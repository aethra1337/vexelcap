//! A small local log for diagnosing problems: `%APPDATA%\Vexelcap\vexelcap.log`.
//!
//! It records starts, errors and crashes, never images, clipboard contents or recognised text,
//! and nothing in it leaves the computer unless the user copies it.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

use crate::app::APP_NAME;
use crate::export::Timestamp;

/// The log is moved to `vexelcap.old.log` once it grows past this size.
const MAX_BYTES: u64 = 256 * 1024;
/// Lines included when the user copies the diagnostic information.
const TAIL_LINES: usize = 60;

static PROCESS: OnceLock<String> = OnceLock::new();
/// Keeps lines written by different threads of one process whole.
static WRITING: Mutex<()> = Mutex::new(());

/// Names this process in the log and records crashes before the process ends.
pub fn init(process: &str) {
    let _ = PROCESS.set(format!("{process} {}", std::process::id()));
    std::panic::set_hook(Box::new(|info| {
        error(&format!("crash: {info}"));
    }));
}

pub fn info(message: &str) {
    write("INFO", message);
}

pub fn error(message: &str) {
    write("ERROR", message);
}

fn folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join(APP_NAME))
}

pub fn path() -> Option<PathBuf> {
    folder().map(|dir| dir.join("vexelcap.log"))
}

fn write(level: &str, message: &str) {
    let (Some(dir), Some(path)) = (folder(), path()) else {
        return;
    };
    let _guard = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    // Logging must never fail the action being logged, so every error here is ignored.
    let _ = fs::create_dir_all(&dir);
    if fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        let _ = fs::rename(&path, dir.join("vexelcap.old.log"));
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    let t = Timestamp::now();
    let process = PROCESS.get().map_or("?", String::as_str);
    // One line per entry keeps the log easy to read and to cut.
    let message = message.replace(['\r', '\n'], " | ");
    let _ = writeln!(
        file,
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} [{process}] {level} {message}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    );
}

/// Version, Windows build and the end of the log, for pasting into a bug report.
pub fn diagnostics() -> String {
    let tail = path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|log| last_lines(&log, TAIL_LINES))
        .unwrap_or_default();
    format!(
        "{APP_NAME} {}\n{}\n\n{tail}",
        env!("CARGO_PKG_VERSION"),
        windows_version()
    )
}

fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// For example "Windows 11 24H2 (build 26100)".
fn windows_version() -> String {
    let read = |name: PCWSTR| {
        let mut buffer = [0_u16; 128];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: `buffer` is live and `size` holds its size in bytes; the value is read only.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        (status == ERROR_SUCCESS).then(|| {
            let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
            String::from_utf16_lossy(&buffer[..end])
        })
    };
    let build = read(w!("CurrentBuild")).unwrap_or_default();
    let release = read(w!("DisplayVersion")).unwrap_or_default();
    // The product name still says Windows 10 on Windows 11; the build number tells them apart.
    let name = match build.parse::<u32>() {
        Ok(number) if number >= 22000 => "Windows 11",
        Ok(_) => "Windows 10",
        Err(_) => "Windows",
    };
    format!("{name} {release} (build {build})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_last_lines() {
        assert_eq!(last_lines("a\nb\nc\nd", 2), "c\nd");
        assert_eq!(last_lines("a\nb", 5), "a\nb");
        assert_eq!(last_lines("", 3), "");
    }

    #[test]
    fn names_the_windows_version() {
        let version = windows_version();
        assert!(version.starts_with("Windows"), "{version}");
        assert!(version.contains("build"), "{version}");
    }
}
