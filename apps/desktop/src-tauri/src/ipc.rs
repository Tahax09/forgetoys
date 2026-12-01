// SPDX-License-Identifier: MIT
use crate::{
    local_log::Event,
    work::{DropTarget, Preview, ResizeProgress, SelectionSummary},
    AppState, Snapshot, DASHBOARD,
};
use forgetoys_core::{
    accent::Group,
    awake::{AwakeError, Request as AwakeRequest, Status as AwakeStatus},
    calc::CalcError,
    color::{self, Color, Contrast, ContrastError, Format, ParseError},
    locksmith,
    ocr::{self, Language},
    palette::Hit,
    registry::UtilityId,
    rename::{self, PendingJournal, Report},
    resize, ruler,
    settings::Appearance,
    shortcut::{Action, ShortcutError},
    text::{self, Transform},
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{
    ipc::{InvokeBody, Request},
    Manager, State, Url, WebviewWindow,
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
    Shortcut(ShortcutError),
    Awake(AwakeError),
    Color(ParseError),
    Contrast(ContrastError),
    Calc(CalcError),
    Ocr(ocr::Error),
    Locksmith(locksmith::Error),
    Ruler(ruler::Error),
    Accent(crate::accent_work::Error),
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

/// The palette window may load only the bundled palette document.
pub fn trusted_palette_url(url: &Url) -> bool {
    let mut base = url.clone();
    base.set_path("/");
    trusted_url(&base) && url.path() == "/palette.html"
}

fn permitted(window: &WebviewWindow) -> bool {
    window.label() == DASHBOARD && window.url().is_ok_and(|url| trusted_url(&url))
}

fn palette_permitted(window: &WebviewWindow) -> bool {
    window.label() == crate::palette::PALETTE
        && window.url().is_ok_and(|url| trusted_palette_url(&url))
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
    call_from(permitted(window), state, body, action)
}

/// Commands the palette window may call (and nothing else).
fn call_palette<'a, T: Deserialize<'a>, R>(
    window: &WebviewWindow,
    state: &Mutex<AppState>,
    body: &'a InvokeBody,
    action: impl FnOnce(&mut AppState, T) -> Result<R, CommandError>,
) -> Result<R, CommandError> {
    call_from(palette_permitted(window), state, body, action)
}

fn call_from<'a, T: Deserialize<'a>, R>(
    trusted: bool,
    state: &Mutex<AppState>,
    body: &'a InvokeBody,
    action: impl FnOnce(&mut AppState, T) -> Result<R, CommandError>,
) -> Result<R, CommandError> {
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
    app: tauri::AppHandle,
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
                match input.id {
                    UtilityId::CommandPalette => {
                        crate::palette::close(&app);
                        state.palette.clear();
                    }
                    UtilityId::Awake => state.awake.release(),
                    UtilityId::ScreenRuler => state.ruler.leave(&app),
                    UtilityId::QuickAccent => crate::accent_work::close(),
                    _ => {}
                }
            }
            state.sync_hotkeys();
            if !input.enabled {
                // Disabled utilities keep no selection, plan or worker.
                for target in [
                    DropTarget::BatchRename,
                    DropTarget::ImageResizer,
                    DropTarget::QuickPreview,
                    DropTarget::TextExtractor,
                    DropTarget::FileLocksmith,
                ] {
                    if target.utility() == input.id {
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
    fn accent_ipc_accepts_only_language_groups_and_empty_activation() {
        assert!(input::<AccentGroup>(&InvokeBody::Json(json!({"group":"french"}))).is_ok());
        assert!(input::<AccentGroup>(&InvokeBody::Json(json!({"group":"custom"}))).is_err());
        assert!(
            input::<AccentGroup>(&InvokeBody::Json(json!({"group":"french", "key":"e"}))).is_err()
        );
        assert!(input::<Empty>(&InvokeBody::Json(json!({"text":"é"}))).is_err());
    }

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
                println!("forgetoys shell route {route}");
            }
            if *route != "screen-ruler" {
                state.ruler.leave(target.app_handle());
            }
            if *route != "quick-accent" {
                crate::accent_work::close();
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
            activate(state, target.utility())?;
        }
        state.work.set_drop_target(input.target);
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
        activate(state, input.target.utility())?;
        Ok(match input.target {
            DropTarget::BatchRename => state.work.rename_summary(),
            DropTarget::ImageResizer => state.work.resize_summary(),
            DropTarget::QuickPreview => state.work.quick_preview_summary(),
            DropTarget::TextExtractor => state.work.ocr_summary(),
            DropTarget::FileLocksmith => state.work.locksmith_summary(),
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
        activate(state, input.target.utility())?;
        state.work.clear(input.target);
        Ok(())
    })
}

/// Opens the native file panel (macOS) as a sheet; the chosen paths arrive asynchronously and
/// the page is told to refresh its selection.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChooseFiles {
    target: DropTarget,
    #[serde(default)]
    directory: bool,
}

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
        move |state, input: ChooseFiles| {
            if input.directory && input.target != DropTarget::FileLocksmith {
                return Err(CommandError::InvalidInput);
            }
            activate(state, input.target.utility())?;
            let epoch = if input.target.scoped_selection() {
                if state.work.drop_target != Some(input.target) {
                    return Err(CommandError::Unavailable);
                }
                state.work.selection_epoch()
            } else {
                0
            };
            if !state.file_panel {
                return Err(CommandError::Unsupported);
            }
            if crate::choose_files(&target_window, input.target, epoch, input.directory) {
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

#[tauri::command]
pub fn quick_preview_status(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<crate::preview_work::Status>, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_quick_preview(state)?;
        Ok(state.work.preview.status())
    })
}

#[tauri::command]
pub fn quick_preview_pixels(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<tauri::ipc::Response, CommandError> {
    call(&window, &state, request.body(), |state, input: Id| {
        activate_quick_preview(state)?;
        state
            .work
            .preview
            .pixels(input.id)
            .map(tauri::ipc::Response::new)
            .ok_or(CommandError::Stale)
    })
}

fn activate_quick_preview(state: &mut AppState) -> Result<(), CommandError> {
    if state.work.drop_target != Some(DropTarget::QuickPreview) {
        return Err(CommandError::Unavailable);
    }
    activate(state, UtilityId::QuickPreview)
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum OcrSource {
    Image,
    Region,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OcrStart {
    source: OcrSource,
    language: Language,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OcrCopy<'a> {
    text: &'a str,
}

#[derive(Serialize)]
pub struct OcrCapabilities {
    languages: Vec<Language>,
    region: bool,
    clipboard: bool,
}

#[derive(Serialize)]
pub struct OcrSnapshot {
    selected: Option<String>,
    status: Option<crate::ocr_work::Status>,
}

fn activate_ocr(state: &mut AppState) -> Result<(), CommandError> {
    if state.work.drop_target != Some(DropTarget::TextExtractor) {
        return Err(CommandError::Unavailable);
    }
    activate(state, UtilityId::TextExtractor)
}

#[tauri::command]
pub fn ocr_capabilities(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<OcrCapabilities, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_ocr(state)?;
        Ok(OcrCapabilities {
            languages: crate::ocr_work::languages(),
            region: crate::ocr_work::REGION_AVAILABLE,
            clipboard: state.capability(forgetoys_core::registry::Capability::Clipboard),
        })
    })
}

#[tauri::command]
pub fn ocr_status(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<OcrSnapshot, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_ocr(state)?;
        Ok(OcrSnapshot {
            selected: state.work.ocr.selection(),
            status: state.work.ocr.status(),
        })
    })
}

#[tauri::command]
pub fn ocr_start(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, input: OcrStart| {
        activate_ocr(state)?;
        match input.source {
            OcrSource::Image => state.work.ocr.image(input.language),
            OcrSource::Region => state.work.ocr.region(app, input.language),
        }
        .map_err(CommandError::Ocr)
    })
}

