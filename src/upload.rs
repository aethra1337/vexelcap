//! Uploads images to x0.at, an open-source file host that needs no account.
//!
//! It keeps files for 3 to 100 days depending on their size; screenshots stay close to 100.
//! Litterbox, used before, began rejecting uploads from unregistered programs.

use image::RgbaImage;

use crate::error::AppError;
use crate::export::{self, FileFormat};
use crate::net;

const HOST: &str = "x0.at";
const PATH: &str = "/";
const BOUNDARY: &str = "----VexelcapBoundary7MA4YWxkTrZu0gW";

fn multipart(png: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(png.len() + 256);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"vexelcap.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The first `http(s)://` address in the server's reply.
fn link_in(reply: &str) -> Option<String> {
    let start = reply.find("https://").or_else(|| reply.find("http://"))?;
    let link: String = reply[start..]
        .chars()
        .take_while(|c| !c.is_whitespace())
        .collect();
    Some(link)
}

/// Uploads the image as PNG and returns its public link.
pub fn upload(image: &RgbaImage) -> Result<String, AppError> {
    let png = export::encode(image, FileFormat::Png, 100)?;
    let headers = format!("Content-Type: multipart/form-data; boundary={BOUNDARY}");
    let response = net::post(HOST, PATH, &headers, &multipart(&png))?;
    let reply = String::from_utf8_lossy(&response.body);
    let reply = reply.trim();
    match (response.status, link_in(reply)) {
        (200, Some(link)) => Ok(link),
        (status, _) => {
            let detail: String = reply.chars().take(180).collect();
            Err(AppError::Network(format!("x0.at HTTP {status}: {detail}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_body_has_the_file_and_ends_with_the_closing_boundary() {
        let body = multipart(b"\x89PNG-bytes");
        let text = String::from_utf8_lossy(&body);
        assert!(text.starts_with(&format!("--{BOUNDARY}\r\n")));
        assert!(text.contains(
            "name=\"file\"; filename=\"vexelcap.png\"\r\nContent-Type: image/png\r\n\r\n"
        ));
        assert!(text.ends_with(&format!("PNG-bytes\r\n--{BOUNDARY}--\r\n")));
    }

    #[test]
    fn finds_the_link_in_the_reply() {
        assert_eq!(
            link_in("https://x0.at/ACjR.png\n"),
            Some("https://x0.at/ACjR.png".to_owned())
        );
        assert_eq!(link_in("File is too large"), None);
    }

    /// Sends a 2×2 test image; run by hand with `cargo test -- --ignored live_upload`.
    #[test]
    #[ignore = "uploads to x0.at"]
    fn live_upload() {
        let image = RgbaImage::from_pixel(2, 2, image::Rgba([255, 107, 53, 255]));
        let link = upload(&image).expect("upload failed");
        assert!(link.starts_with("https://x0.at/"), "{link}");
    }
}
