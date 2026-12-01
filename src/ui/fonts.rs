//! Loads a Windows system font, because egui is built without bundled fonts.

use std::path::{Path, PathBuf};
use std::{env, fs};

use eframe::egui;

use crate::error::AppError;

const SYSTEM_FONT_KEY: &str = "system-ui";
/// Tried in order; all of them ship with Windows 10/11 and cover Turkish glyphs.
const FONT_CANDIDATES: [&str; 3] = ["segoeui.ttf", "arial.ttf", "tahoma.ttf"];

/// Gives the font to egui and returns its bytes for drawing text into images.
pub fn install_system_font(ctx: &egui::Context) -> Result<Vec<u8>, AppError> {
    let font = load_system_font(&system_fonts_dir())?;
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert(
        SYSTEM_FONT_KEY.to_owned(),
        egui::FontData::from_owned(font.clone()),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push(SYSTEM_FONT_KEY.to_owned());
    }
    ctx.set_fonts(fonts);
    Ok(font)
}

fn system_fonts_dir() -> PathBuf {
    env::var_os("WINDIR")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("Fonts")
}

fn load_system_font(fonts_dir: &Path) -> Result<Vec<u8>, AppError> {
    FONT_CANDIDATES
        .iter()
        .find_map(|name| fs::read(fonts_dir.join(name)).ok())
        .ok_or_else(|| AppError::FontNotFound(fonts_dir.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_a_font_from_the_system_directory() {
        let font = load_system_font(&system_fonts_dir());
        assert!(font.is_ok_and(|bytes| !bytes.is_empty()));
    }

    #[test]
    fn reports_an_error_when_no_font_exists() {
        let missing = Path::new("vexelcap-missing-font-dir");
        let result = load_system_font(missing);
        assert!(matches!(result, Err(AppError::FontNotFound(dir)) if dir == missing));
    }
}
