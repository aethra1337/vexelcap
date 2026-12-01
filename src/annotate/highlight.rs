//! Highlighter: a translucent filled rectangle, like a marker pen over text.

use image::RgbaImage;

use super::{Bounds, Color, Mask, Point};

/// Opacity of the highlighter colour.
pub const ALPHA: u8 = 96;

/// The area a drag from `start` to `end` marks. A drag along a line of text is flatter than
/// the text, so the area is at least a band as tall as a line of text, centred on the drag.
pub fn band(start: Point, end: Point, stroke_width: f32) -> Bounds {
    let bounds = Bounds::from_corners(start, end);
    let tallest = 12.0 + stroke_width * 3.0;
    if bounds.height() >= tallest {
        return bounds;
    }
    let middle = (bounds.min.y + bounds.max.y) / 2.0;
    Bounds {
        min: Point::new(bounds.min.x, middle - tallest / 2.0),
        max: Point::new(bounds.max.x, middle + tallest / 2.0),
    }
}

pub fn draw(image: &mut RgbaImage, bounds: Bounds, color: Color) {
    let Some(mut mask) = Mask::new(image, bounds) else {
        return;
    };
    mask.fill(bounds);
    mask.blend(image, color.with_alpha(ALPHA));
}

#[cfg(test)]
mod tests {
    use super::super::tests::{pixel, white, WHITE};
    use super::*;

    #[test]
    fn flat_drags_become_a_band_and_tall_ones_stay() {
        let flat = band(Point::new(10.0, 50.0), Point::new(90.0, 50.0), 4.0);
        assert_eq!((flat.min.x, flat.max.x), (10.0, 90.0));
        assert_eq!((flat.min.y, flat.max.y), (38.0, 62.0));
        let tall = band(Point::new(10.0, 10.0), Point::new(90.0, 60.0), 4.0);
        assert_eq!(
            tall,
            Bounds::from_corners(Point::new(10.0, 10.0), Point::new(90.0, 60.0))
        );
    }

    #[test]
    fn tints_inside_and_keeps_the_underlying_pixels_visible() {
        let mut image = white(20, 20);
        let yellow = Color([255, 220, 0, 255]);
        draw(
            &mut image,
            Bounds::from_corners(Point::new(5.0, 5.0), Point::new(15.0, 15.0)),
            yellow,
        );
        let [r, g, b, a] = pixel(&image, 10, 10);
        assert_eq!((r, a), (255, 255));
        assert!(g < 255 && b > 100 && b < 255, "{g} {b}");
        assert_eq!(pixel(&image, 2, 2), WHITE);
        assert_eq!(pixel(&image, 15, 10), WHITE);
    }
}
