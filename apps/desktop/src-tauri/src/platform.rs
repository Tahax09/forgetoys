// SPDX-License-Identifier: MIT
use forgetoys_core::registry::{Capability as C, CapabilityState as S, CapabilityStatus};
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
        // Linux rows describe published desktop interfaces that have not run on a Linux
        // desktop yet; each says so. Unknown sessions fail closed.
        let mac = self == Self::MacOs;
        let linux = matches!(self, Self::X11 | Self::Wayland);
        let pick = |m: (S, &'static str), x: (S, &'static str), w: (S, &'static str)| match self {
            Self::MacOs => m,
            Self::X11 => x,
            Self::Wayland => w,
            Self::Unknown => (Unsupported, "No positively identified desktop session."),
        };
        let color = pick(
            (Available, "System color sampler with its own magnifier. Starts only when you ask."),
            (Unsupported, "Direct X11 sampling is not implemented. Enter colors manually."),
            (Available, "XDG Desktop Portal PickColor; the desktop asks for consent. Not yet verified on a Linux desktop."),
        );
        let magnifier = pick(
            (Available, "Provided by the system color sampler."),
            (Unsupported, "No sampler on this session."),
            (
                Unsupported,
                "Any magnifier is drawn by the desktop's picker.",
            ),
        );
        let shortcut = pick(
            (Available, "System hot keys; no permission needed. Other apps' shortcuts cannot be detected."),
            (Available, "X11 key grab. Not yet verified on a Linux desktop."),
            (Unsupported, "Wayland needs the GlobalShortcuts portal, which is not supported yet. Use the dashboard instead."),
        );
        let apps = pick(
            (Available, "Applications folders, launched with Launch Services. Listed when the palette opens; nothing is indexed in the background."),
            (Available, "Desktop entries from XDG data folders, launched with GIO. Not yet verified on a Linux desktop."),
            (Available, "Desktop entries from XDG data folders, launched with GIO. Not yet verified on a Linux desktop."),
        );
        let inhibit = pick(
            (Available, "IOKit power assertion, released when Awake stops, expires or the app quits."),
            (Available, "XDG Desktop Portal Inhibit, checked when Awake starts. Not yet verified on a Linux desktop."),
            (Available, "XDG Desktop Portal Inhibit, checked when Awake starts. Not yet verified on a Linux desktop."),
        );
        let clipboard = if mac {
            (
                Available,
                "Explicit copy only. Nothing is read from or monitored on the clipboard.",
            )
        } else if linux {
            (
                Available,
                "Explicit copy through GTK only. Not yet verified on a Linux desktop.",
            )
        } else {
            (Unsupported, "No positively identified desktop session.")
        };
        let menu = if mac {
            (Available, "An optional macOS menu bar item is available.")
        } else {
            (
                Unsupported,
                "Open the dashboard from the application launcher.",
            )
        };
        [
            (AppCatalog, apps.0, apps.1),
            (SelectedFiles, Available, SELECTED_FILES),
            (Clipboard, clipboard.0, clipboard.1),
            (IdleInhibit, inhibit.0, inhibit.1),
            (
                ManualColorEntry,
                Available,
                "Type or paste a color in any supported notation.",
            ),
            (ColorSampling, color.0, color.1),
            (Magnification, magnifier.0, magnifier.1),
            (
                Overlay,
                Unsupported,
                "Not used. Sampling and magnification come from the system picker.",
            ),
            (GlobalShortcut, shortcut.0, shortcut.1),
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

const APP_DIR: &str = "io.github.tahax09.forgetoys";
const LEGACY_DIR: &str = "org.localdesktoputilities.suite";

pub struct Paths {
    pub config: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn resolve(home: &Path) -> Self {
        Self::for_identity(home, APP_DIR)
    }

    pub fn legacy(home: &Path) -> Self {
        Self::for_identity(home, LEGACY_DIR)
    }

    fn for_identity(home: &Path, app_dir: &str) -> Self {
        if cfg!(target_os = "macos") {
            let root = home.join("Library/Application Support").join(app_dir);
            Self {
                config: root.join("config"),
                state: root.join("state"),
            }
        } else {
            Self::xdg(
                home,
                env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
                env::var_os("XDG_STATE_HOME").map(PathBuf::from),
                app_dir,
            )
        }
    }

    fn xdg(home: &Path, config: Option<PathBuf>, state: Option<PathBuf>, app_dir: &str) -> Self {
        Self {
            config: config
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(".config"))
                .join(app_dir),
            state: state
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(".local/state"))
                .join(app_dir),
        }
    }
}

/// Linux: replaces portal-dependent capability rows with what the session's XDG Desktop Portal
/// actually advertises (fail closed when an interface is missing). Returns the probe.
#[cfg(target_os = "linux")]
pub fn apply_portals(
    capabilities: &mut [CapabilityStatus],
    session: Session,
    available: crate::portal::Available,
) -> crate::portal::Available {
    use C::*;
    use S::*;
    if !matches!(session, Session::X11 | Session::Wayland) {
        return available;
    }
    for status in capabilities.iter_mut() {
        let (state, detail) = match status.capability {
            ColorSampling if available.pick_color => (Available, "XDG Desktop Portal PickColor; the desktop shows its picker and asks for consent. Not yet verified on a Linux desktop."),
            ColorSampling => (Unsupported, "The desktop does not offer the PickColor portal. Enter colors manually."),
            GlobalShortcut if session == Session::Wayland && available.global_shortcuts => (Available, "XDG GlobalShortcuts portal; the desktop confirms each shortcut. Not yet verified on a Linux desktop."),
            GlobalShortcut if session == Session::Wayland => (Unsupported, "The desktop does not offer the GlobalShortcuts portal. Use the dashboard instead."),
            IdleInhibit if available.inhibit => (Available, "XDG Desktop Portal Inhibit. Not yet verified on a Linux desktop."),
            IdleInhibit => (Unsupported, "The desktop does not offer the Inhibit portal."),
            SelectedFiles if available.file_chooser => (Available, "Drop files on the window or choose them with the desktop's file chooser."),
            _ => continue,
        };
        status.state = state;
        status.detail = detail;
    }
    available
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
            APP_DIR,
        );
        assert_eq!(p.config, Path::new("/home/test/.config").join(APP_DIR));
        assert_eq!(p.state, Path::new("/state").join(APP_DIR));
    }
}
