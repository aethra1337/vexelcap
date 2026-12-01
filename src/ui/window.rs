//! Direct Win32 calls for the window processes: placement, focus, keyboard and other windows.

use std::ffi::c_void;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    DWMWA_TRANSITIONS_FORCEDISABLED,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MapVirtualKeyW, MAPVK_VK_TO_CHAR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, MessageBoxW, SetForegroundWindow, SetWindowPos, ShowWindow,
    GWL_EXSTYLE, HWND_TOPMOST, MB_ICONERROR, MB_OK, SWP_NOACTIVATE, SW_HIDE, WS_EX_NOACTIVATE,
    WS_EX_TRANSPARENT,
};

use crate::error::AppError;
use crate::i18n;

#[derive(Debug, Clone, Copy)]
pub struct NativeWindow(isize);

impl NativeWindow {
    pub fn from_creation_context(cc: &eframe::CreationContext<'_>) -> Result<Self, AppError> {
        match cc.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => Ok(Self(handle.hwnd.get())),
            _ => Err(AppError::Ui(
                i18n::pick(
                    "pencere tanıtıcısı alınamadı",
                    "could not get the window handle",
                )
                .to_owned(),
            )),
        }
    }

    fn hwnd(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }

    /// Turns off show and hide animations so that the window appears at once.
    pub fn disable_transitions(self) {
        let value = BOOL::from(true);
        // SAFETY: the pointer refers to a live BOOL and the size matches it. A failure only
        // brings back the animation, so the result is ignored.
        let _ = unsafe {
            DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_TRANSITIONS_FORCEDISABLED,
                std::ptr::from_ref(&value).cast(),
                std::mem::size_of::<BOOL>() as u32,
            )
        };
    }

    pub fn hide(self) {
        // SAFETY: changes only the visibility of our own window.
        let _ = unsafe { ShowWindow(self.hwnd(), SW_HIDE) };
    }

    pub fn is_foreground(self) -> bool {
        // SAFETY: a plain query.
        unsafe { GetForegroundWindow() == self.hwnd() }
    }

    pub fn focus(self) {
        // SAFETY: requests foreground activation for our own window; Windows may refuse.
        let _ = unsafe { SetForegroundWindow(self.hwnd()) };
    }

    /// Moves the window over the given screen area, above all other windows, without showing it.
    pub fn cover(self, x: i32, y: i32, width: u32, height: u32) {
        let width = i32::try_from(width).unwrap_or(i32::MAX);
        let height = i32::try_from(height).unwrap_or(i32::MAX);
        // SAFETY: positions our own window; all arguments are plain values.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd(),
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            )
        };
    }

    /// Whether the window currently occupies exactly the given screen area.
    pub fn covers(self, x: i32, y: i32, width: u32, height: u32) -> bool {
        let mut rect = RECT::default();
        // SAFETY: `rect` is a live structure that the call fills in.
        let known = unsafe { GetWindowRect(self.hwnd(), &mut rect) }.is_ok();
        known
            && rect.left == x
            && rect.top == y
            && u32::try_from(rect.right - rect.left) == Ok(width)
            && u32::try_from(rect.bottom - rect.top) == Ok(height)
    }
}

/// Screen rectangles of the visible top-level windows of other programs, front to back.
///
/// Skips windows that cannot be clicked or focused, such as notifications and game overlays,
/// because they are often invisible and would cover the window the user points at.
pub fn visible_windows() -> Vec<RECT> {
    struct Search {
        own_process: u32,
        found: Vec<RECT>,
    }

    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the `Search` passed to EnumWindows below, alive during the call.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        // SAFETY: plain queries about a window handle supplied by Windows.
        unsafe {
            let mut process = 0_u32;
            GetWindowThreadProcessId(hwnd, Some(&mut process));
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let passive = (WS_EX_NOACTIVATE | WS_EX_TRANSPARENT).0 as isize;
            if process == search.own_process
                || style & passive != 0
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
            {
                return BOOL::from(true);
            }
            let mut cloaked = 0_u32;
            let cloak_known = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                std::ptr::from_mut(&mut cloaked).cast(),
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok();
            if cloak_known && cloaked != 0 {
                return BOOL::from(true);
            }
            // The extended frame excludes the invisible resize borders of Windows 10/11.
            let mut rect = RECT::default();
            let extended = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                std::ptr::from_mut(&mut rect).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok();
            if !extended && GetWindowRect(hwnd, &mut rect).is_err() {
                return BOOL::from(true);
            }
            if rect.right - rect.left > 1 && rect.bottom - rect.top > 1 {
                search.found.push(rect);
            }
        }
        BOOL::from(true)
    }

    let mut search = Search {
        // SAFETY: GetCurrentProcessId has no preconditions.
        own_process: unsafe { GetCurrentProcessId() },
        found: Vec::new(),
    };
    // SAFETY: the callback only uses `search`, which outlives the call.
    let _ = unsafe {
        EnumWindows(
            Some(visit),
            LPARAM(std::ptr::from_mut(&mut search) as isize),
        )
    };
    search.found
}

/// Whether a key is held down right now, by Windows virtual-key code.
pub fn key_down(vk: u16) -> bool {
    // SAFETY: GetAsyncKeyState accepts any key code and reads no caller memory.
    let state = unsafe { GetAsyncKeyState(i32::from(vk)) };
    // The most significant bit is set while the key is held.
    state < 0
}

/// The character printed on a key in the active keyboard layout.
pub fn key_character(vk: u16) -> Option<char> {
    // SAFETY: MapVirtualKeyW is a pure lookup.
    let code = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_CHAR) };
    // The top bit marks dead keys; the character itself is in the low word.
    char::from_u32(code & 0xFFFF).filter(|c| !c.is_control() && *c != ' ')
}

/// Reports a fatal error; release builds have no console to print to.
pub fn show_error(detail: &str) {
    let message = HSTRING::from(detail);
    // SAFETY: both strings are null-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            HWND::default(),
            &message,
            w!("Vexelcap"),
            MB_OK | MB_ICONERROR,
        )
    };
}
