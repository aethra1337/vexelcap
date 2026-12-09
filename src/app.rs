//! UI-independent application logic: what happens to a captured or edited image.

use std::time::Instant;

use image::RgbaImage;

use crate::capture::{CaptureBackend, ScreenArea};
use crate::error::AppError;
use crate::export::{self, ClipboardSink, SaveOptions, Timestamp};
use crate::i18n::{self, fill};
use crate::{ocr, offline_ocr, upload};

pub const APP_NAME: &str = "Vexelcap";

/// Something the user can trigger from a shortcut or the tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    CaptureRegion,
    CaptureFullscreen,
    /// Copies the window in front, without opening the editor.
    CaptureWindow,
    /// Copies the area selected last time again, without opening the editor.
    RepeatRegion,
}

impl Action {
    pub const ALL: [Action; 4] = [
        Action::CaptureRegion,
        Action::CaptureFullscreen,
        Action::CaptureWindow,
        Action::RepeatRegion,
    ];

    pub fn label(self) -> &'static str {
        let text = i18n::text();
        match self {
            Action::CaptureRegion => text.capture_region,
            Action::CaptureFullscreen => text.capture_fullscreen,
            Action::CaptureWindow => text.capture_window,
            Action::RepeatRegion => text.repeat_region,
        }
    }
}

/// What to do with an image the user finished editing.
pub enum Request {
    Copy(RgbaImage),
    Save(RgbaImage, SaveOptions),
    /// Recognises the text with Google Lens using this API key and copies it.
    Ocr(RgbaImage, String),
    /// Uploads the image and copies its link.
    Upload(RgbaImage),
}

/// Runs a request; returns the message shown to the user.
pub fn execute(request: Request, clipboard: &mut dyn ClipboardSink) -> Result<String, AppError> {
    let text = i18n::text();
    match request {
        Request::Copy(image) => copy(&image, clipboard, Instant::now()),
        Request::Save(image, options) => {
            let path = export::save(&image, &options, Timestamp::now())?;
            Ok(fill(text.saved, &[&path.display()]))
        }
        Request::Ocr(image, api_key) => {
            let (recognised, message) = match ocr::recognize(&image, &api_key) {
                Ok(recognised) => (recognised, text.text_copied),
                // Google Lens reads more reliably, so Windows OCR only steps in when Lens
                // cannot be reached or refuses the request.
                Err(AppError::Network(reason)) => {
                    crate::log::info(&format!(
                        "Google Lens unavailable, using Windows OCR: {reason}"
                    ));
                    match offline_ocr::recognize(&image) {
                        Ok(recognised) => (recognised, text.text_copied_offline),
                        Err(AppError::NoText) => return Err(AppError::NoText),
                        Err(local) => {
                            return Err(AppError::Network(format!("{reason}; {local}")));
                        }
                    }
                }
                Err(other) => return Err(other),
            };
            clipboard.copy_text(&recognised)?;
            Ok(fill(message, &[&recognised.chars().count()]))
        }
        Request::Upload(image) => {
            let uploaded = upload::upload(&image)?;
            clipboard.copy_text(&uploaded.link)?;
            Ok(fill(text.uploaded, &[&uploaded.link, &uploaded.kept]))
        }
    }
}

/// Captures every monitor straight to the clipboard.
pub fn copy_fullscreen(
    backend: &mut dyn CaptureBackend,
    clipboard: &mut dyn ClipboardSink,
) -> Result<String, AppError> {
    let started = Instant::now();
    let frame = backend.capture_desktop()?;
    copy(&frame.image, clipboard, started)
}

/// Captures the desktop and copies the part of it at `area` to the clipboard.
pub fn copy_area(
    backend: &mut dyn CaptureBackend,
    clipboard: &mut dyn ClipboardSink,
    area: ScreenArea,
) -> Result<String, AppError> {
    let started = Instant::now();
    let frame = backend.capture_desktop()?;
    let image = frame
        .region_of(area)
        .and_then(|region| crate::capture::crop(&frame.image, region))
        .ok_or_else(|| AppError::Capture(i18n::text().area_outside.to_owned()))?;
    copy(&image, clipboard, started)
}

fn copy(
    image: &RgbaImage,
    clipboard: &mut dyn ClipboardSink,
    started: Instant,
) -> Result<String, AppError> {
    clipboard.copy_image(image)?;
    let millis = started.elapsed().as_millis();
    Ok(fill(
        i18n::text().copied,
        &[&image.width(), &image.height(), &millis],
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::capture::mock::MockBackend;

    #[derive(Default)]
    struct MockClipboard {
        images: Arc<Mutex<Vec<(u32, u32)>>>,
        fail: bool,
    }

    impl ClipboardSink for MockClipboard {
        fn copy_image(&mut self, image: &RgbaImage) -> Result<(), AppError> {
            if self.fail {
                return Err(AppError::Clipboard("busy".to_owned()));
            }
            if let Ok(mut images) = self.images.lock() {
                images.push(image.dimensions());
            }
            Ok(())
        }

        fn copy_text(&mut self, _text: &str) -> Result<(), AppError> {
            Ok(())
        }
    }

    #[test]
    fn fullscreen_capture_is_copied_to_the_clipboard() {
        let mut clipboard = MockClipboard::default();
        let message = copy_fullscreen(&mut MockBackend { fail: false }, &mut clipboard);
        assert!(message.is_ok_and(|m| m.contains("16 × 9")));
        assert!(clipboard.images.lock().is_ok_and(|c| *c == [(16, 9)]));
    }

    #[test]
    fn capture_and_clipboard_failures_are_reported() {
        let mut clipboard = MockClipboard::default();
        let failed = copy_fullscreen(&mut MockBackend { fail: true }, &mut clipboard);
        assert!(failed.is_err_and(|e| e.to_string().contains("mock failure")));
        clipboard.fail = true;
        let busy = execute(Request::Copy(RgbaImage::new(2, 2)), &mut clipboard);
        assert!(busy.is_err_and(|e| e.to_string().contains("busy")));
    }

    #[test]
    fn save_writes_a_file_and_names_it() {
        let folder = std::env::temp_dir().join(format!("vexelcap-app-{}", std::process::id()));
        let options = SaveOptions {
            folder: folder.clone(),
            format: export::FileFormat::Jpeg,
            jpeg_quality: 80,
            template: "x".to_owned(),
        };
        let mut clipboard = MockClipboard::default();
        let message = execute(Request::Save(RgbaImage::new(6, 3), options), &mut clipboard);
        assert!(message.is_ok_and(|m| m.contains("x.jpg")));
        assert!(folder.join("x.jpg").exists());
        assert!(clipboard.images.lock().is_ok_and(|c| c.is_empty()));
        let _ = std::fs::remove_dir_all(folder);
    }
}
