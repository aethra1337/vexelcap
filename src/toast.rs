//! A small notification in the bottom right corner, drawn with plain Win32 and GDI so that the
//! background process never needs a graphics context.

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;

use crate::brand;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    CLEARTYPE_QUALITY, DEFAULT_CHARSET, DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_WORDBREAK,
    FW_NORMAL, HDC, HFONT, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassW, SetTimer,
    SetWindowLongPtrW, ShowWindow, SystemParametersInfoW, GWLP_USERDATA, SPI_GETWORKAREA,
    SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_LBUTTONUP, WM_NCDESTROY, WM_PAINT,
    WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS_NAME: PCWSTR = w!("VexelcapToast");
const DURATION_MS: u32 = 2600;
const BACKGROUND: COLORREF = colorref(brand::NEAR_BLACK);
const FOREGROUND: COLORREF = colorref(brand::OFF_WHITE);
const ACCENT: COLORREF = colorref(brand::ORANGE);
/// Width of the orange strip along the left edge.
const ACCENT_WIDTH: i32 = 3;
/// Sizes at 100 % scaling.
const FONT_SIZE: i32 = 15;
const PADDING: i32 = 14;
const MARGIN: i32 = 16;
const MAX_WIDTH: i32 = 380;
const CORNER: i32 = 10;

/// The toast on screen, so that a new one replaces it.
static CURRENT: AtomicIsize = AtomicIsize::new(0);
static REGISTERED: OnceLock<bool> = OnceLock::new();

fn scaled(value: i32) -> i32 {
    // SAFETY: GetDpiForSystem has no preconditions.
    let dpi = unsafe { GetDpiForSystem() };
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

fn font() -> HFONT {
    // SAFETY: creates a new font object; callers delete it after use.
    unsafe {
        CreateFontW(
            -scaled(FONT_SIZE),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0.into(),
            0,
            0,
            CLEARTYPE_QUALITY.0.into(),
            0,
            w!("Segoe UI"),
        )
    }
}

/// Draws or measures `text` inside `rect` with the toast font.
fn draw_text(dc: HDC, text: &mut [u16], rect: &mut RECT, measure: bool) {
    let font = font();
    // SAFETY: `dc` is a valid device context; the old font is restored and ours deleted.
    unsafe {
        let previous = SelectObject(dc, HGDIOBJ(font.0));
        // DT_EDITCONTROL also breaks words longer than a line, such as file paths.
        let flags = DT_NOPREFIX
            | DT_EDITCONTROL
            | DT_WORDBREAK
            | if measure {
                DT_CALCRECT
            } else {
                Default::default()
            };
        DrawTextW(dc, text, rect, flags);
        SelectObject(dc, previous);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}

fn register_class() -> bool {
    *REGISTERED.get_or_init(|| {
        // SAFETY: the class name is static and the window procedure lives for the whole process.
        unsafe {
            let Ok(instance) = GetModuleHandleW(PCWSTR::null()) else {
                return false;
            };
            let class = WNDCLASSW {
                lpfnWndProc: Some(toast_proc),
                hInstance: instance.into(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            RegisterClassW(&class) != 0
        }
    })
}

/// Shows `text` for a few seconds. Must run on a thread that pumps window messages.
pub fn show(text: &str) {
    if text.is_empty() || !register_class() {
        return;
    }
    close_current();
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let padding = scaled(PADDING);
    let mut measured = RECT {
        right: scaled(MAX_WIDTH) - padding * 2,
        ..Default::default()
    };
    // SAFETY: the screen DC is released right after measuring.
    unsafe {
        let dc = GetDC(HWND::default());
        draw_text(dc, &mut wide, &mut measured, true);
        ReleaseDC(HWND::default(), dc);
    }
    let width = measured.right + padding * 2;
    let height = measured.bottom + padding * 2;
    let mut area = RECT::default();
    // SAFETY: `area` is a live RECT that receives the work area.
    let known = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::from_mut(&mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok();
    if !known {
        return;
    }
    let x = area.right - width - scaled(MARGIN);
    let y = area.bottom - height - scaled(MARGIN);
    // SAFETY: the class is registered; the boxed text is owned by the window and freed in
    // WM_NCDESTROY.
    unsafe {
        let Ok(instance) = GetModuleHandleW(PCWSTR::null()) else {
            return;
        };
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS_NAME,
            PCWSTR::null(),
            WS_POPUP,
            x,
            y,
            width,
            height,
            HWND::default(),
            None,
            instance,
            None,
        ) else {
            return;
        };
        let text = Box::into_raw(Box::new(wide));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, text as isize);
        let corner = scaled(CORNER);
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, corner, corner);
        // The window owns the region after this call.
        SetWindowRgn(hwnd, region, false);
        CURRENT.store(hwnd.0 as isize, Ordering::SeqCst);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, 1, DURATION_MS, None);
    }
}

fn close_current() {
    let previous = CURRENT.swap(0, Ordering::SeqCst);
    if previous != 0 {
        // SAFETY: the handle was created by `show`; destroying a stale handle only fails.
        let _ = unsafe { DestroyWindow(HWND(previous as *mut c_void)) };
    }
}

unsafe extern "system" fn toast_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: called by Windows for our window; the text pointer was set in `show`.
            unsafe {
                let dc = BeginPaint(hwnd, &mut paint);
                let brush = CreateSolidBrush(BACKGROUND);
                FillRect(dc, &paint.rcPaint, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
                let mut strip = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut strip);
                strip.right = strip.left + scaled(ACCENT_WIDTH);
                let brush = CreateSolidBrush(ACCENT);
                FillRect(dc, &strip, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
                let text = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Vec<u16>;
                if let Some(text) = text.as_mut() {
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, FOREGROUND);
                    let padding = scaled(PADDING);
                    let mut rect = RECT::default();
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect);
                    rect.left += padding;
                    rect.top += padding;
                    rect.right -= padding;
                    rect.bottom -= padding;
                    draw_text(dc, text, &mut rect, false);
                }
                let _ = EndPaint(hwnd, &paint);
            }
            LRESULT(0)
        }
        WM_TIMER | WM_LBUTTONUP => {
            // SAFETY: destroys our own window.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: the pointer came from Box::into_raw in `show` and is freed exactly once.
            unsafe {
                let text = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut Vec<u16>;
                if !text.is_null() {
                    drop(Box::from_raw(text));
                }
            }
            let _ =
                CURRENT.compare_exchange(hwnd.0 as isize, 0, Ordering::SeqCst, Ordering::SeqCst);
            // SAFETY: default handling of our own window's message.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: default handling of our own window's message.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// GDI colours are stored as 0x00BBGGRR.
const fn colorref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF((b as u32) << 16 | (g as u32) << 8 | r as u32)
}
