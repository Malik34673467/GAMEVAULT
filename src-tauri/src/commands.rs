//! Tauri commands. Thin layer: validate the call, delegate to a core service.
//! TypeScript counterparts live in `src/lib/api.ts`.

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use gamevault_core::models::*;
use gamevault_core::services::{artwork, collections, launch, library, notifications, settings};
use gamevault_core::tracking;
use gamevault_core::ErrorPayload;

use crate::state::{ApiResult, AppState};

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

pub fn validation(field: &str, reason: &str) -> ErrorPayload {
    ErrorPayload {
        code: "validation".into(),
        reason: Some(reason.into()),
        field: Some(field.into()),
        existing_id: None,
        existing_title: None,
        technical: format!("invalid {field}: {reason}"),
    }
}

pub fn open_path(app: &AppHandle, path: &str) -> ApiResult<()> {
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

/// Background image of the app (Settings → Appearance): copied into the app's artwork
/// folder (which the window may show) and stored in the settings. `None` removes it.
#[tauri::command]
pub fn appearance_set_background(
    state: tauri::State<'_, AppState>,
    path: Option<String>,
) -> ApiResult<Option<String>> {
    let db = state.db()?;
    set_background(&db, &state.paths.artwork_dir, path).map_err(|e| ErrorPayload::from(&e))
}

/// Own picture for one place of the app (side bar, top bar, home banner, dialogs).
#[tauri::command]
pub fn appearance_set_image(
    state: tauri::State<'_, AppState>,
    slot: String,
    path: Option<String>,
) -> ApiResult<Option<String>> {
    let db = state.db()?;
    set_slot_image(&db, &state.paths.artwork_dir, &slot, path).map_err(|e| ErrorPayload::from(&e))
}

fn set_slot_image(
    db: &gamevault_core::Database,
    dir: &std::path::Path,
    slot: &str,
    path: Option<String>,
) -> gamevault_core::CoreResult<Option<String>> {
    use gamevault_core::services::settings;
    if !settings::UI_IMAGE_SLOTS.contains(&slot) {
        return Err(gamevault_core::CoreError::validation(
            "appearance",
            "unknown_slot",
        ));
    }
    let prefix = format!("ui-{slot}-");
    let stored = copy_image(dir, &prefix, path)?;
    let mut images = settings::get_all(db)?
        .get("uiImages")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    match &stored {
        Some(p) => images.insert(slot.to_string(), serde_json::Value::String(p.clone())),
        None => images.remove(slot),
    };
    settings::set(db, "uiImages", serde_json::Value::Object(images))?;
    Ok(stored)
}

/// Copies an image into the artwork folder as `<prefix><time>.<ext>` (old ones with the
/// same prefix go). `None` only removes.
fn copy_image(
    dir: &std::path::Path,
    prefix: &str,
    path: Option<String>,
) -> gamevault_core::CoreResult<Option<String>> {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(prefix) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let Some(src) = path else { return Ok(None) };
    let src = std::path::PathBuf::from(src);
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| ["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&e.as_str()))
        .ok_or_else(|| gamevault_core::CoreError::validation("appearance", "not_an_image"))?;
    let size = std::fs::metadata(&src)
        .map_err(gamevault_core::CoreError::from)?
        .len();
    if size > 40 * 1024 * 1024 {
        return Err(gamevault_core::CoreError::validation(
            "appearance",
            "too_big",
        ));
    }
    std::fs::create_dir_all(dir).map_err(gamevault_core::CoreError::from)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dest = dir.join(format!("{prefix}{stamp}.{ext}"));
    std::fs::copy(&src, &dest).map_err(gamevault_core::CoreError::from)?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

fn set_background(
    db: &gamevault_core::Database,
    dir: &std::path::Path,
    path: Option<String>,
) -> gamevault_core::CoreResult<Option<String>> {
    let stored = copy_image(dir, "ui-background", path)?;
    let value = stored
        .clone()
        .map(serde_json::Value::String)
        .unwrap_or(serde_json::Value::Null);
    gamevault_core::services::settings::set(db, "uiBackground", value)?;
    Ok(stored)
}
