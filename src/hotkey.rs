//! Global shortcuts: their text form, validation and registration with Windows.

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use global_hotkey::hotkey::{Code, HotKey};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::app::Action;
use crate::config::HotkeyConfig;
use crate::error::AppError;
use crate::i18n;

const VK_TAB: u16 = 0x09;
const VK_F1: u16 = 0x70;
const VK_F4: u16 = 0x73;
const VK_F24: u16 = 0x87;

/// Windows virtual-key codes with the names that the shortcut parser accepts.
const NAMED_KEYS: [(u16, &str); 34] = [
    (0x08, "Backspace"),
    (VK_TAB, "Tab"),
    (0x0D, "Enter"),
    (0x13, "Pause"),
    (0x20, "Space"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2C, "PrintScreen"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x6A, "NumMultiply"),
    (0x6B, "NumAdd"),
    (0x6D, "NumSubtract"),
    (0x6E, "NumDecimal"),
    (0x6F, "NumDivide"),
    (0x91, "ScrollLock"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
    (0xE2, "IntlBackslash"),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutError {
    Unsupported,
    NeedsModifier,
    Reserved,
}

impl ShortcutError {
    pub fn message(self) -> &'static str {
        let text = crate::i18n::text();
        match self {
            ShortcutError::Unsupported => text.key_unsupported,
            ShortcutError::NeedsModifier => text.key_needs_modifier,
            ShortcutError::Reserved => text.key_reserved,
        }
    }
}

/// The parser name of a virtual key, if the key can be part of a shortcut.
pub fn key_name(vk: u16) -> Option<String> {
    match vk {
        // Digits and letters share their code with their ASCII character.
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(u32::from(vk)).map(String::from),
        0x60..=0x69 => Some(format!("Num{}", vk - 0x60)),
        VK_F1..=VK_F24 => Some(format!("F{}", vk - VK_F1 + 1)),
        _ => NAMED_KEYS
            .iter()
            .find(|(code, _)| *code == vk)
            .map(|(_, name)| (*name).to_owned()),
    }
}

/// The virtual key behind a punctuation name, whose printed label depends on the layout.
pub fn punctuation_key(name: &str) -> Option<u16> {
    NAMED_KEYS
        .iter()
        .find(|(code, candidate)| *code >= 0xBA && *candidate == name)
        .map(|(code, _)| *code)
}

/// Builds the stored text of a shortcut from the keys the user pressed.
pub fn shortcut_text(modifiers: Modifiers, vk: u16) -> Result<String, ShortcutError> {
    let name = key_name(vk).ok_or(ShortcutError::Unsupported)?;
    if modifiers.alt && (vk == VK_F4 || vk == VK_TAB) {
        return Err(ShortcutError::Reserved);
    }
    // Keys used for typing would stop working everywhere if grabbed without a modifier.
    let standalone = matches!(vk, VK_F1..=VK_F24 | 0x13 | 0x2C | 0x91);
    if !(standalone || modifiers.ctrl || modifiers.alt || modifiers.win) {
        return Err(ShortcutError::NeedsModifier);
    }
    let mut text = String::new();
    for (pressed, label) in [
        (modifiers.ctrl, "Ctrl+"),
        (modifiers.alt, "Alt+"),
        (modifiers.shift, "Shift+"),
        (modifiers.win, "Win+"),
    ] {
        if pressed {
            text.push_str(label);
        }
    }
    text.push_str(&name);
    Ok(text)
}

pub fn parse(text: &str) -> Result<HotKey, AppError> {
    // The parser knows the Windows key as "Super".
    text.replace("Win+", "Super+")
        .parse()
        .map_err(|err| AppError::Hotkey(format!("{text}: {err}")))
}

/// Another action that already uses the same key combination.
pub fn conflicting_action(config: &HotkeyConfig, action: Action, text: &str) -> Option<Action> {
    let wanted = parse(text).ok()?;
    Action::ALL.into_iter().find(|other| {
        *other != action
            && config
                .get(*other)
                .and_then(|used| parse(used).ok())
                .is_some_and(|used| used.id() == wanted.id())
    })
}

/// A failed registration in words; the library's own text shows internal key codes.
fn registration_error(keys: &str, err: &global_hotkey::Error) -> AppError {
    let reason = match err {
        global_hotkey::Error::AlreadyRegistered(_) | global_hotkey::Error::FailedToRegister(_) => {
            i18n::text().hotkey_taken.to_owned()
        }
        other => other.to_string(),
    };
    AppError::Hotkey(format!("{keys} ({reason})"))
}

fn escape_hotkey() -> HotKey {
    HotKey::new(None, Code::Escape)
}

type ActionMap = Arc<RwLock<HashMap<u32, Action>>>;

/// Owns the registrations. Must live on the thread that runs the window message loop.
pub struct HotkeyService {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
    actions: ActionMap,
    /// Set while Esc is grabbed for cancelling a selection.
    escape: Option<HotKey>,
}

impl HotkeyService {
    /// `on_action` is called when a registered shortcut is pressed, `on_escape` when Esc
    /// is pressed while grabbed. Create only once.
    pub fn new(
        on_action: impl Fn(Action) + Send + Sync + 'static,
        on_escape: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, AppError> {
        let escape_id = escape_hotkey().id();
        let manager =
            GlobalHotKeyManager::new().map_err(|err| AppError::Hotkey(err.to_string()))?;
        let actions = ActionMap::default();
        let lookup = Arc::clone(&actions);
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state != HotKeyState::Pressed {
                return;
            }
            if event.id == escape_id {
                on_escape();
                return;
            }
            let action = lookup
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&event.id)
                .copied();
            if let Some(action) = action {
                on_action(action);
            }
        }));
        Ok(Self {
            manager,
            registered: Vec::new(),
            actions,
            escape: None,
        })
    }

    /// Takes Esc away from all programs until `release_escape` is called.
    pub fn grab_escape(&mut self) -> Result<(), AppError> {
        if self.escape.is_none() {
            let hotkey = escape_hotkey();
            self.manager
                .register(hotkey)
                .map_err(|err| registration_error("Esc", &err))?;
            self.escape = Some(hotkey);
        }
        Ok(())
    }

    pub fn release_escape(&mut self) {
        if let Some(hotkey) = self.escape.take() {
            // Failing to release only means Windows no longer knows the registration.
            let _ = self.manager.unregister(hotkey);
        }
    }

    /// Replaces all registrations and returns the actions that could not be registered.
    pub fn apply(&mut self, config: &HotkeyConfig) -> Vec<(Action, AppError)> {
        self.suspend();
        let mut failures = Vec::new();
        for action in Action::ALL {
            let Some(text) = config.get(action) else {
                continue;
            };
            let registration = parse(text).and_then(|hotkey| {
                self.manager
                    .register(hotkey)
                    .map(|()| hotkey)
                    .map_err(|err| registration_error(text, &err))
            });
            match registration {
                Ok(hotkey) => {
                    self.registered.push(hotkey);
                    self.actions
                        .write()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(hotkey.id(), action);
                }
                Err(err) => failures.push((action, err)),
            }
        }
        failures
    }

    /// Releases every shortcut, so that the keys can be read while recording a new one.
    pub fn suspend(&mut self) {
        for hotkey in self.registered.drain(..) {
            // Failing to release only means Windows no longer knows the registration.
            let _ = self.manager.unregister(hotkey);
        }
        self.actions
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        alt: false,
        shift: false,
        win: false,
    };
    const NONE: Modifiers = Modifiers {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
    };

    #[test]
    fn every_assignable_key_can_be_parsed() {
        let all = Modifiers {
            ctrl: true,
            alt: false,
            shift: true,
            win: true,
        };
        let mut count = 0;
        for vk in 0..=0xFF_u16 {
            if key_name(vk).is_some() {
                let text = shortcut_text(all, vk);
                assert!(
                    text.as_ref().is_ok_and(|t| parse(t).is_ok()),
                    "key {vk:#x} gave {text:?}"
                );
                count += 1;
            }
        }
        assert_eq!(count, 10 + 26 + 10 + 24 + NAMED_KEYS.len());
    }

    #[test]
    fn modifiers_are_written_in_a_fixed_order() {
        let all = Modifiers {
            ctrl: true,
            alt: true,
            shift: true,
            win: true,
        };
        assert_eq!(
            shortcut_text(all, 0x53),
            Ok("Ctrl+Alt+Shift+Win+S".to_owned())
        );
    }

    #[test]
    fn typing_keys_need_a_modifier_but_special_keys_do_not() {
        assert_eq!(shortcut_text(NONE, 0x53), Err(ShortcutError::NeedsModifier));
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        assert_eq!(
            shortcut_text(shift, 0x53),
            Err(ShortcutError::NeedsModifier)
        );
        assert_eq!(shortcut_text(CTRL, 0x53), Ok("Ctrl+S".to_owned()));
        assert_eq!(shortcut_text(NONE, 0x2C), Ok("PrintScreen".to_owned()));
        assert_eq!(shortcut_text(NONE, 0x78), Ok("F9".to_owned()));
    }

    #[test]
    fn system_combinations_and_unknown_keys_are_rejected() {
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(shortcut_text(alt, VK_F4), Err(ShortcutError::Reserved));
        assert_eq!(shortcut_text(CTRL, 0x10), Err(ShortcutError::Unsupported));
    }

    #[test]
    fn the_same_combination_cannot_serve_two_actions() {
        let config = HotkeyConfig::default();
        let region = Action::CaptureRegion;
        // Spelling and modifier order do not matter.
        assert_eq!(
            conflicting_action(&config, region, "shift+alt+F"),
            Some(Action::CaptureFullscreen)
        );
        assert_eq!(conflicting_action(&config, region, "Alt+Shift+S"), None);
        assert_eq!(
            conflicting_action(&config, region, "Ctrl+PrintScreen"),
            None
        );
    }

    #[test]
    fn default_shortcuts_are_valid() {
        let config = HotkeyConfig::default();
        for action in Action::ALL {
            assert!(config.get(action).is_some_and(|text| parse(text).is_ok()));
        }
    }
}
