//! Commands for the gallery. Originals are never moved or deleted.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use gamevault_core::models::NamedItem;
use gamevault_core::services::media::{
    self, MediaItem, MediaPage, MediaQuery, MediaUpdate, ScanReport,
};

use crate::background;
use crate::commands::open_path;
use crate::state::{payload, ApiResult, AppState};

#[tauri::command]
pub async fn media_query(state: State<'_, AppState>, query: MediaQuery) -> ApiResult<MediaPage> {
    state.with_db(move |db| media::query(db, &query)).await
}

#[tauri::command]
pub async fn media_games(state: State<'_, AppState>) -> ApiResult<Vec<NamedItem>> {
    state.with_db(media::games).await
}

#[tauri::command]
pub async fn media_update(
    state: State<'_, AppState>,
    id: i64,
    update: MediaUpdate,
) -> ApiResult<MediaItem> {
    state.with_db(move |db| media::update(db, id, update)).await
}

/// Removes entries from the gallery only – the files stay where they are.
#[tauri::command]
pub async fn media_remove(state: State<'_, AppState>, ids: Vec<i64>) -> ApiResult<usize> {
    state.with_db(move |db| media::remove(db, &ids)).await
}

#[tauri::command]
pub async fn media_import(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> ApiResult<usize> {
    let scope = app.asset_protocol_scope();
    for p in &paths {
        let _ = scope.allow_file(p);
    }
    state
        .with_db(move |db| media::import_files(db, &paths))
        .await
}

#[tauri::command]
pub async fn media_scan(app: AppHandle) -> ApiResult<ScanReport> {
    tauri::async_runtime::spawn_blocking(move || background::scan_media(&app))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .ok_or_else(|| payload("busy", None, "gallery scan already running"))
}

#[tauri::command]
pub async fn media_thumbnail(state: State<'_, AppState>, id: i64) -> ApiResult<Option<String>> {
    let thumbs = state.paths.thumbs_dir.clone();
    state
        .with_db(move |db| media::thumbnail(db, &thumbs, id))
        .await
}

/// Opens the original file with its default program.
#[tauri::command]
pub async fn media_open(app: AppHandle, state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    let item = state.with_db(move |db| media::get(db, id)).await?;
    if !std::path::Path::new(&item.path).is_file() {
        return Err(payload("file_not_found", None, "media file missing"));
    }
    open_path(&app, &item.path)
}

/// Shows the original file in Explorer.
#[tauri::command]
pub async fn media_reveal(app: AppHandle, state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    let item = state.with_db(move |db| media::get(db, id)).await?;
    app.opener().reveal_item_in_dir(&item.path).map_err(|e| {
        log::error!("could not reveal file: {e}");
        payload("open_failed", None, e.to_string())
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedFolder {
    path: String,
    /// `xbox` (Game Bar), `nvidia`, `pictures`, `videos`
    kind: &'static str,
}

/// Common capture folders that exist on this PC.
#[tauri::command]
pub async fn media_suggested_dirs(app: AppHandle) -> ApiResult<Vec<SuggestedFolder>> {
    let p = app.path();
    let mut out = Vec::new();
    let mut add = |path: Option<PathBuf>, kind: &'static str| {
        if let Some(path) = path.filter(|d| d.is_dir()) {
            out.push(SuggestedFolder {
                path: path.to_string_lossy().into_owned(),
                kind,
            });
        }
    };
    let videos = p.video_dir().ok();
    let pictures = p.picture_dir().ok();
    add(videos.as_ref().map(|v| v.join("Captures")), "xbox");
    add(videos.as_ref().map(|v| v.join("NVIDIA")), "nvidia");
    add(pictures.as_ref().map(|v| v.join("Screenshots")), "pictures");
    add(videos.clone(), "videos");
    Ok(out)
}
