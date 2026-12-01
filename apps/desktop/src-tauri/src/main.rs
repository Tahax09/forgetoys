// SPDX-License-Identifier: MIT
mod accent_work;
mod awake_service;
mod hotkeys;
mod ipc;
mod local_log;
mod locksmith_work;
#[cfg(feature = "measurement")]
mod measure;
mod native;
#[cfg(target_os = "macos")]
mod native_shell;
mod ocr_work;
mod palette;
mod platform;
#[cfg(target_os = "linux")]
mod portal;
mod preview_work;
mod ruler_work;
mod storage;
mod work;

use forgetoys_core::{
    registry::{Capability, CapabilityState, CapabilityStatus, Utility, UtilityId, UTILITIES},
    runtime::Runtime,
    settings::{Appearance, LoadStatus, Loaded, Settings, Store},
};
use local_log::{Event, LocalLog};
use platform::{Paths, Presentation, Session};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    webview::NewWindowResponse,
    AppHandle, Manager, RunEvent, Theme, WebviewUrl, WebviewWindowBuilder,
};

const DASHBOARD: &str = "dashboard";
const OPEN: &str = "open-dashboard";
const QUIT: &str = "quit-suite";

struct AppState {
    loaded: Loaded,
    store: Option<Store>,
    _legacy_guard: Option<Store>,
    log: Option<LocalLog>,
    session: Session,
    capabilities: Vec<CapabilityStatus>,
    runtime: Runtime,
    menu_bar_active: bool,
    paths: Option<Paths>,
    work: work::Work,
    ruler: ruler_work::Work,
    hotkeys: hotkeys::Hotkeys,
    palette: palette::Palette,
    awake: awake_service::AwakeService,
    route_request: Option<RouteRequest>,
    file_panel: bool,
}

/// A page the dashboard should show when it next loads (from the palette or a shortcut).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct RouteRequest {
    route: &'static str,
    /// Start color sampling once the Color Picker page is shown.
    pick: bool,
}

/// Every registered utility runs on demand: no background instance, work only on request.
fn factories() -> [(UtilityId, forgetoys_core::runtime::Factory); 11] {
    [
        (
            UtilityId::BatchRename,
            on_demand as forgetoys_core::runtime::Factory,
        ),
        (UtilityId::ImageResizer, on_demand),
        (UtilityId::TextTransformations, on_demand),
        (UtilityId::CommandPalette, on_demand),
        (UtilityId::Awake, on_demand),
        (UtilityId::ColorPicker, on_demand),
        (UtilityId::QuickPreview, on_demand),
        (UtilityId::TextExtractor, on_demand),
        (UtilityId::FileLocksmith, on_demand),
        (UtilityId::ScreenRuler, on_demand),
        (UtilityId::QuickAccent, on_demand),
    ]
}

