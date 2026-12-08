//! Tauri commands. Thin layer: validate the call, delegate to a core service.
//! TypeScript counterparts live in `src/lib/api.ts`.

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Runtime, State};
use tauri_plugin_opener::OpenerExt;

use gamevault_core::integrations::steam as steam_adapter;
use gamevault_core::models::*;
use gamevault_core::services::{
    artwork, collections, launch, library, notifications, settings, steam as steam_import,
};
use gamevault_core::tracking;
use gamevault_core::ErrorPayload;

use crate::state::{payload, ApiResult, AppState};

// ----- App ------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    os: String,
    data_dir: String,
    db_file: String,
    log_dir: String,
    schema_version: Option<i64>,
    startup_error: Option<ErrorPayload>,
}

#[tauri::command]
pub async fn app_info(app: AppHandle, state: State<'_, AppState>) -> ApiResult<AppInfo> {
    let schema_version = match &state.db {
        Some(db) => db.schema_version().ok(),
        None => None,
    };
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        os: std::env::consts::OS.to_string(),
        data_dir: state.paths.data_dir.to_string_lossy().into_owned(),
        db_file: state.paths.db_file.to_string_lossy().into_owned(),
        log_dir: state.paths.log_dir.to_string_lossy().into_owned(),
        schema_version,
        startup_error: state.startup_error.clone(),
    })
}

/// Opens one of GAMEVAULT's own folders (data or logs) in Explorer.
#[tauri::command]
pub async fn app_open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    which: String,
) -> ApiResult<()> {
    let dir = match which.as_str() {
        "data" => state.paths.data_dir.clone(),
        "logs" => state.paths.log_dir.clone(),
        _ => return Err(validation("which", "unknown_folder")),
    };
    std::fs::create_dir_all(&dir).ok();
    open_path(&app, &dir.to_string_lossy())
}

// ----- Settings -------------------------------------------------------------

#[tauri::command]
pub async fn settings_get_all(state: State<'_, AppState>) -> ApiResult<Map<String, Value>> {
    state.with_db(settings::get_all).await
}

#[tauri::command]
pub async fn settings_set(state: State<'_, AppState>, key: String, value: Value) -> ApiResult<()> {
    state
        .with_db(move |db| settings::set(db, &key, value))
        .await
}

#[tauri::command]
pub async fn settings_reset(state: State<'_, AppState>, key: String) -> ApiResult<()> {
    state.with_db(move |db| settings::reset(db, &key)).await
}

// ----- Library --------------------------------------------------------------

#[tauri::command]
pub async fn library_platforms(state: State<'_, AppState>) -> ApiResult<Vec<Platform>> {
    state.with_db(library::platforms).await
}

#[tauri::command]
pub async fn library_query(
    state: State<'_, AppState>,
    query: GameQuery,
) -> ApiResult<Vec<GameSummary>> {
    state
        .with_db(move |db| library::query_games(db, &query))
        .await
}

#[tauri::command]
pub async fn library_overview(state: State<'_, AppState>) -> ApiResult<LibraryOverview> {
    state.with_db(library::overview).await
}

#[tauri::command]
pub async fn library_genres(state: State<'_, AppState>) -> ApiResult<Vec<NamedItem>> {
    state.with_db(library::genres).await
}

#[tauri::command]
pub async fn library_tags(state: State<'_, AppState>) -> ApiResult<Vec<NamedItem>> {
    state.with_db(library::tags).await
}

// ----- Games ----------------------------------------------------------------

#[tauri::command]
pub async fn game_get(state: State<'_, AppState>, id: i64) -> ApiResult<GameDetails> {
    state.with_db(move |db| library::get_game(db, id)).await
}

#[tauri::command]
pub async fn game_check_executable(
    state: State<'_, AppState>,
    path: String,
) -> ApiResult<ExecutableCheck> {
    state
        .with_db(move |db| library::check_executable(db, &path))
        .await
}

#[tauri::command]
pub async fn game_add_manual(
    state: State<'_, AppState>,
    input: GameInput,
    allow_possible_duplicate: bool,
) -> ApiResult<GameDetails> {
    state
        .with_db(move |db| library::add_manual_game(db, input, allow_possible_duplicate))
        .await
}

