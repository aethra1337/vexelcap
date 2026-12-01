//! Numbered step marker: a filled circle with a white number.

use image::RgbaImage;

use super::{text, Bounds, Color, Font, Mask, Point};

const NUMBER_COLOR: Color = Color([255, 255, 255, 255]);

/// Font size of the number relative to the circle's radius.
pub const NUMBER_SCALE: f32 = 1.1;

pub fn draw(
    image: &mut RgbaImage,
    font: Option<&Font>,
    center: Point,
    number: u32,
    color: Color,
    radius: f32,
) {
    let area = Bounds::from_corners(center, center).expand(radius + 1.0);
    let Some(mut mask) = Mask::new(image, area) else {
        return;
    };
    mask.disc(center, radius);
    mask.blend(image, color);
    if let Some(font) = font {
        let label = number.to_string();
        let size = radius * NUMBER_SCALE;
        let (width, height) = text::measure(font, &label, size);
        let origin = center - Point::new(width / 2.0, height / 2.0);
        text::draw(image, font, origin, &label, NUMBER_COLOR, size);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{pixel, white, RED, WHITE};
    use super::super::text::tests::system_font;
    use super::*;

    #[test]
    fn draws_a_circle_with_a_white_number() {
        let font = system_font();
        let mut image = white(60, 60);
        draw(
            &mut image,
            font.as_ref(),
            Point::new(30.0, 30.0),
            7,
            RED,
            20.0,
        );
        assert_eq!(pixel(&image, 30, 12), [255, 0, 0, 255]);
        assert_eq!(pixel(&image, 2, 2), WHITE);
        // Red pixels have no green; the white number adds it back.
        let light_inside = (20..40)
            .flat_map(|y| (20..40).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel(&image, x, y)[1] > 128)
            .count();
        assert!(light_inside > 10, "{light_inside}");
    }
}