#[cfg(test)]
mod config_tests {
    /// A capability file that tauri.conf.json does not list is silently ignored by Tauri, so
    /// its window gets no commands. Keep the two in step.
    #[test]
    fn every_capability_file_is_registered() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("tauri.conf.json")).unwrap())
                .unwrap();
        let mut listed: Vec<String> = config["app"]["security"]["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        let mut files: Vec<String> = std::fs::read_dir(root.join("capabilities"))
            .unwrap()
            .flatten()
            .map(|e| {
                let text = std::fs::read_to_string(e.path()).unwrap();
                serde_json::from_str::<serde_json::Value>(&text).unwrap()["identifier"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        listed.sort();
        files.sort();
        assert_eq!(listed, files);
    }
}

#[cfg(test)]
mod factory_tests {
    #[test]
    fn every_registered_utility_has_a_factory() {
        let ids: std::collections::BTreeSet<_> =
            super::factories().iter().map(|(id, _)| *id).collect();
        let registered: std::collections::BTreeSet<_> = forgetoys_core::registry::UTILITIES
            .iter()
            .map(|u| u.id)
            .collect();
        assert_eq!(ids, registered);
    }
}

/// On-demand utility instance.
struct OnDemand;

impl forgetoys_core::runtime::Instance for OnDemand {
    fn stop(self: Box<Self>) {}
}

fn on_demand(
    _: forgetoys_core::runtime::Cancellation,
) -> Result<Box<dyn forgetoys_core::runtime::Instance>, forgetoys_core::runtime::StartError> {
    Ok(Box::new(OnDemand))
}

#[derive(Serialize)]
pub struct Snapshot {
    settings: Settings,
    storage: LoadStatus,
    settings_writable: bool,
    utilities: &'static [Utility],
    capabilities: Vec<CapabilityStatus>,
    session: Session,
    presentation: Presentation,
    version: &'static str,
    arch: &'static str,
    menu_bar_active: bool,
    logging_active: bool,
    shortcuts: Vec<hotkeys::Status>,
    /// A native file chooser is available (NSOpenPanel, or the XDG FileChooser portal).
    file_panel: bool,
}

impl AppState {
    fn start(paths: Option<Paths>, storage: Option<storage::Storage>) -> Self {
        let (store, legacy_guard) = storage.map_or((None, None), |storage| {
            (Some(storage.store), storage.legacy_guard)
        });
        // Avoid simultaneous log writers if another process owns this instance's lock.
        let log = store
            .as_ref()
            .and(paths.as_ref())
            .and_then(|p| LocalLog::open(&p.state).ok());
        let loaded = store.as_ref().map(Store::load).unwrap_or(Loaded {
            settings: Settings::default(),
            status: LoadStatus::ReadOnlyStorageError,
        });
        let session = Session::current();
        let mut capabilities = session.capabilities();
        capabilities.push(CapabilityStatus {
            capability: Capability::OfflineOcr,
            state: if cfg!(target_os = "macos") {
                CapabilityState::Available
            } else {
                CapabilityState::Unsupported
            },
            detail: if cfg!(target_os = "macos") {
                "Apple Vision on this Mac"
            } else {
                "Offline OCR is unavailable on this Linux build"
            },
        });
        #[cfg(target_os = "linux")]
        let portals = platform::apply_portals(&mut capabilities, session, portal::probe());
        capabilities.push(CapabilityStatus {
            capability: Capability::FileInspection,
            state: CapabilityState::Available,
            detail: "Read-only inspection of observable same-user processes.",
        });
        capabilities.push(CapabilityStatus {
            capability: Capability::ScreenGeometry,
            state: if session == Session::MacOs {
                CapabilityState::Available
            } else {
                CapabilityState::Unsupported
            },
            detail: if session == Session::MacOs {
                "Single-display AppKit geometry. No Screen Recording permission needed."
            } else {
                "Screen Ruler is unavailable on this desktop session."
            },
        });
        let accent_available = matches!(session, Session::MacOs | Session::X11 | Session::Wayland);
        capabilities.push(CapabilityStatus {
            capability: Capability::AccentChooser,
            state: if accent_available {
                CapabilityState::Available
            } else {
                CapabilityState::Unsupported
            },
            detail: if accent_available {
                "Foreground native chooser with explicit clipboard copy."
            } else {
                "Quick Accent requires a supported desktop session."
            },
        });
        let mut runtime = Runtime::with_factories(factories());
        for status in &capabilities {
            runtime.set_capability(status.capability, status.state);
        }
        for (&id, &enabled) in &loaded.settings.utilities {
            runtime.configure(id, enabled);
        }
        let state = Self {
            loaded,
            store,
            _legacy_guard: legacy_guard,
            log,
            session,
            capabilities,
            runtime,
            menu_bar_active: false,
            paths,
            work: work::Work::default(),
            ruler: ruler_work::Work::default(),
            hotkeys: hotkeys::Hotkeys::new(
                #[cfg(target_os = "linux")]
                (session == Session::Wayland && portals.global_shortcuts),
            ),
            palette: palette::Palette::default(),
            awake: awake_service::AwakeService::new(native::awake_backend()),
            route_request: None,
            #[cfg(target_os = "macos")]
            file_panel: true,
            #[cfg(target_os = "linux")]
            file_panel: portals.file_chooser,
            #[cfg(not(any(target_os = "macos", target_os = "linux")))]
            file_panel: false,
        };
        state.record(Event::Started);
        if state.loaded.status == LoadStatus::Recovered {
            state.record(Event::SettingsRecovered);
        } else if !state.loaded.writable() {
            state.record(Event::SettingsUnavailable);
        }
        state
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            settings: self.loaded.settings.clone(),
            storage: self.loaded.status,
            settings_writable: self.loaded.writable(),
            utilities: &UTILITIES,
            capabilities: self.capabilities.clone(),
            session: self.session,
            presentation: Presentation::current(self.session, native_chrome()),
            version: env!("CARGO_PKG_VERSION"),
            arch: std::env::consts::ARCH,
            menu_bar_active: self.menu_bar_active,
            logging_active: self.log.is_some(),
            shortcuts: self.hotkeys.status.values().cloned().collect(),
            file_panel: self.file_panel,
        }
    }

    fn os(&self) -> forgetoys_core::shortcut::Os {
        if self.session == Session::MacOs {
            forgetoys_core::shortcut::Os::MacOs
        } else {
            forgetoys_core::shortcut::Os::Linux
        }
    }

    fn capability(&self, capability: Capability) -> bool {
        self.capabilities
            .iter()
            .any(|s| s.capability == capability && s.state == CapabilityState::Available)
    }

    fn enabled(&self, id: UtilityId) -> bool {
        self.loaded
            .settings
            .utilities
            .get(&id)
            .copied()
            .unwrap_or(false)
    }

    /// Effective chord per shortcut action (defaults resolved for this platform).
    fn chords(
        &self,
    ) -> Vec<(
        forgetoys_core::shortcut::Action,
        Option<forgetoys_core::shortcut::Chord>,
    )> {
        forgetoys_core::shortcut::ACTIONS
            .iter()
            .map(|action| {
                let setting = self
                    .loaded
                    .settings
                    .shortcuts
                    .get(action)
                    .cloned()
                    .unwrap_or_default();
                (
                    *action,
                    forgetoys_core::shortcut::effective(&setting, *action, self.os()),
                )
            })
            .collect()
    }

    /// Registers shortcuts for enabled utilities only. Main thread.
    fn sync_hotkeys(&mut self) {
        use forgetoys_core::shortcut::Action;
        let wanted: Vec<hotkeys::Wanted> = self
            .chords()
            .into_iter()
            .filter(|(action, _)| *action != Action::QuickAccent || self.session == Session::MacOs)
            .map(|(action, chord)| hotkeys::Wanted {
                action,
                chord,
                enabled: self.enabled(match action {
                    Action::CommandPalette => UtilityId::CommandPalette,
                    Action::ColorPicker => UtilityId::ColorPicker,
                    Action::QuickAccent => UtilityId::QuickAccent,
                }),
            })
            .collect();
        let supported = self.capability(Capability::GlobalShortcut);
        self.hotkeys.sync(&wanted, supported);
    }

    /// Batch Rename recovery journal in the private state directory.
    fn journal_path(&self) -> Option<std::path::PathBuf> {
        self.store.as_ref()?;
        let state = &self.paths.as_ref()?.state;
        std::fs::create_dir_all(state).ok()?;
        Some(state.join("rename-journal.json"))
    }

    fn record(&self, event: Event) {
        if let Some(log) = &self.log {
            log.record(event);
        }
    }

    fn persist(&mut self, proposed: Settings) -> Result<(), ipc::CommandError> {
        if !self.loaded.writable() {
            return Err(ipc::CommandError::StorageUnavailable);
        }
        if proposed == self.loaded.settings {
            return Ok(());
        }
        let store = self
            .store
            .as_ref()
            .ok_or(ipc::CommandError::StorageUnavailable)?;
        if store.save(&proposed).is_err() {
            self.record(Event::SettingsWriteFailed);
            return Err(ipc::CommandError::WriteFailed);
        }
        self.loaded.settings = proposed;
        self.record(Event::PreferenceSaved);
        Ok(())
    }

    fn update_menu_bar(&mut self, app: &AppHandle) {
        self.menu_bar_active = false;
        let Some(status) = self
            .capabilities
            .iter_mut()
            .find(|s| s.capability == Capability::MenuBar)
        else {
            return;
        };
        if self.session != Session::MacOs {
            return;
        }
        let enabled = self.loaded.settings.menu_bar;
        if sync_menu_bar(app, enabled).is_ok() {
            self.menu_bar_active = enabled;
            status.state = CapabilityState::Available;
            status.detail = "An optional macOS menu bar item is available.";
        } else {
            status.state = CapabilityState::TemporarilyUnavailable;
            status.detail =
                "The menu bar item could not be created. Use the application menu or Dock.";
            self.record(Event::TrayUnavailable);
        }
    }
}

/// Native window appearance follows the saved theme so window controls, menus and
/// scroll bars match the dashboard (public NSWindow.appearance through Tauri).
pub fn native_theme(appearance: Appearance) -> Option<Theme> {
    match appearance {
        Appearance::System => None,
        Appearance::Light => Some(Theme::Light),
        Appearance::Dark => Some(Theme::Dark),
    }
}

fn dashboard(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(feature = "measurement")]
    if measure::idle_host_only() {
        return Ok(());
    }
    if let Some(window) = app.get_webview_window(DASHBOARD) {
        window.show()?;
        return window.set_focus();
    }
    let appearance = app
        .state::<Mutex<AppState>>()
        .lock()
        .map(|state| state.loaded.settings.appearance)
        .unwrap_or_default();
    let builder = WebviewWindowBuilder::new(app, DASHBOARD, WebviewUrl::App("index.html".into()))
        .title("ForgeToys")
        .inner_size(1050.0, 720.0)
        .min_inner_size(420.0, 460.0)
        .theme(native_theme(appearance))
        .on_navigation(ipc::trusted_url)
        .on_new_window(|_, _| NewWindowResponse::Deny);
    // Fallback chrome: content under a transparent title bar with native window controls.
    // The native shell replaces it with a system sidebar and unified toolbar.
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    let _window = builder.build()?;
    let drop_app = app.clone();
    _window.on_window_event(move |event| match event {
        tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) => {
            let _ = receive_files(&drop_app, None, None, paths.clone());
        }
        tauri::WindowEvent::Destroyed => {
            if let Ok(mut state) = drop_app.state::<Mutex<AppState>>().lock() {
                state.work.stop(work::DropTarget::QuickPreview);
                state.work.stop(work::DropTarget::TextExtractor);
                state.work.stop(work::DropTarget::FileLocksmith);
                state.ruler.leave(&drop_app);
                accent_work::close();
            }
        }
        _ => {}
    });
    #[cfg(target_os = "macos")]
    native_shell::install(&_window);
    Ok(())
}

