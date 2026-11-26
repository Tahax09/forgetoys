// SPDX-License-Identifier: MIT
//! Global shortcuts through `global-hotkey` (Carbon hot keys on macOS, an X11 key grab on X11).
//! Shortcuts are registered only for enabled utilities on sessions where the GlobalShortcut
//! capability is available; on Wayland nothing is registered (no XWayland fallback). The
//! manager exists only while at least one shortcut is registered.

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyManager,
};
use ldu_core::shortcut::{Action, Chord, Modifier};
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
    /// Re-registers the wanted shortcuts. Main thread only (the macOS manager requires it).
    pub fn sync(&mut self, wanted: &[Wanted], supported: bool) {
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

    pub fn action_for(&self, id: u32) -> Option<Action> {
        self.registered
            .iter()
            .find(|(_, key)| key.id() == id)
            .map(|(action, _)| *action)
    }

    pub fn shutdown(&mut self) {
        self.sync(&[], false);
        self.manager = None;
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
            assert!(ldu_core::shortcut::valid_key(&key), "{key}");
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