#[tauri::command]
pub fn ocr_cancel(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_ocr(state)?;
        state.work.ocr.cancel();
        Ok(())
    })
}

#[tauri::command]
pub fn ocr_copy(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: OcrCopy<'_>| {
            activate_ocr(state)?;
            if !state.work.ocr.can_copy()
                || !state.capability(forgetoys_core::registry::Capability::Clipboard)
            {
                return Err(CommandError::Unavailable);
            }
            ocr::validate_text(input.text).map_err(CommandError::Ocr)?;
            if !crate::native::copy_text(input.text) {
                return Err(CommandError::Unsupported);
            }
            Ok(())
        },
    )
}

#[derive(Serialize)]
pub struct LocksmithSnapshot {
    selected: Vec<String>,
    status: Option<crate::locksmith_work::Status>,
}

fn activate_locksmith(state: &mut AppState) -> Result<(), CommandError> {
    if state.work.drop_target != Some(DropTarget::FileLocksmith) {
        return Err(CommandError::Unavailable);
    }
    activate(state, UtilityId::FileLocksmith)
}

#[tauri::command]
pub fn locksmith_start(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_locksmith(state)?;
        state
            .work
            .locksmith
            .start()
            .map_err(CommandError::Locksmith)
    })
}

#[tauri::command]
pub fn locksmith_status(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<LocksmithSnapshot, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_locksmith(state)?;
        Ok(LocksmithSnapshot {
            selected: state.work.locksmith.names(),
            status: state.work.locksmith.status(),
        })
    })
}