/// Accepts user-chosen files (drop or file panel) for the active file utility and tells the
/// page to refresh. `target` is the utility that opened the panel; drops use the page's target.
pub fn receive_files(
    app: &AppHandle,
    target: Option<work::DropTarget>,
    panel_epoch: Option<u64>,
    paths: Vec<std::path::PathBuf>,
) -> bool {
    let state = app.state::<Mutex<AppState>>();
    let Ok(mut state) = state.lock() else {
        return false;
    };
    let Some(target) = target.or(state.work.drop_target) else {
        return false;
    };
    if target.scoped_selection()
        && (state.work.drop_target != Some(target)
            || panel_epoch.is_some_and(|epoch| epoch != state.work.selection_epoch()))
    {
        return false;
    }
    let id = target.utility();
    if state.runtime.activate(id).is_err() || state.work.select(target, paths).is_err() {
        return false;
    }
    state.record(Event::FilesSelected);
    drop(state);
    if let Some(window) = app.get_webview_window(DASHBOARD) {
        let _ = window.eval("window.__lduFiles?.changed()");
    }
    true
}

/// Opens the Command Palette (shortcut, dashboard button or menu). Main thread.
pub fn open_palette(app: &AppHandle) -> bool {
    let state = app.state::<Mutex<AppState>>();
    let Ok(mut state) = state.lock() else {
        return false;
    };
    if state.runtime.activate(UtilityId::CommandPalette).is_err() {
        return false;
    }
    let awake = state.runtime.activate(UtilityId::Awake).is_ok();
    let sampling =
        state.enabled(UtilityId::ColorPicker) && state.capability(Capability::ColorSampling);
    state.palette.refresh(awake, sampling);
    drop(state);
    palette::show(app).is_ok()
}

