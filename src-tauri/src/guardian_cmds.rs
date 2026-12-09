//! Commands for GAMEVAULT Guardian (Phase 11). Scans run on their own thread,
//! report progress as `gv://guardian` events and can be cancelled.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use gamevault_core::services::guardian::{
    self, Diff, GuardianApp, GuardianEvent, PendingChange, ScanMode, ScanOutcome, Snapshot,
    Suggestion,
};
use gamevault_core::services::launch;

use crate::background::{flag, settings_map};
use crate::state::{payload, ApiResult, AppState};

/// `Documents\GAMEVAULT\Guardian` – copies of configuration files from snapshots.
pub fn backup_dir(state: &AppState) -> PathBuf {
    state
        .paths
        .default_backup_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.data_dir.clone())
        .join("Guardian")
}

#[tauri::command]
pub async fn guardian_list(state: State<'_, AppState>) -> ApiResult<Vec<GuardianApp>> {
    state.with_db(guardian::list).await
}

#[tauri::command]
pub async fn guardian_suggestions(state: State<'_, AppState>) -> ApiResult<Vec<Suggestion>> {
    state.with_db(guardian::suggestions).await
}

/// Registers a folder and creates its inventory right away (in the background).
#[tauri::command]
pub async fn guardian_register(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    path: String,
    game_id: Option<i64>,
) -> ApiResult<i64> {
    let p = path.clone();
    let version = tauri::async_runtime::spawn_blocking(move || {
        guardian::folder_version(std::path::Path::new(&p))
    })
    .await
    .unwrap_or(None);
    let id = state
        .with_db(move |db| guardian::register(db, &name, &path, game_id, version))
        .await?;
    start_job(&app, Job::Baseline(id));
    Ok(id)
}

