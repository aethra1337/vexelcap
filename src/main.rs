// Hide the console window in release builds; debug builds keep it for diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod annotate;
mod app;
mod autostart;
mod brand;
mod capture;
mod config;
mod daemon;
mod error;
mod export;
mod hotkey;
mod i18n;
mod ipc;
mod net;
mod ocr;
mod printscreen;
mod toast;
mod tray;
mod ui;
mod upload;

use std::process::ExitCode;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Without arguments this is the background process; the window processes are started by it
/// with a mode argument.
fn main() -> ExitCode {
    let mode = std::env::args().nth(1);
    let result = match mode.as_deref() {
        Some(ipc::OVERLAY_ARG) => ui::run_overlay(),
        Some(ipc::SETTINGS_ARG) => ui::run_settings(),
        Some(ipc::AUTOSTART_ARG) => daemon::run(true),
        _ => daemon::run(false),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            ui::show_error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}