#[tauri::command]
pub async fn game_update(
    state: State<'_, AppState>,
    id: i64,
    input: GameInput,
) -> ApiResult<GameDetails> {
    state
        .with_db(move |db| library::update_game(db, id, input))
        .await
}

#[tauri::command]
pub async fn game_update_personal(
    state: State<'_, AppState>,
    id: i64,
    update: PersonalUpdate,
) -> ApiResult<GameDetails> {
    state
        .with_db(move |db| library::update_personal(db, id, update))
        .await
}

#[tauri::command]
pub async fn game_set_favorite(
    state: State<'_, AppState>,
    id: i64,
    favorite: bool,
) -> ApiResult<()> {
    state
        .with_db(move |db| library::set_favorite(db, id, favorite))
        .await
}

/// Removes the game from the library only. Game files stay where they are.
#[tauri::command]
pub async fn game_remove(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    let art_dir = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| {
            let files = library::remove_game(db, id)?;
            artwork::delete_files(&art_dir, &files);
            Ok(())
        })
        .await
}

#[tauri::command]
pub async fn game_launch(state: State<'_, AppState>, id: i64) -> ApiResult<launch::LaunchResult> {
    let guard = state.launch_guard.clone();
    state
        .with_db(move |db| launch::launch(db, &guard, id))
        .await
}

#[tauri::command]
pub async fn game_open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> ApiResult<()> {
    let game = state.with_db(move |db| library::get_game(db, id)).await?;
    let dir = game
        .install_path
        .ok_or_else(|| validation("installPath", "missing"))?;
    if !std::path::Path::new(&dir).is_dir() {
        return Err(validation("installPath", "not_found"));
    }
    open_path(&app, &dir)
}

// ----- Artwork --------------------------------------------------------------

#[tauri::command]
pub async fn artwork_set_custom(
    state: State<'_, AppState>,
    game_id: i64,
    kind: ArtworkKind,
    source_path: String,
) -> ApiResult<String> {
    let dir = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| artwork::set_custom(db, &dir, game_id, kind, &source_path))
        .await
}

#[tauri::command]
pub async fn artwork_reset(
    state: State<'_, AppState>,
    game_id: i64,
    kind: ArtworkKind,
) -> ApiResult<()> {
    let dir = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| artwork::reset(db, &dir, game_id, kind))
        .await
}

// ----- Collections ----------------------------------------------------------

#[tauri::command]
pub async fn collections_list(state: State<'_, AppState>) -> ApiResult<Vec<Collection>> {
    state.with_db(collections::list).await
}

#[tauri::command]
pub async fn collection_create(state: State<'_, AppState>, name: String) -> ApiResult<i64> {
    state
        .with_db(move |db| collections::create(db, &name))
        .await
}

#[tauri::command]
pub async fn collection_rename(state: State<'_, AppState>, id: i64, name: String) -> ApiResult<()> {
    state
        .with_db(move |db| collections::rename(db, id, &name))
        .await
}

#[tauri::command]
pub async fn collection_delete(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    state.with_db(move |db| collections::delete(db, id)).await
}

#[tauri::command]
pub async fn collections_reorder(state: State<'_, AppState>, ids: Vec<i64>) -> ApiResult<()> {
    state
        .with_db(move |db| collections::reorder(db, &ids))
        .await
}

#[tauri::command]
pub async fn collection_add_games(
    state: State<'_, AppState>,
    id: i64,
    game_ids: Vec<i64>,
) -> ApiResult<()> {
    state
        .with_db(move |db| collections::add_games(db, id, &game_ids))
        .await
}

#[tauri::command]
pub async fn collection_remove_game(
    state: State<'_, AppState>,
    id: i64,
    game_id: i64,
) -> ApiResult<()> {
    state
        .with_db(move |db| collections::remove_game(db, id, game_id))
        .await
}

#[tauri::command]
pub async fn collection_set_cover(
    state: State<'_, AppState>,
    id: i64,
    game_id: Option<i64>,
) -> ApiResult<()> {
    state
        .with_db(move |db| collections::set_cover(db, id, game_id))
        .await
}

// ----- Notifications --------------------------------------------------------

#[tauri::command]
pub async fn notifications_list(state: State<'_, AppState>) -> ApiResult<Vec<Notification>> {
    state.with_db(notifications::list).await
}

