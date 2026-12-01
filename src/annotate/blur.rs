//! Blur and pixelate: hide the content of a rectangle.

use image::{imageops, RgbaImage};

use super::Bounds;

const BLUR_SIGMA: f32 = 8.0;
const PIXEL_BLOCK: u32 = 12;

pub fn blur(image: &mut RgbaImage, bounds: Bounds) {
    let Some((x, y, width, height)) = bounds.pixels(image.dimensions()) else {
        return;
    };
    let part = imageops::crop_imm(image, x, y, width, height).to_image();
    let blurred = imageops::fast_blur(&part, BLUR_SIGMA);
    imageops::replace(image, &blurred, i64::from(x), i64::from(y));
}

/// Replaces every block of pixels with its average colour.
pub fn pixelate(image: &mut RgbaImage, bounds: Bounds) {
    let Some((x0, y0, width, height)) = bounds.pixels(image.dimensions()) else {
        return;
    };
    for block_y in (y0..y0 + height).step_by(PIXEL_BLOCK as usize) {
        for block_x in (x0..x0 + width).step_by(PIXEL_BLOCK as usize) {
            let right = (block_x + PIXEL_BLOCK).min(x0 + width);
            let bottom = (block_y + PIXEL_BLOCK).min(y0 + height);
            let mut sum = [0_u64; 4];
            for y in block_y..bottom {
                for x in block_x..right {
                    for (total, value) in sum.iter_mut().zip(image.get_pixel(x, y).0) {
                        *total += u64::from(value);
                    }
                }
            }
            let count = u64::from((right - block_x) * (bottom - block_y));
            let average = sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX));
            for y in block_y..bottom {
                for x in block_x..right {
                    image.get_pixel_mut(x, y).0 = average;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::super::Point;
    use super::*;

    fn stripes() -> RgbaImage {
        RgbaImage::from_fn(48, 48, |x, _| {
            if x % 2 == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        })
    }

    fn area(min: f32, max: f32) -> Bounds {
        Bounds::from_corners(Point::new(min, min), Point::new(max, max))
    }

    #[test]
    fn pixelate_makes_blocks_uniform_and_leaves_the_rest() {
        let mut image = stripes();
        pixelate(&mut image, area(0.0, 24.0));
        assert_eq!(image.get_pixel(0, 0), image.get_pixel(11, 11));
        assert_eq!(image.get_pixel(3, 3).0, [127, 127, 127, 255]);
        assert_ne!(image.get_pixel(30, 30), image.get_pixel(31, 30));
    }

    #[test]
    fn blur_smooths_stripes_inside_the_area_only() {
        let mut image = stripes();
        blur(&mut image, area(8.0, 40.0));
        let difference = |x: u32| {
            i32::from(image.get_pixel(x, 24).0[0]) - i32::from(image.get_pixel(x + 1, 24).0[0])
        };
        assert!(difference(24).abs() < 40, "{}", difference(24));
        assert_eq!(difference(2).abs(), 255);
    }

    #[test]
    fn areas_outside_the_image_do_nothing() {
        let mut image = stripes();
        let original = image.clone();
        pixelate(&mut image, area(100.0, 200.0));
        blur(&mut image, area(-20.0, -5.0));
        assert_eq!(image, original);
    }
}