/// Shows a dashboard page, creating the dashboard if needed. Main thread.
pub fn show_route(app: &AppHandle, route: &'static str, pick: bool) {
    let existing = app.get_webview_window(DASHBOARD).is_some();
    if let Ok(mut state) = app.state::<Mutex<AppState>>().lock() {
        state.route_request = Some(RouteRequest { route, pick });
    }
    let _ = dashboard(app);
    if existing {
        if let Some(window) = app.get_webview_window(DASHBOARD) {
            // The page takes the request through `take_route`; this only prompts it.
            let _ = window.eval("window.__lduRoute?.()");
        }
    }
}

/// Global shortcut pressed. Main thread.
fn on_hotkey(app: &AppHandle, id: u32) {
    let action = app
        .state::<Mutex<AppState>>()
        .lock()
        .ok()
        .and_then(|state| state.hotkeys.action_for(id));
    if let Some(action) = action {
        on_action(app, action);
    }
}

/// Runs a shortcut action (from a hot key or the GlobalShortcuts portal). Main thread.
pub fn on_action(app: &AppHandle, action: forgetoys_core::shortcut::Action) {
    match action {
        forgetoys_core::shortcut::Action::CommandPalette => {
            let _ = open_palette(app);
        }
        forgetoys_core::shortcut::Action::ColorPicker => show_route(app, "color-picker", true),
        forgetoys_core::shortcut::Action::QuickAccent => {
            let group = app
                .state::<Mutex<AppState>>()
                .lock()
                .ok()
                .and_then(|mut state| {
                    (state.session == Session::MacOs
                        && state.capability(Capability::Clipboard)
                        && state.runtime.activate(UtilityId::QuickAccent).is_ok())
                    .then_some(state.loaded.settings.quick_accent)
                });
            if let Some(group) = group {
                let _ = accent_work::open(app.get_webview_window(DASHBOARD).as_ref(), group, true);
            }
        }
    }
}

