// SPDX-License-Identifier: MIT
//! XDG Desktop Portal client (Linux) over GIO D-Bus: interface probing, the Request/Response
//! pattern, FileChooser.OpenFile, Screenshot.PickColor and GlobalShortcuts sessions.
//!
//! Every request subscribes to its predicted `Response` path before calling, as the portal
//! documentation recommends, so a fast reply is never missed. The desktop shows its own UI and
//! asks for consent; nothing here bypasses it. Written against the published interfaces and
//! type-checked; not yet run on a Linux desktop.

use gio::prelude::*;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const TIMEOUT_MS: i32 = 5_000;

pub fn session() -> Option<gio::DBusConnection> {
    gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()
}

/// The advertised `version` property of a portal interface, or None when it is absent.
pub fn version(connection: &gio::DBusConnection, interface: &str) -> Option<u32> {
    let args = glib::Variant::tuple_from_iter([interface.to_variant(), "version".to_variant()]);
    let reply = connection
        .call_sync(
            Some(PORTAL),
            PATH,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&args),
            None,
            gio::DBusCallFlags::NONE,
            TIMEOUT_MS,
            None::<&gio::Cancellable>,
        )
        .ok()?;
    reply.child_value(0).as_variant()?.get::<u32>()
}

/// Portal interfaces available in this session (probed once at startup; reading a property
/// shows no UI and asks for nothing).
#[derive(Clone, Copy, Debug, Default)]
pub struct Available {
    pub pick_color: bool,
    pub global_shortcuts: bool,
    pub inhibit: bool,
    pub file_chooser: bool,
}

pub fn probe() -> Available {
    let Some(connection) = session() else {
        return Available::default();
    };
    Available {
        // PickColor arrived in Screenshot version 2.
        pick_color: version(&connection, "org.freedesktop.portal.Screenshot")
            .is_some_and(|v| v >= 2),
        global_shortcuts: version(&connection, "org.freedesktop.portal.GlobalShortcuts")
            .is_some_and(|v| v >= 1),
        inhibit: version(&connection, "org.freedesktop.portal.Inhibit").is_some_and(|v| v >= 1),
        file_chooser: version(&connection, "org.freedesktop.portal.FileChooser")
            .is_some_and(|v| v >= 1),
    }
}