#[tauri::command]
pub fn locksmith_cancel(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_locksmith(state)?;
        state.work.locksmith.cancel();
        Ok(())
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulerScope {
    active: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulerStart {
    mode: ruler::Mode,
}

fn activate_ruler(state: &mut AppState) -> Result<(), CommandError> {
    if !state.ruler.scoped {
        return Err(CommandError::Unavailable);
    }
    activate(state, UtilityId::ScreenRuler)
}

#[tauri::command]
pub fn ruler_scope(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: RulerScope| {
            #[cfg(feature = "measurement")]
            if crate::measure::enabled() {
                println!("ldu ruler scope {}", input.active);
            }
            if input.active {
                activate(state, UtilityId::ScreenRuler)?;
                state.ruler.scoped = true;
            } else {
                state.ruler.leave(&app);
            }
            Ok(())
        },
    )
}

#[tauri::command]
pub fn ruler_start(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: RulerStart| {
            activate_ruler(state)?;
            #[cfg(feature = "measurement")]
            if crate::measure::enabled() {
                println!("ldu ruler start");
            }
            state
                .ruler
                .start(&app, input.mode)
                .map_err(CommandError::Ruler)
        },
    )
}

#[tauri::command]
pub fn ruler_status(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<crate::ruler_work::Status>, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_ruler(state)?;
        Ok(state.ruler.status(&app))
    })
}

#[tauri::command]
pub fn ruler_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_ruler(state)?;
        state.ruler.cancel(&app);
        Ok(())
    })
}

#[tauri::command]
pub fn ruler_copy(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate_ruler(state)?;
        if !state.capability(forgetoys_core::registry::Capability::Clipboard) {
            return Err(CommandError::Unsupported);
        }
        let text = state.ruler.copied_text().ok_or(CommandError::Unavailable)?;
        if !crate::native::copy_text(&text) {
            return Err(CommandError::Unsupported);
        }
        Ok(())
    })
}

