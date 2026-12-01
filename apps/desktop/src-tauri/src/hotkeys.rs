// SPDX-License-Identifier: MIT
//! Global shortcuts through `global-hotkey` (Carbon hot keys on macOS, an X11 key grab on X11).
//! Shortcuts are registered only for enabled utilities on sessions where the GlobalShortcut
//! capability is available. On Wayland the XDG GlobalShortcuts portal is used when the desktop
//! offers it (the desktop confirms each binding); otherwise nothing is registered (never an
//! XWayland key grab). The manager or portal session exists only while something is bound.

use forgetoys_core::shortcut::{Action, Chord, Modifier};
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyManager,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Registered and listening.
    Active,
    /// Turned off, or the utility is disabled.
    Inactive,
    /// The system refused the chord; another application probably owns it.
    Conflict,
    /// Waiting for the desktop (GlobalShortcuts portal) to confirm the binding.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Pending,
    /// Global shortcuts are not available in this session.
    Unsupported,
}

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct Status {
    pub action: Action,
    pub chord: Option<Chord>,
    pub state: State,
}

pub struct Wanted {
    pub action: Action,
    pub chord: Option<Chord>,
    pub enabled: bool,
}

#[derive(Default)]
pub struct Hotkeys {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<(Action, HotKey)>,
    pub status: BTreeMap<Action, Status>,
    app: Option<tauri::AppHandle>,
    /// Wayland session whose desktop offers the GlobalShortcuts portal.
    #[cfg(target_os = "linux")]
    use_portal: bool,
    #[cfg(target_os = "linux")]
    portal: Option<crate::portal::ShortcutSession>,
}

#[cfg(target_os = "linux")]
fn action_id(action: Action) -> &'static str {
    match action {
        Action::CommandPalette => "command-palette",
        Action::ColorPicker => "color-picker",
        Action::QuickAccent => "quick-accent",
    }
}