#[tauri::command]
pub async fn guardian_unregister(state: State<'_, AppState>, app_id: i64) -> ApiResult<()> {
    state
        .with_db(move |db| guardian::unregister(db, app_id))
        .await
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ScanKind {
    /// All applications, size/time check.
    Quick,
    /// One application, every file hashed.
    Deep,
    /// All applications, every file hashed.
    Full,
}

#[derive(Debug, Clone)]
pub enum Job {
    Baseline(i64),
    Scan(Option<i64>, ScanKind),
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    app_id: i64,
    app_name: String,
    index: usize,
    count: usize,
    done: usize,
    total: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Done {
    outcomes: Vec<ScanOutcome>,
    cancelled: bool,
}

/// Runs a Guardian job in the background. Returns false if one is running already.
pub fn start_job(app: &AppHandle, job: Job) -> bool {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else {
        return false;
    };
    let Some(guard) = state.jobs.guardian.try_start() else {
        return false;
    };
    let cancel = state.jobs.guardian.cancel.clone();
    let app = app.clone();
    std::thread::Builder::new()
        .name("gv-guardian".into())
        .spawn(move || {
            let _guard = guard;
            let apps = guardian::list(&db).unwrap_or_default();
            let targets: Vec<(GuardianApp, Option<ScanMode>)> = match &job {
                Job::Baseline(id) => apps
                    .into_iter()
                    .filter(|a| a.id == *id)
                    .map(|a| (a, None))
                    .collect(),
                Job::Scan(id, kind) => apps
                    .into_iter()
                    .filter(|a| id.map(|i| i == a.id).unwrap_or(true))
                    .map(|a| {
                        let mode = match kind {
                            ScanKind::Quick => ScanMode::Quick,
                            ScanKind::Deep | ScanKind::Full => ScanMode::Deep,
                        };
                        (a, Some(mode))
                    })
                    .collect(),
            };
            let count = targets.len();
            let mut outcomes = Vec::new();
            for (index, (a, mode)) in targets.into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let emit = |done: usize, total: usize| {
                    let _ = app.emit(
                        "gv://guardian",
                        Progress {
                            app_id: a.id,
                            app_name: a.name.clone(),
                            index,
                            count,
                            done,
                            total,
                        },
                    );
                };
                let r = match mode {
                    None => guardian::baseline(&db, a.id, &cancel, &emit),
                    Some(m) => guardian::scan(&db, a.id, m, &cancel, &emit),
                };
                match r {
                    Ok(o) => outcomes.push(o),
                    Err(e) => log::warn!("guardian {}: {e}", a.name),
                }
            }
            let cancelled = cancel.load(Ordering::Relaxed);
            let problems: Vec<&ScanOutcome> = outcomes
                .iter()
                .filter(|o| o.verdict == "suspicious" || o.verdict == "missing")
                .collect();
            if !problems.is_empty() && flag(&settings_map(&db), "notifyGuardian") {
                crate::shell::notify_guardian(&app, problems.len());
            }
            let _ = app.emit(
                "gv://guardian-done",
                Done {
                    outcomes,
                    cancelled,
                },
            );
        })
        .is_ok()
}

#[tauri::command]
pub fn guardian_scan(app: AppHandle, app_id: Option<i64>, kind: ScanKind) -> ApiResult<()> {
    if kind == ScanKind::Deep && app_id.is_none() {
        return Err(payload(
            "validation",
            Some("app_required"),
            "deep scan needs an application",
        ));
    }
    if start_job(&app, Job::Scan(app_id, kind)) {
        Ok(())
    } else {
        Err(payload("busy", None, "guardian job running"))
    }
}

#[tauri::command]
pub fn guardian_rebuild(app: AppHandle, app_id: i64) -> ApiResult<()> {
    if start_job(&app, Job::Baseline(app_id)) {
        Ok(())
    } else {
        Err(payload("busy", None, "guardian job running"))
    }
}

#[tauri::command]
pub fn guardian_cancel(state: State<'_, AppState>) {
    state.jobs.guardian.cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn guardian_running(state: State<'_, AppState>) -> bool {
    state.jobs.guardian.is_running()
}

#[tauri::command]
pub async fn guardian_pending(
    state: State<'_, AppState>,
    app_id: i64,
) -> ApiResult<Vec<PendingChange>> {
    state
        .with_db(move |db| guardian::pending(db, app_id, 500))
        .await
}

#[tauri::command]
pub async fn guardian_accept(state: State<'_, AppState>, app_id: i64) -> ApiResult<usize> {
    state.with_db(move |db| guardian::accept(db, app_id)).await
}

#[tauri::command]
pub async fn guardian_events(
    state: State<'_, AppState>,
    app_id: Option<i64>,
) -> ApiResult<Vec<GuardianEvent>> {
    state
        .with_db(move |db| guardian::events(db, app_id, 100))
        .await
}

#[tauri::command]
pub async fn guardian_snapshots(
    state: State<'_, AppState>,
    app_id: i64,
) -> ApiResult<Vec<Snapshot>> {
    state
        .with_db(move |db| guardian::snapshots(db, app_id))
        .await
}

#[tauri::command]
pub async fn guardian_snapshot_create(
    state: State<'_, AppState>,
    app_id: i64,
    label: Option<String>,
    backup: bool,
) -> ApiResult<Snapshot> {
    let dir = backup.then(|| backup_dir(&state));
    state
        .with_db(move |db| guardian::create_snapshot(db, app_id, label.as_deref(), dir.as_deref()))
        .await
}

#[tauri::command]
pub async fn guardian_snapshot_delete(
    state: State<'_, AppState>,
    snapshot_id: i64,
) -> ApiResult<()> {
    let dir = backup_dir(&state);
    state
        .with_db(move |db| guardian::delete_snapshot(db, snapshot_id, Some(&dir)))
        .await
}

/// Differences between two snapshots (`null` = current known-good state).
#[tauri::command]
pub async fn guardian_compare(
    state: State<'_, AppState>,
    app_id: i64,
    from: Option<i64>,
    to: Option<i64>,
) -> ApiResult<Diff> {
    state
        .with_db(move |db| guardian::compare(db, app_id, from, to))
        .await
}

#[tauri::command]
pub async fn guardian_backed_up(
    state: State<'_, AppState>,
    snapshot_id: i64,
) -> ApiResult<Vec<String>> {
    state
        .with_db(move |db| guardian::backed_up_files(db, snapshot_id))
        .await
}

/// Puts one backed-up file back (the UI asks for confirmation first).
#[tauri::command]
pub async fn guardian_restore(
    state: State<'_, AppState>,
    snapshot_id: i64,
    rel_path: String,
) -> ApiResult<()> {
    let dir = backup_dir(&state);
    state
        .with_db(move |db| guardian::restore_file(db, snapshot_id, &rel_path, &dir))
        .await
}

/// Starts the official repair of the launcher (the UI asks for confirmation first).
/// Returns the method: `steam`, `epic` or `none`.
#[tauri::command]
pub async fn guardian_repair(state: State<'_, AppState>, app_id: i64) -> ApiResult<String> {
    let a = state.with_db(move |db| guardian::get(db, app_id)).await?;
    let (method, uri) = match (a.platform_id.as_deref(), a.platform_game_id.as_deref()) {
        (Some("steam"), Some(id)) if id.chars().all(|c| c.is_ascii_digit()) => {
            ("steam", format!("steam://validate/{id}"))
        }
        // The Epic launcher has no public link for "Verify"; it opens on the library.
        (Some("epic"), _) => ("epic", "com.epicgames.launcher://store/library".to_string()),
        _ => return Ok("none".into()),
    };
    launch::system_open_uri(&uri).map_err(|e| payload("open_failed", None, e.to_string()))?;
    let m = method.to_string();
    state
        .with_db(move |db| {
            guardian::record_event(
                db,
                app_id,
                "repair",
                "info",
                (0, 0, 0),
                &serde_json::json!({ "method": m }),
            )
        })
        .await?;
    Ok(method.into())
}