#[cfg(test)]
mod work_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ruler_only_accepts_closed_modes_and_host_owned_geometry() {
        assert!(input::<RulerStart>(&InvokeBody::Json(json!({"mode": "point-to-point"}))).is_ok());
        for value in [
            json!({"mode": "edge"}),
            json!({"mode": "horizontal", "x": 5, "y": 10}),
            json!({"mode": "vertical", "display": 1}),
        ] {
            assert!(input::<RulerStart>(&InvokeBody::Json(value)).is_err());
        }
        assert!(
            input::<RulerScope>(&InvokeBody::Json(json!({"active": true, "display": 1}))).is_err()
        );
        assert!(input::<Empty>(&InvokeBody::Json(json!({"text": "fake result"}))).is_err());
    }

    #[test]
    fn locksmith_never_accepts_process_ids_or_file_paths_as_commands() {
        assert!(input::<Empty>(&InvokeBody::Json(json!({}))).is_ok());
        assert!(input::<Empty>(&InvokeBody::Json(json!({"pid": 42}))).is_err());
        assert!(input::<Empty>(&InvokeBody::Json(json!({"path": "/input"}))).is_err());
        assert!(input::<ChooseFiles>(&InvokeBody::Json(
            json!({"target": "file-locksmith", "directory": true})
        ))
        .is_ok());
        assert!(input::<ChooseFiles>(&InvokeBody::Json(
            json!({"target": "file-locksmith", "path": "/input"})
        ))
        .is_err());
    }

    #[test]
    fn ocr_ipc_uses_closed_source_and_language_and_refuses_paths() {
        assert!(input::<OcrStart>(&InvokeBody::Json(
            json!({"source": "image", "language": "italian"})
        ))
        .is_ok());
        for value in [
            json!({"source": "image", "language": "eng+ara"}),
            json!({"source": "file", "language": "english"}),
            json!({"source": "region", "language": "arabic", "width": 100}),
            json!({"source": "image", "language": "english", "path": "/tmp/image.png"}),
        ] {
            assert!(input::<OcrStart>(&InvokeBody::Json(value)).is_err());
        }
        assert!(input::<OcrCopy>(&InvokeBody::Raw(vec![1, 2])).is_err());
        assert!(input::<OcrCopy>(&InvokeBody::Json(
            json!({"text": "سلام", "path": "/tmp/image.png"})
        ))
        .is_err());
    }

    #[test]
    fn preview_ipc_accepts_only_empty_status_and_a_raster_id() {
        assert!(input::<Empty>(&InvokeBody::Json(json!({}))).is_ok());
        assert!(input::<Id>(&InvokeBody::Json(json!({"id": 1}))).is_ok());
        assert!(input::<Empty>(&InvokeBody::Json(json!({"path": "/tmp/input.txt"}))).is_err());
        assert!(input::<Id>(&InvokeBody::Json(
            json!({"id": 1, "path": "/tmp/input.png"})
        ))
        .is_err());
        assert!(input::<Id>(&InvokeBody::Raw(vec![1])).is_err());
    }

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

// ---------------------------------------------------------------------------------------------
// Stage 3: Command Palette, Awake, Color Picker

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccentGroup {
    group: Group,
}

#[tauri::command]
pub fn accent_open(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    let result = call(&window, &state, request.body(), |state, _: Empty| {
        activate(state, UtilityId::QuickAccent)?;
        if !window.is_focused().unwrap_or(false) {
            return Err(CommandError::Unavailable);
        }
        crate::accent_work::open(Some(&window), state.loaded.settings.quick_accent, false)
            .map_err(CommandError::Accent)
    });
    #[cfg(feature = "measurement")]
    if crate::measure::enabled() {
        println!("ldu accent open {result:?}");
    }
    result
}

#[tauri::command]
pub fn accent_close(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |_, _: Empty| {
        crate::accent_work::close();
        Ok(())
    })
}

#[tauri::command]
pub fn accent_group(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: AccentGroup| {
            activate(state, UtilityId::QuickAccent)?;
            let mut settings = state.loaded.settings.clone();
            settings.quick_accent = input.group;
            state.persist(settings)?;
            crate::accent_work::close();
            Ok(state.snapshot())
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetShortcut {
    action: Action,
    setting: forgetoys_core::shortcut::Setting,
}

/// Saves a shortcut preference after validation; registration status is in the snapshot.
#[tauri::command]
pub fn set_shortcut(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: SetShortcut| {
            if input.action == Action::QuickAccent && state.session != crate::Session::MacOs {
                return Err(CommandError::Unsupported);
            }
            if let forgetoys_core::shortcut::Setting::Custom(chord) = &input.setting {
                let others = state.chords();
                forgetoys_core::shortcut::check(chord, input.action, &others, state.os())
                    .map_err(CommandError::Shortcut)?;
            }
            let mut settings = state.loaded.settings.clone();
            settings.shortcuts.insert(input.action, input.setting);
            state.persist(settings)?;
            state.sync_hotkeys();
            Ok(state.snapshot())
        },
    )
}

#[tauri::command]
pub fn palette_open(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate(state, UtilityId::CommandPalette)
    })?;
    if crate::open_palette(&app) {
        Ok(())
    } else {
        Err(CommandError::Unavailable)
    }
}

