//! Background services: playtime tracking and Steam install refresh.
//! They run on their own threads and never block the UI.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use gamevault_core::integrations::steam;
use gamevault_core::services::{settings, steam as steam_import};
use gamevault_core::tracking::{self, ProcessSource, TrackEvent};
use gamevault_core::Database;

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

fn bool_setting(db: &Database, key: &str) -> bool {
    settings::get_all(db)
        .ok()
        .and_then(|m| m.get(key).and_then(|v| v.as_bool()))
        .unwrap_or(true)
}

fn string_list_setting(db: &Database, key: &str) -> Vec<String> {
    settings::get_all(db)
        .ok()
        .and_then(|m| m.get(key).cloned())
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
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
                        } => TrackingEvent {
                            game_id,
                            running: false,
                            session_id,
                            duration_secs: (!discarded).then_some(duration_secs),
                        },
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

/// Refreshes installed state of known Steam games at startup (creates nothing).
pub fn refresh_steam(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let art = state.paths.artwork_dir.clone();
    let cancel = state.scan_cancel.clone();
    let app = app.clone();
    std::thread::spawn(move || {
        if !bool_setting(&db, "steamEnabled") {
            return;
        }
        let has_steam_games = steam_import::integration_state(&db, "steam")
            .map(|s| s.game_count > 0)
            .unwrap_or(false);
        if !has_steam_games {
            return;
        }
        cancel.store(false, Ordering::Relaxed);
        let extra = string_list_setting(&db, "steamExtraLibraries");
        let scan = steam::scan(&steam::steam_root_candidates(), &extra, &cancel, &|_| {});
        match steam_import::refresh_installed(&db, &art, &scan) {
            Ok(r) => {
                log::info!("steam refresh: {r:?}");
                let _ = app.emit("gv://library-changed", ());
            }
            Err(e) => log::warn!("steam refresh failed: {e}"),
        }
    });
}
