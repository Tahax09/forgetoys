// SPDX-License-Identifier: MIT
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum UtilityId {
    CommandPalette,
    BatchRename,
    ImageResizer,
    TextTransformations,
    Awake,
    ColorPicker,
    QuickPreview,
    TextExtractor,
    FileLocksmith,
    ScreenRuler,
    QuickAccent,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    AppCatalog,
    SelectedFiles,
    OfflineOcr,
    FileInspection,
    ScreenGeometry,
    AccentChooser,
    Clipboard,
    IdleInhibit,
    ManualColorEntry,
    ColorSampling,
    Magnification,
    Overlay,
    GlobalShortcut,
    MenuBar,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum CapabilityState {
    Available,
    Unsupported,
    PermissionRequired,
    Denied,
    TemporarilyUnavailable,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
pub struct CapabilityStatus {
    pub capability: Capability,
    pub state: CapabilityState,
    pub detail: &'static str,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Utility {
    pub id: UtilityId,
    pub name: &'static str,
    pub description: &'static str,
    pub required: &'static [Capability],
    pub optional: &'static [Capability],
    pub implementation_stage: u8,
}

use Capability as C;
use UtilityId as U;

pub const UTILITIES: [Utility; 11] = [
    Utility {
        id: U::CommandPalette,
        name: "Command Palette",
        description: "Find applications and run built-in actions.",
        required: &[C::AppCatalog],
        optional: &[C::GlobalShortcut],
        implementation_stage: 3,
    },
    Utility {
        id: U::BatchRename,
        name: "Batch Rename",
        description: "Preview and rename a group of files.",
        required: &[C::SelectedFiles],
        optional: &[],
        implementation_stage: 2,
    },
    Utility {
        id: U::ImageResizer,
        name: "Image Resizer",
        description: "Resize selected PNG and JPEG files.",
        required: &[C::SelectedFiles],
        optional: &[],
        implementation_stage: 2,
    },
    Utility {
        id: U::TextTransformations,
        name: "Text Transformations",
        description: "Transform plain text and copy the result.",
        required: &[],
        optional: &[C::Clipboard],
        implementation_stage: 2,
    },
    Utility {
        id: U::Awake,
        name: "Awake",
        description: "Keep the computer awake for a set time.",
        required: &[C::IdleInhibit],
        optional: &[],
        implementation_stage: 3,
    },
    Utility {
        id: U::ColorPicker,
        name: "Color Picker",
        description: "Enter or sample colors and check their contrast.",
        required: &[C::ManualColorEntry],
        optional: &[
            C::ColorSampling,
            C::Clipboard,
            C::Magnification,
            C::Overlay,
            C::GlobalShortcut,
        ],
        implementation_stage: 3,
    },
    Utility {
        id: U::QuickPreview,
        name: "Quick Preview",
        description: "Preview a selected image or plain-text file.",
        required: &[C::SelectedFiles],
        optional: &[],
        implementation_stage: 4,
    },
    Utility {
        id: U::TextExtractor,
        name: "Text Extractor",
        description: "Recognize editable text in a selected image or screen region.",
        required: &[C::OfflineOcr],
        optional: &[C::SelectedFiles, C::Clipboard],
        implementation_stage: 4,
    },
    Utility {
        id: U::FileLocksmith,
        name: "File Locksmith",
        description: "See which processes have references to selected files and folders.",
        required: &[C::SelectedFiles, C::FileInspection],
        optional: &[],
        implementation_stage: 4,
    },
    Utility {
        id: U::ScreenRuler,
        name: "Screen Ruler",
        description: "Measure points, distances and boxes on a display.",
        required: &[C::ScreenGeometry],
        optional: &[C::Clipboard],
        implementation_stage: 4,
    },
    Utility {
        id: U::QuickAccent,
        name: "Quick Accent",
        description: "Choose accented characters and copy them for use in any editor.",
        required: &[C::AccentChooser, C::Clipboard],
        optional: &[],
        implementation_stage: 4,
    },
];

pub fn utility(id: UtilityId) -> &'static Utility {
    UTILITIES
        .iter()
        .find(|item| item.id == id)
        .expect("every stable ID is registered")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ids_round_trip_and_match_the_registry() {
        let mut names = BTreeSet::new();
        for item in UTILITIES {
            assert_eq!(utility(item.id).id, item.id);
            let json = serde_json::to_string(&item.id).unwrap();
            assert_eq!(serde_json::from_str::<UtilityId>(&json).unwrap(), item.id);
            assert!(names.insert(json));
        }
        assert_eq!(names.len(), 11);
        assert!(serde_json::from_str::<UtilityId>("\"external\"").is_err());
    }

    #[test]
    fn color_picker_can_use_manual_entry_without_sampling() {
        let color = utility(U::ColorPicker);
        assert_eq!(color.required, &[C::ManualColorEntry]);
        for option in [
            C::ColorSampling,
            C::Magnification,
            C::Overlay,
            C::GlobalShortcut,
        ] {
            assert!(color.optional.contains(&option));
        }
    }
}