fn code(key: &str) -> Option<Code> {
    use Code::*;
    const LETTERS: [Code; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [Code; 10] = [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    const FUNCTIONS: [Code; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    match key.as_bytes() {
        [c @ b'A'..=b'Z'] => Some(LETTERS[usize::from(c - b'A')]),
        [c @ b'0'..=b'9'] => Some(DIGITS[usize::from(c - b'0')]),
        _ if key == "Space" => Some(Space),
        [b'F', ..] => key[1..]
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=12).contains(n))
            .map(|n| FUNCTIONS[n - 1]),
        _ => None,
    }
}

pub fn hotkey(chord: &Chord) -> Option<HotKey> {
    let mut modifiers = Modifiers::empty();
    for modifier in &chord.modifiers {
        modifiers |= match modifier {
            Modifier::Meta => Modifiers::META,
            Modifier::Control => Modifiers::CONTROL,
            Modifier::Alt => Modifiers::ALT,
            Modifier::Shift => Modifiers::SHIFT,
        };
    }
    Some(HotKey::new(Some(modifiers), code(&chord.key)?))
}

impl Hotkeys {
    pub fn new(#[cfg(target_os = "linux")] use_portal: bool) -> Self {
        Self {
            #[cfg(target_os = "linux")]
            use_portal,
            ..Self::default()
        }
    }

    /// The app handle used to deliver portal results and activations.
    pub fn attach(&mut self, app: tauri::AppHandle) {
        self.app = Some(app);
    }

    /// Re-registers the wanted shortcuts. Main thread only (the macOS manager requires it).
    pub fn sync(&mut self, wanted: &[Wanted], supported: bool) {
        #[cfg(target_os = "linux")]
        if self.use_portal {
            return self.sync_portal(wanted, supported);
        }
        if let Some(manager) = &self.manager {
            for (_, key) in self.registered.drain(..) {
                let _ = manager.unregister(key);
            }
        }
        self.status.clear();
        for item in wanted {
            let mut state = if !supported {
                State::Unsupported
            } else if !item.enabled || item.chord.is_none() {
                State::Inactive
            } else {
                State::Conflict
            };
            if state == State::Conflict {
                if let Some(key) = item.chord.as_ref().and_then(hotkey) {
                    if self.manager.is_none() {
                        self.manager = GlobalHotKeyManager::new().ok();
                    }
                    if let Some(manager) = &self.manager {
                        if manager.register(key).is_ok() {
                            self.registered.push((item.action, key));
                            state = State::Active;
                        }
                    }
                }
            }
            self.status.insert(
                item.action,
                Status {
                    action: item.action,
                    chord: item.chord.clone(),
                    state,
                },
            );
        }
        if self.registered.is_empty() {
            // No listener while nothing is registered.
            self.manager = None;
        }
    }

    #[cfg(target_os = "linux")]
    fn sync_portal(&mut self, wanted: &[Wanted], supported: bool) {
        use tauri::Manager;
        // Closing the previous session removes its bindings.
        self.portal = None;
        self.status.clear();
        let mut bind = Vec::new();
        for item in wanted {
            let state = match (&item.chord, supported && item.enabled) {
                (_, false) if !supported => State::Unsupported,
                (Some(chord), true) => {
                    let description = match item.action {
                        Action::CommandPalette => "Open the Command Palette",
                        Action::ColorPicker => "Pick a color",
                        Action::QuickAccent => "Open Quick Accent",
                    };
                    bind.push((
                        action_id(item.action).to_owned(),
                        description.to_owned(),
                        chord.clone(),
                    ));
                    State::Pending
                }
                _ => State::Inactive,
            };
            self.status.insert(
                item.action,
                Status {
                    action: item.action,
                    chord: item.chord.clone(),
                    state,
                },
            );
        }
        let Some(app) = self.app.clone() else { return };
        if bind.is_empty() {
            return;
        }
        let actions: Vec<Action> = wanted
            .iter()
            .filter(|w| w.enabled && w.chord.is_some())
            .map(|w| w.action)
            .collect();
        let bound_app = app.clone();
        let bound = std::sync::Arc::new(move |ids: Vec<String>| {
            let app = bound_app.clone();
            let actions = actions.clone();
            let _ = bound_app.run_on_main_thread(move || {
                if let Ok(mut state) = app.state::<std::sync::Mutex<crate::AppState>>().lock() {
                    for action in &actions {
                        if let Some(status) = state.hotkeys.status.get_mut(action) {
                            if status.state == State::Pending {
                                status.state = if ids.iter().any(|id| id == action_id(*action)) {
                                    State::Active
                                } else {
                                    State::Conflict
                                };
                            }
                        }
                    }
                }
            });
        });
        let activated_app = app.clone();
        let activated = std::sync::Arc::new(move |id: String| {
            let app = activated_app.clone();
            let action = forgetoys_core::shortcut::ACTIONS
                .iter()
                .copied()
                .find(|a| action_id(*a) == id);
            if let Some(action) = action {
                let _ = activated_app.run_on_main_thread(move || crate::on_action(&app, action));
            }
        });
        self.portal = crate::portal::bind_shortcuts(bind, bound, activated);
        if self.portal.is_none() {
            for status in self.status.values_mut() {
                if status.state == State::Pending {
                    status.state = State::Conflict;
                }
            }
        }
    }

    pub fn action_for(&self, id: u32) -> Option<Action> {
        self.registered
            .iter()
            .find(|(_, key)| key.id() == id)
            .map(|(action, _)| *action)
    }

    pub fn shutdown(&mut self) {
        self.sync(&[], false);
        self.manager = None;
        #[cfg(target_os = "linux")]
        {
            self.portal = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_valid_key_maps_to_a_code() {
        for key in ('A'..='Z')
            .map(String::from)
            .chain(('0'..='9').map(String::from))
            .chain((1..=12).map(|n| format!("F{n}")))
            .chain(["Space".to_owned()])
        {
            assert!(code(&key).is_some(), "{key}");
            assert!(forgetoys_core::shortcut::valid_key(&key), "{key}");
        }
        assert!(code("F13").is_none() && code("a").is_none() && code("Enter").is_none());
        let chord = Chord::new(&[Modifier::Meta, Modifier::Shift], "Space");
        let key = hotkey(&chord).unwrap();
        assert_eq!(
            key,
            HotKey::new(Some(Modifiers::META | Modifiers::SHIFT), Code::Space)
        );
    }
}
