//! Text drawn with a system font.

use std::sync::Arc;

use ab_glyph::{point, Font as _, FontArc, PxScale, PxScaleFont, ScaleFont};
use image::RgbaImage;

use super::{Bounds, Color, Mask, Point};

/// A cheaply cloneable font.
#[derive(Clone)]
pub struct Font(Arc<FontArc>);

impl Font {
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        FontArc::try_from_vec(bytes)
            .ok()
            .map(|font| Self(Arc::new(font)))
    }
}

/// Width and height of `text` at `size` pixels; lines are separated by `\n`.
pub fn measure(font: &Font, text: &str, size: f32) -> (f32, f32) {
    let scaled = font.0.as_scaled(PxScale::from(size));
    let line_height = scaled.height() + scaled.line_gap();
    let width = text
        .split('\n')
        .map(|line| line_width(&scaled, line))
        .fold(0.0, f32::max);
    let lines = text.split('\n').count() as f32;
    (width, scaled.height() + line_height * (lines - 1.0))
}

fn line_width(scaled: &PxScaleFont<&FontArc>, line: &str) -> f32 {
    let mut width = 0.0;
    let mut previous = None;
    for character in line.chars() {
        let id = scaled.glyph_id(character);
        if let Some(previous) = previous {
            width += scaled.kern(previous, id);
        }
        width += scaled.h_advance(id);
        previous = Some(id);
    }
    width
}

pub fn draw(
    image: &mut RgbaImage,
    font: &Font,
    origin: Point,
    text: &str,
    color: Color,
    size: f32,
) {
    let (width, height) = measure(font, text, size);
    let area = Bounds::from_corners(origin, origin + Point::new(width, height));
    let Some(mut mask) = Mask::new(image, area.expand(size)) else {
        return;
    };
    let scaled = font.0.as_scaled(PxScale::from(size));
    let line_height = scaled.height() + scaled.line_gap();
    for (index, line) in text.split('\n').enumerate() {
        let baseline = origin.y + scaled.ascent() + line_height * index as f32;
        let mut x = origin.x;
        let mut previous = None;
        for character in line.chars() {
            let id = scaled.glyph_id(character);
            if let Some(previous) = previous {
                x += scaled.kern(previous, id);
            }
            let glyph = id.with_scale_and_position(size, point(x, baseline));
            if let Some(outline) = font.0.outline_glyph(glyph) {
                let corner = outline.px_bounds().min;
                outline.draw(|gx, gy, coverage| {
                    let px = corner.x as i64 + i64::from(gx);
                    let py = corner.y as i64 + i64::from(gy);
                    mask.add(px, py, coverage);
                });
            }
            x += scaled.h_advance(id);
            previous = Some(id);
        }
    }
    mask.blend(image, color);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{white, RED, WHITE};
    use super::*;

    pub fn system_font() -> Option<Font> {
        let windows = std::env::var_os("WINDIR")?;
        let bytes = std::fs::read(std::path::Path::new(&windows).join("Fonts/segoeui.ttf")).ok()?;
        Font::from_bytes(bytes)
    }

    #[test]
    fn text_is_drawn_inside_its_measured_box() {
        let Some(font) = system_font() else {
            panic!("Segoe UI not found");
        };
        let (width, height) = measure(&font, "Ağ", 20.0);
        assert!(
            width > 15.0 && width < 40.0 && (20.0..32.0).contains(&height),
            "{width} x {height}"
        );
        let mut image = white(80, 40);
        draw(&mut image, &font, Point::new(10.0, 5.0), "Ağ", RED, 20.0);
        let mut inside = 0;
        for (x, y, pixel) in image.enumerate_pixels() {
            if pixel.0 != WHITE {
                let within_x = (x as f32) >= 9.0 && (x as f32) <= 10.0 + width + 1.0;
                assert!(within_x && (y as f32) <= 5.0 + height + 1.0, "({x}, {y})");
                inside += 1;
            }
        }
        assert!(inside > 30, "{inside}");
    }

    #[test]
    fn more_lines_are_taller() {
        let Some(font) = system_font() else {
            panic!("Segoe UI not found");
        };
        let (_, one) = measure(&font, "a", 16.0);
        let (_, two) = measure(&font, "a\nb", 16.0);
        assert!(two > one * 1.8);
    }
}
