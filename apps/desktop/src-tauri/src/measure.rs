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
    let root = PathBuf::from(std::env::var_os("FORGETOYS_MEASURE_DIR")?);
    root.is_absolute().then(|| Paths {
        config: root.join("config"),
        state: root.join("state"),
    })
}

pub fn legacy_paths(paths: &Paths) -> Paths {
    let root = paths.config.with_file_name("legacy");
    Paths {
        config: root.join("config"),
        state: root.join("state"),
    }
}

pub fn enabled() -> bool {
    paths().is_some()
}

/// Keep dashboard creation and reopen events out of a disposable host-only idle sample.
pub fn idle_host_only() -> bool {
    enabled() && std::env::var_os("FORGETOYS_MEASURE_IDLE_HOST_ONLY").is_some()
}

pub fn ready() {
    if enabled() {
        println!("forgetoys ready {}", PHASE.load(Ordering::Acquire));
    }
}

#[cfg(target_os = "macos")]
pub fn shell_installed(installed: bool, description: String) {
    if enabled() {
        println!(
            "forgetoys shell installed={} {description}",
            u8::from(installed)
        );
    }
}

#[cfg(target_os = "macos")]
pub fn shell_layout(description: String, captured: bool) {
    if enabled() {
        println!(
            "forgetoys shell layout {description} captured={}",
            u8::from(captured)
        );
    }
}

/// FORGETOYS_MEASURE_ROUTE=route[:scroll-offset] for captures.
#[cfg(target_os = "macos")]
pub fn capture_route() -> Option<(String, u32)> {
    let value = std::env::var("FORGETOYS_MEASURE_ROUTE").ok()?;
    let (route, offset) = value.split_once(':').unwrap_or((&value, "0"));
    Some((route.to_owned(), offset.parse().ok()?))
}

/// Destination for the own-window capture: FORGETOYS_MEASURE_CAPTURE (absolute path), if set.
#[cfg(target_os = "macos")]
pub fn capture_path() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("FORGETOYS_MEASURE_CAPTURE")?);
    path.is_absolute().then_some(path)
}

/// FORGETOYS_MEASURE_WEB_CHROME=1 keeps the web fallback chrome (A/B against native chrome).
#[cfg(target_os = "macos")]
pub fn web_chrome_only() -> bool {
    std::env::var_os("FORGETOYS_MEASURE_WEB_CHROME").is_some()
}

/// FORGETOYS_MEASURE_CYCLES=n warm reopen cycles (default 5, bounded to 1..=60).
fn cycles() -> u8 {
    std::env::var("FORGETOYS_MEASURE_CYCLES")
        .ok()
        .and_then(|value| value.parse::<u8>().ok())
        .map_or(5, |value| value.clamp(1, 60))
}

/// Reports after a dashboard close so the driver can check resource release.
fn closed(phase: u8) {
    #[cfg(target_os = "macos")]
    println!(
        "ldu closed {phase} shell-models={}",
        crate::native_shell::live_models()
    );
    #[cfg(not(target_os = "macos"))]
    println!("ldu closed {phase}");
}

pub fn page_loaded(window: &Webview, payload: &PageLoadPayload<'_>) {
    if enabled()
        && std::env::var_os("FORGETOYS_MEASURE_QA").is_some()
        && window.label() == DASHBOARD
        && payload.event() == PageLoadEvent::Finished
    {
        let smoke = include_str!("../../tests/wkwebview-smoke.js");
        if std::env::var_os("FORGETOYS_MEASURE_ACCENT_ONLY").is_some() {
            let _ = window.eval(format!("window.__lduSmokeAccentOnly = true;\n{smoke}"));
        } else {
            let _ = window.eval(smoke);
        }
    }
}

