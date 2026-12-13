//! GAMEVAULT download manager (desktop side): a supervisor thread starts queued
//! downloads up to the chosen number at a time; each runs on its own thread and
//! can be paused or cancelled. Progress goes to the UI (`gv://download-progress`)
//! and to paired phones.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use gamevault_core::services::automation::Event as AutoEvent;
use gamevault_core::services::downloads::{
    self, Download, HttpSource, Limiter, Outcome, Progress, CANCEL, PAUSE, RUN,
};
use gamevault_core::Database;

use crate::background::settings_map;
use crate::state::{payload, ApiResult, AppState};

pub struct DlManager {
    running: Mutex<HashMap<i64, Arc<AtomicU8>>>,
    retries: Mutex<HashMap<i64, u32>>,
    limiter: Arc<Limiter>,
    wake: (Mutex<bool>, Condvar),
    source: HttpSource,
    last_progress: Mutex<HashMap<i64, Progress>>,
}

static MANAGER: OnceLock<Arc<DlManager>> = OnceLock::new();

pub fn manager() -> Option<&'static Arc<DlManager>> {
    MANAGER.get()
}

impl DlManager {
    fn wake(&self) {
        let (m, c) = &self.wake;
        *m.lock().unwrap_or_else(|p| p.into_inner()) = true;
        c.notify_all();
    }

    pub fn is_running(&self, id: i64) -> bool {
        self.running
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(&id)
    }

