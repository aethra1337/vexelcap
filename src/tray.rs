//! System tray icon and its menu.

use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

use crate::app::{Action, APP_NAME};
use crate::brand;
use crate::error::AppError;
use crate::i18n;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    /// Chosen in the menu, which needs a moment to fade out before capturing.
    Run(Action),
    /// Region capture after a short delay, for menus that close when focus moves.
    Later,
    /// A left click on the icon.
    Click,
    OpenSettings,
    Quit,
}

type CommandHandler = Arc<dyn Fn(TrayCommand) + Send + Sync>;

/// Keeps the icon alive; dropping it removes the icon from the tray.
pub struct TrayService {
    icon: TrayIcon,
    on_command: CommandHandler,
}

impl TrayService {
    /// Must be called once, on the thread that runs the window message loop.
    pub fn new(on_command: impl Fn(TrayCommand) + Send + Sync + 'static) -> Result<Self, AppError> {
        let on_command: CommandHandler = Arc::new(on_command);
        let from_icon = Arc::clone(&on_command);
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                from_icon(TrayCommand::Click);
            }
        }));

        let menu = build_menu(&on_command)?;
        let icon = {
            let side = icon_side();
            Icon::from_rgba(brand::mark(side), side, side).map_err(tray_error)?
        };
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(APP_NAME)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(tray_error)?;
        Ok(Self { icon, on_command })
    }

    /// Rebuilds the menu, for example after the language changed.
    pub fn refresh_menu(&self) -> Result<(), AppError> {
        let menu = build_menu(&self.on_command)?;
        self.icon.set_menu(Some(Box::new(menu)));
        Ok(())
    }
}

/// Creates the menu in the current language and routes its clicks to `on_command`.
fn build_menu(on_command: &CommandHandler) -> Result<Menu, AppError> {
    let text = i18n::text();
    let menu = Menu::new();
    let mut commands: Vec<(MenuId, TrayCommand)> = Vec::new();
    // Capturing the window in front from the menu would capture the taskbar instead.
    for action in Action::ALL
        .into_iter()
        .filter(|action| *action != Action::CaptureWindow)
    {
        add_item(
            &menu,
            &mut commands,
            action.label(),
            TrayCommand::Run(action),
        )?;
    }
    add_item(
        &menu,
        &mut commands,
        text.capture_region_later,
        TrayCommand::Later,
    )?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(tray_error)?;
    add_item(
        &menu,
        &mut commands,
        text.settings,
        TrayCommand::OpenSettings,
    )?;
    add_item(&menu, &mut commands, text.quit, TrayCommand::Quit)?;

    let from_menu = Arc::clone(on_command);
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some((_, command)) = commands.iter().find(|(id, _)| *id == event.id) {
            from_menu(*command);
        }
    })));
    Ok(menu)
}

fn add_item(
    menu: &Menu,
    commands: &mut Vec<(MenuId, TrayCommand)>,
    label: &str,
    command: TrayCommand,
) -> Result<(), AppError> {
    let item = MenuItem::new(label, true, None);
    menu.append(&item).map_err(tray_error)?;
    commands.push((item.id().clone(), command));
    Ok(())
}

fn tray_error(err: impl std::fmt::Display) -> AppError {
    AppError::Tray(err.to_string())
}

/// The size Windows shows small icons at, for the current display scaling.
fn icon_side() -> u32 {
    // SAFETY: GetSystemMetrics only reads a system value.
    let side = unsafe { GetSystemMetrics(SM_CXSMICON) };
    u32::try_from(side)
        .ok()
        .filter(|side| (16..=256).contains(side))
        .unwrap_or(32)
}
