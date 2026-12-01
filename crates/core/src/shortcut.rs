// SPDX-License-Identifier: MIT
//! Global shortcut model, validation and conflict detection shared by the host and settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Modifier {
    Meta,
    Control,
    Alt,
    Shift,
}

/// A key combination in the page's notation: modifiers plus one key ("A"–"Z", "0"–"9",
/// "F1"–"F12" or "Space").
#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq, Hash)]
#[serde(deny_unknown_fields)]
pub struct Chord {
    pub modifiers: Vec<Modifier>,
    pub key: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    CommandPalette,
    ColorPicker,
    QuickAccent,
}

pub const ACTIONS: [Action; 3] = [
    Action::CommandPalette,
    Action::ColorPicker,
    Action::QuickAccent,
];

/// Per-action preference: the platform default, turned off, or a custom chord.
#[derive(Clone, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case", tag = "mode", content = "chord")]
pub enum Setting {
    #[default]
    Default,
    Off,
    Custom(Chord),
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ShortcutError {
    /// Needs a non-Shift modifier and one supported key.
    Invalid,
    /// Used by the operating system or a standard application command.
    Reserved,
    /// Already assigned to another action in this app.
    Duplicate,
    /// The operating system refused the registration (another app may own it).
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Os {
    MacOs,
    Linux,
}

impl Chord {
    pub fn new(modifiers: &[Modifier], key: &str) -> Self {
        let mut modifiers = modifiers.to_vec();
        modifiers.sort();
        modifiers.dedup();
        Self {
            modifiers,
            key: key.to_owned(),
        }
    }

    fn normalized(&self) -> Self {
        Self::new(&self.modifiers, &self.key)
    }

    pub fn has(&self, modifier: Modifier) -> bool {
        self.modifiers.contains(&modifier)
    }
}

pub fn valid_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    match bytes {
        [c] => c.is_ascii_uppercase() || c.is_ascii_digit(),
        _ if key == "Space" => true,
        [b'F', rest @ ..] => std::str::from_utf8(rest)
            .ok()
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=12).contains(&n) && !rest.starts_with(b"0")),
        _ => false,
    }
}

/// Platform defaults. macOS avoids ⌘Space (Spotlight), ⌥Space (non-breaking space) and
/// ⌃⌥Space (input sources). Linux follows PowerToys Run's Alt+Space. Color Picker is off by
/// default because every common chord collides with application commands.
pub fn default_chord(action: Action, os: Os) -> Option<Chord> {
    use Modifier::*;
    match (action, os) {
        (Action::CommandPalette, Os::MacOs) => Some(Chord::new(&[Meta, Shift], "Space")),
        (Action::CommandPalette, Os::Linux) => Some(Chord::new(&[Alt], "Space")),
        (Action::ColorPicker | Action::QuickAccent, _) => None,
    }
}

pub fn effective(setting: &Setting, action: Action, os: Os) -> Option<Chord> {
    match setting {
        Setting::Default => default_chord(action, os),
        Setting::Off => None,
        Setting::Custom(chord) => Some(chord.normalized()),
    }
}

fn reserved(chord: &Chord, os: Os) -> bool {
    use Modifier::*;
    let c = chord.normalized();
    let is = |mods: &[Modifier], key: &str| c == Chord::new(mods, key);
    match os {
        Os::MacOs => {
            is(&[Meta], "Space")
                || is(&[Control], "Space")
                || is(&[Control, Alt], "Space")
                || is(&[Alt], "Space")
                || is(&[Meta, Alt], "Space")
                || (c.modifiers == [Meta]
                    && [
                        "Q", "W", "H", "M", "C", "V", "X", "Z", "A", "S", "N", "O", "P", "F", "T",
                    ]
                    .contains(&c.key.as_str()))
                || (c.modifiers == [Meta, Shift] && ["3", "4", "5", "Z"].contains(&c.key.as_str()))
        }
        Os::Linux => {
            is(&[Alt], "F4")
                || is(&[Alt], "F2")
                || is(&[Control, Alt], "T")
                || (c.modifiers == [Control]
                    && ["C", "V", "X", "Z", "A", "S", "Q", "W"].contains(&c.key.as_str()))
                || c.modifiers == [Meta]
        }
    }
}

