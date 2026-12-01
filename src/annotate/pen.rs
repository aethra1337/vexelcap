//! Freehand pen stroke.

use image::RgbaImage;

use super::{stroke, Color, Point};

pub fn draw(image: &mut RgbaImage, points: &[Point], color: Color, width: f32) {
    stroke(image, points, color, width);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{pixel, white, WHITE};
    use super::*;

    #[test]
    fn overlapping_semi_transparent_strokes_blend_once() {
        let mut image = white(20, 20);
        let blue = Color([0, 0, 255, 128]);
        let back_and_forth = [
            Point::new(2.0, 10.0),
            Point::new(18.0, 10.0),
            Point::new(2.0, 10.0),
        ];
        draw(&mut image, &back_and_forth, blue, 4.0);
        let [r, g, b, _] = pixel(&image, 10, 10);
        assert_eq!((r, g, b), (127, 127, 255));
    }

    #[test]
    fn a_single_click_leaves_a_dot() {
        let mut image = white(10, 10);
        draw(
            &mut image,
            &[Point::new(5.0, 5.0)],
            Color([0, 0, 0, 255]),
            4.0,
        );
        assert_eq!(pixel(&image, 5, 5), [0, 0, 0, 255]);
        assert_eq!(pixel(&image, 0, 0), WHITE);
    }
}
