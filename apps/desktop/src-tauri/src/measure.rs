// SPDX-License-Identifier: MIT
//! Opt-in native measurement driver. Excluded from ordinary artifacts.
use crate::{dashboard, platform::Paths, DASHBOARD};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering},
    thread,
    time::Duration,
};
use tauri::{
    webview::{PageLoadEvent, PageLoadPayload},
    AppHandle, Manager, Webview,
};

static PHASE: AtomicU8 = AtomicU8::new(0);

pub fn paths() -> Option<Paths> {
    let root = PathBuf::from(std::env::var_os("LDU_MEASURE_DIR")?);
    root.is_absolute().then(|| Paths {
        config: root.join("config"),
        state: root.join("state"),
    })
}

pub fn enabled() -> bool {
    paths().is_some()
}

pub fn ready() {
    if enabled() {
        println!("ldu ready {}", PHASE.load(Ordering::Acquire));
    }
}

#[cfg(target_os = "macos")]
pub fn shell_installed(installed: bool, description: String) {
    if enabled() {
        println!("ldu shell installed={} {description}", u8::from(installed));
    }
}

#[cfg(target_os = "macos")]
pub fn shell_layout(description: String, captured: bool) {
    if enabled() {
        println!(
            "ldu shell layout {description} captured={}",
            u8::from(captured)
        );
    }
}

/// LDU_MEASURE_ROUTE=route[:scroll-offset] for captures.
#[cfg(target_os = "macos")]
pub fn capture_route() -> Option<(String, u32)> {
    let value = std::env::var("LDU_MEASURE_ROUTE").ok()?;
    let (route, offset) = value.split_once(':').unwrap_or((&value, "0"));
    Some((route.to_owned(), offset.parse().ok()?))
}

/// Destination for the own-window capture: LDU_MEASURE_CAPTURE (absolute path), if set.
#[cfg(target_os = "macos")]
pub fn capture_path() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("LDU_MEASURE_CAPTURE")?);
    path.is_absolute().then_some(path)
}

pub fn page_loaded(window: &Webview, payload: &PageLoadPayload<'_>) {
    if enabled()
        && std::env::var_os("LDU_MEASURE_QA").is_some()
        && window.label() == DASHBOARD
        && payload.event() == PageLoadEvent::Finished
    {
        let _ = window.eval(include_str!("../../tests/wkwebview-smoke.js"));
    }
}

pub fn schedule(app: &AppHandle) {
    if std::env::var_os("LDU_MEASURE_QA").is_some() {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(22));
        let main = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = main.get_webview_window(DASHBOARD) {
                let _ = window.destroy();
            }
            println!("ldu background");
        });
        thread::sleep(Duration::from_secs(25));

        for phase in 1..=5 {
            let main = app.clone();
            let _ = app.run_on_main_thread(move || {
                PHASE.store(phase, Ordering::Release);
                println!("ldu reopen {phase}");
                let _ = dashboard(&main);
            });
            thread::sleep(Duration::from_secs(2));
            let main = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(window) = main.get_webview_window(DASHBOARD) {
                    let _ = window.destroy();
                }
            });
            thread::sleep(Duration::from_secs(1));
        }
        app.exit(0);
    });
}