fn token() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(
        "ldu{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

pub fn options(entries: &[(&str, glib::Variant)]) -> glib::Variant {
    let dict = glib::VariantDict::new(None);
    for (key, value) in entries {
        dict.insert_value(key, value);
    }
    dict.end()
}

fn request_path(connection: &gio::DBusConnection, token: &str) -> Option<String> {
    let sender = connection.unique_name()?;
    let sender = sender.trim_start_matches(':').replace('.', "_");
    Some(format!("{PATH}/request/{sender}/{token}"))
}

type Respond = Box<dyn FnOnce(u32, glib::Variant) + Send>;

/// Calls a portal method that answers through a Request object. `respond` runs once with the
/// response code (0 success, 1 cancelled, 2 other) and the results dictionary.
pub fn request(
    connection: &gio::DBusConnection,
    interface: &str,
    method: &str,
    arguments: impl FnOnce(glib::Variant) -> glib::Variant,
    respond: Respond,
) -> bool {
    let token = token();
    let Some(path) = request_path(connection, &token) else {
        return false;
    };
    let once: Arc<Mutex<Option<Respond>>> = Arc::new(Mutex::new(Some(respond)));
    let id_slot: Arc<Mutex<Option<gio::SignalSubscriptionId>>> = Arc::default();
    let (handler_once, handler_slot, handler_connection) =
        (once.clone(), id_slot.clone(), connection.clone());
    let id = connection.signal_subscribe(
        Some(PORTAL),
        Some("org.freedesktop.portal.Request"),
        Some("Response"),
        Some(&path),
        None,
        gio::DBusSignalFlags::NO_MATCH_RULE,
        move |_, _, _, _, _, parameters| {
            let code = parameters.child_value(0).get::<u32>().unwrap_or(2);
            let results = parameters.child_value(1);
            if let Some(respond) = handler_once.lock().ok().and_then(|mut slot| slot.take()) {
                respond(code, results);
            }
            if let Some(id) = handler_slot.lock().ok().and_then(|mut slot| slot.take()) {
                handler_connection.signal_unsubscribe(id);
            }
        },
    );
    let stored = id_slot.lock().map(|mut slot| *slot = Some(id));
    drop(stored);
    let args = arguments(token.to_variant());
    let called = connection.call_sync(
        Some(PORTAL),
        PATH,
        interface,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        TIMEOUT_MS,
        None::<&gio::Cancellable>,
    );
    if called.is_err() {
        if let Some(id) = id_slot.lock().ok().and_then(|mut slot| slot.take()) {
            connection.signal_unsubscribe(id);
        }
        if let Some(respond) = once.lock().ok().and_then(|mut slot| slot.take()) {
            respond(2, options(&[]));
        }
        return false;
    }
    true
}

/// FileChooser.OpenFile with optional multiple selection. `done` receives local paths (empty when
/// cancelled). Only `file://` URIs are accepted.
pub fn open_files(folders: bool, multiple: bool, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
    let Some(connection) = session() else {
        return done(Vec::new());
    };
    request(
        &connection,
        "org.freedesktop.portal.FileChooser",
        "OpenFile",
        |token| {
            let opts = options(&[
                ("handle_token", token),
                ("multiple", multiple.to_variant()),
                ("directory", folders.to_variant()),
                ("modal", true.to_variant()),
            ]);
            glib::Variant::tuple_from_iter(["".to_variant(), "Choose files".to_variant(), opts])
        },
        Box::new(move |code, results| {
            if code != 0 {
                return done(Vec::new());
            }
            let uris: Vec<String> = glib::VariantDict::new(Some(&results))
                .lookup_value("uris", None)
                .and_then(|v| v.get::<Vec<String>>())
                .unwrap_or_default();
            let paths = uris
                .iter()
                .filter_map(|uri| gio::File::for_uri(uri).path())
                .filter(|path| path.is_absolute())
                .collect();
            done(paths)
        }),
    );
}

/// Screenshot.PickColor. `done` receives sRGB components, or None when cancelled or refused.
pub type PickDone = Box<dyn FnOnce(Option<(f64, f64, f64)>) + Send>;

pub fn pick_color(done: PickDone) {
    let Some(connection) = session() else {
        return done(None);
    };
    request(
        &connection,
        "org.freedesktop.portal.Screenshot",
        "PickColor",
        |token| {
            glib::Variant::tuple_from_iter(["".to_variant(), options(&[("handle_token", token)])])
        },
        Box::new(move |code, results| {
            let color = (code == 0)
                .then(|| glib::VariantDict::new(Some(&results)).lookup_value("color", None))
                .flatten()
                .and_then(|v| v.get::<(f64, f64, f64)>());
            done(color)
        }),
    );
}

/// XDG shortcut-specification trigger for a chord, e.g. "LOGO+SHIFT+space".
pub fn trigger(chord: &forgetoys_core::shortcut::Chord) -> String {
    use forgetoys_core::shortcut::Modifier;
    let mut parts: Vec<String> = chord
        .modifiers
        .iter()
        .map(|m| match m {
            Modifier::Meta => "LOGO",
            Modifier::Control => "CTRL",
            Modifier::Alt => "ALT",
            Modifier::Shift => "SHIFT",
        })
        .map(str::to_owned)
        .collect();
    parts.push(match chord.key.as_str() {
        "Space" => "space".into(),
        key if key.len() == 1 => key.to_ascii_lowercase(),
        key => key.to_owned(),
    });
    parts.join("+")
}

/// A GlobalShortcuts session. Dropping it closes the session, which removes the bindings.
pub struct ShortcutSession {
    connection: gio::DBusConnection,
    handle: Arc<Mutex<Option<String>>>,
    activated: Option<gio::SignalSubscriptionId>,
}

impl Drop for ShortcutSession {
    fn drop(&mut self) {
        if let Some(id) = self.activated.take() {
            self.connection.signal_unsubscribe(id);
        }
        if let Some(handle) = self.handle.lock().ok().and_then(|mut h| h.take()) {
            let _ = self.connection.call_sync(
                Some(PORTAL),
                &handle,
                "org.freedesktop.portal.Session",
                "Close",
                None,
                None,
                gio::DBusCallFlags::NONE,
                TIMEOUT_MS,
                None::<&gio::Cancellable>,
            );
        }
    }
}

/// Creates a session and asks the desktop to bind `shortcuts` (id, description, chord).
/// `bound` reports which ids the desktop accepted (the user may change or refuse them);
/// `activated` runs with the id when a bound shortcut is pressed.
pub fn bind_shortcuts(
    shortcuts: Vec<(String, String, forgetoys_core::shortcut::Chord)>,
    bound: Arc<dyn Fn(Vec<String>) + Send + Sync>,
    activated: Arc<dyn Fn(String) + Send + Sync>,
) -> Option<ShortcutSession> {
    let connection = session()?;
    let handle: Arc<Mutex<Option<String>>> = Arc::default();
    let session_token = token();
    let sender = connection
        .unique_name()?
        .trim_start_matches(':')
        .replace('.', "_");
    let expected = format!("{PATH}/session/{sender}/{session_token}");
    let on_activated = activated.clone();
    let filter_session = expected.clone();
    let subscription = connection.signal_subscribe(
        Some(PORTAL),
        Some("org.freedesktop.portal.GlobalShortcuts"),
        Some("Activated"),
        Some(PATH),
        None,
        gio::DBusSignalFlags::NONE,
        move |_, _, _, _, _, parameters| {
            let session = parameters
                .child_value(0)
                .str()
                .map(str::to_owned)
                .unwrap_or_default();
            if session == filter_session {
                if let Some(id) = parameters.child_value(1).str() {
                    on_activated(id.to_owned());
                }
            }
        },
    );
    let bind_connection = connection.clone();
    let bind_handle = handle.clone();
    let created = request(
        &connection,
        "org.freedesktop.portal.GlobalShortcuts",
        "CreateSession",
        |token| {
            glib::Variant::tuple_from_iter([options(&[
                ("handle_token", token),
                ("session_handle_token", session_token.to_variant()),
            ])])
        },
        Box::new(move |code, results| {
            let session = (code == 0)
                .then(|| {
                    glib::VariantDict::new(Some(&results)).lookup_value("session_handle", None)
                })
                .flatten()
                .and_then(|v| v.str().map(str::to_owned).or_else(|| v.get::<String>()));
            let Some(session) = session else {
                return bound(Vec::new());
            };
            if let Ok(mut slot) = bind_handle.lock() {
                *slot = Some(session.clone());
            }
            let list: Vec<glib::Variant> = shortcuts
                .iter()
                .map(|(id, description, chord)| {
                    let props = options(&[
                        ("description", description.to_variant()),
                        ("preferred_trigger", trigger(chord).to_variant()),
                    ]);
                    glib::Variant::tuple_from_iter([id.to_variant(), props])
                })
                .collect();
            let array = glib::Variant::array_from_iter_with_type(
                glib::VariantTy::new("(sa{sv})").expect("type"),
                list,
            );
            let session_path = glib::variant::ObjectPath::try_from(session).ok();
            let Some(session_path) = session_path else {
                return bound(Vec::new());
            };
            let ok = request(
                &bind_connection,
                "org.freedesktop.portal.GlobalShortcuts",
                "BindShortcuts",
                move |token| {
                    glib::Variant::tuple_from_iter([
                        session_path.to_variant(),
                        array,
                        "".to_variant(),
                        options(&[("handle_token", token)]),
                    ])
                },
                Box::new({
                    let bound = bound.clone();
                    move |code, results| {
                        let ids = (code == 0)
                            .then(|| {
                                glib::VariantDict::new(Some(&results))
                                    .lookup_value("shortcuts", None)
                            })
                            .flatten()
                            .map(|list| {
                                (0..list.n_children())
                                    .filter_map(|i| {
                                        list.child_value(i).child_value(0).str().map(str::to_owned)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        bound(ids)
                    }
                }),
            );
            if !ok {
                bound(Vec::new());
            }
        }),
    );
    if !created {
        connection.signal_unsubscribe(subscription);
        return None;
    }
    Some(ShortcutSession {
        connection,
        handle,
        activated: Some(subscription),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use forgetoys_core::shortcut::{Chord, Modifier::*};

    #[test]
    fn triggers_follow_the_shortcut_specification() {
        assert_eq!(
            trigger(&Chord::new(&[Meta, Shift], "Space")),
            "LOGO+SHIFT+space"
        );
        assert_eq!(trigger(&Chord::new(&[Control, Alt], "K")), "CTRL+ALT+k");
        assert_eq!(trigger(&Chord::new(&[Alt], "F4")), "ALT+F4");
    }
}