/// Opens the native file panel. Returns false where no panel is available (Linux uses drops).
pub fn choose_files(
    window: &tauri::WebviewWindow,
    target: work::DropTarget,
    epoch: u64,
    directory: bool,
) -> bool {
    #[cfg(target_os = "macos")]
    return native_shell::choose_files(window, target, epoch, directory);
    #[cfg(target_os = "linux")]
    {
        // XDG FileChooser portal: the desktop shows its own dialog.
        let app = window.app_handle().clone();
        let folders = directory || target == work::DropTarget::BatchRename;
        portal::open_files(
            folders,
            target.multiple_selection(),
            Box::new(move |paths| {
                if !paths.is_empty() {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let _ = receive_files(&handle, Some(target), Some(epoch), paths);
                    });
                }
            }),
        );
        true
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (window, target, epoch, directory);
        false
    }
}

pub fn native_chrome() -> bool {
    #[cfg(target_os = "macos")]
    return native_shell::active();
    #[cfg(not(target_os = "macos"))]
    false
}

pub fn shell_select(window: &tauri::WebviewWindow, route: &'static str) -> bool {
    #[cfg(target_os = "macos")]
    if native_shell::active() {
        native_shell::select(window, route);
        return true;
    }
    let _ = (window, route);
    false
}

pub const SHELL_ROUTES: [&str; 15] = [
    "dashboard",
    "general",
    "awake",
    "color-picker",
    "command-palette",
    "text-transformations",
    "quick-accent",
    "batch-rename",
    "image-resizer",
    "quick-preview",
    "text-extractor",
    "file-locksmith",
    "screen-ruler",
    "diagnostics",
    "search",
];

fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, OPEN, "Open Dashboard", true, Some("CmdOrCtrl+1"))?;
    let quit = MenuItem::with_id(app, QUIT, "Quit ForgeToys", true, Some("CmdOrCtrl+Q"))?;
    let app_menu = Submenu::with_items(app, "ForgeToys", true, &[&open, &quit])?;
    let cut = PredefinedMenuItem::cut(app, None)?;
    let copy = PredefinedMenuItem::copy(app, None)?;
    let paste = PredefinedMenuItem::paste(app, None)?;
    let select = PredefinedMenuItem::select_all(app, None)?;
    let edit = Submenu::with_items(app, "Edit", true, &[&cut, &copy, &paste, &select])?;
    Menu::with_items(app, &[&app_menu, &edit])
}

