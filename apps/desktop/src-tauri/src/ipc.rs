// SPDX-License-Identifier: MIT
use crate::{
    local_log::Event,
    work::{DropTarget, Preview, ResizeProgress, SelectionSummary},
    AppState, Snapshot, DASHBOARD,
};
use ldu_core::{
    registry::UtilityId,
    rename::{self, PendingJournal, Report},
    resize,
    settings::Appearance,
    text::{self, Transform},
};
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
    /// The utility is disabled or a required capability is unavailable.
    Unavailable,
    /// A plan or job identifier is not the current one.
    Stale,
    Busy,
    Rename(rename::RenameError),
    Text(text::TextError),
    Resize(resize::OptionsError),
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

fn call<'a, T: Deserialize<'a>, R>(
    window: &WebviewWindow,
    state: &Mutex<AppState>,
    body: &'a InvokeBody,
    action: impl FnOnce(&mut AppState, T) -> Result<R, CommandError>,
) -> Result<R, CommandError> {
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
struct TextInput {
    transform: Transform,
    text: String,
}

#[derive(Serialize)]
pub struct TextOutput {
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    target: Option<DropTarget>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Utility {
    target: DropTarget,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenamePreview {
    options: rename::Options,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResizeStart {
    options: resize::Options,
}

fn utility_of(target: DropTarget) -> UtilityId {
    match target {
        DropTarget::BatchRename => UtilityId::BatchRename,
        DropTarget::ImageResizer => UtilityId::ImageResizer,
    }
}

fn activate(state: &mut AppState, id: UtilityId) -> Result<(), CommandError> {
    state
        .runtime
        .activate(id)
        .map_err(|_| CommandError::Unavailable)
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
            if !input.enabled {
                // Disabled utilities keep no selection, plan or worker.
                for target in [DropTarget::BatchRename, DropTarget::ImageResizer] {
                    if utility_of(target) == input.id {
                        state.work.stop(target);
                    }
                }
            }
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

/// Applies one bounded text transformation to text the user entered in the page.
#[tauri::command]
pub fn text_transform(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<TextOutput, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: TextInput| {
            activate(state, UtilityId::TextTransformations)?;
            text::apply(input.transform, &input.text)
                .map(|text| TextOutput { text })
                .map_err(CommandError::Text)
        },
    )
}

/// Tells the host which file utility page receives dropped files (or none).
#[tauri::command]
pub fn set_drop_target(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, input: Target| {
        if let Some(target) = input.target {
            activate(state, utility_of(target))?;
        }
        state.work.drop_target = input.target;
        Ok(())
    })
}

/// Current selection summary for a file utility. Paths are never returned.
#[tauri::command]
pub fn file_selection(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<SelectionSummary, CommandError> {
    call(&window, &state, request.body(), |state, input: Utility| {
        activate(state, utility_of(input.target))?;
        Ok(match input.target {
            DropTarget::BatchRename => state.work.rename_summary(),
            DropTarget::ImageResizer => state.work.resize_summary(),
        })
    })
}

#[tauri::command]
pub fn clear_selection(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, input: Utility| {
        activate(state, utility_of(input.target))?;
        state.work.clear(input.target);
        Ok(())
    })
}

/// Opens the native file panel (macOS) as a sheet; the chosen paths arrive asynchronously and
/// the page is told to refresh its selection.
#[tauri::command]
pub fn choose_files(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    let target_window = window.clone();
    call(
        &window,
        &state,
        request.body(),
        move |state, input: Utility| {
            activate(state, utility_of(input.target))?;
            if crate::choose_files(&target_window, input.target) {
                Ok(())
            } else {
                Err(CommandError::Unsupported)
            }
        },
    )
}

#[tauri::command]
pub fn rename_preview(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Preview, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: RenamePreview| {
            activate(state, UtilityId::BatchRename)?;
            state
                .work
                .preview(&input.options)
                .map_err(CommandError::Rename)
        },
    )
}

/// Executes the previewed plan off the main thread. The state lock is not held while files
/// are renamed, so the page stays responsive and can request cancellation.
#[tauri::command]
pub async fn rename_execute(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Report, CommandError> {
    let (plan, cancel, journal) = call(&window, &state, request.body(), |state, input: Id| {
        activate(state, UtilityId::BatchRename)?;
        let journal = state
            .journal_path()
            .ok_or(CommandError::StorageUnavailable)?;
        let (plan, cancel) = state.work.take_plan(input.id).ok_or(CommandError::Stale)?;
        Ok((plan, cancel, journal))
    })?;
    let report = tauri::async_runtime::spawn_blocking(move || {
        rename::execute(&plan, &journal, &|| {
            cancel.load(std::sync::atomic::Ordering::Acquire)
        })
    })
    .await
    .map_err(|_| CommandError::WriteFailed)?;
    if let Ok(mut state) = state.lock() {
        if report.renamed > 0 {
            state.work.after_rename();
        }
        state.record(if report.outcome == rename::Outcome::Completed {
            Event::RenameCompleted
        } else {
            Event::RenameNotCompleted
        });
    }
    Ok(report)
}

#[tauri::command]
pub fn rename_cancel(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        state.work.cancel_rename();
        Ok(())
    })
}

#[tauri::command]
pub fn rename_pending(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<PendingJournal>, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate(state, UtilityId::BatchRename)?;
        Ok(state.journal_path().and_then(|path| rename::pending(&path)))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recovery {
    restore: bool,
}

/// Restores an interrupted run to its original names, or forgets it without touching files.
#[tauri::command]
pub fn rename_recover(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<Report>, CommandError> {
    call(&window, &state, request.body(), |state, input: Recovery| {
        activate(state, UtilityId::BatchRename)?;
        let path = state
            .journal_path()
            .ok_or(CommandError::StorageUnavailable)?;
        if input.restore {
            Ok(Some(rename::recover(&path)))
        } else {
            rename::discard(&path).map_err(|_| CommandError::WriteFailed)?;
            Ok(None)
        }
    })
}

#[tauri::command]
pub fn resize_start(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<u64, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: ResizeStart| {
            activate(state, UtilityId::ImageResizer)?;
            if state.work.resize_summary().count == 0 {
                return Err(CommandError::InvalidInput);
            }
            if state.work.resize_running() {
                return Err(CommandError::Busy);
            }
            state
                .work
                .start_resize(input.options)
                .map_err(CommandError::Resize)
        },
    )
}

#[tauri::command]
pub fn resize_status(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<ResizeProgress>, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate(state, UtilityId::ImageResizer)?;
        Ok(state.work.resize_status())
    })
}

