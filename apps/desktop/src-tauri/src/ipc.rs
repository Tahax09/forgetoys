// SPDX-License-Identifier: MIT
use crate::{local_log::Event, AppState, Snapshot, DASHBOARD};
use ldu_core::{registry::UtilityId, settings::Appearance};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{
    ipc::{InvokeBody, Request},
    State, Url, WebviewWindow,
};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommandError {
    UntrustedSource,
    InvalidInput,
    StorageUnavailable,
    WriteFailed,
    Unsupported,
}

pub fn trusted_url(url: &Url) -> bool {
    let platform_origin = if cfg!(target_os = "windows") {
        url.scheme() == "http" && url.host_str() == Some("tauri.localhost")
    } else {
        url.scheme() == "tauri" && url.host_str() == Some("localhost")
    };
    platform_origin
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && matches!(url.path(), "" | "/" | "/index.html")
}

fn permitted(window: &WebviewWindow) -> bool {
    window.label() == DASHBOARD && window.url().is_ok_and(|url| trusted_url(&url))
}

fn input<'a, T: Deserialize<'a>>(body: &'a InvokeBody) -> Result<T, CommandError> {
    match body {
        InvokeBody::Json(value) => T::deserialize(value).map_err(|_| CommandError::InvalidInput),
        InvokeBody::Raw(_) => Err(CommandError::InvalidInput),
    }
}

fn call<'a, T: Deserialize<'a>>(
    window: &WebviewWindow,
    state: &Mutex<AppState>,
    body: &'a InvokeBody,
    action: impl FnOnce(&mut AppState, T) -> Result<Snapshot, CommandError>,
) -> Result<Snapshot, CommandError> {
    let trusted = permitted(window);
    let mut state = state.lock().map_err(|_| CommandError::StorageUnavailable)?;
    if !trusted {
        state.record(Event::RejectedIpc);
        return Err(CommandError::UntrustedSource);
    }
    let input = input(body).inspect_err(|_| state.record(Event::RejectedIpc))?;
    action(&mut state, input)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetUtility {
    id: UtilityId,
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetAppearance {
    appearance: Appearance,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShellRoute {
    route: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetMenu {
    enabled: bool,
}

#[tauri::command]
pub fn dashboard_snapshot(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        #[cfg(feature = "measurement")]
        crate::measure::ready();
        Ok(state.snapshot())
    })
}

#[tauri::command]
pub fn set_utility_enabled(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: SetUtility| {
            let mut settings = state.loaded.settings.clone();
            settings.utilities.insert(input.id, input.enabled);
            state.persist(settings)?;
            state.runtime.configure(input.id, input.enabled);
            Ok(state.snapshot())
        },
    )
}

#[tauri::command]
pub fn set_appearance(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: SetAppearance| {
            let mut settings = state.loaded.settings.clone();
            settings.appearance = input.appearance;
            state.persist(settings)?;
            // The preference is saved; a failure to restyle native chrome is cosmetic.
            let _ = window.set_theme(crate::native_theme(input.appearance));
            Ok(state.snapshot())
        },
    )
}

#[tauri::command]
pub fn set_menu_bar(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(&window, &state, request.body(), |state, input: SetMenu| {
        if state.session != crate::Session::MacOs {
            return Err(CommandError::Unsupported);
        }
        let mut settings = state.loaded.settings.clone();
        settings.menu_bar = input.enabled;
        state.persist(settings)?;
        state.update_menu_bar(&app);
        Ok(state.snapshot())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_remote_and_non_dashboard_documents() {
        let origin = if cfg!(target_os = "windows") {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        assert!(trusted_url(&Url::parse(origin).unwrap()));
        assert!(trusted_url(
            &Url::parse(&format!("{origin}/index.html")).unwrap()
        ));
        for url in [
            "https://example.org/index.html".to_string(),
            "tauri://localhost.example.org/index.html".to_string(),
            format!("{origin}/arbitrary.html"),
            format!("{origin}/index.html?remote=true"),
            format!("{origin}/#fragment"),
            format!("{}:8123/index.html", origin),
        ] {
            assert!(!trusted_url(&Url::parse(&url).unwrap()), "{url}");
        }
    }

    #[test]
    fn rejects_unknown_utility_fields_values_and_raw_bodies() {
        for json in [
            json!({"id":"shell","enabled":true}),
            json!({"id":"awake","enabled":"true"}),
            json!({"id":"awake","enabled":true,"path":"/tmp"}),
            json!({"enabled":true}),
        ] {
            assert!(matches!(
                input::<SetUtility>(&InvokeBody::Json(json)),
                Err(CommandError::InvalidInput)
            ));
        }
        assert!(matches!(
            input::<SetUtility>(&InvokeBody::Raw(vec![0])),
            Err(CommandError::InvalidInput)
        ));
        assert!(input::<SetUtility>(&InvokeBody::Json(
            json!({"id":"color-picker","enabled":true})
        ))
        .is_ok());
        assert!(input::<Empty>(&InvokeBody::Json(json!({"unexpected":true}))).is_err());
    }
}

/// Mirrors the page route into the native macOS sidebar and title. Closed set of routes only.
#[tauri::command]
pub fn shell_route(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    let target = window.clone();
    call(
        &window,
        &state,
        request.body(),
        move |state, input: ShellRoute| {
            let route = crate::SHELL_ROUTES
                .iter()
                .find(|route| **route == input.route)
                .ok_or(CommandError::InvalidInput)?;
            #[cfg(feature = "measurement")]
            if crate::measure::enabled() {
                println!("ldu shell route {route}");
            }
            if !crate::shell_select(&target, route) {
                return Err(CommandError::Unsupported);
            }
            Ok(state.snapshot())
        },
    )
}
