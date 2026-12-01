//! Arrow: a line with a filled triangular head at its end.

use image::RgbaImage;

use super::{Bounds, Color, Mask, Point};

/// The corners of the head and the point where the shaft meets it.
pub fn head(from: Point, to: Point, width: f32) -> ([Point; 3], Point) {
    let along = to - from;
    let length = along.length();
    if length < f32::EPSILON {
        return ([to; 3], to);
    }
    let direction = along * (1.0 / length);
    let normal = Point::new(-direction.y, direction.x);
    // The head never takes more than half of the arrow.
    let head_length = (width * 4.0 + 6.0).min(length * 0.5);
    let base = to - direction * head_length;
    let half_width = head_length * 0.6;
    (
        [to, base + normal * half_width, base - normal * half_width],
        base,
    )
}

pub fn draw(image: &mut RgbaImage, from: Point, to: Point, color: Color, width: f32) {
    let (corners, base) = head(from, to, width);
    let area = Bounds::from_corners(from, to).expand(width * 4.0 + 8.0);
    let Some(mut mask) = Mask::new(image, area) else {
        return;
    };
    mask.segment(from, base, width);
    mask.triangle(corners);
    mask.blend(image, color);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{pixel, white, RED, WHITE};
    use super::*;

    #[test]
    fn head_points_at_the_end_and_stays_within_the_arrow() {
        let (corners, base) = head(Point::new(0.0, 0.0), Point::new(100.0, 0.0), 3.0);
        assert_eq!(corners[0], Point::new(100.0, 0.0));
        assert!((base.x - 82.0).abs() < 0.01 && base.y == 0.0);
        assert!(corners[1].y > 0.0 && corners[2].y < 0.0);
        let (_, short_base) = head(Point::new(0.0, 0.0), Point::new(10.0, 0.0), 3.0);
        assert!((short_base.x - 5.0).abs() < 0.01);
    }

    #[test]
    fn draws_shaft_and_wide_head() {
        let mut image = white(60, 30);
        draw(
            &mut image,
            Point::new(5.0, 15.0),
            Point::new(55.0, 15.0),
            RED,
            2.0,
        );
        assert_eq!(pixel(&image, 20, 15), [255, 0, 0, 255]);
        // The head is wider than the shaft.
        assert_eq!(pixel(&image, 46, 19), [255, 0, 0, 255]);
        assert_eq!(pixel(&image, 20, 19), WHITE);
    }
}
