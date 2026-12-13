//! Starting with Windows through the current user's `Run` registry key.

use std::path::Path;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

use crate::error::AppError;
use crate::i18n;
use crate::ipc::AUTOSTART_ARG;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("Vexelcap");

/// The command Windows runs at sign-in.
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

pub fn is_enabled() -> bool {
    has_value(VALUE_NAME)
}

pub fn set_enabled(enabled: bool) -> Result<(), AppError> {
    set_value(VALUE_NAME, enabled)
}

fn has_value(name: PCWSTR) -> bool {
    let mut size = 0_u32;
    // SAFETY: only the size of the value is queried; no buffer is written.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    status == ERROR_SUCCESS
}

fn set_value(name: PCWSTR, enabled: bool) -> Result<(), AppError> {
    let fail = |what: &str| AppError::Autostart(what.to_owned());
    if !enabled {
        // SAFETY: both names are static null-terminated strings.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, name) };
        return if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(fail(&status.to_hresult().message()))
        };
    }
    let exe = std::env::current_exe().map_err(|err| fail(&err.to_string()))?;
    let command = HSTRING::from(command_line(&exe));
    // The stored size includes the terminating null character.
    let bytes = u32::try_from((command.len() + 1) * 2)
        .map_err(|_| fail(i18n::pick("yol çok uzun", "path too long")))?;
    // SAFETY: `command` is a live null-terminated UTF-16 string of `bytes` bytes.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            name,
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            bytes,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(fail(&status.to_hresult().message()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_paths_with_spaces() {
        let command = command_line(Path::new(r"C:\Program Files\Vexelcap\vexelcap.exe"));
        assert_eq!(
            command,
            r#""C:\Program Files\Vexelcap\vexelcap.exe" --autostart"#
        );
    }

    /// Uses its own value name: writing the real one would point the user's
    /// autostart entry at the test executable.
    #[test]
    #[ignore = "writes to the user's registry"]
    fn toggles_a_run_entry() {
        let name = w!("VexelcapTest");
        set_value(name, true).expect("turning on failed");
        let on = has_value(name);
        set_value(name, false).expect("turning off failed");
        assert!(on && !has_value(name));
    }
}
