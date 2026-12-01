//! Ellipse outline, drawn as a closed polyline.

use std::f32::consts::TAU;

use image::RgbaImage;

use super::{stroke, Bounds, Color, Point};

/// Points around the ellipse inscribed in `bounds`; the first point is repeated at the end.
pub fn outline(bounds: Bounds) -> Vec<Point> {
    let center = Point::new(
        (bounds.min.x + bounds.max.x) / 2.0,
        (bounds.min.y + bounds.max.y) / 2.0,
    );
    let (rx, ry) = (bounds.width() / 2.0, bounds.height() / 2.0);
    // About one point every four pixels of circumference keeps the curve smooth.
    let steps = ((rx + ry) * TAU / 8.0).clamp(24.0, 512.0) as usize;
    (0..=steps)
        .map(|i| {
            let angle = i as f32 / steps as f32 * TAU;
            Point::new(center.x + rx * angle.cos(), center.y + ry * angle.sin())
        })
        .collect()
}

pub fn draw(image: &mut RgbaImage, bounds: Bounds, color: Color, width: f32) {
    stroke(image, &outline(bounds), color, width);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{pixel, white, RED, WHITE};
    use super::*;

    #[test]
    fn touches_the_middle_of_each_side_but_not_the_corners() {
        let mut image = white(50, 30);
        let bounds = Bounds::from_corners(Point::new(5.0, 5.0), Point::new(45.0, 25.0));
        draw(&mut image, bounds, RED, 3.0);
        for (x, y) in [(5, 15), (44, 14), (25, 5), (25, 24)] {
            assert_eq!(pixel(&image, x, y), [255, 0, 0, 255], "({x}, {y})");
        }
        assert_eq!(pixel(&image, 6, 6), WHITE);
        assert_eq!(pixel(&image, 25, 15), WHITE);
    }

    #[test]
    fn outline_is_closed() {
        let points = outline(Bounds::from_corners(
            Point::new(0.0, 0.0),
            Point::new(8.0, 4.0),
        ));
        assert!(points.len() > 24);
        let gap = points[0] - points[points.len() - 1];
        assert!(gap.length() < 0.001);
    }
}