/// QA only: simulates a user drop of each supplied fixture once the page is its drop target.
pub fn qa_drops(app: &AppHandle) {
    use crate::work::DropTarget;
    for (variable, target) in [
        ("FORGETOYS_MEASURE_DROP_RENAME", DropTarget::BatchRename),
        ("FORGETOYS_MEASURE_DROP_RESIZE", DropTarget::ImageResizer),
        ("FORGETOYS_MEASURE_DROP_PREVIEW", DropTarget::QuickPreview),
        ("FORGETOYS_MEASURE_DROP_OCR", DropTarget::TextExtractor),
        (
            "FORGETOYS_MEASURE_DROP_LOCKSMITH",
            DropTarget::FileLocksmith,
        ),
    ] {
        let Some(dir) = std::env::var_os(variable).map(PathBuf::from) else {
            continue;
        };
        if !dir.is_absolute() {
            continue;
        }
        let app = app.clone();
        thread::spawn(move || {
            for _ in 0..300 {
                thread::sleep(Duration::from_millis(100));
                let ready = app
                    .state::<std::sync::Mutex<crate::AppState>>()
                    .lock()
                    .is_ok_and(|state| state.work.drop_target == Some(target));
                if !ready {
                    continue;
                }
                let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                    .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
                    .unwrap_or_default();
                files.sort();
                if crate::receive_files(&app, Some(target), None, files) {
                    println!("ldu qa dropped {target:?}");
                    return;
                }
            }
        });
    }
}

/// FORGETOYS_MEASURE_PALETTE=n: open and hide the Command Palette n times (it must be enabled in
/// the disposable settings), printing a marker per show; the page's first query marks
/// keyboard-ready. Then exit.
fn palette_cycles(app: &AppHandle, cycles: u32) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(4));
        for cycle in 0..cycles {
            let main = app.clone();
            let _ = app.run_on_main_thread(move || {
                println!("ldu palette show {cycle}");
                let opened = crate::open_palette(&main);
                if !opened {
                    println!("ldu palette failed");
                }
            });
            thread::sleep(Duration::from_millis(1200));
            let main = app.clone();
            let _ = app.run_on_main_thread(move || crate::palette::hide(&main));
            thread::sleep(Duration::from_millis(600));
        }
        app.exit(0);
    });
}

pub fn palette_query(seq: u64) {
    if enabled() {
        println!("ldu palette query {seq}");
    }
}

/// FORGETOYS_MEASURE_IDLE=seconds: optionally open and hide the palette once
/// (FORGETOYS_MEASURE_IDLE_PALETTE), close the dashboard, mark the idle window, wait, then exit.
fn idle(app: &AppHandle, seconds: u64) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        if std::env::var_os("FORGETOYS_MEASURE_IDLE_PALETTE").is_some() {
            let main = app.clone();
            let _ = app.run_on_main_thread(move || {
                println!("ldu idle palette {}", crate::open_palette(&main));
            });
            thread::sleep(Duration::from_secs(2));
            let main = app.clone();
            let _ = app.run_on_main_thread(move || crate::palette::hide(&main));
        }
        let main = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = main.get_webview_window(DASHBOARD) {
                let _ = window.destroy();
            }
            if std::env::var_os("FORGETOYS_MEASURE_IDLE_ACCENT").is_some() {
                let active = main
                    .state::<std::sync::Mutex<crate::AppState>>()
                    .lock()
                    .is_ok_and(|state| {
                        state
                            .hotkeys
                            .status
                            .get(&forgetoys_core::shortcut::Action::QuickAccent)
                            .is_some_and(|shortcut| shortcut.state == crate::hotkeys::State::Active)
                    });
                println!("ldu idle accent {active}");
            }
            println!("ldu idle start");
        });
        thread::sleep(Duration::from_secs(seconds));
        println!("ldu idle end");
        app.exit(0);
    });
}

pub fn schedule(app: &AppHandle) {
    if let Some(seconds) = std::env::var("FORGETOYS_MEASURE_IDLE")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        idle(app, seconds.clamp(10, 900));
        return;
    }
    if let Some(cycles) = std::env::var("FORGETOYS_MEASURE_PALETTE")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
    {
        palette_cycles(app, cycles.clamp(1, 50));
        return;
    }
    if std::env::var_os("FORGETOYS_MEASURE_QA").is_some() {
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
        thread::sleep(Duration::from_secs(1));
        let _ = app.run_on_main_thread(|| closed(0));
        thread::sleep(Duration::from_secs(24));

        let cycles = cycles();
        let settle = std::env::var("FORGETOYS_MEASURE_GAP_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map_or(1000, |value| value.clamp(200, 30_000));
        for phase in 1..=cycles {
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
            thread::sleep(Duration::from_millis(settle));
            let _ = app.run_on_main_thread(move || closed(phase));
            thread::sleep(Duration::from_millis(100));
        }
        app.exit(0);
    });
}
