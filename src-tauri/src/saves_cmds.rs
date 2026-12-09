//! Commands for save-game backups and mods (Phase 7).

use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use gamevault_core::integrations::steam;
use gamevault_core::services::library;
use gamevault_core::services::saves_mods::{
    self as sm, FolderKind, GameFolder, GameWithFolders, ModEntry, SaveBackup,
};
use gamevault_core::Database;

use crate::background::{flag, settings_map};
use crate::commands::open_path;
use crate::state::{payload, ApiResult, AppState};

fn gamevault_docs(state: &AppState) -> PathBuf {
    state
        .paths
        .default_backup_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.data_dir.clone())
}

pub fn saves_root(state: &AppState) -> PathBuf {
    gamevault_docs(state).join("Spielstände")
}

fn removed_mods_root(state: &AppState) -> PathBuf {
    gamevault_docs(state).join("Entfernte Mods")
}

fn game_running(state: &AppState, game_id: i64) -> bool {
    state
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .iter()
        .any(|r| r.game_id == game_id)
}

#[tauri::command]
pub async fn folders_overview(state: State<'_, AppState>) -> ApiResult<Vec<GameWithFolders>> {
    state.with_db(sm::games_with_folders).await
}

#[tauri::command]
pub async fn folders_list(
    state: State<'_, AppState>,
    game_id: i64,
    kind: FolderKind,
) -> ApiResult<Vec<GameFolder>> {
    state
        .with_db(move |db| sm::folders(db, game_id, kind))
        .await
}

#[tauri::command]
pub async fn folder_add(
    state: State<'_, AppState>,
    game_id: i64,
    kind: FolderKind,
    path: String,
    pattern: Option<String>,
    label: Option<String>,
) -> ApiResult<GameFolder> {
    state
        .with_db(move |db| {
            sm::add_folder(
                db,
                game_id,
                kind,
                &path,
                pattern.as_deref(),
                label.as_deref(),
            )
        })
        .await
}

/// Looks for mod loaders and mod folders in the install folders (one game or all).
#[tauri::command]
pub async fn mods_detect<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    game_id: Option<i64>,
) -> ApiResult<Vec<gamevault_core::services::mod_detect::GameModSuggestions>> {
    let p = app.path();
    let documents = p
        .document_dir()
        .or_else(|_| p.home_dir().map(|h| h.join("Documents")))
        .unwrap_or_default();
    let local = p.local_data_dir().unwrap_or_default();
    state
        .with_db(move |db| {
            gamevault_core::services::mod_detect::detect(db, game_id, &documents, &local)
        })
        .await
}

#[tauri::command]
pub async fn folder_remove(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    state.with_db(move |db| sm::remove_folder(db, id)).await
}

