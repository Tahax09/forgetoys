// SPDX-License-Identifier: MIT
//! Command Palette host: a small keyboard-first window, created on first use and destroyed
//! when the utility is disabled. The catalog (built-in actions and installed applications) is
//! built when the palette opens, refreshed at most every 30 s while in use, and kept only in
//! memory. Application paths never leave the host; the page sees opaque entry IDs.

use crate::native;
use ldu_core::palette::{Entry, Kind};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::AtomicU64, Arc},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const PALETTE: &str = "palette";
const REFRESH: Duration = Duration::from_secs(30);
/// A hidden palette keeps its WebView for fast reopening, then releases it (and its WebKit
/// processes) after this long without use.
pub const RELEASE_AFTER: Duration = Duration::from_secs(120);

/// Incremented on every show; a pending release only fires if no show happened since.
static SHOWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn release_later(app: &AppHandle) {
    use std::sync::atomic::Ordering;
    let generation = SHOWS.load(Ordering::Acquire);
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("ldu-palette-release".into())
        .spawn(move || {
            std::thread::sleep(release_delay());
            if SHOWS.load(Ordering::Acquire) != generation {
                return;
            }
            let main = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(window) = main.get_webview_window(PALETTE) {
                    if !window.is_visible().unwrap_or(true)
                        && SHOWS.load(Ordering::Acquire) == generation
                    {
                        let _ = window.destroy();
                        #[cfg(feature = "measurement")]
                        println!("ldu palette released");
                    }
                }
            });
        });
}

fn release_delay() -> Duration {
    #[cfg(feature = "measurement")]
    if let Some(seconds) = std::env::var("LDU_MEASURE_PALETTE_RELEASE")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Duration::from_secs(seconds.clamp(1, 600));
    }
    RELEASE_AFTER
}

#[derive(Default)]
pub struct Palette {
    pub catalog: Arc<Vec<Entry>>,
    apps: HashMap<String, PathBuf>,
    built: Option<Instant>,
    /// Newest query sequence; older searches stop early.
    pub latest: Arc<AtomicU64>,
}

/// Built-in actions. Utility pages are always listed; Awake and Color Picker actions only
/// when those utilities can run.
pub fn actions(awake: bool, sampling: bool) -> Vec<Entry> {
    let mut out = vec![
        action(
            "open:dashboard",
            "Open Dashboard",
            "Local Desktop Utilities",
            &["home", "settings"],
        ),
        action(
            "open:general",
            "General settings",
            "Local Desktop Utilities",
            &["theme", "appearance", "preferences"],
        ),
        action(
            "open:batch-rename",
            "Batch Rename",
            "Utility",
            &["rename", "files"],
        ),
        action(
            "open:image-resizer",
            "Image Resizer",
            "Utility",
            &["resize", "images", "photos"],
        ),
        action(
            "open:text-transformations",
            "Text Transformations",
            "Utility",
            &["case", "json", "sort"],
        ),
        action(
            "open:color-picker",
            "Color Picker",
            "Utility",
            &["colour", "contrast", "hex"],
        ),
        action(
            "open:awake",
            "Awake settings",
            "Utility",
            &["sleep", "caffeine"],
        ),
    ];
    if awake {
        out.extend([
            action(
                "awake:30",
                "Keep awake for 30 minutes",
                "Awake",
                &["sleep", "caffeine"],
            ),
            action(
                "awake:60",
                "Keep awake for 1 hour",
                "Awake",
                &["sleep", "caffeine"],
            ),
            action(
                "awake:indefinite",
                "Keep awake until turned off",
                "Awake",
                &["sleep", "caffeine"],
            ),
            action(
                "awake:off",
                "Turn off Awake",
                "Awake",
                &["sleep", "caffeine", "stop"],
            ),
        ]);
    }
    if sampling {
        out.push(action(
            "color:pick",
            "Pick a color from the screen",
            "Color Picker",
            &["eyedropper", "sample"],
        ));
    }
    out
}

fn action(id: &str, title: &str, subtitle: &str, keywords: &[&str]) -> Entry {
    Entry {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        kind: Kind::Action,
        keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
    }
}

impl Palette {
    /// Rebuilds the catalog if it is missing or older than the refresh interval.
    pub fn refresh(&mut self, awake: bool, sampling: bool) {
        if self.built.is_some_and(|t| t.elapsed() < REFRESH) {
            return;
        }
        let mut catalog = actions(awake, sampling);
        self.apps.clear();
        for (index, app) in native::list_apps()
            .into_iter()
            .take(ldu_core::palette::CATALOG_LIMIT)
            .enumerate()
        {
            let id = format!("app:{index}");
            catalog.push(Entry {
                id: id.clone(),
                title: app.name,
                subtitle: "Application".into(),
                kind: Kind::Application,
                keywords: app.keywords,
            });
            self.apps.insert(id, app.path);
        }
        self.catalog = Arc::new(catalog);
        self.built = Some(Instant::now());
    }

    pub fn app_path(&self, id: &str) -> Option<&PathBuf> {
        self.apps.get(id)
    }

    /// Drops the catalog when the palette is disabled.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Shows the palette, creating its window on first use. Main thread.
pub fn show(app: &AppHandle) -> tauri::Result<()> {
    SHOWS.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    if let Some(window) = app.get_webview_window(PALETTE) {
        window.show()?;
        window.set_focus()?;
        let _ = window.eval("window.__lduPalette?.reset()");
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, PALETTE, WebviewUrl::App("palette.html".into()))
        .title("Command Palette")
        .inner_size(640.0, 420.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .center()
        .focused(true)
        .on_navigation(crate::ipc::trusted_palette_url)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .build()?;
    let hide = window.clone();
    let owner = app.clone();
    window.on_window_event(move |event| {
        // Like other launchers, the palette goes away when it loses focus.
        if let tauri::WindowEvent::Focused(false) = event {
            let _ = hide.eval("window.__lduPalette?.sleep()");
            let _ = hide.hide();
            release_later(&owner);
        }
    });
    Ok(())
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PALETTE) {
        // Blur the search field first so the hidden page does not keep repainting its caret.
        let _ = window.eval("window.__lduPalette?.sleep()");
        let _ = window.hide();
        release_later(app);
    }
}

/// Destroys the window (and its WebView process) when the utility is disabled.
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PALETTE) {
        let _ = window.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_depend_on_capabilities_and_ids_are_unique() {
        let base = actions(false, false).len();
        assert_eq!(actions(true, false).len(), base + 4);
        assert_eq!(actions(true, true).len(), base + 5);
        let all = actions(true, true);
        let ids: std::collections::HashSet<_> = all.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids.len(), all.len());
        for entry in &all {
            if let Some(route) = entry.id.strip_prefix("open:") {
                assert!(crate::SHELL_ROUTES.contains(&route), "{route}");
            }
        }
    }
}