#[tauri::command]
pub async fn notifications_mark_read(state: State<'_, AppState>, id: Option<i64>) -> ApiResult<()> {
    state
        .with_db(move |db| notifications::mark_read(db, id))
        .await
}

#[tauri::command]
pub async fn notifications_clear(state: State<'_, AppState>, id: Option<i64>) -> ApiResult<()> {
    state.with_db(move |db| notifications::clear(db, id)).await
}

// ----- Helpers --------------------------------------------------------------

fn validation(field: &str, reason: &str) -> ErrorPayload {
    ErrorPayload {
        code: "validation".into(),
        reason: Some(reason.into()),
        field: Some(field.into()),
        existing_id: None,
        existing_title: None,
        technical: format!("invalid {field}: {reason}"),
    }
}

fn open_path(app: &AppHandle, path: &str) -> ApiResult<()> {
    app.opener().open_path(path, None::<&str>).map_err(|e| {
        log::error!("could not open folder: {e}");
        ErrorPayload {
            code: "open_failed".into(),
            reason: None,
            field: None,
            existing_id: None,
            existing_title: None,
            technical: e.to_string(),
        }
    })
}

// ----- Steam / integrations -------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationsInfo {
    adapters: Vec<gamevault_core::integrations::AdapterInfo>,
    steam: steam_import::IntegrationState,
    steam_root: Option<String>,
}

#[tauri::command]
pub async fn integrations_info(state: State<'_, AppState>) -> ApiResult<IntegrationsInfo> {
    let steam = state
        .with_db(|db| steam_import::integration_state(db, "steam"))
        .await?;
    let steam_root = tauri::async_runtime::spawn_blocking(|| {
        steam_adapter::find_steam_root(&steam_adapter::steam_root_candidates())
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .unwrap_or(None);
    Ok(IntegrationsInfo {
        adapters: gamevault_core::integrations::adapters(),
        steam,
        steam_root,
    })
}

/// Scans Steam (read-only). Progress is sent as `gv://steam-scan` events.
#[tauri::command]
pub async fn steam_scan<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> ApiResult<steam_import::ScanReport> {
    let extra: Vec<String> = state
        .with_db(settings::get_all)
        .await?
        .get("steamExtraLibraries")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let cancel = state.scan_cancel.clone();
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    let emitter = app.clone();
    let scan = tauri::async_runtime::spawn_blocking(move || {
        steam_adapter::scan(
            &steam_adapter::steam_root_candidates(),
            &extra,
            &cancel,
            &|p| {
                let _ = emitter.emit("gv://steam-scan", p);
            },
        )
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?;
    *state.last_scan.lock().unwrap_or_else(|p| p.into_inner()) = Some(scan.clone());
    state
        .with_db(move |db| steam_import::discover(db, scan))
        .await
}

#[tauri::command]
pub async fn steam_scan_cancel(state: State<'_, AppState>) -> ApiResult<()> {
    state
        .scan_cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub async fn steam_import(
    state: State<'_, AppState>,
    items: Vec<steam_import::ImportItem>,
) -> ApiResult<steam_import::ImportReport> {
    let scan = state
        .last_scan
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .ok_or_else(|| payload("validation", Some("scan_required"), "no steam scan yet"))?;
    let art = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| {
            let report = steam_import::import(db, &art, &scan, &items)?;
            // Keep the install state of everything else in sync, too.
            steam_import::refresh_installed(db, &art, &scan)?;
            Ok(report)
        })
        .await
}

// ----- Playtime -------------------------------------------------------------

#[tauri::command]
pub async fn tracking_running(state: State<'_, AppState>) -> ApiResult<Vec<RunningGame>> {
    Ok(state
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running())
}

#[tauri::command]
pub async fn sessions_list(state: State<'_, AppState>, game_id: i64) -> ApiResult<Vec<Session>> {
    state
        .with_db(move |db| tracking::list_sessions(db, game_id, 200))
        .await
}

#[tauri::command]
pub async fn session_delete(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    state
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .forget_session(id);
    state
        .with_db(move |db| tracking::delete_session(db, id))
        .await
}

#[tauri::command]
pub async fn session_correct(state: State<'_, AppState>, id: i64, minutes: i64) -> ApiResult<()> {
    state
        .with_db(move |db| tracking::correct_session(db, id, minutes))
        .await
}
