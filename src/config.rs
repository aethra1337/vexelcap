//! User settings, stored as JSON in `%APPDATA%\Vexelcap\config.json`.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use serde::{Deserialize, Serialize};

use crate::annotate::Tool;
use crate::app::{Action, APP_NAME};
use crate::capture::ScreenArea;
use crate::error::AppError;
use crate::export::{self, FileFormat, SaveOptions};
use crate::i18n::{self, Language};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub language: Language,
    pub hotkeys: HotkeyConfig,
    pub export: ExportConfig,
    pub online: OnlineConfig,
    pub editor: EditorConfig,
    /// The user already answered whether Windows may keep the PrintScreen key.
    pub print_screen_asked: bool,
    /// The area selected last time, for "capture the last region again".
    pub last_region: Option<ScreenArea>,
}

/// The annotation tool, colour and thickness used last time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorConfig {
    pub tool: Tool,
    pub color: usize,
    pub width: u8,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            tool: Tool::Arrow,
            color: 0,
            width: 4,
        }
    }
}

/// Settings of the features that send images to other services.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineConfig {
    /// Own Google API key for text recognition; `None` uses the built-in one.
    pub lens_api_key: Option<String>,
    /// The user accepted that uploaded images are public. The key changed with the upload
    /// service, so that the warning is shown again for the new one.
    #[serde(rename = "upload_confirmed_quax")]
    pub upload_confirmed: bool,
}

impl OnlineConfig {
    pub fn lens_api_key(&self) -> String {
        self.lens_api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .unwrap_or(crate::ocr::DEFAULT_API_KEY)
            .to_owned()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportConfig {
    /// `None` uses `Pictures\Vexelcap` in the user's profile.
    pub folder: Option<PathBuf>,
    pub format: FileFormat,
    pub jpeg_quality: u8,
    pub file_name: String,
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            folder: None,
            format: FileFormat::Png,
            jpeg_quality: 90,
            file_name: "Vexelcap_{date}_{time}".to_owned(),
        }
    }
}

impl ExportConfig {
    pub fn folder(&self) -> PathBuf {
        self.folder
            .clone()
            .filter(|folder| !folder.as_os_str().to_string_lossy().trim().is_empty())
            .unwrap_or_else(export::default_folder)
    }

    pub fn options(&self) -> SaveOptions {
        SaveOptions {
            folder: self.folder(),
            format: self.format,
            jpeg_quality: self.jpeg_quality,
            template: self.file_name.clone(),
        }
    }
}

/// Shortcut text per action; `None` means the user removed the shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub capture_region: Option<String>,
    pub capture_fullscreen: Option<String>,
    pub capture_window: Option<String>,
    pub repeat_region: Option<String>,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            capture_region: Some("Alt+Shift+S".to_owned()),
            capture_fullscreen: Some("Alt+Shift+F".to_owned()),
            capture_window: Some("Alt+Shift+W".to_owned()),
            repeat_region: Some("Alt+Shift+A".to_owned()),
        }
    }
}

impl HotkeyConfig {
    pub fn get(&self, action: Action) -> Option<&str> {
        match action {
            Action::CaptureRegion => self.capture_region.as_deref(),
            Action::CaptureFullscreen => self.capture_fullscreen.as_deref(),
            Action::CaptureWindow => self.capture_window.as_deref(),
            Action::RepeatRegion => self.repeat_region.as_deref(),
        }
    }

    pub fn set(&mut self, action: Action, shortcut: Option<String>) {
        match action {
            Action::CaptureRegion => self.capture_region = shortcut,
            Action::CaptureFullscreen => self.capture_fullscreen = shortcut,
            Action::CaptureWindow => self.capture_window = shortcut,
            Action::RepeatRegion => self.repeat_region = shortcut,
        }
    }
}

impl Config {
    pub fn default_path() -> Result<PathBuf, AppError> {
        env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join(APP_NAME).join("config.json"))
            .ok_or_else(|| {
                AppError::Config(
                    i18n::pick("APPDATA tanımlı değil", "APPDATA is not set").to_owned(),
                )
            })
    }

    /// A missing file yields the defaults; an unreadable or invalid one is an error.
    pub fn load(path: &Path) -> Result<Self, AppError> {
        match fs::read_to_string(path) {
            // Editors such as Notepad may prepend a byte order mark.
            Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}'))
                .map_err(|err| AppError::Config(err.to_string())),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(AppError::Config(err.to_string())),
        }
    }

    /// Writes to a temporary file first so that a crash cannot leave a partial file.
    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        let fail = |err: io::Error| AppError::Config(err.to_string());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(fail)?;
        }
        let text =
            serde_json::to_string_pretty(self).map_err(|err| AppError::Config(err.to_string()))?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, text).map_err(fail)?;
        fs::rename(&temporary, path).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        env::temp_dir()
            .join(format!("vexelcap-test-{}-{name}", std::process::id()))
            .join("config.json")
    }

    #[test]
    fn missing_file_gives_defaults() {
        let config = Config::load(&temp_file("missing"));
        assert!(config.is_ok_and(|c| c == Config::default()));
    }

    #[test]
    fn saved_settings_are_loaded_again() {
        let path = temp_file("roundtrip");
        let mut config = Config::default();
        config.hotkeys.set(
            Action::CaptureFullscreen,
            Some("Ctrl+PrintScreen".to_owned()),
        );
        config.language = Language::En;
        config.export.format = FileFormat::Webp;
        config.export.folder = Some(PathBuf::from(r"D:\Görüntüler"));
        assert!(config.save(&path).is_ok());
        // Saving twice must replace the existing file.
        assert!(config.save(&path).is_ok());
        assert!(Config::load(&path).is_ok_and(|loaded| loaded == config));
        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn removed_shortcut_stays_removed_and_missing_fields_use_defaults() {
        let removed: Result<Config, _> =
            serde_json::from_str(r#"{"hotkeys":{"capture_fullscreen":null}}"#);
        assert!(removed.is_ok_and(|c| c.hotkeys.get(Action::CaptureFullscreen).is_none()));
        let empty: Result<Config, _> = serde_json::from_str("{}");
        assert!(empty.is_ok_and(|c| c == Config::default()));
        // Files written before the export settings existed still load.
        let old: Result<Config, _> =
            serde_json::from_str(r#"{"hotkeys":{"capture_region":"Ctrl+K"}}"#);
        assert!(old.is_ok_and(|c| c.export == ExportConfig::default()
            && c.hotkeys.get(Action::CaptureRegion) == Some("Ctrl+K")));
    }

    #[test]
    fn json_uses_readable_names() {
        let config = Config {
            language: Language::Tr,
            ..Config::default()
        };
        let text = serde_json::to_string(&config).unwrap_or_default();
        assert!(text.contains(r#""language":"tr""#), "{text}");
        assert!(text.contains(r#""format":"png""#), "{text}");
    }

    #[test]
    fn invalid_json_is_an_error() {
        let path = temp_file("invalid");
        let written = path
            .parent()
            .is_some_and(|dir| fs::create_dir_all(dir).is_ok())
            && fs::write(&path, "not json").is_ok();
        assert!(written);
        assert!(Config::load(&path).is_err());
        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}
