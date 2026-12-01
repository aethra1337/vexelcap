//! Shortcut settings: lists the actions and records new key combinations.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use eframe::egui;

use super::window::{self, NativeWindow};
use crate::app::Action;
use crate::config::{ExportConfig, HotkeyConfig, OnlineConfig};
use crate::export::{self, FileFormat, Timestamp};
use crate::hotkey::{self, Modifiers};
use crate::i18n;
use crate::i18n::Language;

const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_ESCAPE: u16 = 0x1B;
const VK_LWIN: u16 = 0x5B;
const VK_RWIN: u16 = 0x5C;
/// How often the keyboard is read while recording.
const POLL_INTERVAL: Duration = Duration::from_millis(15);

pub enum SettingsCommand {
    /// Recording started: registered shortcuts must be released.
    StartRecording,
    /// Recording ended without a change: shortcuts must be registered again.
    CancelRecording,
    Assign(Action, Option<String>),
    ResetDefaults,
}

struct Recording {
    action: Action,
    /// False until all keys are released, so that held keys are not recorded.
    armed: bool,
}

#[derive(Default)]
pub struct HotkeySettings {
    recording: Option<Recording>,
    pub message: Option<String>,
}

impl HotkeySettings {
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Abandons a recording, for example when the window loses focus.
    pub fn cancel(&mut self) -> Option<SettingsCommand> {
        self.recording
            .take()
            .map(|_| SettingsCommand::CancelRecording)
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        config: &HotkeyConfig,
        failures: &[(Action, String)],
    ) -> Option<SettingsCommand> {
        let text = i18n::text();
        let mut command = self.poll_keyboard(window::key_down);
        ui.strong(text.hotkeys);
        egui::Grid::new("hotkeys")
            .num_columns(4)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                for action in Action::ALL {
                    ui.label(action.label());
                    let recording = self.recording.as_ref().is_some_and(|r| r.action == action);
                    if recording {
                        ui.colored_label(ui.visuals().warn_fg_color, text.press_keys);
                        if ui.button(text.cancel).clicked() {
                            command = self.cancel();
                        }
                    } else {
                        ui.monospace(
                            config
                                .get(action)
                                .map_or_else(|| text.unassigned.to_owned(), display_text),
                        );
                        if ui.button(text.change).clicked() {
                            self.recording = Some(Recording {
                                action,
                                armed: false,
                            });
                            self.message = None;
                            command = Some(SettingsCommand::StartRecording);
                        }
                    }
                    let removable = !recording && config.get(action).is_some();
                    if ui
                        .add_enabled(removable, egui::Button::new(text.remove))
                        .clicked()
                    {
                        self.recording = None;
                        command = Some(SettingsCommand::Assign(action, None));
                    }
                    ui.end_row();
                }
            });
        if ui.button(text.reset_hotkeys).clicked() {
            self.recording = None;
            command = Some(SettingsCommand::ResetDefaults);
        }
        if self.is_recording() {
            ui.label(text.recording_hint);
            ui.ctx().request_repaint_after(POLL_INTERVAL);
        }
        if let Some(message) = &self.message {
            ui.label(message);
        }
        for (_, failure) in failures {
            ui.colored_label(ui.visuals().error_fg_color, failure);
        }
        command
    }

    /// Reads the keyboard through Windows, which also reports PrintScreen and the Win key.
    fn poll_keyboard(&mut self, key_down: impl Fn(u16) -> bool) -> Option<SettingsCommand> {
        let recording = self.recording.as_mut()?;
        let pressed = (0..=u8::MAX)
            .map(u16::from)
            .find(|&vk| (vk == VK_ESCAPE || hotkey::key_name(vk).is_some()) && key_down(vk));
        let Some(vk) = pressed else {
            recording.armed = true;
            return None;
        };
        if !recording.armed {
            return None;
        }
        recording.armed = false;
        if vk == VK_ESCAPE {
            return self.cancel();
        }
        let modifiers = Modifiers {
            ctrl: key_down(VK_CONTROL),
            alt: key_down(VK_MENU),
            shift: key_down(VK_SHIFT),
            win: key_down(VK_LWIN) || key_down(VK_RWIN),
        };
        let action = recording.action;
        match hotkey::shortcut_text(modifiers, vk) {
            Ok(text) => {
                self.recording = None;
                Some(SettingsCommand::Assign(action, Some(text)))
            }
            Err(err) => {
                self.message = Some(err.message().to_owned());
                None
            }
        }
    }
}

