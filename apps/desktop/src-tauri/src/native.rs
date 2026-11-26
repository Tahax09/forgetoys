// SPDX-License-Identifier: MIT
//! Platform services for Stage 3 utilities: application discovery and launch, Awake leases,
//! user-initiated color sampling and explicit clipboard writes.
//!
//! macOS: `native/Utilities.swift` (NSWorkspace, IOKit power assertions, NSColorSampler,
//! NSPasteboard). Linux: freedesktop.org desktop entries launched through GIO, the XDG Desktop
//! Portal Inhibit and Screenshot.PickColor interfaces over D-Bus, and the GTK clipboard.
//! Linux paths are written to the published interfaces but have not run on a Linux desktop.

use ldu_core::awake::{AwakeError, Backend, Lease};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppRecord {
    pub path: PathBuf,
    pub name: String,
    pub keywords: Vec<String>,
}

#[derive(Clone, Copy, Debug, serde::Serialize, PartialEq)]
pub struct Sample {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub alpha: f64,
    /// The sampled color lay outside sRGB (e.g. a Display P3 or HDR pixel).
    pub outside_srgb: bool,
}

pub type SampleDone = Box<dyn FnOnce(Option<Sample>) + Send>;

// ---------------------------------------------------------------------------------------------
#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::{
        ffi::{c_char, CString},
        os::unix::ffi::OsStrExt,
        sync::Mutex,
    };

    type ColorCallback = extern "C" fn(bool, f64, f64, f64, f64, bool);

    extern "C" {
        fn ldu_list_apps(length: *mut usize) -> *mut u8;
        fn ldu_open_app(path: *const c_char) -> bool;
        fn ldu_awake_begin(display: bool) -> u32;
        fn ldu_awake_end(identifier: u32);
        fn ldu_sample_color(callback: ColorCallback);
        fn ldu_copy_text(text: *const c_char) -> bool;
        fn free(pointer: *mut std::ffi::c_void);
    }

    pub fn list_apps() -> Vec<AppRecord> {
        let mut length = 0usize;
        // SAFETY: Swift returns a malloc'd buffer of `length` bytes (or null), freed below.
        let pointer = unsafe { ldu_list_apps(&mut length) };
        if pointer.is_null() {
            return Vec::new();
        }
        // SAFETY: valid for `length` bytes until freed.
        let bytes = unsafe { std::slice::from_raw_parts(pointer, length) }.to_vec();
        // SAFETY: allocated with malloc by the Swift side.
        unsafe { free(pointer.cast()) };
        bytes
            .split(|b| *b == 0)
            .filter_map(|record| {
                let tab = record.iter().position(|b| *b == b'\t')?;
                let path = PathBuf::from(std::ffi::OsStr::from_bytes(&record[..tab]));
                let name = String::from_utf8_lossy(&record[tab + 1..]).into_owned();
                Some(AppRecord {
                    path,
                    name,
                    keywords: Vec::new(),
                })
            })
            .collect()
    }

    pub fn open_app(path: &std::path::Path) -> bool {
        let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: valid C string for the duration of the call; main thread.
        unsafe { ldu_open_app(path.as_ptr()) }
    }

    pub fn copy_text(text: &str) -> bool {
        let Ok(text) = CString::new(text) else {
            return false;
        };
        // SAFETY: valid C string; main thread.
        unsafe { ldu_copy_text(text.as_ptr()) }
    }

    static SAMPLE: Mutex<Option<SampleDone>> = Mutex::new(None);

    extern "C" fn on_sample(ok: bool, r: f64, g: f64, b: f64, alpha: f64, outside: bool) {
        let done = SAMPLE.lock().ok().and_then(|mut slot| slot.take());
        if let Some(done) = done {
            done(ok.then_some(Sample {
                r,
                g,
                b,
                alpha,
                outside_srgb: outside,
            }));
        }
    }

    /// Main thread only. A second request while the sampler is open is refused.
    pub fn sample_color(done: SampleDone) {
        let Ok(mut slot) = SAMPLE.lock() else {
            return done(None);
        };
        if slot.is_some() {
            drop(slot);
            return done(None);
        }
        *slot = Some(done);
        drop(slot);
        // SAFETY: main thread; the callback is a 'static function.
        unsafe { ldu_sample_color(on_sample) };
    }

    pub struct Assertion(u32);

    impl Lease for Assertion {}

    impl Drop for Assertion {
        fn drop(&mut self) {
            // SAFETY: releases an assertion this process created.
            unsafe { ldu_awake_end(self.0) };
        }
    }

    pub struct PowerAssertions;

    impl Backend for PowerAssertions {
        fn acquire(&mut self, keep_display: bool) -> Result<Box<dyn Lease>, AwakeError> {
            // SAFETY: IOKit power assertions are thread-safe.
            let id = unsafe { ldu_awake_begin(keep_display) };
            if id == 0 {
                Err(AwakeError::Unavailable)
            } else {
                Ok(Box::new(Assertion(id)))
            }
        }
    }

    pub fn backend() -> Box<dyn Backend> {
        Box::new(PowerAssertions)
    }
}

