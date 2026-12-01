//! Screen capture abstraction, independent of the underlying Windows API.

pub mod gdi;

use image::{imageops, RgbaImage};

use crate::error::AppError;

/// A captured image and its position on the virtual desktop, in physical pixels.
pub struct Frame {
    pub origin_x: i32,
    pub origin_y: i32,
    pub image: RgbaImage,
}

/// A rectangle in the pixel coordinates of a captured image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Copies a part of an image; `None` if the region is empty or reaches outside it.
pub fn crop(image: &RgbaImage, region: Region) -> Option<RgbaImage> {
    let right = region.x.checked_add(region.width)?;
    let bottom = region.y.checked_add(region.height)?;
    let empty = region.width == 0 || region.height == 0;
    if empty || right > image.width() || bottom > image.height() {
        return None;
    }
    Some(imageops::crop_imm(image, region.x, region.y, region.width, region.height).to_image())
}

pub trait CaptureBackend: Send {
    /// Captures every monitor as a single image.
    fn capture_desktop(&mut self) -> Result<Frame, AppError>;

    /// Blocks until windows hidden just before this call have left the screen.
    fn wait_for_compositor(&mut self) {}
}

/// Converts GDI's BGRX bytes to opaque RGBA in place.
pub fn bgra_to_rgba(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = u8::MAX;
    }
}

#[cfg(test)]
pub mod mock {
    use image::{Rgba, RgbaImage};

    use super::{CaptureBackend, Frame};
    use crate::error::AppError;

    /// Returns a small frame in which every pixel encodes its own coordinates.
    pub struct MockBackend {
        pub fail: bool,
    }

    impl CaptureBackend for MockBackend {
        fn capture_desktop(&mut self) -> Result<Frame, AppError> {
            if self.fail {
                return Err(AppError::Capture("mock failure".to_owned()));
            }
            Ok(Frame {
                origin_x: -8,
                origin_y: 0,
                image: RgbaImage::from_fn(16, 9, |x, y| Rgba([x as u8, y as u8, 0, 255])),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::MockBackend;
    use super::*;

    #[test]
    fn swaps_red_and_blue_and_forces_opacity() {
        let mut pixels = [1, 2, 3, 0, 10, 20, 30, 40];
        bgra_to_rgba(&mut pixels);
        assert_eq!(pixels, [3, 2, 1, 255, 30, 20, 10, 255]);
    }

    #[test]
    fn mock_backend_returns_a_frame() {
        let frame = MockBackend { fail: false }.capture_desktop();
        assert!(frame.is_ok_and(|f| f.image.dimensions() == (16, 9) && f.origin_x == -8));
    }

    #[test]
    fn crop_returns_exactly_the_requested_pixels() {
        let region = Region {
            x: 3,
            y: 2,
            width: 4,
            height: 5,
        };
        let cropped = MockBackend { fail: false }
            .capture_desktop()
            .ok()
            .and_then(|frame| crop(&frame.image, region));
        assert!(cropped.is_some_and(|image| {
            image.dimensions() == (4, 5)
                && image.get_pixel(0, 0).0 == [3, 2, 0, 255]
                && image.get_pixel(3, 4).0 == [6, 6, 0, 255]
        }));
    }

    #[test]
    fn crop_rejects_empty_and_outside_regions() {
        let Ok(frame) = MockBackend { fail: false }.capture_desktop() else {
            panic!("mock capture failed");
        };
        for (x, y, width, height) in [
            (0, 0, 0, 4),
            (13, 0, 4, 4),
            (0, 6, 4, 4),
            (u32::MAX, 0, 2, 2),
        ] {
            let region = Region {
                x,
                y,
                width,
                height,
            };
            assert!(crop(&frame.image, region).is_none(), "{region:?}");
        }
    }
}
