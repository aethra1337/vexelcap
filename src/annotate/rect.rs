//! Rectangle outline.

use image::RgbaImage;

use super::{stroke, Bounds, Color, Point};

pub fn draw(image: &mut RgbaImage, bounds: Bounds, color: Color, width: f32) {
    let Bounds { min, max } = bounds;
    let corners = [
        min,
        Point::new(max.x, min.y),
        max,
        Point::new(min.x, max.y),
        min,
    ];
    stroke(image, &corners, color, width);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{pixel, white, RED, WHITE};
    use super::*;

    #[test]
    fn draws_the_border_but_not_the_inside() {
        let mut image = white(40, 40);
        let bounds = Bounds::from_corners(Point::new(30.0, 30.0), Point::new(10.0, 10.0));
        draw(&mut image, bounds, RED, 2.0);
        for (x, y) in [(9, 20), (10, 20), (29, 20), (20, 9), (20, 29)] {
            assert_eq!(pixel(&image, x, y), [255, 0, 0, 255], "({x}, {y})");
        }
        assert_eq!(pixel(&image, 20, 20), WHITE);
        assert_eq!(pixel(&image, 2, 2), WHITE);
    }
}
