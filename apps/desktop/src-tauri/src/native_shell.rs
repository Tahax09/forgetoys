// SPDX-License-Identifier: MIT
//! macOS native window chrome (native/Shell.swift). The sidebar, toolbar, title and search field
//! are system views; the existing WKWebView is hosted in the detail column. Messages between
//! the two sides carry only closed route identifiers and a bounded search string.
use crate::DASHBOARD;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};
use tauri::{AppHandle, Manager, WebviewWindow};

type Callback = extern "C" fn(*const c_char, *const c_char);
type FilesCallback = extern "C" fn(u8, u64, *const u8, usize);

extern "C" {
    fn forgetoys_shell_install(
        window: *mut c_void,
        webview: *mut c_void,
        config: *const c_char,
        callback: Callback,
    ) -> bool;
    fn forgetoys_shell_select(window: *mut c_void, route: *const c_char);
    fn forgetoys_choose_files(
        window: *mut c_void,
        target: u8,
        files: bool,
        folders: bool,
        multiple: bool,
        epoch: u64,
        callback: FilesCallback,
    );
    #[cfg(feature = "measurement")]
    fn forgetoys_shell_describe(window: *mut c_void) -> *mut c_char;
    #[cfg(feature = "measurement")]
    fn forgetoys_shell_free(pointer: *mut c_char);
    #[cfg(feature = "measurement")]
    fn forgetoys_shell_live() -> i32;
    #[cfg(feature = "measurement")]
    fn forgetoys_shell_capture(window: *mut c_void, path: *const c_char) -> bool;
}

/// Every route the shell may announce or accept. Anything else is rejected.
use crate::SHELL_ROUTES as ROUTES;
const QUERY_LIMIT: usize = 200;

static APP: OnceLock<AppHandle> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

// SF Symbols are drawn by the system at runtime; no symbol artwork is bundled.
const CONFIG: &str = r#"{"selected":"dashboard","sections":[
 {"title":"","items":[{"id":"dashboard","title":"Dashboard","symbol":"square.grid.2x2"},{"id":"general","title":"General","symbol":"gearshape"}]},
 {"title":"System Tools","items":[{"id":"awake","title":"Awake","symbol":"cup.and.saucer"},{"id":"color-picker","title":"Color Picker","symbol":"eyedropper"},{"id":"command-palette","title":"Command Palette","symbol":"command"},{"id":"text-transformations","title":"Text Transformations","symbol":"textformat"},{"id":"quick-accent","title":"Quick Accent","symbol":"character.book.closed"}]},
 {"title":"File Management","items":[{"id":"batch-rename","title":"Batch Rename","symbol":"character.cursor.ibeam"},{"id":"image-resizer","title":"Image Resizer","symbol":"photo.on.rectangle.angled"},{"id":"quick-preview","title":"Quick Preview","symbol":"doc.text.magnifyingglass"},{"id":"text-extractor","title":"Text Extractor","symbol":"text.viewfinder"},{"id":"file-locksmith","title":"File Locksmith","symbol":"lock.document"},{"id":"screen-ruler","title":"Screen Ruler","symbol":"ruler"}]},
 {"title":"Support","items":[{"id":"diagnostics","title":"Diagnostics","symbol":"stethoscope"}]}]}"#;

/// Script to run in the page for a native event, or None if the event is not allowed.
pub fn script_for(kind: &str, value: &str) -> Option<String> {
    match kind {
        "navigate" if ROUTES.contains(&value) && value != "search" => Some(format!(
            "window.__lduShell?.navigate({})",
            serde_json::to_string(value).ok()?
        )),
        "search" => {
            let query: String = value.chars().take(QUERY_LIMIT).collect();
            Some(format!(
                "window.__lduShell?.search({})",
                serde_json::to_string(&query).ok()?
            ))
        }
        _ => None,
    }
}

extern "C" fn on_native_event(kind: *const c_char, value: *const c_char) {
    // SAFETY: the Swift side passes valid NUL-terminated strings for the duration of the call.
    let (kind, value) = unsafe { (CStr::from_ptr(kind), CStr::from_ptr(value)) };
    let (Ok(kind), Ok(value)) = (kind.to_str(), value.to_str()) else {
        return;
    };
    let Some(script) = script_for(kind, value) else {
        return;
    };
    if let Some(window) = APP.get().and_then(|app| app.get_webview_window(DASHBOARD)) {
        let _ = window.eval(script);
    }
}

/// Installs the native chrome around the dashboard WebView. On failure the web chrome stays.
pub fn install(window: &WebviewWindow) {
    let _ = APP.set(window.app_handle().clone());
    // Test-only A/B switch: keep the web fallback chrome to compare native chrome cost.
    #[cfg(feature = "measurement")]
    if crate::measure::web_chrome_only() {
        return;
    }
    let _ = window.with_webview(|webview| {
        let config = CString::new(CONFIG).expect("static config");
        // SAFETY: runs on the main thread with live NSWindow and WKWebView pointers owned by Tauri.
        let installed = unsafe {
            forgetoys_shell_install(
                webview.ns_window(),
                webview.inner(),
                config.as_ptr(),
                on_native_event,
            )
        };
        ACTIVE.store(installed, Ordering::Release);
        #[cfg(feature = "measurement")]
        crate::measure::shell_installed(installed, describe(webview.ns_window()));
        #[cfg(feature = "measurement")]
        if installed {
            after_layout();
        }
        if installed {
            if let Some(window) = APP.get().and_then(|app| app.get_webview_window(DASHBOARD)) {
                let _ = window.eval("window.__lduShell?.attach()");
            }
        }
    });
}

