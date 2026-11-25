// SPDX-License-Identifier: MIT
mod ipc;
mod local_log;
#[cfg(feature = "measurement")]
mod measure;
#[cfg(target_os = "macos")]
mod native_shell;
mod platform;
mod work;

use ldu_core::{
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
    log: Option<LocalLog>,
    session: Session,
    capabilities: Vec<CapabilityStatus>,
    runtime: Runtime,
    menu_bar_active: bool,
    paths: Option<Paths>,
    work: work::Work,
}

/// Stage 2 utilities hold no background instance: work runs only on a user request.
struct OnDemand;

impl ldu_core::runtime::Instance for OnDemand {
    fn stop(self: Box<Self>) {}
}

fn on_demand(
    _: ldu_core::runtime::Cancellation,
) -> Result<Box<dyn ldu_core::runtime::Instance>, ldu_core::runtime::StartError> {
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
}

impl AppState {
    fn start(paths: Option<Paths>) -> Self {
        let store = paths
            .as_ref()
            .and_then(|p| Store::open(p.config.clone()).ok());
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
        let capabilities = session.capabilities();
        let mut runtime = Runtime::with_factories([
            (
                UtilityId::BatchRename,
                on_demand as ldu_core::runtime::Factory,
            ),
            (UtilityId::ImageResizer, on_demand),
            (UtilityId::TextTransformations, on_demand),
        ]);
        for status in &capabilities {
            runtime.set_capability(status.capability, status.state);
        }
        for (&id, &enabled) in &loaded.settings.utilities {
            runtime.configure(id, enabled);
        }
        let state = Self {
            loaded,
            store,
            log,
            session,
            capabilities,
            runtime,
            menu_bar_active: false,
            paths,
            work: work::Work::default(),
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
        }
    }

    /// Batch Rename recovery journal in the private state directory.
    fn journal_path(&self) -> Option<std::path::PathBuf> {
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
        .title("Local Desktop Utilities")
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
    _window.on_window_event(move |event| {
        if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
            let _ = receive_files(&drop_app, None, paths.clone());
        }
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
    paths: Vec<std::path::PathBuf>,
) -> bool {
    let state = app.state::<Mutex<AppState>>();
    let Ok(mut state) = state.lock() else {
        return false;
    };
    let Some(target) = target.or(state.work.drop_target) else {
        return false;
    };
    let id = match target {
        work::DropTarget::BatchRename => UtilityId::BatchRename,
        work::DropTarget::ImageResizer => UtilityId::ImageResizer,
    };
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

/// Opens the native file panel. Returns false where no panel is available (Linux uses drops).
pub fn choose_files(window: &tauri::WebviewWindow, target: work::DropTarget) -> bool {
    #[cfg(target_os = "macos")]
    return native_shell::choose_files(window, target);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, target);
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

pub const SHELL_ROUTES: [&str; 10] = [
    "dashboard",
    "general",
    "awake",
    "color-picker",
    "command-palette",
    "text-transformations",
    "batch-rename",
    "image-resizer",
    "diagnostics",
    "search",
];

fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, OPEN, "Open Dashboard", true, Some("CmdOrCtrl+1"))?;
    let quit = MenuItem::with_id(
        app,
        QUIT,
        "Quit Local Desktop Utilities",
        true,
        Some("CmdOrCtrl+Q"),
    )?;
    let app_menu = Submenu::with_items(app, "Local Desktop Utilities", true, &[&open, &quit])?;
    let cut = PredefinedMenuItem::cut(app, None)?;
    let copy = PredefinedMenuItem::copy(app, None)?;
    let paste = PredefinedMenuItem::paste(app, None)?;
    let select = PredefinedMenuItem::select_all(app, None)?;
    let edit = Submenu::with_items(app, "Edit", true, &[&cut, &copy, &paste, &select])?;
    Menu::with_items(app, &[&app_menu, &edit])
}

#[cfg(target_os = "macos")]
fn sync_menu_bar(app: &AppHandle, enabled: bool) -> tauri::Result<()> {
    const ID: &str = "local-utilities";
    if !enabled {
        app.remove_tray_by_id(ID);
    } else if app.tray_by_id(ID).is_none() {
        let open = MenuItem::with_id(app, OPEN, "Open Dashboard", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit])?;
        let icon = app
            .default_window_icon()
            .ok_or(tauri::Error::AssetNotFound("menu bar icon".into()))?
            .clone();
        tauri::tray::TrayIconBuilder::with_id(ID)
            .menu(&menu)
            .tooltip("Local Desktop Utilities")
            .icon(icon)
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
            ipc::resize_cancel
        ])
        .setup(|app| {
            let paths = app.path().home_dir().ok().map(|home| Paths::resolve(&home));
            #[cfg(feature = "measurement")]
            let paths = measure::paths().or(paths);
            let mut state = AppState::start(paths);
            state.update_menu_bar(app.handle());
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
            if let Ok(mut state) = app.state::<Mutex<AppState>>().lock() {
                state.work.shutdown();
                state.runtime.shutdown();
            }
        }
        _ => {}
    });
}