/// Checks a proposed chord for `action` against validity, reserved system chords and the
/// other actions' effective chords.
pub fn check(
    chord: &Chord,
    action: Action,
    others: &[(Action, Option<Chord>)],
    os: Os,
) -> Result<Chord, ShortcutError> {
    let chord = chord.normalized();
    if !valid_key(&chord.key)
        || chord.modifiers.iter().all(|m| *m == Modifier::Shift)
        || chord.modifiers.len() > 4
    {
        return Err(ShortcutError::Invalid);
    }
    if reserved(&chord, os)
        || (action == Action::QuickAccent
            && os == Os::MacOs
            && (!chord.has(Modifier::Meta)
                || chord.modifiers.len() < 2
                || (chord.has(Modifier::Control) && chord.has(Modifier::Alt))))
    {
        return Err(ShortcutError::Reserved);
    }
    if others
        .iter()
        .any(|(other, c)| *other != action && c.as_ref() == Some(&chord))
    {
        return Err(ShortcutError::Duplicate);
    }
    Ok(chord)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Modifier::*;

    #[test]
    fn validation_reserved_and_duplicates() {
        let none: [(Action, Option<Chord>); 0] = [];
        assert!(check(
            &Chord::new(&[Meta, Shift], "Space"),
            Action::CommandPalette,
            &none,
            Os::MacOs
        )
        .is_ok());
        assert_eq!(
            check(
                &Chord::new(&[Shift], "A"),
                Action::ColorPicker,
                &none,
                Os::MacOs
            ),
            Err(ShortcutError::Invalid)
        );
        assert_eq!(
            check(&Chord::new(&[], "A"), Action::ColorPicker, &none, Os::MacOs),
            Err(ShortcutError::Invalid)
        );
        assert_eq!(
            check(
                &Chord::new(&[Meta], "Enter"),
                Action::ColorPicker,
                &none,
                Os::MacOs
            ),
            Err(ShortcutError::Invalid)
        );
        assert_eq!(
            check(
                &Chord::new(&[Meta], "F0"),
                Action::ColorPicker,
                &none,
                Os::MacOs
            ),
            Err(ShortcutError::Invalid)
        );
        assert_eq!(
            check(
                &Chord::new(&[Meta], "Space"),
                Action::CommandPalette,
                &none,
                Os::MacOs
            ),
            Err(ShortcutError::Reserved)
        );
        assert_eq!(
            check(
                &Chord::new(&[Meta], "Q"),
                Action::CommandPalette,
                &none,
                Os::MacOs
            ),
            Err(ShortcutError::Reserved)
        );
        assert_eq!(
            check(
                &Chord::new(&[Alt], "F4"),
                Action::CommandPalette,
                &none,
                Os::Linux
            ),
            Err(ShortcutError::Reserved)
        );
        let taken = [(
            Action::CommandPalette,
            Some(Chord::new(&[Control, Alt], "P")),
        )];
        assert_eq!(
            check(
                &Chord::new(&[Alt, Control], "P"),
                Action::ColorPicker,
                &taken,
                Os::Linux
            ),
            Err(ShortcutError::Duplicate)
        );
        assert!(check(
            &Chord::new(&[Alt, Control], "P"),
            Action::CommandPalette,
            &taken,
            Os::Linux
        )
        .is_ok());
        assert!(
            valid_key("F12")
                && valid_key("7")
                && !valid_key("F13")
                && !valid_key("a")
                && !valid_key("F01")
        );
    }

    #[test]
    fn accent_chord_avoids_text_input_voiceover_and_suite_conflicts() {
        let check_accent = |mods, key| {
            check(
                &Chord::new(mods, key),
                Action::QuickAccent,
                &[(
                    Action::CommandPalette,
                    default_chord(Action::CommandPalette, Os::MacOs),
                )],
                Os::MacOs,
            )
        };
        assert_eq!(check_accent(&[Alt], "E"), Err(ShortcutError::Reserved));
        assert_eq!(check_accent(&[Meta], "1"), Err(ShortcutError::Reserved));
        assert_eq!(
            check_accent(&[Meta, Control, Alt], "K"),
            Err(ShortcutError::Reserved)
        );
        assert_eq!(
            check_accent(&[Meta, Shift], "Space"),
            Err(ShortcutError::Duplicate)
        );
        assert!(check_accent(&[Meta, Shift], "K").is_ok());
    }

    #[test]
    fn defaults_are_valid_and_not_reserved() {
        for os in [Os::MacOs, Os::Linux] {
            for action in ACTIONS {
                if let Some(chord) = default_chord(action, os) {
                    assert!(check(&chord, action, &[], os).is_ok(), "{action:?} {os:?}");
                }
            }
        }
        assert_eq!(
            effective(&Setting::Off, Action::CommandPalette, Os::MacOs),
            None
        );
        assert_eq!(
            effective(
                &Setting::Custom(Chord::new(&[Shift, Meta, Shift], "K")),
                Action::ColorPicker,
                Os::MacOs
            ),
            Some(Chord::new(&[Meta, Shift], "K"))
        );
    }

    #[test]
    fn settings_serialization_is_strict() {
        let json = serde_json::to_string(&Setting::Custom(Chord::new(&[Meta], "K"))).unwrap();
        assert_eq!(
            json,
            r#"{"mode":"custom","chord":{"modifiers":["Meta"],"key":"K"}}"#
        );
        assert!(serde_json::from_str::<Setting>(
            r#"{"mode":"custom","chord":{"modifiers":["Meta"],"key":"K","x":1}}"#
        )
        .is_err());
        assert_eq!(
            serde_json::from_str::<Setting>(r#"{"mode":"off"}"#).unwrap(),
            Setting::Off
        );
    }
}
