//! Background services: playtime tracking, launcher refresh, online
//! enrichment, achievement sync, gallery scan and automatic backups.
//! They run on their own threads and never block the UI.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use serde_json::{Map, Value};

use gamevault_core::http::Http;
use gamevault_core::integrations::{self, steam, steam_web, AdapterResult, DetectStatus};
use gamevault_core::services::import::{self, FullScan};
use gamevault_core::services::{achievements, backup, dlc, media, provider, roblox, settings};
use gamevault_core::tracking::{self, ProcessSource, TrackEvent};
use gamevault_core::Database;

use crate::secrets;
use crate::state::AppState;

const POLL: Duration = Duration::from_secs(3);
const TARGET_RELOAD: Duration = Duration::from_secs(10);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingEvent {
    pub game_id: i64,
    pub running: bool,
    pub session_id: i64,
    pub duration_secs: Option<i64>,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn settings_map(db: &Database) -> Map<String, Value> {
    settings::get_all(db).unwrap_or_else(|_| settings::defaults())
}

pub fn flag(m: &Map<String, Value>, key: &str) -> bool {
    m.get(key).and_then(Value::as_bool).unwrap_or(true)
}

pub fn list(m: &Map<String, Value>, key: &str) -> Vec<String> {
    m.get(key)
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn text(m: &Map<String, Value>, key: &str) -> Option<String> {
    m.get(key).and_then(Value::as_str).map(str::to_string)
}

fn bool_setting(db: &Database, key: &str) -> bool {
    flag(&settings_map(db), key)
}

fn string_list_setting(db: &Database, key: &str) -> Vec<String> {
    list(&settings_map(db), key)
}

pub fn language(m: &Map<String, Value>) -> String {
    text(m, "language").unwrap_or_else(|| "en".into())
}

/// Starts the process monitor. Sessions left open by a crash are closed first.
pub fn start_tracking(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    if let Err(e) = tracking::recover_sessions(&db) {
        log::error!("session recovery failed: {e}");
    }
    let tracker = state.tracker.clone();
    let app = app.clone();
    std::thread::Builder::new()
        .name("gv-tracking".into())
        .spawn(move || {
            let Some(mut source) = ProcessSource::new() else {
                return;
            };
            let mut targets = Vec::new();
            let mut loaded_at: Option<Instant> = None;
            loop {
                std::thread::sleep(POLL);
                let enabled = bool_setting(&db, "trackingEnabled");
                let events = {
                    let mut t = tracker.lock().unwrap_or_else(|p| p.into_inner());
                    if !enabled {
                        t.stop_all(&db).unwrap_or_default()
                    } else {
                        if loaded_at
                            .map(|l| l.elapsed() >= TARGET_RELOAD)
                            .unwrap_or(true)
                        {
                            match tracking::load_targets(&db) {
                                Ok(t) => targets = t,
                                Err(e) => log::warn!("could not load tracking targets: {e}"),
                            }
                            loaded_at = Some(Instant::now());
                        }
                        let procs = source.snapshot();
                        let exclusions = string_list_setting(&db, "processExclusions");
                        match t.tick(&db, &targets, &procs, &exclusions, now_unix()) {
                            Ok(ev) => ev,
                            Err(e) => {
                                log::error!("tracking tick failed: {e}");
                                Vec::new()
                            }
                        }
                    }
                };
                for ev in events {
                    match &ev {
                        TrackEvent::Started { game_id, .. } => crate::automation_engine::emit(
                            gamevault_core::services::automation::Event::GameStart(*game_id),
                        ),
                        TrackEvent::Ended {
                            game_id, discarded, ..
                        } if !*discarded => {
                            crate::automation_engine::emit(
                                gamevault_core::services::automation::Event::GameEnd(*game_id),
                            );
                            crate::pc_cmds::on_game_end(&app, *game_id);
                            crate::mods_background::wake();
                        }
                        _ => {}
                    }
                    crate::remote::status_changed();
                    crate::discord::wake();
                    let payload = match ev {
                        TrackEvent::Started {
                            game_id,
                            session_id,
                        } => TrackingEvent {
                            game_id,
                            running: true,
                            session_id,
                            duration_secs: None,
                        },
                        TrackEvent::Ended {
                            game_id,
                            session_id,
                            duration_secs,
                            discarded,
                        } => {
                            if !discarded {
                                crate::shell::notify_session_end(&app, game_id, duration_secs);
                                crate::saves_cmds::auto_save_backup(&app, game_id);
                                // New achievements from this session show up right away.
                                let a = app.clone();
                                let _ = std::thread::Builder::new()
                                    .name("gv-ach-session".into())
                                    .spawn(move || {
                                        // Quickly for the summary after playing, and once
                                        // more in case Steam was not up to date yet.
                                        std::thread::sleep(Duration::from_secs(6));
                                        scan_media(&a);
                                        if !is_steam_game(&a, game_id) {
                                            return;
                                        }
                                        sync_achievements(&a, Some(game_id), 1);
                                        std::thread::sleep(Duration::from_secs(45));
                                        sync_achievements(&a, Some(game_id), 1);
                                    });
                            }
                            TrackingEvent {
                                game_id,
                                running: false,
                                session_id,
                                duration_secs: (!discarded).then_some(duration_secs),
                            }
                        }
                    };
                    let _ = app.emit("gv://tracking", payload);
                }
            }
        })
        .map(|_| ())
        .unwrap_or_else(|e| log::error!("could not start tracking thread: {e}"));
}

/// Closes running sessions when GAMEVAULT exits normally.
pub fn stop_tracking(app: &AppHandle) {
    stop_tracking_for(&app.state::<AppState>());
}

pub fn stop_tracking_for(state: &AppState) {
    let Some(db) = state.db.clone() else { return };
    let mut t = state.tracker.lock().unwrap_or_else(|p| p.into_inner());
    if let Err(e) = t.stop_all(&db) {
        log::error!("could not close sessions on exit: {e}");
    }
}

// ----- Library scan ----------------------------------------------------------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanEvent {
    pub platform_id: String,
    pub index: usize,
    pub count: usize,
}

fn platform_enabled(m: &Map<String, Value>, id: &str) -> bool {
    if id == "steam" && !flag(m, "steamEnabled") {
        return false;
    }
    !list(m, "disabledPlatforms").iter().any(|p| p == id)
}

/// Scans every enabled platform. Returns the scan and a Steam Web API error reason.
pub fn full_scan(
    db: &Database,
    http: &dyn Http,
    cancel: &AtomicBool,
    progress: &dyn Fn(ScanEvent),
) -> (FullScan, Option<String>) {
    let m = settings_map(db);
    let count = integrations::SCANNABLE.len();
    let mut scan = FullScan::default();
    let mut web_error = None;
    for (index, id) in integrations::SCANNABLE.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            scan.cancelled = true;
            break;
        }
        progress(ScanEvent {
            platform_id: id.to_string(),
            index,
            count,
        });
        if *id == "steam" {
            if !platform_enabled(&m, "steam") {
                scan.steam_status = Some(DetectStatus::Disabled);
                continue;
            }
            let mut s = steam::scan_for_user(
                &steam::steam_root_candidates(),
                &list(&m, "steamExtraLibraries"),
                text(&m, "steamUserId").as_deref(),
                cancel,
                &|_| {},
            );
            if s.cancelled {
                scan.cancelled = true;
            }
            if let (Some(key), Some(user)) = (secrets::steam_key(), s.user.clone()) {
                if flag(&m, "onlineMetadata") {
                    match steam_web::owned_games(http, &key, &user.steam_id64) {
                        Ok(list) => steam::merge_web_owned(&mut s, list),
                        Err(e) => {
                            log::warn!("steam web api: {e}");
                            web_error = Some(e.reason().to_string());
                        }
                    }
                }
            }
            scan.steam_status = Some(
                if s.steam_root.is_some() || s.libraries.iter().any(|l| l.accessible) {
                    DetectStatus::Found
                } else {
                    DetectStatus::NotInstalled
                },
            );
            scan.steam = Some(s);
        } else if *id == "roblox" && platform_enabled(&m, id) {
            let (mut r, visits) = integrations::roblox::detect_with_visits();
            if let Err(e) = roblox::sync_visits(db, &visits) {
                log::warn!("roblox play time: {e}");
            }
            if flag(&m, "onlineMetadata") {
                roblox::resolve_scan(db, http, &mut r, &visits);
            }
            scan.others.push(r);
        } else if platform_enabled(&m, id) {
            scan.others.push(integrations::detect(id));
        } else {
            scan.others
                .push(AdapterResult::new(id, DetectStatus::Disabled));
        }
    }
    (scan, web_error)
}

