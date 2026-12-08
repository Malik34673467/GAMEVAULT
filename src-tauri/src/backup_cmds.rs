//! Commands for vault backups. They also work when the database could not be
//! opened, so a broken install can always be restored.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, State};

use gamevault_core::services::backup::{self, BackupInfo, BackupKind, RestoreOutcome};

use crate::background::{self, settings_map};
use crate::commands::open_path;
use crate::state::{payload, to_payload, ApiResult, AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOverview {
    dir: String,
    default_dir: String,
    backups: Vec<BackupInfo>,
    /// Result of a restore that ran at this start (shown once).
    last_restore: Option<RestoreOutcome>,
}

fn current_dir(state: &AppState) -> std::path::PathBuf {
    match &state.db {
        Some(db) => background::backup_dir(state, &settings_map(db)),
        None => background::known_backup_dirs(state)
            .into_iter()
            .rev()
            .find(|d| d.is_dir())
            .unwrap_or_else(|| state.paths.default_backup_dir.clone()),
    }
}

#[tauri::command]
pub async fn backups_overview(state: State<'_, AppState>) -> ApiResult<BackupOverview> {
    let dir = current_dir(&state);
    let mut dirs = background::known_backup_dirs(&state);
    if !dirs.contains(&dir) {
        dirs.push(dir.clone());
    }
    let mut backups: Vec<BackupInfo> = tauri::async_runtime::spawn_blocking(move || {
        dirs.iter().flat_map(|d| backup::list(d)).collect()
    })
    .await
    .unwrap_or_default();
    backups.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    backups.dedup_by(|a, b| a.path == b.path);
    Ok(BackupOverview {
        dir: dir.to_string_lossy().into_owned(),
        default_dir: state
            .paths
            .default_backup_dir
            .to_string_lossy()
            .into_owned(),
        backups,
        last_restore: state
            .restore_outcome
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take(),
    })
}

#[tauri::command]
pub async fn backup_create(app: AppHandle, state: State<'_, AppState>) -> ApiResult<BackupInfo> {
    let db = state.db()?;
    let dir = current_dir(&state);
    let target = dir.clone();
    let info = tauri::async_runtime::spawn_blocking(move || {
        backup::create(&db, &target, BackupKind::Manual)
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?
    .map_err(|e| {
        let mut p = to_payload(e);
        p.reason.get_or_insert_with(|| "backup_failed".into());
        p
    })?;
    background::remember_backup_dir(&state, &dir);
    let _ = app.emit("gv://backups-changed", ());
    Ok(info)
}

fn find(state: &AppState, file_name: &str) -> ApiResult<std::path::PathBuf> {
    let mut dirs = background::known_backup_dirs(state);
    dirs.push(current_dir(state));
    dirs.iter()
        .find_map(|d| backup::resolve(d, file_name).ok())
        .ok_or_else(|| payload("not_found", None, "backup not found"))
}

#[tauri::command]
pub async fn backup_delete<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    file_name: String,
) -> ApiResult<()> {
    let path = find(&state, &file_name)?;
    std::fs::remove_file(&path).map_err(|e| payload("io", None, e.to_string()))?;
    let _ = app.emit("gv://backups-changed", ());
    Ok(())
}

/// Schedules the restore and restarts GAMEVAULT. The current state is saved
/// as a "pre-restore" backup first.
#[tauri::command]
pub async fn backup_restore(
    app: AppHandle,
    state: State<'_, AppState>,
    file_name: String,
) -> ApiResult<()> {
    let path = find(&state, &file_name)?;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| current_dir(&state));
    let data = state.paths.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || backup::request_restore(&data, &path, &dir))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .map_err(to_payload)?;
    log::info!("restore of {file_name} scheduled – restarting");
    crate::background::stop_tracking(&app);
    app.restart();
}

#[tauri::command]
pub async fn backup_open_folder(app: AppHandle, state: State<'_, AppState>) -> ApiResult<()> {
    let dir = current_dir(&state);
    std::fs::create_dir_all(&dir).map_err(|e| payload("io", None, e.to_string()))?;
    open_path(&app, &dir.to_string_lossy())
}
