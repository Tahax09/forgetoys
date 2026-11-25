// SPDX-License-Identifier: MIT
use ldu_core::registry::{Capability as C, CapabilityState as S, CapabilityStatus};
use serde::Serialize;
use std::{
    env,
    path::{Path, PathBuf},
};

/// Window material plan for the macOS presentation. System materials (Liquid Glass on macOS 26+,
/// sidebar vibrancy on 14-15) render only in native chrome: the sidebar, toolbar and search field
/// built in native/Shell.swift. Web content stays opaque; a transparent WebView would need Tauri's
/// unapproved `macos-private-api` feature and is not used.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WindowMaterial {
    Opaque,
    Vibrancy,
    LiquidGlass,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Presentation {
    pub material: WindowMaterial,
    pub detail: &'static str,
    pub os_major: Option<u32>,
    pub native_chrome: bool,
}

pub fn plan_material(os_major: Option<u32>, native_chrome: bool) -> (WindowMaterial, &'static str) {
    match os_major {
        None => (WindowMaterial::Opaque, "Opaque surfaces. Native window materials are macOS only."),
        Some(_) if !native_chrome => (
            WindowMaterial::Opaque,
            "Opaque web chrome. The native sidebar and toolbar are unavailable.",
        ),
        Some(major) if major >= 26 => (
            WindowMaterial::LiquidGlass,
            "System Liquid Glass in the native sidebar, toolbar and search field. Content is opaque.",
        ),
        Some(_) => (
            WindowMaterial::Vibrancy,
            "System sidebar material in native chrome. Content is opaque.",
        ),
    }
}

impl Presentation {
    pub fn current(session: Session, native_chrome: bool) -> Self {
        let os_major = (session == Session::MacOs).then(macos_major).flatten();
        let (material, detail) = plan_material(os_major, native_chrome);
        Self {
            material,
            detail,
            os_major,
            native_chrome,
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_major() -> Option<u32> {
    let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
    u32::try_from(version.majorVersion).ok()
}

#[cfg(not(target_os = "macos"))]
fn macos_major() -> Option<u32> {
    None
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Session {
    MacOs,
    X11,
    Wayland,
    Unknown,
}

impl Session {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            linux_session(
                env::var("XDG_SESSION_TYPE").ok().as_deref(),
                present("WAYLAND_DISPLAY") || present("WAYLAND_SOCKET"),
                present("DISPLAY"),
            )
        } else {
            Self::Unknown
        }
    }

    pub fn capabilities(self) -> Vec<CapabilityStatus> {
        use C::*;
        use S::*;
        let color = match self {
            Self::MacOs => (PermissionRequired, "The AppKit picker requires an explicit user selection. Sampling is planned for Stage 3."),
            Self::Wayland => (TemporarilyUnavailable, "A working compositor PickColor route and explicit consent must be verified."),
            Self::X11 => (TemporarilyUnavailable, "An explicit X11 sample is planned for Stage 3."),
            Self::Unknown => (Unsupported, "No positively identified sampling session."),
        };
        let menu = if self == Self::MacOs {
            (Available, "An optional macOS menu bar item is available.")
        } else {
            (
                Unsupported,
                "Open the dashboard from the application launcher.",
            )
        };
        [
            (
                AppCatalog,
                Unsupported,
                "Application discovery is planned for Stage 3.",
            ),
            (
                SelectedFiles,
                Available,
                SELECTED_FILES,
            ),
            (
                Clipboard,
                Unsupported,
                "Utility clipboard operations are not implemented.",
            ),
            (
                IdleInhibit,
                Unsupported,
                "Power assertion and portal leases are not implemented.",
            ),
            (
                ManualColorEntry,
                Available,
                "Portable color conversion and contrast math is implemented. The Color Picker entry form is planned for Stage 3.",
            ),
            (ColorSampling, color.0, color.1),
            (
                Magnification,
                Unsupported,
                "Independent optional capability. No backend enabled.",
            ),
            (
                Overlay,
                Unsupported,
                "Independent optional capability. No backend enabled.",
            ),
            (
                GlobalShortcut,
                Unsupported,
                "Independent optional capability. No backend enabled.",
            ),
            (MenuBar, menu.0, menu.1),
        ]
        .map(|(capability, state, detail)| CapabilityStatus {
            capability,
            state,
            detail,
        })
        .to_vec()
    }
}

fn present(name: &str) -> bool {
    env::var_os(name).is_some_and(|value| !value.is_empty())
}

fn linux_session(declared: Option<&str>, wayland: bool, x_display: bool) -> Session {
    if wayland || declared == Some("wayland") {
        return Session::Wayland;
    }
    // DISPLAY alone is ambiguous. Never silently use XWayland as a native backend.
    if declared == Some("x11") && x_display {
        return Session::X11;
    }
    Session::Unknown
}

const APP_DIR: &str = "org.localdesktoputilities.suite";

pub struct Paths {
    pub config: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn resolve(home: &Path) -> Self {
        if cfg!(target_os = "macos") {
            let root = home.join("Library/Application Support").join(APP_DIR);
            Self {
                config: root.join("config"),
                state: root.join("state"),
            }
        } else {
            Self::xdg(
                home,
                env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
                env::var_os("XDG_STATE_HOME").map(PathBuf::from),
            )
        }
    }

    fn xdg(home: &Path, config: Option<PathBuf>, state: Option<PathBuf>) -> Self {
        Self {
            config: config
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(".config"))
                .join(APP_DIR),
            state: state
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(".local/state"))
                .join(APP_DIR),
        }
    }
}

/// File selection is a user gesture: a drop on the dashboard window, or the native file panel
/// on macOS. Paths stay in the host; the page sees names and counts only.
#[cfg(target_os = "macos")]
const SELECTED_FILES: &str = "Drop files on the window or choose them with the file panel.";
#[cfg(not(target_os = "macos"))]
const SELECTED_FILES: &str =
    "Drop files on the window. A native file panel is not available yet on this platform.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materials_are_availability_gated_and_need_native_chrome() {
        for major in [14, 15, 26, 27] {
            assert_eq!(plan_material(Some(major), false).0, WindowMaterial::Opaque);
        }
        assert_eq!(plan_material(None, true).0, WindowMaterial::Opaque);
        assert_eq!(plan_material(Some(15), true).0, WindowMaterial::Vibrancy);
        assert_eq!(plan_material(Some(26), true).0, WindowMaterial::LiquidGlass);
        assert_eq!(plan_material(Some(27), true).0, WindowMaterial::LiquidGlass);
    }

    #[test]
    fn wayland_wins_even_when_xwayland_is_active() {
        assert_eq!(linux_session(None, false, true), Session::Unknown);
        assert_eq!(linux_session(Some("x11"), true, true), Session::Wayland);
        assert_eq!(
            linux_session(Some("wayland"), false, true),
            Session::Wayland
        );
        assert_eq!(linux_session(Some("x11"), false, true), Session::X11);
    }

    #[test]
    fn xdg_ignores_relative_paths() {
        let p = Paths::xdg(
            Path::new("/home/test"),
            Some("relative".into()),
            Some("/state".into()),
        );
        assert_eq!(p.config, Path::new("/home/test/.config").join(APP_DIR));
        assert_eq!(p.state, Path::new("/state").join(APP_DIR));
    }
}
