//! Uploads images to an anonymous file host and returns the public link.
//!
//! qu.ax is tried first and keeps files for 30 days. When it cannot be reached or refuses the
//! file, tmpfiles.org is used instead, which keeps them for an hour. Neither needs an account.
//! x0.at, used before, went offline; Litterbox links do not open on some networks.

use image::RgbaImage;
use serde_json::Value;

use crate::error::AppError;
use crate::export::{self, FileFormat};
use crate::i18n;
use crate::net;

const BOUNDARY: &str = "----VexelcapBoundary7MA4YWxkTrZu0gW";

/// One file host: where to send the file and where its reply keeps the link.
#[derive(Clone, Copy)]
struct Host {
    name: &'static str,
    host: &'static str,
    path: &'static str,
    /// Name of the multipart field that carries the file.
    field: &'static str,
    /// JSON pointer to the link in the reply.
    link: &'static str,
    /// How long the file stays online, in Turkish and English.
    kept: (&'static str, &'static str),
}

const HOSTS: [Host; 2] = [
    Host {
        name: "qu.ax",
        host: "qu.ax",
        path: "/upload.php",
        field: "files[]",
        link: "/files/0/url",
        kept: ("30 gün", "30 days"),
    },
    Host {
        name: "tmpfiles.org",
        host: "tmpfiles.org",
        path: "/api/v1/upload",
        field: "file",
        link: "/data/url",
        kept: ("1 saat", "1 hour"),
    },
];

/// A finished upload.
pub struct Uploaded {
    pub link: String,
    /// How long the link works, in the interface language.
    pub kept: &'static str,
}

fn multipart(field: &str, png: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(png.len() + 256);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; \
             filename=\"vexelcap.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The `https://` link at `pointer` in a JSON reply.
fn link_in(reply: &str, pointer: &str) -> Option<String> {
    let value: Value = serde_json::from_str(reply).ok()?;
    let link = value.pointer(pointer)?.as_str()?;
    link.starts_with("https://").then(|| link.to_owned())
}

fn send(host: &Host, png: &[u8]) -> Result<String, AppError> {
    let headers = format!("Content-Type: multipart/form-data; boundary={BOUNDARY}");
    let response =
        net::post(host.host, host.path, &headers, &multipart(host.field, png)).map_err(|err| {
            match err {
                AppError::Network(reason) => AppError::Network(format!("{}: {reason}", host.name)),
                other => other,
            }
        })?;
    let reply = String::from_utf8_lossy(&response.body);
    let reply = reply.trim();
    match (response.status, link_in(reply, host.link)) {
        (200, Some(link)) => Ok(link),
        (status, _) => {
            let detail: String = reply.chars().take(180).collect();
            Err(AppError::Network(format!(
                "{} HTTP {status}: {detail}",
                host.name
            )))
        }
    }
}

/// Uploads the image as PNG to the first host that accepts it.
pub fn upload(image: &RgbaImage) -> Result<Uploaded, AppError> {
    let png = export::encode(image, FileFormat::Png, 100)?;
    upload_to(&HOSTS, &png)
}

fn upload_to(hosts: &[Host], png: &[u8]) -> Result<Uploaded, AppError> {
    let mut failures = Vec::new();
    for host in hosts {
        match send(host, png) {
            Ok(link) => {
                if !failures.is_empty() {
                    crate::log::info(&format!(
                        "upload: used {} after {}",
                        host.name,
                        failures.join("; ")
                    ));
                }
                return Ok(Uploaded {
                    link,
                    kept: i18n::pick(host.kept.0, host.kept.1),
                });
            }
            Err(AppError::Network(reason)) => failures.push(reason),
            Err(other) => return Err(other),
        }
    }
    Err(AppError::Network(failures.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_body_has_the_file_and_ends_with_the_closing_boundary() {
        let body = multipart("files[]", b"\x89PNG-bytes");
        let text = String::from_utf8_lossy(&body);
        assert!(text.starts_with(&format!("--{BOUNDARY}\r\n")));
        assert!(text.contains(
            "name=\"files[]\"; filename=\"vexelcap.png\"\r\nContent-Type: image/png\r\n\r\n"
        ));
        assert!(text.ends_with(&format!("PNG-bytes\r\n--{BOUNDARY}--\r\n")));
    }

    #[test]
    fn finds_the_link_in_each_hosts_reply() {
        let quax =
            r#"{"files":[{"duplicate":false,"url":"https:\/\/qu.ax\/4YUFp"}],"success":true}"#;
        assert_eq!(
            link_in(quax, HOSTS[0].link),
            Some("https://qu.ax/4YUFp".to_owned())
        );
        let tmpfiles =
            r#"{"status":"success","data":{"url":"https://tmpfiles.org/abc/vexelcap.png"}}"#;
        assert_eq!(
            link_in(tmpfiles, HOSTS[1].link),
            Some("https://tmpfiles.org/abc/vexelcap.png".to_owned())
        );
    }

    #[test]
    fn rejects_replies_without_a_secure_link() {
        assert_eq!(link_in("File is too large", "/files/0/url"), None);
        assert_eq!(link_in(r#"{"success":false}"#, "/files/0/url"), None);
        assert_eq!(
            link_in(r#"{"files":[{"url":"http://qu.ax/x"}]}"#, "/files/0/url"),
            None
        );
    }

    /// Sends a 2×2 test image to every host; run by hand with
    /// `cargo test -- --ignored live_upload`.
    #[test]
    #[ignore = "uploads to qu.ax and tmpfiles.org"]
    fn live_upload() {
        let image = RgbaImage::from_pixel(2, 2, image::Rgba([255, 107, 53, 255]));
        let png = export::encode(&image, FileFormat::Png, 100).unwrap();
        for host in &HOSTS {
            let link = send(host, &png).unwrap_or_else(|err| panic!("{}: {err}", host.name));
            assert!(
                link.starts_with(&format!("https://{}/", host.host)),
                "{link}"
            );
        }
    }

    /// An unreachable host is skipped for the next one, and when all fail the error names
    /// each of them; run by hand with `cargo test -- --ignored live_fallback`.
    #[test]
    #[ignore = "uploads to tmpfiles.org"]
    fn live_fallback() {
        let image = RgbaImage::from_pixel(2, 2, image::Rgba([255, 107, 53, 255]));
        let png = export::encode(&image, FileFormat::Png, 100).unwrap();
        let unreachable = Host {
            host: "vexelcap-upload-test.invalid",
            ..HOSTS[0]
        };
        let uploaded = upload_to(&[unreachable, HOSTS[1]], &png).expect("fallback failed");
        assert!(
            uploaded.link.starts_with("https://tmpfiles.org/"),
            "{}",
            uploaded.link
        );

        let both_down = [
            unreachable,
            Host {
                host: "vexelcap-upload-test-2.invalid",
                ..HOSTS[1]
            },
        ];
        let Err(AppError::Network(reason)) = upload_to(&both_down, &png) else {
            panic!("expected a network error");
        };
        assert!(
            reason.contains("qu.ax") && reason.contains("tmpfiles.org"),
            "{reason}"
        );
    }
}