#[tauri::command]
pub fn resize_cancel(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, input: Id| {
        if state.work.cancel_resize(input.id) {
            Ok(())
        } else {
            Err(CommandError::Stale)
        }
    })
}

#[cfg(test)]
mod work_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn work_inputs_are_strict_and_never_take_paths() {
        for (ok, value) in [
            (true, json!({"transform":"uppercase","text":"x"})),
            (false, json!({"transform":"shell","text":"x"})),
            (
                false,
                json!({"transform":"uppercase","text":"x","path":"/etc"}),
            ),
        ] {
            assert_eq!(input::<TextInput>(&InvokeBody::Json(value)).is_ok(), ok);
        }
        assert!(input::<Utility>(&InvokeBody::Json(json!({"target":"batch-rename"}))).is_ok());
        assert!(input::<Utility>(&InvokeBody::Json(
            json!({"target":"batch-rename","paths":["/"]})
        ))
        .is_err());
        assert!(input::<Utility>(&InvokeBody::Json(json!({"target":"awake"}))).is_err());
        assert!(input::<Target>(&InvokeBody::Json(json!({"target":null}))).is_ok());
        assert!(input::<Id>(&InvokeBody::Json(json!({"id":-1}))).is_err());
        assert!(input::<Id>(&InvokeBody::Json(json!({"id":"1"}))).is_err());
        let preview = json!({"options":{"search":"a","replace":"b","regex":false,"case_sensitive":false,
            "match_all":true,"scope":"stem","case":null,"enumerate":false,"include_files":true,"include_folders":true}});
        assert!(input::<RenamePreview>(&InvokeBody::Json(preview.clone())).is_ok());
        let mut extra = preview;
        extra["options"]["paths"] = json!(["/tmp"]);
        assert!(input::<RenamePreview>(&InvokeBody::Json(extra)).is_err());
        let resize = json!({"options":{"size_name":"S","width":10,"height":10,"unit":"pixels","fit":"fit",
            "shrink_only":true,"ignore_orientation":true,"format":"same","jpeg_quality":90,
            "keep_color_profile":true,"file_name":"%1 (%2)"}});
        assert!(input::<ResizeStart>(&InvokeBody::Json(resize.clone())).is_ok());
        let mut bad = resize;
        bad["options"]["destination"] = json!("/");
        assert!(input::<ResizeStart>(&InvokeBody::Json(bad)).is_err());
    }
}