/// Opens a registered save or mod folder in Explorer (only folders, never files).
#[tauri::command]
pub async fn folder_open(app: AppHandle, state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    let path: String = state
        .with_db(move |db| {
            db.conn()?
                .query_row("SELECT path FROM game_folders WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .map_err(|_| gamevault_core::CoreError::not_found("folder", id))
        })
        .await?;
    if !std::path::Path::new(&path).is_dir() {
        return Err(payload(
            "validation",
            Some("folder_missing"),
            "folder missing",
        ));
    }
    open_path(&app, &path)
}

/// Typical save locations whose folder name matches the game.
#[tauri::command]
pub async fn save_suggestions<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<Vec<String>> {
    let p = app.path();
    let mut roots: Vec<PathBuf> = Vec::new();
    // `dedup` below: Documents may be found twice (known folder + home fallback).
    if let Ok(docs) = p.document_dir() {
        roots.push(docs.join("My Games"));
        roots.push(docs.clone());
    }
    if let Ok(home) = p.home_dir() {
        roots.push(home.join("Documents"));
        roots.push(home.join("Saved Games"));
        roots.push(home.join("AppData").join("LocalLow"));
    }
    for d in [p.config_dir(), p.local_data_dir()].into_iter().flatten() {
        roots.push(d);
    }
    roots.dedup();
    let steam_root = steam::find_steam_root(&steam::steam_root_candidates());
    state
        .with_db(move |db| {
            let game = library::get_game(db, game_id)?;
            let mut cloud = Vec::new();
            if let (Some(root), Some(app_id)) = (steam_root, game.platform_game_id.clone()) {
                if game.summary.platform_id == "steam" {
                    for u in steam::read_users(&root) {
                        cloud.push(
                            root.join("userdata")
                                .join(u.account_id.to_string())
                                .join(&app_id)
                                .join("remote"),
                        );
                    }
                }
            }
            Ok(sm::suggest_save_folders(
                &roots,
                &game.summary.title,
                &cloud,
            ))
        })
        .await
}

#[tauri::command]
pub async fn saves_overview(state: State<'_, AppState>) -> ApiResult<Vec<sm::SaveGameOverview>> {
    let root = saves_root(&state);
    state.with_db(move |db| sm::save_overview(db, &root)).await
}

#[tauri::command]
pub async fn save_backups_list(
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<Vec<SaveBackup>> {
    let root = saves_root(&state);
    state
        .with_db(move |db| sm::list_save_backups(db, &root, game_id))
        .await
}

#[tauri::command]
pub async fn save_backup_create(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<SaveBackup> {
    let root = saves_root(&state);
    let b = state
        .with_db(move |db| sm::create_save_backup(db, &root, game_id, "manual"))
        .await?;
    let _ = app.emit("gv://saves-changed", game_id);
    Ok(b)
}

#[tauri::command]
pub async fn save_backup_restore(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
    file_name: String,
) -> ApiResult<usize> {
    if game_running(&state, game_id) {
        return Err(payload(
            "validation",
            Some("game_running"),
            "close the game first",
        ));
    }
    let root = saves_root(&state);
    let n = state
        .with_db(move |db| sm::restore_save_backup(db, &root, game_id, &file_name))
        .await?;
    let _ = app.emit("gv://saves-changed", game_id);
    Ok(n)
}

#[tauri::command]
pub async fn save_backup_delete(
    state: State<'_, AppState>,
    game_id: i64,
    file_name: String,
) -> ApiResult<()> {
    let root = saves_root(&state);
    state
        .with_db(move |db| sm::delete_save_backup(db, &root, game_id, &file_name))
        .await
}

#[tauri::command]
pub async fn save_backups_open(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<()> {
    let root = saves_root(&state);
    let dir = state
        .with_db(move |db| {
            let title = library::get_game(db, game_id)?.summary.title;
            let dir = sm::game_backup_dir(&root, game_id, &title);
            std::fs::create_dir_all(&dir)?;
            Ok(dir)
        })
        .await?;
    open_path(&app, &dir.to_string_lossy())
}

#[tauri::command]
pub async fn mods_list(state: State<'_, AppState>, game_id: i64) -> ApiResult<Vec<ModEntry>> {
    state.with_db(move |db| sm::list_mods(db, game_id)).await
}

#[tauri::command]
pub async fn mod_set_enabled(
    state: State<'_, AppState>,
    game_id: i64,
    folder_id: i64,
    name: String,
    enabled: bool,
) -> ApiResult<()> {
    if game_running(&state, game_id) {
        return Err(payload(
            "validation",
            Some("game_running"),
            "close the game first",
        ));
    }
    state
        .with_db(move |db| sm::set_mod_enabled(db, game_id, folder_id, &name, enabled))
        .await
}

#[tauri::command]
pub async fn mods_install(
    state: State<'_, AppState>,
    game_id: i64,
    folder_id: i64,
    sources: Vec<String>,
) -> ApiResult<usize> {
    state
        .with_db(move |db| sm::install_mods(db, game_id, folder_id, &sources))
        .await
}

#[tauri::command]
pub async fn mod_remove(
    state: State<'_, AppState>,
    game_id: i64,
    folder_id: i64,
    name: String,
) -> ApiResult<String> {
    if game_running(&state, game_id) {
        return Err(payload(
            "validation",
            Some("game_running"),
            "close the game first",
        ));
    }
    let root = removed_mods_root(&state);
    state
        .with_db(move |db| sm::remove_mod(db, game_id, folder_id, &name, &root))
        .await
}

#[tauri::command]
pub async fn mod_notes(
    state: State<'_, AppState>,
    game_id: i64,
    name: String,
    notes: Option<String>,
) -> ApiResult<()> {
    state
        .with_db(move |db| sm::set_mod_notes(db, game_id, &name, notes.as_deref()))
        .await
}

/// Automatic save backup after a play session (if the game has save folders).
pub fn auto_save_backup(app: &AppHandle, game_id: i64) {
    let state = app.state::<AppState>();
    let Some(db): Option<std::sync::Arc<Database>> = state.db.clone() else {
        return;
    };
    let m = settings_map(&db);
    if !flag(&m, "saveBackupAuto") {
        return;
    }
    if sm::folders(&db, game_id, FolderKind::Saves)
        .map(|f| f.iter().all(|x| !x.exists))
        .unwrap_or(true)
    {
        return;
    }
    let keep = m
        .get("saveBackupKeep")
        .and_then(|v| v.as_u64())
        .unwrap_or(10) as usize;
    let root = saves_root(&state);
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-save-backup".into())
        .spawn(move || {
            // Give the game a moment to finish writing its save files.
            std::thread::sleep(std::time::Duration::from_secs(20));
            match sm::create_save_backup(&db, &root, game_id, "auto") {
                Ok(b) => {
                    log::info!("save backup created ({} files)", b.files);
                    let _ = sm::prune_auto(&db, &root, game_id, keep.max(1));
                    let _ = app.emit("gv://saves-changed", game_id);
                }
                Err(e) => log::warn!("automatic save backup failed: {e}"),
            }
        });
}