const RENAME: u8 = 1;
const RESIZE: u8 = 2;
const PREVIEW: u8 = 3;
const OCR: u8 = 4;
const LOCKSMITH: u8 = 5;

/// Opens the system file panel as a sheet on the dashboard window.
pub fn choose_files(
    window: &WebviewWindow,
    target: crate::work::DropTarget,
    epoch: u64,
    directory: bool,
) -> bool {
    let _ = APP.set(window.app_handle().clone());
    let (code, folders) = match target {
        crate::work::DropTarget::BatchRename => (RENAME, true),
        crate::work::DropTarget::ImageResizer => (RESIZE, false),
        crate::work::DropTarget::QuickPreview => (PREVIEW, false),
        crate::work::DropTarget::TextExtractor => (OCR, false),
        crate::work::DropTarget::FileLocksmith => (LOCKSMITH, directory),
    };
    let target_window = window.clone();
    window
        .run_on_main_thread(move || {
            if let Ok(ns_window) = target_window.ns_window() {
                // SAFETY: main thread, live NSWindow owned by Tauri; the callback is 'static.
                unsafe {
                    forgetoys_choose_files(
                        ns_window,
                        code,
                        code != LOCKSMITH || !directory,
                        folders,
                        target.multiple_selection(),
                        epoch,
                        on_files,
                    )
                };
            }
        })
        .is_ok()
}

extern "C" fn on_files(target: u8, epoch: u64, bytes: *const u8, length: usize) {
    use std::os::unix::ffi::OsStrExt;
    let target = match target {
        RENAME => crate::work::DropTarget::BatchRename,
        RESIZE => crate::work::DropTarget::ImageResizer,
        PREVIEW => crate::work::DropTarget::QuickPreview,
        OCR => crate::work::DropTarget::TextExtractor,
        LOCKSMITH => crate::work::DropTarget::FileLocksmith,
        _ => return,
    };
    // Bound the panel result like any other selection before copying it.
    if bytes.is_null() || length > 64 << 20 {
        return;
    }
    // SAFETY: Swift passes a buffer of `length` bytes valid for the duration of the call.
    let data = unsafe { std::slice::from_raw_parts(bytes, length) };
    let paths: Vec<std::path::PathBuf> = data
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| std::path::PathBuf::from(std::ffi::OsStr::from_bytes(p)))
        .collect();
    if let Some(app) = APP.get() {
        let _ = crate::receive_files(app, Some(target), Some(epoch), paths);
    }
}

/// Mirrors a validated route from the page into the native sidebar and title.
pub fn select(window: &WebviewWindow, route: &'static str) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(ns_window) = target.ns_window() {
            let route = CString::new(route).expect("static route");
            // SAFETY: main thread, live NSWindow owned by Tauri.
            unsafe { forgetoys_shell_select(ns_window, route.as_ptr()) };
        }
    });
}

/// Test-only lifecycle probe: native shell models still alive. Main thread only.
#[cfg(feature = "measurement")]
pub fn live_models() -> i32 {
    // SAFETY: reads a Swift dictionary count; called on the main thread.
    unsafe { forgetoys_shell_live() }
}

/// Test-only: after layout settles, describe the native view tree and capture the window.
#[cfg(feature = "measurement")]
fn after_layout() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let Some(window) = APP.get().and_then(|app| app.get_webview_window(DASHBOARD)) else {
            return;
        };
        // Optional route and scroll offset so captures show content under the toolbar.
        if let Some((route, offset)) = crate::measure::capture_route() {
            println!("forgetoys shell capture-route {route} {offset}");
            if let Some(script) = script_for("navigate", &route) {
                let _ = window.eval(format!(
                    "{script};setTimeout(()=>window.scrollTo(0,{offset}),300)"
                ));
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            let Ok(ns_window) = target.ns_window() else {
                return;
            };
            let captured = crate::measure::capture_path().is_some_and(|path| {
                let path = CString::new(path.to_string_lossy().into_owned()).expect("path");
                // SAFETY: main thread, live NSWindow; Swift copies the path.
                unsafe { forgetoys_shell_capture(ns_window, path.as_ptr()) }
            });
            crate::measure::shell_layout(describe(ns_window), captured);
        });
    });
}

#[cfg(feature = "measurement")]
fn describe(ns_window: *mut c_void) -> String {
    // SAFETY: main thread; the Swift side returns a malloc'd string released with forgetoys_shell_free.
    unsafe {
        let raw = forgetoys_shell_describe(ns_window);
        if raw.is_null() {
            return String::new();
        }
        let text = CStr::from_ptr(raw).to_string_lossy().into_owned();
        forgetoys_shell_free(raw);
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_events_are_closed_and_bounded() {
        assert_eq!(
            script_for("navigate", "awake").as_deref(),
            Some("window.__lduShell?.navigate(\"awake\")")
        );
        assert!(script_for("navigate", "javascript:alert(1)").is_none());
        assert!(script_for("navigate", "search").is_none());
        assert!(script_for("eval", "1").is_none());
        let hostile = script_for("search", "\");alert(1);(\"").unwrap();
        assert_eq!(
            hostile,
            "window.__lduShell?.search(\"\\\");alert(1);(\\\"\")"
        );
        let long = script_for("search", &"x".repeat(500)).unwrap();
        assert_eq!(long.matches('x').count(), QUERY_LIMIT);
        let config: serde_json::Value = serde_json::from_str(CONFIG).unwrap();
        let ids: Vec<&str> = config["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["items"].as_array().unwrap())
            .map(|i| i["id"].as_str().unwrap())
            .collect();
        assert!(ids.iter().all(|id| ROUTES.contains(id)));
        assert_eq!(ids.len(), ROUTES.len() - 1);
    }
}
