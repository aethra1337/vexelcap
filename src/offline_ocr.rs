//! Text recognition with the OCR engine built into Windows, used when Google Lens cannot be
//! reached. It works without a network, but reads unusual fonts and layouts less reliably.

use image::{imageops, RgbaImage};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

use crate::error::AppError;
use crate::i18n;

/// Small text is read much better after enlarging it.
const UPSCALE_BELOW: u32 = 800;

/// Reads the text in `image` with the languages of the user's Windows profile.
pub fn recognize(image: &RgbaImage) -> Result<String, AppError> {
    let prepared = prepare(image, max_dimension());
    // WinRT calls block on their own thread, away from the window's message loop.
    let reader = std::thread::Builder::new()
        .name("offline-ocr".to_owned())
        .spawn(move || run(&prepared))
        .map_err(|err| fail(&err.to_string()))?;
    let text = reader
        .join()
        .map_err(|_| fail("thread"))?
        .map_err(|err| fail(&err.message()))?;
    if text.trim().is_empty() {
        Err(AppError::NoText)
    } else {
        Ok(text)
    }
}

fn max_dimension() -> u32 {
    OcrEngine::MaxImageDimension().unwrap_or(2600)
}

/// Enlarges small pictures and shrinks those larger than the engine accepts.
fn prepare(image: &RgbaImage, limit: u32) -> RgbaImage {
    let (width, height) = image.dimensions();
    let longest = width.max(height).max(1);
    let factor = if longest > limit {
        limit as f32 / longest as f32
    } else if longest < UPSCALE_BELOW {
        2.0_f32.min(limit as f32 / longest as f32)
    } else {
        1.0
    };
    if (factor - 1.0).abs() < f32::EPSILON {
        return image.clone();
    }
    let scaled = |side: u32| ((side as f32 * factor).round() as u32).max(1);
    imageops::resize(
        image,
        scaled(width),
        scaled(height),
        imageops::FilterType::Triangle,
    )
}

fn run(image: &RgbaImage) -> windows::core::Result<String> {
    let (width, height) = image.dimensions();
    let mut bgra = image.as_raw().clone();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bgra)?;
    let buffer = writer.DetachBuffer()?;
    let side = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        side(width),
        side(height),
        BitmapAlphaMode::Premultiplied,
    )?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let result = engine.RecognizeAsync(&bitmap)?.get()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        lines.push(line.Text()?.to_string());
    }
    Ok(lines.join("\n"))
}

fn fail(detail: &str) -> AppError {
    AppError::Ocr(format!(
        "{}: {detail}",
        i18n::pick("Windows metin tanıma", "Windows text recognition")
    ))
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn small_pictures_are_enlarged_and_large_ones_shrunk() {
        let small = RgbaImage::from_pixel(200, 50, Rgba([255; 4]));
        assert_eq!(prepare(&small, 2600).dimensions(), (400, 100));
        let large = RgbaImage::from_pixel(5200, 100, Rgba([255; 4]));
        assert_eq!(prepare(&large, 2600).dimensions(), (2600, 50));
        let fine = RgbaImage::from_pixel(1000, 500, Rgba([255; 4]));
        assert_eq!(prepare(&fine, 2600).dimensions(), (1000, 500));
    }

    /// Needs an OCR language installed in Windows; run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "uses the Windows OCR engine"]
    fn recognizes_generated_text_offline() {
        let Some(font) = crate::annotate::Font::from_bytes(
            std::fs::read(r"C:\Windows\Fonts\segoeui.ttf").unwrap_or_default(),
        ) else {
            panic!("font missing");
        };
        let base = RgbaImage::from_pixel(520, 120, Rgba([255, 255, 255, 255]));
        let shapes = [crate::annotate::Shape::Text {
            origin: crate::annotate::Point::new(20.0, 30.0),
            text: "Vexelcap offline test".to_owned(),
            color: crate::annotate::Color([0, 0, 0, 255]),
            size: 40.0,
        }];
        let image = crate::annotate::render(&base, &shapes, Some(&font));
        let text = recognize(&image);
        println!("{text:?}");
        assert!(text.is_ok_and(|t| t.contains("Vexelcap") && t.contains("offline")));
    }
}