// ---------------------------------------------------------------------------------------------
#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use gio::prelude::*;
    use std::{collections::HashSet, path::Path, sync::Mutex};

    const DESKTOP_FILES: usize = 5_000;

    fn data_dirs() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
        let dirs =
            std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        data_home
            .into_iter()
            .chain(
                dirs.split(':')
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute()),
            )
            .map(|d| d.join("applications"))
            .collect()
    }

    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>, depth: u8) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            if out.len() >= DESKTOP_FILES {
                return;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < 2 {
                walk(&entry.path(), &format!("{prefix}{name}-"), out, depth + 1);
            } else if kind.is_file() && name.ends_with(".desktop") {
                out.push((format!("{prefix}{name}"), entry.path()));
            }
        }
    }

    /// Desktop entries from XDG data directories; the first file with a given desktop-file ID
    /// wins, as the specification requires.
    pub fn list_apps() -> Vec<AppRecord> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let mut files = Vec::new();
        for dir in data_dirs() {
            walk(&dir, "", &mut files, 0);
        }
        let mut seen = HashSet::new();
        files
            .into_iter()
            .filter(|(id, _)| seen.insert(id.clone()))
            .filter_map(|(_, path)| {
                let meta = std::fs::metadata(&path).ok()?;
                if meta.len() > 64 * 1024 {
                    return None;
                }
                let text = std::fs::read_to_string(&path).ok()?;
                let app = ldu_core::palette::parse_desktop_entry(&text, &desktop)?;
                let mut keywords = app.keywords;
                keywords.extend(app.generic_name);
                Some(AppRecord {
                    path,
                    name: app.name,
                    keywords,
                })
            })
            .collect()
    }

    /// Launches through GIO with the desktop file, never by interpreting Exec ourselves.
    pub fn open_app(path: &Path) -> bool {
        let Some(info) = gio::DesktopAppInfo::from_filename(path) else {
            return false;
        };
        info.launch(&[], None::<&gio::AppLaunchContext>).is_ok()
    }

    pub fn copy_text(text: &str) -> bool {
        let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        clipboard.set_text(text);
        true
    }

    fn session() -> Option<gio::DBusConnection> {
        gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()
    }

    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";

    fn token() -> String {
        format!(
            "ldu{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos())
        )
    }

    fn options(entries: &[(&str, glib::Variant)]) -> glib::Variant {
        let dict = glib::VariantDict::new(None);
        for (key, value) in entries {
            dict.insert_value(key, value);
        }
        dict.end()
    }

    pub struct Inhibit {
        connection: gio::DBusConnection,
        handle: String,
    }

    impl Lease for Inhibit {}

    impl Drop for Inhibit {
        fn drop(&mut self) {
            let _ = self.connection.call_sync(
                Some(PORTAL),
                &self.handle,
                "org.freedesktop.portal.Request",
                "Close",
                None,
                None,
                gio::DBusCallFlags::NONE,
                2_000,
                None::<&gio::Cancellable>,
            );
        }
    }

    pub struct PortalInhibit;

    impl Backend for PortalInhibit {
        fn acquire(&mut self, keep_display: bool) -> Result<Box<dyn Lease>, AwakeError> {
            let connection = session().ok_or(AwakeError::Unavailable)?;
            // Flags: 4 = suspend, 8 = idle (screen blank/lock).
            let flags: u32 = if keep_display { 4 | 8 } else { 4 };
            let opts = options(&[
                ("handle_token", token().to_variant()),
                ("reason", "Awake is on".to_variant()),
            ]);
            let args = glib::Variant::tuple_from_iter(["".to_variant(), flags.to_variant(), opts]);
            let reply = connection
                .call_sync(
                    Some(PORTAL),
                    PATH,
                    "org.freedesktop.portal.Inhibit",
                    "Inhibit",
                    Some(&args),
                    None,
                    gio::DBusCallFlags::NONE,
                    5_000,
                    None::<&gio::Cancellable>,
                )
                .map_err(|_| AwakeError::Unavailable)?;
            let handle = reply
                .child_value(0)
                .str()
                .map(str::to_owned)
                .ok_or(AwakeError::Unavailable)?;
            Ok(Box::new(Inhibit { connection, handle }))
        }
    }

    pub fn backend() -> Box<dyn Backend> {
        Box::new(PortalInhibit)
    }

    static PICK: Mutex<Option<SampleDone>> = Mutex::new(None);

    /// XDG Screenshot.PickColor: the portal shows its own picker and asks for consent.
    pub fn sample_color(done: SampleDone) {
        let Ok(mut slot) = PICK.lock() else {
            return done(None);
        };
        if slot.is_some() {
            drop(slot);
            return done(None);
        }
        let Some(connection) = session() else {
            drop(slot);
            return done(None);
        };
        *slot = Some(done);
        drop(slot);
        let finish = |sample: Option<Sample>| {
            if let Some(done) = PICK.lock().ok().and_then(|mut s| s.take()) {
                done(sample);
            }
        };
        let args = glib::Variant::tuple_from_iter([
            "".to_variant(),
            options(&[("handle_token", token().to_variant())]),
        ]);
        let reply = connection.call_sync(
            Some(PORTAL),
            PATH,
            "org.freedesktop.portal.Screenshot",
            "PickColor",
            Some(&args),
            None,
            gio::DBusCallFlags::NONE,
            5_000,
            None::<&gio::Cancellable>,
        );
        let Some(handle) = reply
            .ok()
            .and_then(|r| r.child_value(0).str().map(str::to_owned))
        else {
            return finish(None);
        };
        let subscription: std::sync::Arc<Mutex<Option<gio::SignalSubscriptionId>>> =
            Default::default();
        let slot_for_handler = subscription.clone();
        let conn_for_handler = connection.clone();
        let id = connection.signal_subscribe(
            Some(PORTAL),
            Some("org.freedesktop.portal.Request"),
            Some("Response"),
            Some(&handle),
            None,
            gio::DBusSignalFlags::NO_MATCH_RULE,
            move |_, _, _, _, _, parameters| {
                let response = parameters.child_value(0).get::<u32>().unwrap_or(2);
                let color = (response == 0)
                    .then(|| {
                        glib::VariantDict::new(Some(&parameters.child_value(1)))
                            .lookup_value("color", None)
                    })
                    .flatten()
                    .and_then(|v| v.get::<(f64, f64, f64)>());
                finish(color.map(|(r, g, b)| Sample {
                    r,
                    g,
                    b,
                    alpha: 1.0,
                    outside_srgb: false,
                }));
                if let Some(id) = slot_for_handler.lock().ok().and_then(|mut s| s.take()) {
                    conn_for_handler.signal_unsubscribe(id);
                }
            },
        );
        let stored = subscription.lock().map(|mut slot| *slot = Some(id));
        drop(stored);
    }
}

// ---------------------------------------------------------------------------------------------
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod imp {
    use super::*;
    pub fn list_apps() -> Vec<AppRecord> {
        Vec::new()
    }
    pub fn open_app(_: &std::path::Path) -> bool {
        false
    }
    pub fn copy_text(_: &str) -> bool {
        false
    }
    pub fn sample_color(done: SampleDone) {
        done(None)
    }
    struct None_;
    impl Backend for None_ {
        fn acquire(&mut self, _: bool) -> Result<Box<dyn Lease>, AwakeError> {
            Err(AwakeError::Unavailable)
        }
    }
    pub fn backend() -> Box<dyn Backend> {
        Box::new(None_)
    }
}

pub use imp::{backend as awake_backend, copy_text, list_apps, open_app, sample_color};
