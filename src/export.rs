//! Sends finished images out of the application: clipboard and image files.

use std::borrow::Cow;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, thread};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ImageEncoder, RgbaImage};
use serde::{Deserialize, Serialize};
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::error::AppError;

/// Another process may hold the clipboard for a moment, so a few attempts are made.
const CLIPBOARD_ATTEMPTS: u32 = 5;
const CLIPBOARD_RETRY_DELAY: Duration = Duration::from_millis(40);
/// Characters Windows does not allow in file names.
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

pub trait ClipboardSink: Send {
    fn copy_image(&mut self, image: &RgbaImage) -> Result<(), AppError>;
    fn copy_text(&mut self, text: &str) -> Result<(), AppError>;
}

pub struct SystemClipboard;

/// Runs `write`, retrying while another process holds the clipboard.
fn with_clipboard(
    write: impl Fn(&mut arboard::Clipboard) -> Result<(), arboard::Error>,
) -> Result<(), AppError> {
    let mut attempt = 1;
    loop {
        match arboard::Clipboard::new().and_then(|mut clipboard| write(&mut clipboard)) {
            Ok(()) => return Ok(()),
            Err(err) if attempt >= CLIPBOARD_ATTEMPTS => {
                return Err(AppError::Clipboard(err.to_string()));
            }
            Err(_) => thread::sleep(CLIPBOARD_RETRY_DELAY),
        }
        attempt += 1;
    }
}

impl ClipboardSink for SystemClipboard {
    fn copy_image(&mut self, image: &RgbaImage) -> Result<(), AppError> {
        with_clipboard(|clipboard| {
            clipboard.set_image(arboard::ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: Cow::Borrowed(image.as_raw()),
            })
        })
    }

    fn copy_text(&mut self, text: &str) -> Result<(), AppError> {
        with_clipboard(|clipboard| clipboard.set_text(text))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileFormat {
    #[default]
    Png,
    Jpeg,
    Webp,
}

impl FileFormat {
    pub const ALL: [FileFormat; 3] = [FileFormat::Png, FileFormat::Jpeg, FileFormat::Webp];

    pub fn extension(self) -> &'static str {
        match self {
            FileFormat::Png => "png",
            FileFormat::Jpeg => "jpg",
            FileFormat::Webp => "webp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FileFormat::Png => "PNG",
            FileFormat::Jpeg => "JPEG",
            FileFormat::Webp => "WebP",
        }
    }
}

/// How and where an image is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveOptions {
    pub folder: PathBuf,
    pub format: FileFormat,
    pub jpeg_quality: u8,
    pub template: String,
}

/// Local date and time, as used in file names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

impl Timestamp {
    pub fn now() -> Self {
        // SAFETY: GetLocalTime takes no arguments and only returns a value.
        let time = unsafe { GetLocalTime() };
        Self {
            year: time.wYear,
            month: time.wMonth,
            day: time.wDay,
            hour: time.wHour,
            minute: time.wMinute,
            second: time.wSecond,
        }
    }
}

/// `%USERPROFILE%\Pictures\Vexelcap`.
pub fn default_folder() -> PathBuf {
    env::var_os("USERPROFILE")
        .map_or_else(env::temp_dir, PathBuf::from)
        .join("Pictures")
        .join("Vexelcap")
}