    pub fn active_count(&self) -> usize {
        self.running.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    fn signal(&self, id: i64, s: u8) -> bool {
        match self
            .running
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&id)
        {
            Some(f) => {
                f.store(s, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn progress_of(&self, id: i64) -> Option<Progress> {
        self.last_progress
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&id)
            .copied()
    }
}

fn int(m: &serde_json::Map<String, serde_json::Value>, k: &str, d: i64) -> i64 {
    m.get(k).and_then(|v| v.as_i64()).unwrap_or(d)
}

/// `Downloads\GAMEVAULT` unless the user chose another folder.
pub fn target_dir(app: &AppHandle, db: &Database) -> PathBuf {
    let m = settings_map(db);
    if let Some(d) = m
        .get("downloadDir")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return PathBuf::from(d);
    }
    app.path()
        .download_dir()
        .map(|d| d.join("GAMEVAULT"))
        .unwrap_or_else(|_| app.state::<AppState>().paths.data_dir.join("Downloads"))
}

pub fn start(app: &AppHandle) {
    let Some(db) = app.state::<AppState>().db.clone() else {
        return;
    };
    let _ = downloads::recover(&db);
    let mgr = Arc::new(DlManager {
        running: Mutex::new(HashMap::new()),
        retries: Mutex::new(HashMap::new()),
        limiter: Arc::new(Limiter::default()),
        wake: (Mutex::new(false), Condvar::new()),
        source: HttpSource::new(&app.package_info().version.to_string()),
        last_progress: Mutex::new(HashMap::new()),
    });
    if MANAGER.set(mgr.clone()).is_err() {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-downloads".into())
        .spawn(move || loop {
            {
                let (m, c) = &mgr.wake;
                let guard = m.lock().unwrap_or_else(|p| p.into_inner());
                let (mut g, _) = c
                    .wait_timeout_while(guard, Duration::from_secs(3), |w| !*w)
                    .unwrap_or_else(|p| p.into_inner());
                *g = false;
            }
            let s = settings_map(&db);
            let kbps = int(&s, "downloadLimitKbps", 0).max(0) as u64;
            mgr.limiter
                .bytes_per_sec
                .store(kbps * 1024, Ordering::Relaxed);
            let parallel = int(&s, "downloadParallel", 2).clamp(1, 5) as usize;
            let free = parallel.saturating_sub(mgr.active_count());
            if free == 0 {
                continue;
            }
            for id in downloads::next_queued(&db, free + mgr.active_count()).unwrap_or_default() {
                if mgr.active_count() >= parallel {
                    break;
                }
                if mgr.is_running(id) {
                    continue;
                }
                spawn_worker(&app, &db, &mgr, id);
            }
        });
}

fn spawn_worker(app: &AppHandle, db: &Arc<Database>, mgr: &Arc<DlManager>, id: i64) {
    let stop = Arc::new(AtomicU8::new(RUN));
    mgr.running
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(id, stop.clone());
    let (app, db, mgr) = (app.clone(), db.clone(), mgr.clone());
    let _ = std::thread::Builder::new().name(format!("gv-dl-{id}")).spawn(move || {
        changed(&app);
        let emit_app = app.clone();
        let mgr2 = mgr.clone();
        let last_remote = Mutex::new(Instant::now() - Duration::from_secs(5));
        let outcome = downloads::run(&db, id, &mgr.source, &stop, &mgr.limiter, &|p: Progress| {
            mgr2.last_progress.lock().unwrap_or_else(|x| x.into_inner()).insert(id, p);
            let _ = emit_app.emit("gv://download-progress", p);
            let mut l = last_remote.lock().unwrap_or_else(|x| x.into_inner());
            if l.elapsed() >= Duration::from_secs(1) {
                *l = Instant::now();
                crate::remote::broadcast("downloads", "view", &serde_json::json!({ "progress": p }));
            }
        });
        // Network trouble: try again twice, a little later.
        let retry = matches!(&outcome, Outcome::Failed(e) if matches!(e.as_str(), "connection_lost" | "timeout" | "network" | "connection_failed"))
            && {
                let mut r = mgr.retries.lock().unwrap_or_else(|p| p.into_inner());
                let n = r.entry(id).or_insert(0);
                *n += 1;
                *n <= 2
            };
        let _ = downloads::finish(&db, id, &outcome);
        mgr.running.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        mgr.last_progress.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        if retry {
            std::thread::sleep(Duration::from_secs(10));
            let _ = downloads::resume(&db, id);
        } else {
            mgr.retries.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            announce(&app, &db, id, &outcome);
        }
        changed(&app);
        mgr.wake();
    });
}

fn changed(app: &AppHandle) {
    let _ = app.emit("gv://downloads-changed", ());
    crate::remote::broadcast("downloads", "view", &serde_json::json!({ "changed": true }));
}

fn announce(app: &AppHandle, db: &Database, id: i64, outcome: &Outcome) {
    let Ok(d) = downloads::get(db, id) else {
        return;
    };
    let de = crate::shell::is_german(app);
    match outcome {
        Outcome::Done(_) => {
            let (t, b) = if de {
                ("Download fertig".to_string(), d.file_name.clone())
            } else {
                ("Download finished".to_string(), d.file_name.clone())
            };
            crate::shell::notify_as(app, "notifyDownloads", "downloadDone", &t, &b);
            crate::automation_engine::emit(AutoEvent::DownloadDone(d.file_name.clone()));
        }
        Outcome::Failed(e) => {
            let (t, b) = if de {
                (
                    "Download fehlgeschlagen".to_string(),
                    format!("{} ({e})", d.file_name),
                )
            } else {
                (
                    "Download failed".to_string(),
                    format!("{} ({e})", d.file_name),
                )
            };
            crate::shell::notify_as(app, "notifyDownloads", "downloadFailed", &t, &b);
            crate::automation_engine::emit(AutoEvent::DownloadFailed(d.file_name.clone()));
        }
        _ => {}
    }
}

// ----- Actions (used by the UI, automations and phones) -----------------------------------

pub fn add(
    app: &AppHandle,
    url: &str,
    name: Option<&str>,
) -> Result<i64, gamevault_core::ErrorPayload> {
    let db = app.state::<AppState>().db()?;
    let dir = target_dir(app, &db);
    let id =
        downloads::add(&db, url, &dir, name).map_err(|e| gamevault_core::ErrorPayload::from(&e))?;
    changed(app);
    if let Some(m) = manager() {
        m.wake();
    }
    Ok(id)
}

pub fn pause(app: &AppHandle, id: i64) -> Result<(), gamevault_core::ErrorPayload> {
    let db = app.state::<AppState>().db()?;
    let signalled = manager().map(|m| m.signal(id, PAUSE)).unwrap_or(false);
    if !signalled {
        downloads::pause_queued(&db, id).map_err(|e| gamevault_core::ErrorPayload::from(&e))?;
    }
    changed(app);
    Ok(())
}

pub fn resume(app: &AppHandle, id: i64) -> Result<(), gamevault_core::ErrorPayload> {
    let db = app.state::<AppState>().db()?;
    downloads::resume(&db, id).map_err(|e| gamevault_core::ErrorPayload::from(&e))?;
    if let Some(m) = manager() {
        m.retries
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id);
        m.wake();
    }
    changed(app);
    Ok(())
}

pub fn cancel(app: &AppHandle, id: i64) -> Result<(), gamevault_core::ErrorPayload> {
    let db = app.state::<AppState>().db()?;
    let signalled = manager().map(|m| m.signal(id, CANCEL)).unwrap_or(false);
    if !signalled {
        downloads::cancel_idle(&db, id).map_err(|e| gamevault_core::ErrorPayload::from(&e))?;
    }
    changed(app);
    Ok(())
}

/// Pauses everything that is running or waiting. Returns how many.
pub fn pause_all(app: &AppHandle) -> usize {
    let Ok(db) = app.state::<AppState>().db() else {
        return 0;
    };
    let list = downloads::list(&db).unwrap_or_default();
    let mut n = 0;
    for d in list
        .iter()
        .filter(|d| d.status == "downloading" || d.status == "queued")
    {
        if pause(app, d.id).is_ok() {
            n += 1;
        }
    }
    n
}

/// Continues everything that is paused. Returns how many.
pub fn resume_all(app: &AppHandle) -> usize {
    let Ok(db) = app.state::<AppState>().db() else {
        return 0;
    };
    let list = downloads::list(&db).unwrap_or_default();
    let mut n = 0;
    for d in list.iter().filter(|d| d.status == "paused") {
        if resume(app, d.id).is_ok() {
            n += 1;
        }
    }
    n
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DownloadView {
    #[serde(flatten)]
    pub d: Download,
    pub speed: u64,
    pub live_done: Option<u64>,
}

pub fn list_view(db: &Database) -> Vec<DownloadView> {
    let m = manager();
    downloads::list(db)
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            let p = m.and_then(|m| m.progress_of(d.id));
            DownloadView {
                speed: p.map(|p| p.speed).unwrap_or(0),
                live_done: p.map(|p| p.done),
                d,
            }
        })
        .collect()
}

pub fn any_running() -> bool {
    manager().map(|m| m.active_count() > 0).unwrap_or(false)
}

// ----- Commands ---------------------------------------------------------------------

#[tauri::command]
pub async fn downloads_list(state: State<'_, AppState>) -> ApiResult<Vec<DownloadView>> {
    let db = state.db()?;
    Ok(tauri::async_runtime::spawn_blocking(move || list_view(&db))
        .await
        .unwrap_or_default())
}

#[tauri::command]
pub async fn downloads_add(app: AppHandle, url: String, name: Option<String>) -> ApiResult<i64> {
    tauri::async_runtime::spawn_blocking(move || add(&app, &url, name.as_deref()))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
}

#[tauri::command]
pub fn downloads_pause(app: AppHandle, id: i64) -> ApiResult<()> {
    pause(&app, id)
}

#[tauri::command]
pub fn downloads_resume(app: AppHandle, id: i64) -> ApiResult<()> {
    resume(&app, id)
}

#[tauri::command]
pub fn downloads_cancel(app: AppHandle, id: i64) -> ApiResult<()> {
    cancel(&app, id)
}

#[tauri::command]
pub fn downloads_pause_all(app: AppHandle) -> usize {
    pause_all(&app)
}

#[tauri::command]
pub fn downloads_resume_all(app: AppHandle) -> usize {
    resume_all(&app)
}

#[tauri::command]
pub async fn downloads_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> ApiResult<()> {
    state.with_db(move |db| downloads::remove(db, id)).await?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn downloads_clear(app: AppHandle, state: State<'_, AppState>) -> ApiResult<usize> {
    let n = state.with_db(downloads::clear_finished).await?;
    changed(&app);
    Ok(n)
}

/// Shows the file (or its folder) in Explorer – never opens or runs the file.
#[tauri::command]
pub async fn downloads_reveal(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> ApiResult<()> {
    let d = state.with_db(move |db| downloads::get(db, id)).await?;
    let path = d.path();
    let r = if path.exists() {
        app.opener().reveal_item_in_dir(&path)
    } else {
        app.opener().open_path(d.target_dir.clone(), None::<&str>)
    };
    r.map_err(|e| payload("open_failed", None, e.to_string()))
}

#[tauri::command]
pub async fn downloads_folder(app: AppHandle, state: State<'_, AppState>) -> ApiResult<String> {
    let db = state.db()?;
    Ok(target_dir(&app, &db).to_string_lossy().into_owned())
}