// ----- Startup jobs -------------------------------------------------------------

/// Directory for vault backups (user setting or `Documents\GAMEVAULT\Backups`).
pub fn backup_dir(state: &AppState, m: &Map<String, Value>) -> PathBuf {
    text(m, "backupDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.default_backup_dir.clone())
}

/// Remembers where backups go, so a broken database can still find them.
pub fn remember_backup_dir(state: &AppState, dir: &std::path::Path) {
    let _ = std::fs::write(
        state.paths.data_dir.join("backup-location.txt"),
        dir.to_string_lossy().as_bytes(),
    );
}

/// All folders that may hold backups (works without a database).
pub fn known_backup_dirs(state: &AppState) -> Vec<PathBuf> {
    let mut dirs = vec![state.paths.default_backup_dir.clone()];
    if let Ok(p) = std::fs::read_to_string(state.paths.data_dir.join("backup-location.txt")) {
        let p = PathBuf::from(p.trim());
        if !p.as_os_str().is_empty() && !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    dirs
}

pub fn auto_backup(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let m = settings_map(&db);
    if !flag(&m, "backupAuto") {
        return;
    }
    let Some(_guard) = state.jobs.backup.try_start() else {
        return;
    };
    let dir = backup_dir(&state, &m);
    // Nothing to protect yet on a fresh install.
    let has_games = gamevault_core::services::library::overview(&db)
        .map(|o| o.total_games > 0)
        .unwrap_or(false);
    if !has_games || !backup::auto_due(&dir, 24) {
        return;
    }
    match backup::create(&db, &dir, backup::BackupKind::Auto) {
        Ok(b) => {
            remember_backup_dir(&state, &dir);
            let keep = m.get("backupKeep").and_then(Value::as_u64).unwrap_or(10) as usize;
            let removed = backup::prune(&dir, keep);
            log::info!("automatic backup {} ({} old removed)", b.file_name, removed);
            let _ = app.emit("gv://backups-changed", ());
        }
        Err(e) => {
            log::error!("automatic backup failed: {e}");
            let _ = app.emit("gv://backup-failed", e.code());
            crate::shell::notify_backup_failed(app);
        }
    }
}

/// Updates install state and launcher playtime of known games.
pub fn refresh_library(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let has_imported = db
        .conn()
        .and_then(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM games WHERE platform_game_id IS NOT NULL",
                [],
                |r| r.get::<_, i64>(0),
            )?)
        })
        .map(|n| n > 0)
        .unwrap_or(false);
    if !has_imported {
        return;
    }
    let cancel = AtomicBool::new(false);
    let (scan, _) = full_scan(&db, &*state.http, &cancel, &|_| {});
    match import::refresh(&db, &state.paths.artwork_dir, &scan) {
        Ok(r) => {
            log::info!("library refresh: {r:?}");
            let _ = app.emit("gv://library-changed", ());
        }
        Err(e) => log::warn!("library refresh failed: {e}"),
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub job: &'static str,
    pub done: usize,
    pub total: usize,
    pub running: bool,
}

