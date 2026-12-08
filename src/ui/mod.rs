//! The window processes: region selection with annotation, and settings.
//!
//! Each runs in its own short-lived process started by the background process, so the memory
//! a graphics context needs is given back as soon as the window closes.

mod fonts;
mod icons;
mod overlay;
mod settings;
mod theme;
mod toolbar;
mod window;

use std::io::Write;
use std::path::PathBuf;

use eframe::egui;
use image::RgbaImage;

use self::overlay::{Finish, Overlay, Selection};
use self::settings::{HotkeySettings, SettingsCommand};
use self::toolbar::ToolState;
pub use self::window::show_error;
use self::window::NativeWindow;
use crate::annotate::Font;
use crate::app::{self, Action, Request, APP_NAME};
use crate::config::{Config, HotkeyConfig};
use crate::error::AppError;
use crate::export::{ClipboardSink, SystemClipboard};
use crate::hotkey::{self, HotkeyService};
use crate::i18n::{self, fill};
use crate::ipc::{self, Outcome};
use crate::{autostart, printscreen};

fn load_config() -> (Config, Option<PathBuf>) {
    let path = Config::default_path().ok();
    let config = path
        .as_deref()
        .and_then(|path| Config::load(path).ok())
        .unwrap_or_default();
    i18n::set_language(config.language);
    (config, path)
}

fn save_config(config: &Config, path: Option<&PathBuf>) -> Result<(), AppError> {
    match path {
        Some(path) => config.save(path),
        None => Err(AppError::Config(
            i18n::pick("APPDATA tanımlı değil", "APPDATA is not set").to_owned(),
        )),
    }
}

fn load_texture(
    ctx: &egui::Context,
    name: &str,
    image: &RgbaImage,
    options: egui::TextureOptions,
) -> egui::TextureHandle {
    let size = [image.width() as usize, image.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(name, pixels, options)
}

/// Reports the result to the background process and ends this process.
fn exit_with(outcome: Option<Outcome>) -> ! {
    if let Some(outcome) = outcome {
        let mut out = std::io::stdout().lock();
        // Without a reader the notification is lost, nothing else.
        let _ = ipc::write_outcome(&mut out, &outcome);
        let _ = out.flush();
    }
    std::process::exit(0)
}

// ---------------------------------------------------------------------------------------------
// Region selection

pub fn run_overlay() -> Result<(), AppError> {
    let frame = ipc::read_frame(&mut std::io::stdin().lock()).map_err(|err| {
        AppError::Ui(format!(
            "{}: {err}",
            i18n::pick("ekran görüntüsü alınamadı", "could not read the screenshot")
        ))
    })?;
    let (config, config_path) = load_config();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_decorations(false)
            .with_taskbar(false)
            .with_always_on_top()
            .with_inner_size([320.0, 240.0]),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(OverlayApp::new(cc, frame, config, config_path)?))),
    )
    .map_err(|err| AppError::Ui(err.to_string()))
}

struct OverlayApp {
    window: NativeWindow,
    overlay: Overlay,
    config: Config,
    config_path: Option<PathBuf>,
    /// Keeps Esc for this process while it runs; also released when the process exits.
    hotkeys: HotkeyService,
    escape: std::sync::Arc<std::sync::atomic::AtomicBool>,
    frames: u32,
    /// The config changed in a way `remember_choices` cannot see by comparing.
    unsaved: bool,
}

