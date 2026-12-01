//! Windows' own use of the PrintScreen key, which opens the Snipping Tool.
//!
//! While it is on, Windows takes the key before any program, so a Vexelcap shortcut on
//! PrintScreen never fires. Vexelcap only turns it off after asking the user.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD,
};

use crate::config::HotkeyConfig;
use crate::error::AppError;

const KEY: PCWSTR = w!("Control Panel\\Keyboard");
const VALUE: PCWSTR = w!("PrintScreenKeyForSnippingEnabled");

/// Whether PrintScreen opens the Snipping Tool. Windows 11 does so when the value is missing.
pub fn opens_snipping_tool() -> bool {
    let mut value = 0_u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `value` is a live u32 and `size` holds its size in bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            VALUE,
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast()),
            Some(&mut size),
        )
    };
    status != ERROR_SUCCESS || value != 0
}

pub fn set_opens_snipping_tool(enabled: bool) -> Result<(), AppError> {
    let value = u32::from(enabled);
    // SAFETY: the data pointer refers to a live u32 of the given size.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            VALUE,
            REG_DWORD.0,
            Some(std::ptr::from_ref(&value).cast()),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(AppError::PrintScreen(status.to_hresult().message()))
    }
}

/// Whether one of Vexelcap's shortcuts uses the PrintScreen key.
pub fn used_by(hotkeys: &HotkeyConfig) -> bool {
    crate::app::Action::ALL.into_iter().any(|action| {
        hotkeys
            .get(action)
            .is_some_and(|keys| keys.rsplit('+').next() == Some("PrintScreen"))
    })
}

/// Whether the user should be asked to free the key.
pub fn conflicts(hotkeys: &HotkeyConfig) -> bool {
    used_by(hotkeys) && opens_snipping_tool()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Action;

    #[test]
    fn finds_shortcuts_that_use_the_key() {
        let mut hotkeys = HotkeyConfig::default();
        assert!(!used_by(&hotkeys));
        hotkeys.set(Action::CaptureFullscreen, Some("PrintScreen".to_owned()));
        assert!(used_by(&hotkeys));
        hotkeys.set(
            Action::CaptureFullscreen,
            Some("Ctrl+PrintScreen".to_owned()),
        );
        assert!(used_by(&hotkeys));
        hotkeys.set(Action::CaptureFullscreen, None);
        assert!(!used_by(&hotkeys));
    }

    /// Switches the Windows setting both ways and then restores what was there before.
    #[test]
    #[ignore = "writes to the user's registry"]
    fn switches_the_windows_setting() {
        let before = opens_snipping_tool();
        set_opens_snipping_tool(true).expect("turning on failed");
        let on = opens_snipping_tool();
        set_opens_snipping_tool(false).expect("turning off failed");
        let off = opens_snipping_tool();
        set_opens_snipping_tool(before).expect("restoring failed");
        assert!(on && !off);
        assert_eq!(opens_snipping_tool(), before);
    }
}