/// Downloads missing artwork and metadata for Steam games.
/// DLC lists from local launcher files (Steam app info, Epic catalog cache).
fn sync_local_dlcs(
    db: &gamevault_core::Database,
    steam_root: Option<&std::path::Path>,
    epic: &[integrations::epic_catalog::CatalogItem],
) {
    if let Some(root) = steam_root {
        let libs = steam::collect_libraries(Some(root), &[]);
        match dlc::sync_steam(db, root, &libs) {
            Ok(n) => log::info!("steam dlcs: {n}"),
            Err(e) => log::warn!("steam dlcs: {e}"),
        }
    }
    match dlc::sync_epic(db, epic) {
        Ok(n) => log::info!("epic dlcs: {n}"),
        Err(e) => log::warn!("epic dlcs: {e}"),
    }
}

pub fn enrich(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let m = settings_map(&db);
    let steam_root = steam::find_steam_root(&steam::steam_root_candidates());
    let (epic, caches) = integrations::epic_catalog::load_with_report();
    for c in &caches {
        log::info!("epic catalog cache: exists={} items={}", c.exists, c.items);
    }
    sync_local_dlcs(&db, steam_root.as_deref(), &epic);
    if !flag(&m, "onlineMetadata") {
        return;
    }
    let Some(_guard) = state.jobs.enrich.try_start() else {
        return;
    };
    let lang = language(&m);
    // Epic games first get their official artwork from the Epic catalog.
    match dlc::epic_artwork(&db, &*state.http, &state.paths.artwork_dir, &epic) {
        Ok(n) if n > 0 => {
            let _ = app.emit("gv://library-changed", ());
        }
        Ok(_) => {}
        Err(e) => log::info!("epic artwork: {}", e.reason()),
    }
    let opts = provider::EnrichOptions {
        artwork: true,
        metadata: true,
        lang: &lang,
        store_delay: Duration::from_millis(1600),
        max_games: 2000,
        steam_root: steam_root.as_deref(),
        other_platforms: true,
    };
    let emitter = app.clone();
    let last_emit = std::sync::Mutex::new(Instant::now());
    let result = provider::run(
        &db,
        &*state.http,
        &state.paths.artwork_dir,
        &opts,
        &state.jobs.enrich.cancel,
        &|done, total| {
            let _ = emitter.emit(
                "gv://job",
                JobProgress {
                    job: "enrich",
                    done,
                    total,
                    running: done < total,
                },
            );
            // Show new covers while the job runs.
            let mut last = last_emit.lock().unwrap_or_else(|p| p.into_inner());
            if last.elapsed() > Duration::from_secs(8) {
                *last = Instant::now();
                let _ = emitter.emit("gv://library-changed", ());
            }
        },
    );
    match result {
        Ok(r) => {
            log::info!("enrichment: {r:?}");
            if r.artwork + r.metadata > 0 {
                let _ = app.emit("gv://library-changed", ());
            }
        }
        Err(e) => log::warn!("enrichment failed: {e}"),
    }
    let _ = roblox::fill_metadata(&db);
    match roblox::fetch_artwork(&db, &*state.http, &state.paths.artwork_dir) {
        Ok(n) if n > 0 => {
            let _ = app.emit("gv://library-changed", ());
        }
        Ok(_) => {}
        Err(e) => log::info!("roblox artwork: {}", e.reason()),
    }
}