#[cfg(target_os = "macos")]
fn sync_menu_bar(app: &AppHandle, enabled: bool) -> tauri::Result<()> {
    const ID: &str = "forgetoys";
    if !enabled {
        app.remove_tray_by_id(ID);
    } else if app.tray_by_id(ID).is_none() {
        let open = MenuItem::with_id(app, OPEN, "Open Dashboard", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit])?;
        let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;
        tauri::tray::TrayIconBuilder::with_id(ID)
            .menu(&menu)
            .tooltip("ForgeToys")
            .icon(icon)
            .icon_as_template(true)
            .build(app)?;
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn sync_menu_bar(_: &AppHandle, _: bool) -> tauri::Result<()> {
    Ok(())
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(feature = "measurement")]
    let builder = builder.on_page_load(measure::page_loaded);
    let app = builder
        .invoke_handler(tauri::generate_handler![
            ipc::dashboard_snapshot,
            ipc::set_utility_enabled,
            ipc::set_appearance,
            ipc::set_menu_bar,
            ipc::shell_route,
            ipc::text_transform,
            ipc::set_drop_target,
            ipc::file_selection,
            ipc::clear_selection,
            ipc::choose_files,
            ipc::rename_preview,
            ipc::rename_execute,
            ipc::rename_cancel,
            ipc::rename_pending,
            ipc::rename_recover,
            ipc::resize_start,
            ipc::resize_status,
            ipc::resize_cancel,
            ipc::quick_preview_status,
            ipc::quick_preview_pixels,
            ipc::ocr_capabilities,
            ipc::ocr_status,
            ipc::ocr_start,
            ipc::ocr_cancel,
            ipc::ocr_copy,
            ipc::locksmith_start,
            ipc::locksmith_status,
            ipc::locksmith_cancel,
            ipc::ruler_scope,
            ipc::ruler_start,
            ipc::ruler_status,
            ipc::ruler_cancel,
            ipc::ruler_copy,
            ipc::accent_open,
            ipc::accent_close,
            ipc::accent_group,
            ipc::set_shortcut,
            ipc::palette_open,
            ipc::take_route,
            ipc::awake_set,
            ipc::awake_status,
            ipc::color_convert,
            ipc::color_contrast,
            ipc::color_sample,
            ipc::color_copy,
            ipc::color_history,
            ipc::palette_query,
            ipc::palette_run,
            ipc::palette_hide
        ])
        .setup(|app| {
            let home = app.path().home_dir().ok();
            let paths = home.as_deref().map(Paths::resolve);
            let legacy = home.as_deref().map(Paths::legacy);
            #[cfg(feature = "measurement")]
            let (paths, legacy) = match measure::paths() {
                Some(isolated) => {
                    let previous = measure::legacy_paths(&isolated);
                    (Some(isolated), Some(previous))
                }
                None => (paths, legacy),
            };
            let storage = match paths
                .as_ref()
                .map(|p| storage::Storage::open(p, legacy.as_ref()))
            {
                Some(Ok(storage)) => Some(storage),
                Some(Err(error)) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    // A duplicate exits before it can create windows or register shortcuts.
                    app.handle().exit(0);
                    return Ok(());
                }
                _ => None,
            };
            let mut state = AppState::start(paths, storage);
            state.update_menu_bar(app.handle());
            state.hotkeys.attach(app.handle().clone());
            let hotkey_app = app.handle().clone();
            global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
                move |event: global_hotkey::GlobalHotKeyEvent| {
                    if event.state == global_hotkey::HotKeyState::Pressed {
                        let app = hotkey_app.clone();
                        let _ = hotkey_app.run_on_main_thread(move || on_hotkey(&app, event.id));
                    }
                },
            ));
            state.sync_hotkeys();
            app.manage(Mutex::new(state));
            app.set_menu(app_menu(app.handle())?)?;
            #[cfg(feature = "measurement")]
            if measure::enabled() {
                measure::qa_drops(app.handle());
                measure::schedule(app.handle());
            }
            dashboard(app.handle())?;
            Ok(())
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => {
                let _ = dashboard(app);
            }
            QUIT => app.exit(0),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("initialize the desktop host");

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            let _ = dashboard(app);
        }
        #[cfg(target_os = "macos")]
        RunEvent::ExitRequested {
            code: None, api, ..
        } if app.webview_windows().is_empty() => api.prevent_exit(),
        RunEvent::Exit => {
            let Some(state) = app.try_state::<Mutex<AppState>>() else {
                return;
            };
            let Ok(mut state) = state.lock() else {
                return;
            };
            state.ruler.leave(app);
            accent_work::close();
            state.work.shutdown();
            state.awake.release();
            state.hotkeys.shutdown();
            state.palette.clear();
            state.runtime.shutdown();
        }
        _ => {}
    });
}
