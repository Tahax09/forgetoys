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