/// Expands the `{…}` fields of a template into a file name without extension.
pub fn file_stem(template: &str, time: Timestamp, size: (u32, u32)) -> String {
    let fields = [
        (
            "{date}",
            format!("{:04}-{:02}-{:02}", time.year, time.month, time.day),
        ),
        (
            "{time}",
            format!("{:02}-{:02}-{:02}", time.hour, time.minute, time.second),
        ),
        ("{year}", format!("{:04}", time.year)),
        ("{month}", format!("{:02}", time.month)),
        ("{day}", format!("{:02}", time.day)),
        ("{hour}", format!("{:02}", time.hour)),
        ("{minute}", format!("{:02}", time.minute)),
        ("{second}", format!("{:02}", time.second)),
        ("{width}", size.0.to_string()),
        ("{height}", size.1.to_string()),
    ];
    let expanded = fields
        .iter()
        .fold(template.to_owned(), |text, (field, value)| {
            text.replace(field, value)
        });
    let cleaned: String = expanded
        .chars()
        .map(|c| {
            if FORBIDDEN.contains(&c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    // Windows drops trailing dots and spaces, which would change the name.
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "Vexelcap".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// A path in `folder` that does not exist yet: `name.ext`, `name (2).ext`, …
pub fn free_path(folder: &Path, stem: &str, extension: &str) -> PathBuf {
    let candidate = |n: u32| {
        let name = if n == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({n}).{extension}")
        };
        folder.join(name)
    };
    (1..u32::MAX)
        .map(candidate)
        .find(|path| !path.exists())
        .unwrap_or_else(|| candidate(u32::MAX))
}

pub fn encode(
    image: &RgbaImage,
    format: FileFormat,
    jpeg_quality: u8,
) -> Result<Vec<u8>, AppError> {
    let mut bytes = Vec::new();
    let fail = |err: image::ImageError| AppError::Export(err.to_string());
    match format {
        FileFormat::Png => {
            image
                .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
                .map_err(fail)?;
        }
        FileFormat::Jpeg => {
            // JPEG has no transparency.
            let rgb = DynamicImage::ImageRgba8(image.clone()).into_rgb8();
            JpegEncoder::new_with_quality(&mut bytes, jpeg_quality.clamp(1, 100))
                .encode_image(&rgb)
                .map_err(fail)?;
        }
        FileFormat::Webp => {
            WebPEncoder::new_lossless(&mut bytes)
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(fail)?;
        }
    }
    Ok(bytes)
}

/// Encodes and writes the image; returns the path of the new file.
pub fn save(
    image: &RgbaImage,
    options: &SaveOptions,
    time: Timestamp,
) -> Result<PathBuf, AppError> {
    let bytes = encode(image, options.format, options.jpeg_quality)?;
    let fail = |err: std::io::Error| AppError::Export(err.to_string());
    fs::create_dir_all(&options.folder).map_err(fail)?;
    let stem = file_stem(&options.template, time, image.dimensions());
    let path = free_path(&options.folder, &stem, options.format.extension());
    // `create_new` refuses to replace a file created in the meantime.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(fail)?;
    std::io::Write::write_all(&mut file, &bytes).map_err(fail)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    const TIME: Timestamp = Timestamp {
        year: 2026,
        month: 3,
        day: 7,
        hour: 9,
        minute: 5,
        second: 1,
    };

    fn sample() -> RgbaImage {
        RgbaImage::from_fn(13, 7, |x, y| Rgba([x as u8 * 19, y as u8 * 30, 90, 255]))
    }

    fn temp_folder(name: &str) -> PathBuf {
        env::temp_dir().join(format!("vexelcap-export-{}-{name}", std::process::id()))
    }

    #[test]
    fn every_format_decodes_back_to_the_same_size() {
        for format in FileFormat::ALL {
            let bytes = encode(&sample(), format, 90);
            let decoded = bytes.ok().and_then(|b| image::load_from_memory(&b).ok());
            assert!(
                decoded.is_some_and(|d| (d.width(), d.height()) == (13, 7)),
                "{format:?}"
            );
        }
    }

    #[test]
    fn lossless_formats_keep_every_pixel() {
        for format in [FileFormat::Png, FileFormat::Webp] {
            let decoded = encode(&sample(), format, 90)
                .ok()
                .and_then(|b| image::load_from_memory(&b).ok())
                .map(|d| d.into_rgba8());
            assert_eq!(decoded, Some(sample()), "{format:?}");
        }
    }

    #[test]
    fn template_fields_are_expanded() {
        assert_eq!(
            file_stem("Vexelcap_{date}_{time}", TIME, (1, 2)),
            "Vexelcap_2026-03-07_09-05-01"
        );
        assert_eq!(
            file_stem(
                "{year}{month}{day}-{hour}{minute}{second}-{width}x{height}",
                TIME,
                (640, 480)
            ),
            "20260307-090501-640x480"
        );
    }

    #[test]
    fn forbidden_characters_and_empty_names_are_replaced() {
        assert_eq!(file_stem("a/b:c*?", TIME, (1, 1)), "a_b_c__");
        assert_eq!(file_stem("  name. ", TIME, (1, 1)), "name");
        assert_eq!(file_stem("", TIME, (1, 1)), "Vexelcap");
    }

    #[test]
    fn saving_twice_never_overwrites() {
        let folder = temp_folder("save");
        let options = SaveOptions {
            folder: folder.clone(),
            format: FileFormat::Png,
            jpeg_quality: 90,
            template: "shot".to_owned(),
        };
        let first = save(&sample(), &options, TIME);
        let second = save(&sample(), &options, TIME);
        assert!(first.as_ref().is_ok_and(|p| p.ends_with("shot.png")));
        assert!(second.as_ref().is_ok_and(|p| p.ends_with("shot (2).png")));
        let readable = second.ok().and_then(|p| image::open(p).ok());
        assert!(readable.is_some_and(|i| i.width() == 13));
        let _ = fs::remove_dir_all(folder);
    }
}
