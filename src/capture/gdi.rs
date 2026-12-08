//! GDI BitBlt capture of the whole virtual desktop.

use std::ffi::c_void;
use std::ptr;

use image::RgbaImage;
use windows::Win32::Foundation::{HANDLE, HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, GetWindowRect, IsIconic, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use super::{bgra_to_rgba, CaptureBackend, Frame, ScreenArea};
use crate::error::AppError;
use crate::i18n;

pub struct GdiBackend;

/// Where the window in front is on the screen, without the invisible resize borders of
/// Windows 10/11; `None` when there is no visible window in front.
pub fn foreground_window_area() -> Option<ScreenArea> {
    // SAFETY: plain queries about the window in front; `rect` is a live RECT of the size
    // passed, which the calls fill in.
    let rect = unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() || IsIconic(window).as_bool() {
            return None;
        }
        let mut rect = RECT::default();
        let extended = DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            ptr::from_mut(&mut rect).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok();
        if !extended && GetWindowRect(window, &mut rect).is_err() {
            return None;
        }
        rect
    };
    let width = u32::try_from(rect.right - rect.left).ok()?;
    let height = u32::try_from(rect.bottom - rect.top).ok()?;
    (width > 1 && height > 1).then_some(ScreenArea {
        x: rect.left,
        y: rect.top,
        width,
        height,
    })
}

impl CaptureBackend for GdiBackend {
    fn capture_desktop(&mut self) -> Result<Frame, AppError> {
        let bounds = Bounds::virtual_desktop()?;
        let mut pixels = copy_screen(&bounds)?;
        bgra_to_rgba(&mut pixels);
        let image = RgbaImage::from_raw(bounds.width, bounds.height, pixels).ok_or_else(|| {
            capture_error(i18n::pick(
                "piksel tamponu boyutu uyuşmuyor",
                "pixel buffer size mismatch",
            ))
        })?;
        Ok(Frame {
            origin_x: bounds.x,
            origin_y: bounds.y,
            image,
        })
    }

    fn wait_for_compositor(&mut self) {
        for _ in 0..2 {
            // SAFETY: DwmFlush takes no arguments and only blocks until the next composition.
            if unsafe { DwmFlush() }.is_err() {
                break;
            }
        }
    }
}

struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Bounds {
    fn virtual_desktop() -> Result<Self, AppError> {
        // SAFETY: GetSystemMetrics has no preconditions and reads no caller memory.
        let (x, y, width, height) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        match (u32::try_from(width), u32::try_from(height)) {
            (Ok(width), Ok(height)) if width > 0 && height > 0 => Ok(Self {
                x,
                y,
                width,
                height,
            }),
            _ => Err(capture_error(i18n::pick(
                "ekran boyutu okunamadı",
                "could not read the screen size",
            ))),
        }
    }

    fn byte_len(&self) -> Result<usize, AppError> {
        (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| {
                capture_error(i18n::pick(
                    "ekran boyutu çok büyük",
                    "screen size too large",
                ))
            })
    }
}

struct ScreenDc(HDC);

impl Drop for ScreenDc {
    fn drop(&mut self) {
        // SAFETY: the DC came from GetDC(null) and is released exactly once.
        unsafe { ReleaseDC(HWND::default(), self.0) };
    }
}

struct MemoryDc(HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: the DC came from CreateCompatibleDC and is deleted exactly once.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the bitmap is owned by this guard and no longer selected into any DC.
        let _ = unsafe { DeleteObject(HGDIOBJ(self.0 .0)) };
    }
}

/// Returns the desktop pixels as top-down 32-bit BGRX rows.
fn copy_screen(bounds: &Bounds) -> Result<Vec<u8>, AppError> {
    let len = bounds.byte_len()?;
    let too_large = || {
        capture_error(i18n::pick(
            "ekran boyutu çok büyük",
            "screen size too large",
        ))
    };
    let width = i32::try_from(bounds.width).map_err(|_| too_large())?;
    let height = i32::try_from(bounds.height).map_err(|_| too_large())?;

    // SAFETY: a null window handle requests the DC of the whole screen.
    let screen = ScreenDc(unsafe { GetDC(HWND::default()) });
    if screen.0.is_invalid() {
        return Err(capture_error(i18n::pick(
            "ekran DC alınamadı",
            "could not get the screen DC",
        )));
    }
    // SAFETY: `screen` holds a valid DC for the duration of the call.
    let memory = MemoryDc(unsafe { CreateCompatibleDC(screen.0) });
    if memory.0.is_invalid() {
        return Err(capture_error(i18n::pick(
            "bellek DC oluşturulamadı",
            "could not create a memory DC",
        )));
    }

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // A negative height selects a top-down bitmap.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = ptr::null_mut();
    // SAFETY: `info` and `bits` are valid for the call; no file mapping is supplied.
    let bitmap = Bitmap(
        unsafe {
            CreateDIBSection(
                screen.0,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            )
        }
        .map_err(|err| {
            capture_error(&format!(
                "{}: {err}",
                i18n::pick("bitmap oluşturulamadı", "could not create the bitmap")
            ))
        })?,
    );
    if bits.is_null() {
        return Err(capture_error(i18n::pick(
            "bitmap belleği ayrılamadı",
            "bitmap memory was not allocated",
        )));
    }

    // SAFETY: both handles are valid; the previous object is restored below.
    let previous = unsafe { SelectObject(memory.0, HGDIOBJ(bitmap.0 .0)) };
    // SAFETY: source and destination DCs are valid and the bitmap is width x height.
    let blit = unsafe {
        BitBlt(
            memory.0,
            0,
            0,
            width,
            height,
            screen.0,
            bounds.x,
            bounds.y,
            SRCCOPY | CAPTUREBLT,
        )
    };
    // SAFETY: restores the object that was selected before, which also flushes our use.
    unsafe {
        SelectObject(memory.0, previous);
        let _ = GdiFlush();
    }
    blit.map_err(|err| {
        capture_error(&format!(
            "{}: {err}",
            i18n::pick("ekran kopyalanamadı", "could not copy the screen")
        ))
    })?;

    // SAFETY: the DIB section owns `len` readable bytes at `bits` until `bitmap` is dropped,
    // and the data is copied out before that happens.
    let pixels = unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), len) }.to_vec();
    Ok(pixels)
}

fn capture_error(message: &str) -> AppError {
    AppError::Capture(message.to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// Needs an interactive desktop: `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "requires an interactive desktop"]
    fn captures_the_real_desktop() {
        let started = Instant::now();
        let frame = GdiBackend.capture_desktop();
        let elapsed = started.elapsed();
        assert!(frame.is_ok_and(|f| {
            println!("{}x{} in {elapsed:?}", f.image.width(), f.image.height());
            f.image.pixels().all(|p| p.0[3] == 255)
        }));
    }
}