/// Reads new Roblox visits from the player logs (cheap; runs every few minutes).
pub fn sync_roblox_playtime(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let m = settings_map(&db);
    if !platform_enabled(&m, "roblox") {
        return;
    }
    let Some(local) = integrations::roblox::local_app_data() else {
        return;
    };
    let dirs = integrations::roblox::data_dirs(&local);
    // Roblox itself appears as soon as there are experiences (they are grouped under it).
    let _ = roblox::ensure_app(&db, integrations::roblox::player_exe(&dirs).as_deref());
    let visits = integrations::roblox::read_visits(&dirs);
    match roblox::sync_visits(&db, &visits) {
        Ok(n) if n > 0 => {
            let _ = app.emit("gv://library-changed", ());
        }
        Ok(_) => {}
        Err(e) => log::warn!("roblox play time: {e}"),
    }
}

fn is_steam_game(app: &AppHandle, game_id: i64) -> bool {
    let state = app.state::<AppState>();
    state
        .db
        .clone()
        .and_then(|db| gamevault_core::services::library::get_game(&db, game_id).ok())
        .map(|g| g.summary.platform_id == "steam")
        .unwrap_or(false)
}

/// Synchronizes Steam achievements (one game or all recently played ones).
pub fn sync_achievements(
    app: &AppHandle,
    game_id: Option<i64>,
    max_games: usize,
) -> Option<achievements::SyncReport> {
    let state = app.state::<AppState>();
    let db = state.db.clone()?;
    let m = settings_map(&db);
    let key = secrets::steam_key()?;
    if !flag(&m, "onlineMetadata") {
        return None;
    }
    let candidates = steam::steam_root_candidates();
    let root = steam::find_steam_root(&candidates)?;
    let user = steam::pick_user(
        &steam::read_users(&root),
        text(&m, "steamUserId").as_deref(),
    )?;
    let _guard = state.jobs.achievements.try_start()?;
    let lang = language(&m);
    let opts = achievements::SyncOptions {
        key: &key,
        steam_id: &user.steam_id64,
        lang: &lang,
        max_games,
        delay: Duration::from_millis(250),
        game_id,
    };
    let emitter = app.clone();
    let result = achievements::run_sync(
        &db,
        &*state.http,
        &opts,
        &state.jobs.achievements.cancel,
        &|done, total| {
            let _ = emitter.emit(
                "gv://job",
                JobProgress {
                    job: "achievements",
                    done,
                    total,
                    running: done < total,
                },
            );
        },
    );
    match result {
        Ok(r) => {
            log::info!("achievement sync: {r:?}");
            let _ = app.emit("gv://achievements-changed", &r);
            crate::shell::notify_achievements(app, r.newly_unlocked_known);
            Some(r)
        }
        Err(e) => {
            log::warn!("achievement sync failed: {e}");
            None
        }
    }
}