/// Save settings. Returns true when the change should be written to disk.
/// `window` owns the folder picker, so that it stays in front of the settings window.
pub fn show_export(ui: &mut egui::Ui, export: &mut ExportConfig, window: NativeWindow) -> bool {
    let text = i18n::text();
    let mut save = false;
    ui.strong(text.saving);
    egui::Grid::new("export")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(text.folder);
            ui.horizontal(|ui| {
                let mut folder = export
                    .folder
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                let hint = export::default_folder().display().to_string();
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut folder)
                        .hint_text(hint)
                        // Leaves room for both buttons; long paths scroll inside the field.
                        .desired_width(230.0),
                );
                if edit.changed() {
                    export.folder = (!folder.is_empty()).then(|| PathBuf::from(folder));
                }
                save |= edit.lost_focus();
                if ui.button(text.change_folder).clicked() {
                    if let Some(path) = window.pick_folder(&export.folder(), text.choose_folder) {
                        export.folder = Some(path);
                        save = true;
                    }
                }
                if ui.button(text.open_folder).clicked() {
                    let path = export.folder();
                    // Opening the folder is a convenience; failures are not worth a message.
                    if fs::create_dir_all(&path).is_ok() {
                        let _ = Command::new("explorer.exe").arg(&path).spawn();
                    }
                }
            });
            ui.end_row();

            ui.label(text.format);
            egui::ComboBox::from_id_salt("format")
                .selected_text(export.format.label())
                .show_ui(ui, |ui| {
                    for format in FileFormat::ALL {
                        save |= ui
                            .selectable_value(&mut export.format, format, format.label())
                            .changed();
                    }
                });
            ui.end_row();

            if export.format == FileFormat::Jpeg {
                ui.label(text.jpeg_quality);
                save |= ui
                    .add(egui::Slider::new(&mut export.jpeg_quality, 1..=100))
                    .changed();
                ui.end_row();
            }

            ui.label(text.file_name);
            let edit =
                ui.add(egui::TextEdit::singleline(&mut export.file_name).desired_width(320.0));
            save |= edit.lost_focus();
            ui.end_row();

            ui.label("");
            ui.vertical(|ui| {
                let stem = export::file_stem(&export.file_name, Timestamp::now(), (1280, 720));
                let example = format!("{stem}.{}", export.format.extension());
                ui.small(i18n::fill(text.example, &[&example]));
                ui.small(text.file_name_help);
            });
            ui.end_row();
        });
    save
}

/// Settings of the features that use the network. Returns true when they should be saved.
pub fn show_online(ui: &mut egui::Ui, online: &mut OnlineConfig) -> bool {
    let text = i18n::text();
    ui.strong(text.online);
    ui.small(text.online_note);
    let mut save = false;
    ui.horizontal(|ui| {
        ui.label(text.lens_key);
        let mut key = online.lens_api_key.clone().unwrap_or_default();
        let edit = ui.add(
            egui::TextEdit::singleline(&mut key)
                .hint_text(text.lens_key_hint)
                .password(true)
                .desired_width(320.0),
        );
        if edit.changed() {
            online.lens_api_key = (!key.is_empty()).then_some(key);
        }
        save = edit.lost_focus();
    });
    save
}

/// Language choice; returns the newly chosen language.
pub fn show_language(ui: &mut egui::Ui, current: Language) -> Option<Language> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.strong(i18n::text().language);
        for (language, name) in [(Language::Tr, "Türkçe"), (Language::En, "English")] {
            if ui.selectable_label(current == language, name).clicked() && current != language {
                chosen = Some(language);
            }
        }
    });
    chosen
}

/// Replaces layout-dependent punctuation names with the character on the user's keyboard.
fn display_text(stored: &str) -> String {
    let (modifiers, key) = stored
        .rfind('+')
        .map_or(("", stored), |index| stored.split_at(index + 1));
    let character = hotkey::punctuation_key(key).and_then(window::key_character);
    match character {
        Some(character) => format!("{modifiers}{character}"),
        None => stored.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTION: Action = Action::CaptureFullscreen;
    const VK_S: u16 = 0x53;
    const VK_F9: u16 = 0x78;

    fn recording() -> HotkeySettings {
        HotkeySettings {
            recording: Some(Recording {
                action: ACTION,
                armed: false,
            }),
            message: None,
        }
    }

    fn poll(settings: &mut HotkeySettings, held: &[u16]) -> Option<SettingsCommand> {
        settings.poll_keyboard(|vk| held.contains(&vk))
    }

    fn assigned(command: Option<SettingsCommand>) -> Option<String> {
        match command {
            Some(SettingsCommand::Assign(ACTION, shortcut)) => shortcut,
            _ => None,
        }
    }

    #[test]
    fn keys_held_when_recording_starts_are_ignored() {
        let mut settings = recording();
        assert!(poll(&mut settings, &[VK_F9]).is_none());
        assert!(poll(&mut settings, &[]).is_none());
        assert_eq!(
            assigned(poll(&mut settings, &[VK_F9])),
            Some("F9".to_owned())
        );
        assert!(!settings.is_recording());
    }

    #[test]
    fn a_refused_key_keeps_recording_until_a_valid_one() {
        let mut settings = recording();
        poll(&mut settings, &[]);
        assert!(poll(&mut settings, &[VK_S]).is_none());
        assert!(settings.is_recording() && settings.message.is_some());
        // Adding a modifier counts only after the first key has been released.
        assert!(poll(&mut settings, &[VK_CONTROL, VK_S]).is_none());
        poll(&mut settings, &[VK_CONTROL]);
        assert_eq!(
            assigned(poll(&mut settings, &[VK_CONTROL, VK_MENU, VK_S])),
            Some("Ctrl+Alt+S".to_owned())
        );
    }

    #[test]
    fn escape_cancels_the_recording() {
        let mut settings = recording();
        poll(&mut settings, &[]);
        let command = poll(&mut settings, &[VK_ESCAPE]);
        assert!(matches!(command, Some(SettingsCommand::CancelRecording)));
        assert!(!settings.is_recording());
    }
}