impl OverlayApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        frame: crate::capture::Frame,
        config: Config,
        config_path: Option<PathBuf>,
    ) -> Result<Self, AppError> {
        let font = Font::from_bytes(fonts::install_system_font(&cc.egui_ctx)?);
        theme::apply(&cc.egui_ctx);
        let window = NativeWindow::from_creation_context(cc)?;
        window.disable_transitions();
        let (width, height) = frame.image.dimensions();
        window.cover(frame.origin_x, frame.origin_y, width, height);

        let rects: Vec<_> = window::visible_windows()
            .into_iter()
            .map(|r| (r.left, r.top, r.right, r.bottom))
            .collect();
        let windows =
            overlay::windows_in_frame(&rects, (frame.origin_x, frame.origin_y), (width, height));

        let escape = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let pressed = escape.clone();
        let ctx = cc.egui_ctx.clone();
        let mut hotkeys = HotkeyService::new(
            |_| {},
            move || {
                pressed.store(true, std::sync::atomic::Ordering::SeqCst);
                ctx.request_repaint();
            },
        )?;
        // Esc must work even if Windows did not give the overlay focus; right click also cancels.
        let _ = hotkeys.grab_escape();

        let overlay = Overlay::new(
            &cc.egui_ctx,
            frame,
            windows,
            font,
            ToolState::from(config.editor),
            config.online.upload_confirmed,
        )?;
        Ok(Self {
            window,
            overlay,
            config,
            config_path,
            hotkeys,
            escape,
            frames: 0,
            unsaved: false,
        })
    }

    fn complete(&mut self, finish: Finish, image: RgbaImage) -> ! {
        self.window.hide();
        self.hotkeys.release_escape();
        // Only a finished capture becomes the region that "capture last region" repeats.
        if let Some(area) = self.overlay.selected_area() {
            self.config.last_region = Some(area);
            self.unsaved = true;
        }
        self.remember_choices();
        let request = match finish {
            Finish::Copy => Request::Copy(image),
            Finish::Save => Request::Save(image, self.config.export.options()),
            Finish::CopyText => Request::Ocr(image, self.config.online.lens_api_key()),
            Finish::Upload => Request::Upload(image),
        };
        let outcome = match app::execute(request, &mut SystemClipboard) {
            Ok(message) => Outcome::Done(message),
            Err(err) => Outcome::Failed(err.to_string()),
        };
        exit_with(Some(outcome))
    }

    fn cancel(&mut self) -> ! {
        self.window.hide();
        self.remember_choices();
        exit_with(None)
    }

    /// Keeps the tool, colour, thickness and upload consent for next time.
    fn remember_choices(&mut self) {
        let editor = self.overlay.tools().into();
        let confirmed = self.overlay.upload_confirmed();
        let changed = self.config.editor != editor
            || self.config.online.upload_confirmed != confirmed
            || std::mem::take(&mut self.unsaved);
        if changed {
            self.config.editor = editor;
            self.config.online.upload_confirmed = confirmed;
            // Losing these preferences is harmless.
            let _ = save_config(&self.config, self.config_path.as_ref());
        }
    }
}

impl eframe::App for OverlayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (x, y, width, height) = self.overlay.bounds();
        // Windows may move the window when it spans monitors with different scaling.
        if !self.window.covers(x, y, width, height) {
            self.window.cover(x, y, width, height);
        }
        // eframe shows the window after the first frame; take the focus once it is visible.
        self.frames = self.frames.saturating_add(1);
        if self.frames <= 10 && !self.window.is_foreground() {
            self.window.focus();
            ctx.request_repaint();
        }

        let mut selection = self.overlay.show(ctx);
        if self.escape.swap(false, std::sync::atomic::Ordering::SeqCst) && self.overlay.escape() {
            selection = Selection::Cancelled;
        }
        // Alt+F4 cancels instead of leaving a half-finished capture.
        if ctx.input(|i| i.viewport().close_requested()) {
            selection = Selection::Cancelled;
        }
        match selection {
            Selection::Pending => {}
            Selection::Cancelled => self.cancel(),
            Selection::Done(finish, image) => self.complete(finish, image),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Settings

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Hotkeys,
    Saving,
    General,
}

pub fn run_settings() -> Result<(), AppError> {
    let (config, config_path) = load_config();
    let title = format!("{APP_NAME} · {}", i18n::text().settings);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([520.0, 380.0])
            .with_min_inner_size([460.0, 320.0])
            .with_icon(theme::window_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(SettingsApp::new(cc, config, config_path)?))),
    )
    .map_err(|err| AppError::Ui(err.to_string()))
}

struct SettingsApp {
    config: Config,
    config_path: Option<PathBuf>,
    /// Used to check that a new shortcut is free; released when the window closes.
    hotkeys: HotkeyService,
    hotkey_failures: Vec<(Action, String)>,
    shortcuts: HotkeySettings,
    tab: Tab,
    autostart: bool,
    /// Windows opens the Snipping Tool on PrintScreen.
    snipping: bool,
    message: Option<String>,
    window: NativeWindow,
}