/// Folders the gallery scans: user folders plus Steam screenshot folders.
pub fn media_sources(db: &Database) -> Vec<media::ScanSource> {
    let m = settings_map(db);
    let mut out: Vec<media::ScanSource> = list(&m, "mediaDirs")
        .into_iter()
        .map(|d| media::ScanSource {
            dir: PathBuf::from(d),
            game_id: None,
            max_depth: 3,
        })
        .collect();
    if flag(&m, "mediaSteamScreenshots") {
        if let Some(root) = steam::find_steam_root(&steam::steam_root_candidates()) {
            if let Some(user) = steam::pick_user(
                &steam::read_users(&root),
                text(&m, "steamUserId").as_deref(),
            ) {
                let ids: std::collections::HashMap<String, i64> = db
                    .conn()
                    .ok()
                    .and_then(|c| {
                        let mut stmt = c
                            .prepare("SELECT platform_game_id, id FROM games WHERE platform_id = 'steam' AND platform_game_id IS NOT NULL")
                            .ok()?;
                        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).ok()?;
                        Some(rows.flatten().collect())
                    })
                    .unwrap_or_default();
                for (app_id, dir) in steam::screenshot_dirs(&root, user.account_id) {
                    out.push(media::ScanSource {
                        dir,
                        game_id: ids.get(&app_id).copied(),
                        max_depth: 0,
                    });
                }
            }
        }
    }
    out
}

/// Lets the webview show files from the gallery folders (asset protocol).
pub fn allow_media_scope(app: &AppHandle, db: &Database) {
    let scope = app.asset_protocol_scope();
    for src in media_sources(db) {
        if let Err(e) = scope.allow_directory(&src.dir, src.max_depth > 0) {
            log::warn!("could not allow media folder: {e}");
        }
    }
    // Single files the user added by hand.
    if let Ok(conn) = db.conn() {
        if let Ok(mut stmt) = conn.prepare("SELECT path FROM media WHERE source = 'import'") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for p in rows.flatten() {
                    let _ = scope.allow_file(&p);
                }
            }
        }
    }
}

pub fn scan_media(app: &AppHandle) -> Option<media::ScanReport> {
    let state = app.state::<AppState>();
    let db = state.db.clone()?;
    let _guard = state.jobs.media.try_start()?;
    allow_media_scope(app, &db);
    let sources = media_sources(&db);
    match media::scan(&db, &sources) {
        Ok(r) => {
            log::info!("gallery scan: {} new, {} removed", r.added, r.removed);
            let _ = media::prune_thumbnails(&db, &state.paths.thumbs_dir);
            let _ = app.emit("gv://media-changed", ());
            Some(r)
        }
        Err(e) => {
            log::warn!("gallery scan failed: {e}");
            None
        }
    }
}

/// Everything that runs once after start, in a sensible order.
pub fn start_background(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("gv-startup".into())
        .spawn(move || {
            // Let the window appear first.
            std::thread::sleep(Duration::from_secs(2));
            {
                use gamevault_core::services::automation::Event;
                if std::env::args().any(|a| a == crate::shell::MINIMIZED_ARG) {
                    crate::automation_engine::emit(Event::WindowsStart);
                }
                crate::automation_engine::emit(Event::AppStart);
            }
            auto_backup(&app);
            refresh_library(&app);
            sync_roblox_playtime(&app);
            let state = app.state::<AppState>();
            let Some(db) = state.db.clone() else { return };
            allow_media_scope(&app, &db);
            let m = settings_map(&db);
            if flag(&m, "mediaAutoScan") {
                scan_media(&app);
            }
            // Achievements run alongside the (slower) picture lookup.
            if flag(&m, "achievementsAutoSync") {
                let a = app.clone();
                let _ = std::thread::Builder::new()
                    .name("gv-achievements".into())
                    .spawn(move || {
                        sync_achievements(&a, None, 5000);
                    });
            }
            enrich(&app);
        })
        .map(|_| ())
        .unwrap_or_else(|e| log::error!("could not start background jobs: {e}"));
}

/// Runs a job on its own thread.
pub fn spawn(name: &str, app: &AppHandle, job: fn(&AppHandle)) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name(format!("gv-{name}"))
        .spawn(move || job(&app));
}