/// The page that the dashboard should show after it loads, if any (taken once).
#[tauri::command]
pub fn take_route(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<crate::RouteRequest>, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        Ok(state.route_request.take())
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteQuery {
    query: String,
    seq: u64,
}

#[derive(Serialize)]
pub struct PaletteResults {
    seq: u64,
    hits: Vec<Hit>,
}

/// Searches off the main thread; a newer query cancels older ones.
#[tauri::command]
pub async fn palette_query(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<PaletteResults, CommandError> {
    use std::sync::atomic::Ordering;
    let (catalog, latest, query, seq) = call_palette(
        &window,
        &state,
        request.body(),
        |state, input: PaletteQuery| {
            activate(state, UtilityId::CommandPalette)?;
            if input.query.len() > 4 * forgetoys_core::palette::QUERY_LIMIT {
                return Err(CommandError::InvalidInput);
            }
            state.palette.latest.fetch_max(input.seq, Ordering::AcqRel);
            #[cfg(feature = "measurement")]
            crate::measure::palette_query(input.seq);
            Ok((
                state.palette.catalog.clone(),
                state.palette.latest.clone(),
                input.query,
                input.seq,
            ))
        },
    )?;
    let hits = tauri::async_runtime::spawn_blocking(move || {
        forgetoys_core::palette::search(&query, &catalog, &|| latest.load(Ordering::Acquire) != seq)
    })
    .await
    .map_err(|_| CommandError::Stale)?
    .ok_or(CommandError::Stale)?;
    Ok(PaletteResults { seq, hits })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteRun {
    id: String,
    query: String,
}

/// Runs a palette entry by its host-assigned ID. Main thread.
#[tauri::command]
pub fn palette_run(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    enum Run {
        App(std::path::PathBuf),
        Route(&'static str),
        Pick,
        Copy(String),
        Awake(AwakeRequest),
    }
    let run = call_palette(
        &window,
        &state,
        request.body(),
        |state, input: PaletteRun| {
            activate(state, UtilityId::CommandPalette)?;
            let id = input.id.as_str();
            if let Some(path) = state.palette.app_path(id) {
                return Ok(Run::App(path.clone()));
            }
            if let Some(route) = id.strip_prefix("open:") {
                let route = crate::SHELL_ROUTES
                    .iter()
                    .find(|r| **r == route)
                    .ok_or(CommandError::InvalidInput)?;
                return Ok(Run::Route(route));
            }
            if id == "calc" {
                if input.query.len() > forgetoys_core::calc::INPUT_LIMIT {
                    return Err(CommandError::InvalidInput);
                }
                let value =
                    forgetoys_core::calc::evaluate(&input.query).map_err(CommandError::Calc)?;
                if !state.capability(forgetoys_core::registry::Capability::Clipboard) {
                    return Err(CommandError::Unsupported);
                }
                return Ok(Run::Copy(forgetoys_core::calc::format(value)));
            }
            if id == "color:pick" {
                activate(state, UtilityId::ColorPicker)?;
                return Ok(Run::Pick);
            }
            let keep_display = state.loaded.settings.awake.keep_display;
            let request = match id {
                "awake:30" => AwakeRequest::Timed {
                    minutes: 30,
                    keep_display,
                },
                "awake:60" => AwakeRequest::Timed {
                    minutes: 60,
                    keep_display,
                },
                "awake:indefinite" => AwakeRequest::Indefinite { keep_display },
                "awake:off" => AwakeRequest::Off,
                _ => return Err(CommandError::InvalidInput),
            };
            activate(state, UtilityId::Awake)?;
            Ok(Run::Awake(request))
        },
    )?;
    crate::palette::hide(&app);
    match run {
        Run::App(path) => crate::native::open_app(&path)
            .then_some(())
            .ok_or(CommandError::Unsupported),
        Run::Route(route) => {
            crate::show_route(&app, route, false);
            Ok(())
        }
        Run::Pick => {
            crate::show_route(&app, "color-picker", true);
            Ok(())
        }
        Run::Copy(text) => crate::native::copy_text(&text)
            .then_some(())
            .ok_or(CommandError::Unsupported),
        Run::Awake(request) => {
            let notify = awake_notifier(&app);
            let status = state
                .lock()
                .map_err(|_| CommandError::StorageUnavailable)?
                .awake
                .apply(request, notify);
            notify_awake(&app);
            status.map(|_| ()).map_err(CommandError::Awake)
        }
    }
}

#[tauri::command]
pub fn palette_hide(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call_palette(&window, &state, request.body(), |_, _: Empty| Ok(()))?;
    crate::palette::hide(&app);
    Ok(())
}

fn notify_awake(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(DASHBOARD) {
        let _ = window.eval("window.__lduAwake?.changed()");
    }
}

fn awake_notifier(app: &tauri::AppHandle) -> std::sync::Arc<dyn Fn() + Send + Sync> {
    let app = app.clone();
    std::sync::Arc::new(move || {
        let target = app.clone();
        let _ = app.run_on_main_thread(move || notify_awake(&target));
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AwakeSet {
    request: AwakeRequest,
}

#[tauri::command]
pub fn awake_set(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<AwakeStatus, CommandError> {
    call(&window, &state, request.body(), |state, input: AwakeSet| {
        activate(state, UtilityId::Awake)?;
        let status = state
            .awake
            .apply(input.request, awake_notifier(&app))
            .map_err(CommandError::Awake)?;
        // Remember the form choices; the lease itself is never restored at startup.
        let mut settings = state.loaded.settings.clone();
        match input.request {
            AwakeRequest::Timed {
                minutes,
                keep_display,
            } => {
                settings.awake = forgetoys_core::settings::AwakePrefs {
                    minutes,
                    keep_display,
                }
            }
            AwakeRequest::Indefinite { keep_display } => settings.awake.keep_display = keep_display,
            AwakeRequest::Off => {}
        }
        let _ = state.persist(settings);
        Ok(status)
    })
}

#[tauri::command]
pub fn awake_status(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<AwakeStatus, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate(state, UtilityId::Awake)?;
        Ok(state.awake.status())
    })
}

#[derive(Serialize)]
pub struct ColorInfo {
    formats: std::collections::BTreeMap<Format, String>,
    hex: String,
    rgba: [u8; 4],
    in_gamut: bool,
    detected: Option<Format>,
}

fn color_info(color: &Color, detected: Option<Format>) -> ColorInfo {
    ColorInfo {
        formats: color::FORMATS
            .iter()
            .map(|f| (*f, color::format(color, *f)))
            .collect(),
        hex: color::format(
            &Color {
                alpha: color.alpha,
                ..*color
            },
            Format::Hex,
        ),
        rgba: color.to_rgba8(),
        in_gamut: color.in_gamut(),
        detected,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColorInput {
    input: String,
}

#[tauri::command]
pub fn color_convert(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<ColorInfo, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: ColorInput| {
            activate(state, UtilityId::ColorPicker)?;
            let (format, color) = color::parse(&input.input).map_err(CommandError::Color)?;
            Ok(color_info(&color, Some(format)))
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContrastInput {
    foreground: String,
    background: String,
}

#[tauri::command]
pub fn color_contrast(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Contrast, CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: ContrastInput| {
            activate(state, UtilityId::ColorPicker)?;
            let (_, fg) = color::parse(&input.foreground).map_err(CommandError::Color)?;
            let (_, bg) = color::parse(&input.background).map_err(CommandError::Color)?;
            color::contrast(&fg, &bg).map_err(CommandError::Contrast)
        },
    )
}

/// Opens the system sampler; resolves with the picked color, or null when cancelled.
#[tauri::command]
pub async fn color_sample(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Option<ColorInfo>, CommandError> {
    call(&window, &state, request.body(), |state, _: Empty| {
        activate(state, UtilityId::ColorPicker)?;
        if state.capability(forgetoys_core::registry::Capability::ColorSampling) {
            Ok(())
        } else {
            Err(CommandError::Unsupported)
        }
    })?;
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        crate::native::sample_color(Box::new(move |sample| {
            let _ = sender.send(sample);
        }))
    })
    .map_err(|_| CommandError::Unsupported)?;
    let sample = tauri::async_runtime::spawn_blocking(move || {
        receiver
            .recv_timeout(std::time::Duration::from_secs(600))
            .ok()
            .flatten()
    })
    .await
    .map_err(|_| CommandError::Unsupported)?;
    let Some(sample) = sample else {
        return Ok(None);
    };
    let color = Color {
        r: sample.r,
        g: sample.g,
        b: sample.b,
        alpha: sample.alpha.clamp(0.0, 1.0),
    };
    let mut info = color_info(&color, None);
    info.in_gamut = !sample.outside_srgb && color.in_gamut();
    if let Ok(mut state) = state.lock() {
        let mut settings = state.loaded.settings.clone();
        settings.color_picker.remember(&info.hex);
        if settings != state.loaded.settings {
            let _ = state.persist(settings);
        }
    }
    Ok(Some(info))
}

/// Copies one color notation. Only text that parses as a color is accepted.
#[tauri::command]
pub fn color_copy(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<(), CommandError> {
    call(
        &window,
        &state,
        request.body(),
        |state, input: ColorInput| {
            activate(state, UtilityId::ColorPicker)?;
            let (_, color) = color::parse(&input.input).map_err(CommandError::Color)?;
            if !state.capability(forgetoys_core::registry::Capability::Clipboard) {
                return Err(CommandError::Unsupported);
            }
            if !crate::native::copy_text(input.input.trim()) {
                return Err(CommandError::Unsupported);
            }
            let mut settings = state.loaded.settings.clone();
            settings
                .color_picker
                .remember(&color::format(&color, Format::Hex));
            if settings != state.loaded.settings {
                let _ = state.persist(settings);
            }
            Ok(())
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    enabled: bool,
    /// Removes one color; with `enabled` unchanged and `remove` null, clears nothing.
    remove: Option<String>,
    clear: bool,
}

/// History is off by default; turning it off or clearing deletes every stored color.
#[tauri::command]
pub fn color_history(
    window: WebviewWindow,
    state: State<'_, Mutex<AppState>>,
    request: Request<'_>,
) -> Result<Snapshot, CommandError> {
    call(&window, &state, request.body(), |state, input: History| {
        activate(state, UtilityId::ColorPicker)?;
        let mut settings = state.loaded.settings.clone();
        let prefs = &mut settings.color_picker;
        prefs.history_enabled = input.enabled;
        if !input.enabled || input.clear {
            prefs.history.clear();
        }
        if let Some(hex) = input.remove {
            prefs.history.retain(|h| *h != hex);
        }
        state.persist(settings)?;
        Ok(state.snapshot())
    })
}

#[cfg(test)]
mod stage3_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stage3_inputs_are_strict() {
        let ok = |v| input::<SetShortcut>(&InvokeBody::Json(v)).is_ok();
        assert!(ok(
            json!({"action":"command-palette","setting":{"mode":"default"}})
        ));
        assert!(ok(
            json!({"action":"color-picker","setting":{"mode":"custom","chord":{"modifiers":["Meta","Shift"],"key":"C"}}})
        ));
        assert!(!ok(json!({"action":"shell","setting":{"mode":"off"}})));
        assert!(!ok(
            json!({"action":"color-picker","setting":{"mode":"custom","chord":{"modifiers":["Hyper"],"key":"C"}}})
        ));
        assert!(input::<PaletteRun>(&InvokeBody::Json(json!({"id":"app:1","query":""}))).is_ok());
        assert!(input::<PaletteRun>(&InvokeBody::Json(
            json!({"id":"app:1","query":"","path":"/bin/sh"})
        ))
        .is_err());
        assert!(input::<PaletteQuery>(&InvokeBody::Json(json!({"query":"x","seq":-1}))).is_err());
        assert!(input::<AwakeSet>(&InvokeBody::Json(
            json!({"request":{"mode":"timed","minutes":30,"keep_display":true}})
        ))
        .is_ok());
        assert!(
            input::<AwakeSet>(&InvokeBody::Json(json!({"request":{"mode":"forever"}}))).is_err()
        );
        assert!(
            input::<ColorInput>(&InvokeBody::Json(json!({"input":"#fff","clipboard":true})))
                .is_err()
        );
        assert!(input::<History>(&InvokeBody::Json(
            json!({"enabled":true,"remove":null,"clear":false})
        ))
        .is_ok());
    }

    #[test]
    fn palette_document_is_the_only_palette_origin() {
        let origin = if cfg!(target_os = "windows") {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        assert!(trusted_palette_url(
            &Url::parse(&format!("{origin}/palette.html")).unwrap()
        ));
        for url in [
            format!("{origin}/index.html"),
            format!("{origin}/palette.html?x=1"),
            "https://example.org/palette.html".into(),
            format!("{origin}/palette.html#a"),
        ] {
            assert!(!trusted_palette_url(&Url::parse(&url).unwrap()), "{url}");
        }
    }
}