impl SettingsApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        config: Config,
        config_path: Option<PathBuf>,
    ) -> Result<Self, AppError> {
        fonts::install_system_font(&cc.egui_ctx)?;
        theme::apply(&cc.egui_ctx);
        let window = NativeWindow::from_creation_context(cc)?;
        window.focus();
        let mut app = Self {
            config,
            config_path,
            hotkeys: HotkeyService::new(crate::daemon::forward, || {})?,
            hotkey_failures: Vec::new(),
            shortcuts: HotkeySettings::default(),
            tab: Tab::Hotkeys,
            autostart: autostart::is_enabled(),
            snipping: printscreen::opens_snipping_tool(),
            message: None,
            window,
        };
        app.register_hotkeys();
        Ok(app)
    }

    fn register_hotkeys(&mut self) {
        self.hotkey_failures = self
            .hotkeys
            .apply(&self.config.hotkeys)
            .into_iter()
            .map(|(action, err)| (action, format!("{}: {err}", action.label())))
            .collect();
    }

    fn apply(&mut self, command: SettingsCommand) {
        match command {
            SettingsCommand::StartRecording => self.hotkeys.suspend(),
            SettingsCommand::CancelRecording => self.register_hotkeys(),
            SettingsCommand::Assign(action, shortcut) => self.assign(action, shortcut),
            SettingsCommand::ResetDefaults => {
                self.config.hotkeys = HotkeyConfig::default();
                self.register_hotkeys();
                self.save();
            }
        }
    }

    /// Keeps the previous shortcut when the new one cannot be used.
    fn assign(&mut self, action: Action, shortcut: Option<String>) {
        let text = i18n::text();
        let conflict = shortcut
            .as_deref()
            .and_then(|keys| hotkey::conflicting_action(&self.config.hotkeys, action, keys));
        if let Some(other) = conflict {
            self.shortcuts.message = Some(fill(text.hotkey_conflict, &[&other.label()]));
            self.register_hotkeys();
            return;
        }
        let previous = self.config.hotkeys.clone();
        self.config.hotkeys.set(action, shortcut);
        self.register_hotkeys();
        if self
            .hotkey_failures
            .iter()
            .any(|(failed, _)| *failed == action)
        {
            self.config.hotkeys = previous;
            self.register_hotkeys();
            self.shortcuts.message = Some(text.hotkey_taken.to_owned());
            return;
        }
        self.save();
    }

    fn set_snipping(&mut self, enabled: bool) {
        match printscreen::set_opens_snipping_tool(enabled) {
            Ok(()) => {
                self.snipping = enabled;
                // The user decided here, so the background process does not ask again.
                self.config.print_screen_asked = true;
                self.save();
            }
            Err(err) => self.message = Some(err.to_string()),
        }
    }

    fn save(&mut self) {
        self.message = Some(match save_config(&self.config, self.config_path.as_ref()) {
            Ok(()) => i18n::text().settings_saved.to_owned(),
            Err(err) => err.to_string(),
        });
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().focused) == Some(false) {
            if let Some(command) = self.shortcuts.cancel() {
                self.apply(command);
            }
        }
        let text = i18n::text();
        let mut command = None;
        let mut save = false;
        let mut language = None;
        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (Tab::Hotkeys, text.hotkeys),
                    (Tab::Saving, text.saving),
                    (Tab::General, text.general),
                ] {
                    if ui.selectable_label(self.tab == tab, label).clicked() && self.tab != tab {
                        if let Some(cancelled) = self.shortcuts.cancel() {
                            command = Some(cancelled);
                        }
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(2.0);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.small(self.message.as_deref().unwrap_or(" "));
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::Hotkeys => {
                    if let Some(recorded) =
                        self.shortcuts
                            .show(ui, &self.config.hotkeys, &self.hotkey_failures)
                    {
                        command = Some(recorded);
                    }
                    // Asks inline when a shortcut needs the key that Windows keeps.
                    if self.snipping && printscreen::used_by(&self.config.hotkeys) {
                        ui.add_space(10.0);
                        ui.colored_label(ui.visuals().warn_fg_color, text.print_screen_busy);
                        if ui.button(text.print_screen_free).clicked() {
                            self.set_snipping(false);
                        }
                    }
                }
                Tab::Saving => {
                    save = settings::show_export(ui, &mut self.config.export, self.window)
                }
                Tab::General => {
                    language = settings::show_language(ui, self.config.language);
                    ui.add_space(8.0);
                    if ui.checkbox(&mut self.autostart, text.autostart).changed() {
                        if let Err(err) = autostart::set_enabled(self.autostart) {
                            self.autostart = autostart::is_enabled();
                            self.message = Some(err.to_string());
                        }
                    }
                    let mut snipping = self.snipping;
                    if ui
                        .checkbox(&mut snipping, text.print_screen_setting)
                        .changed()
                    {
                        self.set_snipping(snipping);
                    }
                    ui.add_space(12.0);
                    save = settings::show_online(ui, &mut self.config.online);
                    ui.add_space(12.0);
                    if ui
                        .button(text.copy_diagnostics)
                        .on_hover_text(text.diagnostics_hint)
                        .clicked()
                    {
                        let copied = SystemClipboard.copy_text(&crate::log::diagnostics());
                        self.message = Some(match copied {
                            Ok(()) => text.diagnostics_copied.to_owned(),
                            Err(err) => err.to_string(),
                        });
                    }
                }
            });
        });
        if let Some(command) = command {
            self.apply(command);
        }
        if save {
            self.save();
        }
        if let Some(language) = language {
            self.config.language = language;
            i18n::set_language(language);
            self.register_hotkeys();
            self.save();
        }
    }
}
