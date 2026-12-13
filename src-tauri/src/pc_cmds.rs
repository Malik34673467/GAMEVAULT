//! Commands for the "PC" section: Hardware Center and Storage Manager (Phase 10).
//!
//! Live hardware values are only measured while the Hardware page asks for them
//! (or while the optional history is switched on). Scans run on their own thread,
//! report progress as events and can be cancelled.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use gamevault_core::services::hardware::{
    self, HistoryPoint, HwSnapshot, SessionWithHardware, SystemInfo,
};
use gamevault_core::services::storage::{
    self, CleanupGroup, CleanupReport, Drive, GameStorage, ScanContext, StorageAlert,
};
use gamevault_core::Database;

use crate::background::{flag, settings_map};
use crate::state::{payload, ApiResult, AppState};

fn int(m: &serde_json::Map<String, serde_json::Value>, key: &str, default: i64) -> i64 {
    m.get(key).and_then(|v| v.as_i64()).unwrap_or(default)
}

/// Local calendar day (from SQLite, so no extra date library is needed).
fn today(db: &Database) -> String {
    db.conn()
        .ok()
        .and_then(|c| {
            c.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
                .ok()
        })
        .unwrap_or_default()
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn with_monitor<T>(f: impl FnOnce(&mut hardware::HwMonitor) -> T) -> ApiResult<T> {
    let mut guard = hardware::shared().lock().unwrap_or_else(|p| p.into_inner());
    match guard.as_mut() {
        Some(m) => Ok(f(m)),
        None => Err(payload(
            "hardware_unavailable",
            None,
            "system information not available",
        )),
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
}

// ----- Hardware -----------------------------------------------------------------------

#[tauri::command]
pub async fn hw_info() -> ApiResult<SystemInfo> {
    blocking(|| with_monitor(|m| m.info())).await
}

#[tauri::command]
pub async fn hw_sample() -> ApiResult<HwSnapshot> {
    blocking(|| with_monitor(|m| m.sample())).await
}

/// Stored history: `range` is one of 30m, 1h, 24h, 7d.
#[tauri::command]
pub async fn hw_history(state: State<'_, AppState>, range: String) -> ApiResult<Vec<HistoryPoint>> {
    let secs = match range.as_str() {
        "30m" => 1_800,
        "1h" => 3_600,
        "24h" => 86_400,
        "7d" => 604_800,
        _ => return Err(payload("validation", Some("invalid_range"), range)),
    };
    let to = unix_now();
    state
        .with_db(move |db| hardware::history(db, to - secs, to, 240))
        .await
}

#[tauri::command]
pub async fn hw_sessions(state: State<'_, AppState>) -> ApiResult<Vec<SessionWithHardware>> {
    state.with_db(|db| hardware::recent_sessions(db, 20)).await
}

#[tauri::command]
pub async fn hw_history_clear(state: State<'_, AppState>) -> ApiResult<()> {
    state
        .with_db(|db| {
            db.conn()?.execute("DELETE FROM hw_samples", [])?;
            Ok(())
        })
        .await
}

// ----- Storage ------------------------------------------------------------------------

#[tauri::command]
pub async fn storage_drives() -> ApiResult<Vec<Drive>> {
    blocking(|| Ok(storage::drives())).await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanProgress {
    files: u64,
    bytes: u64,
    current: String,
}

fn scan_context(app: &AppHandle, db: &Database) -> ScanContext {
    let game_dirs = db
        .conn()
        .ok()
        .and_then(|c| {
            let mut s = c
                .prepare("SELECT install_path FROM installations WHERE install_path IS NOT NULL AND install_path <> ''")
                .ok()?;
            let rows = s.query_map([], |r| r.get::<_, String>(0)).ok()?;
            Some(rows.flatten().collect::<Vec<_>>())
        })
        .unwrap_or_default();
    let mut temp_dirs = vec![std::env::temp_dir().to_string_lossy().into_owned()];
    if let Ok(win) = std::env::var("SystemRoot") {
        temp_dirs.push(format!("{win}\\Temp"));
    }
    ScanContext {
        game_dirs,
        download_dirs: app
            .path()
            .download_dir()
            .map(|d| vec![d.to_string_lossy().into_owned()])
            .unwrap_or_default(),
        temp_dirs,
    }
}

/// Starts a folder analysis in the background. Progress: `gv://storage-scan`,
/// result: `gv://storage-scan-done` (or `gv://storage-scan-failed`).
#[tauri::command]
pub fn storage_scan_start(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> ApiResult<()> {
    let root = PathBuf::from(path.trim());
    if path.trim().is_empty() || !root.is_absolute() || !root.is_dir() {
        return Err(payload("validation", Some("folder_missing"), path));
    }
    let db = state.db()?;
    let Some(guard) = state.jobs.storage_scan.try_start() else {
        return Err(payload("busy", None, "scan already running"));
    };
    let cancel = state.jobs.storage_scan.cancel.clone();
    let app2 = app.clone();
    std::thread::Builder::new()
        .name("gv-storage-scan".into())
        .spawn(move || {
            let _guard = guard;
            let ctx = scan_context(&app2, &db);
            let res = storage::scan(&root, &ctx, &cancel, &|files, bytes, current| {
                let _ = app2.emit(
                    "gv://storage-scan",
                    ScanProgress {
                        files,
                        bytes,
                        current: current.to_string(),
                    },
                );
            });
            match res {
                Ok(r) => {
                    let _ = app2.emit("gv://storage-scan-done", r);
                }
                Err(e) => {
                    log::warn!("storage scan failed: {e}");
                    let _ = app2.emit("gv://storage-scan-failed", e.to_string());
                }
            }
        })
        .map_err(|e| payload("internal", None, e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub fn storage_scan_cancel(state: State<'_, AppState>) {
    state
        .jobs
        .storage_scan
        .cancel
        .store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn storage_scan_running(state: State<'_, AppState>) -> bool {
    state.jobs.storage_scan.is_running()
}

#[tauri::command]
pub async fn storage_games(state: State<'_, AppState>) -> ApiResult<Vec<GameStorage>> {
    state
        .with_db(|db| storage::game_storage(db, &storage::drives()))
        .await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MeasureProgress {
    done: usize,
    total: usize,
    finished: bool,
}

/// Measures install folders (all installed games, or one). Progress: `gv://game-sizes`.
#[tauri::command]
pub fn storage_measure_games(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: Option<i64>,
) -> ApiResult<()> {
    let db = state.db()?;
    let Some(guard) = state.jobs.game_sizes.try_start() else {
        return Err(payload("busy", None, "measurement already running"));
    };
    let cancel = state.jobs.game_sizes.cancel.clone();
    std::thread::Builder::new()
        .name("gv-game-sizes".into())
        .spawn(move || {
            let _guard = guard;
            let r = storage::measure_games(&db, game_id, &cancel, &|done, total| {
                let _ = app.emit(
                    "gv://game-sizes",
                    MeasureProgress {
                        done,
                        total,
                        finished: false,
                    },
                );
            });
            if let Err(e) = r {
                log::warn!("game size measurement failed: {e}");
            }
            let _ = app.emit(
                "gv://game-sizes",
                MeasureProgress {
                    done: 0,
                    total: 0,
                    finished: true,
                },
            );
        })
        .map_err(|e| payload("internal", None, e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub fn storage_measure_cancel(state: State<'_, AppState>) {
    state.jobs.game_sizes.cancel.store(true, Ordering::Relaxed);
}

/// The only folders cleanup may touch (computed here, never taken from the UI).
fn cleanup_roots(state: &AppState) -> Vec<(&'static str, PathBuf, u64)> {
    vec![
        // User temp folder: only entries untouched for 24 hours.
        ("temp", std::env::temp_dir(), 86_400),
        // GAMEVAULT's own preview pictures – they are recreated when needed.
        ("thumbs", state.paths.thumbs_dir.clone(), 0),
    ]
}

/// What cleanup would move to the Recycle Bin – shown to the user first.
#[tauri::command]
pub async fn storage_cleanup_preview(state: State<'_, AppState>) -> ApiResult<Vec<CleanupGroup>> {
    let roots = cleanup_roots(&state);
    blocking(move || {
        Ok(roots
            .iter()
            .filter(|(_, p, _)| p.is_dir())
            .map(|(id, p, age)| storage::cleanup_candidates(id, p, *age))
            .collect())
    })
    .await
}

/// Moves the entries the user confirmed into the Recycle Bin.
#[tauri::command]
pub async fn storage_cleanup(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> ApiResult<CleanupReport> {
    if paths.len() > 10_000 {
        return Err(payload(
            "validation",
            Some("too_many"),
            paths.len().to_string(),
        ));
    }
    let allowed: Vec<PathBuf> = cleanup_roots(&state)
        .into_iter()
        .map(|(_, p, _)| p)
        .collect();
    blocking(move || {
        let r = storage::cleanup(&paths, &allowed);
        log::info!(
            "cleanup: {} moved to recycle bin, {} skipped",
            r.moved,
            r.skipped
        );
        Ok(r)
    })
    .await
}

#[tauri::command]
pub async fn storage_alerts(state: State<'_, AppState>) -> ApiResult<Vec<StorageAlert>> {
    state
        .with_db(|db| {
            let m = gamevault_core::services::settings::get_all(db)?;
            let drives = storage::drives();
            storage::alerts(
                db,
                &drives,
                int(&m, "storageMinFreeGb", 20) as u64,
                int(&m, "storageMinFreePct", 10) as f32,
                &today(db),
            )
        })
        .await
}

#[tauri::command]
pub fn open_in_explorer(app: AppHandle, path: String) -> ApiResult<()> {
    let p = Path::new(&path);
    if !p.is_absolute() || !p.exists() {
        return Err(payload("validation", Some("folder_missing"), path));
    }
    let dir = if p.is_dir() {
        p.to_path_buf()
    } else {
        p.parent().map(PathBuf::from).unwrap_or_default()
    };
    crate::commands::open_path(&app, &dir.to_string_lossy())
}

// ----- Background monitor -------------------------------------------------------------

/// Records hardware history (only when switched on) and checks drives for alerts.
pub fn start_pc_monitor(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-pc-monitor".into())
        .spawn(move || {
            let Some(db) = app.state::<AppState>().db.clone() else {
                return;
            };
            let mut last_sample: Option<Instant> = None;
            let mut last_prune: Option<Instant> = None;
            let mut last_storage: Option<Instant> = None;
            let mut notified: HashSet<(String, String, String)> = HashSet::new();
            let mut reminded: HashSet<i64> = HashSet::new();
            let mut health = Health::default();
            let mut last_guardian: Option<Instant> = None;
            // Give the app time to start.
            std::thread::sleep(Duration::from_secs(20));
            loop {
                let m = settings_map(&db);
                if m.get("hwHistory")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    let every =
                        Duration::from_secs(int(&m, "hwHistoryIntervalSec", 30).max(5) as u64);
                    if last_sample.map(|t| t.elapsed() >= every).unwrap_or(true) {
                        last_sample = Some(Instant::now());
                        if let Ok(s) = with_monitor(|mon| mon.sample()) {
                            if let Err(e) = hardware::store_sample(&db, &s) {
                                log::warn!("hardware history: {e}");
                            }
                        }
                    }
                }
                if last_prune
                    .map(|t| t.elapsed() >= Duration::from_secs(3_600))
                    .unwrap_or(true)
                {
                    last_prune = Some(Instant::now());
                    let _ = hardware::prune_history(&db, int(&m, "hwRetentionDays", 14));
                }
                play_reminder(&app, &m, &mut reminded);
                health.check(&app, &m);
                if last_guardian
                    .map(|t| t.elapsed() >= Duration::from_secs(3_600))
                    .unwrap_or(true)
                {
                    last_guardian = Some(Instant::now());
                    auto_guardian(&app, &db, &m);
                }
                if last_storage
                    .map(|t| t.elapsed() >= Duration::from_secs(1_800))
                    .unwrap_or(true)
                {
                    last_storage = Some(Instant::now());
                    check_storage(&app, &db, &m, &mut notified);
                }
                std::thread::sleep(Duration::from_secs(5));
            }
        });
}

/// Games that showed a Windows error report while running (crash suspected).
static CRASHED: Mutex<Option<HashSet<i64>>> = Mutex::new(None);

/// Watches GPU temperature and game crashes (every 5 s, cheap).
#[derive(Default)]
struct Health {
    hot_count: u32,
    last_temp_alert: Option<Instant>,
    procs: Option<gamevault_core::sysinfo::System>,
}

impl Health {
    fn check(&mut self, app: &AppHandle, m: &serde_json::Map<String, serde_json::Value>) {
        // Temperature: 3 readings in a row above the limit, at most every 30 minutes.
        if flag(m, "tempAlert") {
            let limit = int(m, "tempLimitC", 85) as f32;
            let hot = hardware::nvml_live()
                .into_iter()
                .find(|g| g.temp_c.map(|t| t >= limit).unwrap_or(false));
            match hot {
                Some(g) => {
                    self.hot_count += 1;
                    let quiet = self
                        .last_temp_alert
                        .map(|t| t.elapsed() < Duration::from_secs(1800))
                        .unwrap_or(false);
                    if self.hot_count >= 3 && !quiet {
                        self.last_temp_alert = Some(Instant::now());
                        let t = g.temp_c.unwrap_or(limit);
                        let de = crate::shell::is_german(app);
                        let (title, body) = if de {
                            (
                                "Grafikkarte sehr heiß".to_string(),
                                format!("{}: {t:.0} °C (Grenze {limit:.0} °C).", g.name),
                            )
                        } else {
                            (
                                "Graphics card very hot".to_string(),
                                format!("{}: {t:.0} °C (limit {limit:.0} °C).", g.name),
                            )
                        };
                        crate::shell::notify(app, "tempAlert", &title, &body);
                    }
                }
                None => self.hot_count = 0,
            }
        }
        // Crashes: Windows starts WerFault.exe when a program crashes.
        let running: Vec<i64> = app
            .state::<AppState>()
            .tracker
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .running()
            .iter()
            .map(|r| r.game_id)
            .collect();
        if running.is_empty() || !cfg!(windows) {
            self.procs = None;
            return;
        }
        if self.procs.is_none() {
            self.procs = gamevault_core::sysinfo::System::new().ok();
        }
        let Some(sys) = self.procs.as_mut() else {
            return;
        };
        sys.refresh_processes(gamevault_core::sysinfo::ProcessesToUpdate::All, true);
        let wer = sys.processes().values().any(|p| {
            p.name()
                .to_string_lossy()
                .eq_ignore_ascii_case("werfault.exe")
        });
        if wer {
            let mut c = CRASHED.lock().unwrap_or_else(|p| p.into_inner());
            c.get_or_insert_with(HashSet::new).extend(running);
        }
    }
}

/// A game ended: if Windows reported an error meanwhile, it probably crashed.
pub fn on_game_end(app: &AppHandle, game_id: i64) {
    let crashed = CRASHED
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_mut()
        .map(|c| c.remove(&game_id))
        .unwrap_or(false);
    if !crashed {
        return;
    }
    let Some(db) = app.state::<AppState>().db.clone() else {
        return;
    };
    let title = gamevault_core::services::library::get_game(&db, game_id)
        .map(|g| g.summary.title)
        .unwrap_or_default();
    let de = crate::shell::is_german(app);
    let (t, b) = if de {
        (
            "Spiel abgestürzt?".to_string(),
            format!(
                "{title} wurde beendet, kurz nachdem Windows einen Fehlerbericht erstellt hat."
            ),
        )
    } else {
        (
            "Game crashed?".to_string(),
            format!("{title} ended shortly after Windows created an error report."),
        )
    };
    crate::shell::notify(app, "notifyCrash", &t, &b);
}

/// Reminds once per session after the chosen playtime (0 = off).
fn play_reminder(
    app: &AppHandle,
    m: &serde_json::Map<String, serde_json::Value>,
    reminded: &mut HashSet<i64>,
) {
    let limit = int(m, "playReminderMinutes", 0);
    if limit <= 0 {
        return;
    }
    let running = app
        .state::<AppState>()
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running();
    let now = unix_now();
    reminded.retain(|s| running.iter().any(|r| r.session_id == *s));
    for r in running {
        let minutes = (now - r.started_at_unix) / 60;
        if minutes >= limit && reminded.insert(r.session_id) {
            crate::shell::notify_play_reminder(app, r.game_id, minutes);
        }
    }
}

/// Automatic Guardian quick scan (daily/weekly), never while a game runs.
fn auto_guardian(app: &AppHandle, db: &Database, m: &serde_json::Map<String, serde_json::Value>) {
    let days = match m.get("guardianAutoScan").and_then(|v| v.as_str()) {
        Some("daily") => 1,
        Some("weekly") | None => 7,
        _ => return,
    };
    let gaming = !app
        .state::<AppState>()
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .is_empty();
    if !gaming && gamevault_core::services::guardian::auto_due(db, days).unwrap_or(false) {
        crate::guardian_cmds::start_job(
            app,
            crate::guardian_cmds::Job::Scan(None, crate::guardian_cmds::ScanKind::Quick),
        );
    }
}

fn check_storage(
    app: &AppHandle,
    db: &Database,
    m: &serde_json::Map<String, serde_json::Value>,
    notified: &mut HashSet<(String, String, String)>,
) {
    let drives = storage::drives();
    let day = today(db);
    // Alerts compare with earlier days, so check first and record today afterwards.
    let alerts = storage::alerts(
        db,
        &drives,
        int(m, "storageMinFreeGb", 20) as u64,
        int(m, "storageMinFreePct", 10) as f32,
        &day,
    )
    .unwrap_or_default();
    if let Err(e) = storage::record_drives(db, &drives, &day) {
        log::warn!("drive history: {e}");
    }
    for a in alerts {
        // Each alert at most once per day and drive.
        if notified.insert((day.clone(), a.mount.clone(), a.kind.clone())) {
            if flag(m, "storageAlerts") {
                crate::shell::notify_storage(app, &a);
            }
            crate::automation_engine::emit(
                gamevault_core::services::automation::Event::StorageLow(a.mount.clone()),
            );
        }
    }
}
