//! Keeps an eye on the mod folders of all games while GAMEVAULT runs: new mods get the
//! "Neu" mark, games get the "Gemoddet" label. Looks every few minutes (never while a game
//! runs) instead of keeping folders open – so games can be moved or uninstalled any time.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use gamevault_core::services::mod_watch::{self, Look};
use gamevault_core::services::notifications;
use gamevault_core::Database;

use crate::state::AppState;

const EVERY: Duration = Duration::from_secs(150);
static WAKE: OnceLock<Sender<()>> = OnceLock::new();

/// `Documents` and `AppData\Local` (some games load mods from there).
pub fn user_dirs<R: Runtime>(app: &AppHandle<R>) -> (PathBuf, PathBuf) {
    let p = app.path();
    let documents = p
        .document_dir()
        .or_else(|_| p.home_dir().map(|h| h.join("Documents")))
        .unwrap_or_default();
    (documents, p.local_data_dir().unwrap_or_default())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModsChanged {
    game_ids: Vec<i64>,
}

/// Tells the window that the mods of a game changed.
pub fn changed<R: Runtime>(app: &AppHandle<R>, game_ids: Vec<i64>) {
    let _ = app.emit("gv://mods-changed", ModsChanged { game_ids });
}

/// Look again soon (a game ended, the library changed).
pub fn wake() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.send(());
    }
}

pub fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if WAKE.set(tx).is_err() {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-mods".into())
        .spawn(move || {
            // The window, the library and the backup come first.
            std::thread::sleep(Duration::from_secs(20));
            let mut seen: HashMap<i64, String> = HashMap::new();
            loop {
                if !playing(&app) {
                    scan(&app, &mut seen);
                }
                match rx.recv_timeout(EVERY) {
                    Err(RecvTimeoutError::Disconnected) => return,
                    Ok(()) => {
                        // Several wishes at once are one look.
                        std::thread::sleep(Duration::from_secs(5));
                        while rx.try_recv().is_ok() {}
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        });
}

fn playing(app: &AppHandle) -> bool {
    !app.state::<AppState>()
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .is_empty()
}

fn scan(app: &AppHandle, seen: &mut HashMap<i64, String>) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let (documents, local) = user_dirs(app);
    let games = match mod_watch::games(&db) {
        Ok(g) => g,
        Err(e) => {
            log::warn!("mod watch: {e}");
            return;
        }
    };
    let mut ids = Vec::new();
    for (id, _) in games {
        if playing(app) {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
        let Ok(sig) = mod_watch::signature(&db, id, &documents, &local) else {
            continue;
        };
        if seen.get(&id) == Some(&sig) {
            continue;
        }
        let first = seen.insert(id, sig).is_none();
        match mod_watch::look(&db, id, &documents, &local) {
            Ok(Some(l)) => {
                if !l.added.is_empty() || !l.new_mods.is_empty() {
                    log::info!(
                        "mods: {} new folder(s), {} new file(s), {} active",
                        l.added.len(),
                        l.new_mods.len(),
                        l.active
                    );
                }
                if !first || !l.added.is_empty() || !l.new_mods.is_empty() {
                    ids.push(id);
                }
                tell(app, &db, &l);
            }
            Ok(None) => {}
            Err(e) => log::info!("mod watch: {e}"),
        }
    }
    if !ids.is_empty() {
        changed(app, ids);
    }
}

fn tell(app: &AppHandle, db: &Database, l: &Look) {
    if l.new_mods.is_empty() {
        return;
    }
    let names: Vec<&str> = l.new_mods.iter().take(3).map(String::as_str).collect();
    if let Ok(c) = db.conn() {
        let _ = notifications::push(
            &c,
            "mods_found",
            serde_json::json!({
                "gameId": l.game_id,
                "title": l.title,
                "count": l.new_mods.len(),
                "names": names.join(", "),
            }),
        );
    }
    let _ = app.emit("gv://notifications-changed", ());
    if crate::shell::window_hidden(app) {
        let more = if l.new_mods.len() > names.len() {
            " …"
        } else {
            ""
        };
        let title = if crate::shell::is_german(app) {
            format!("Neue Mods in {}", l.title)
        } else {
            format!("New mods in {}", l.title)
        };
        crate::shell::notify(
            app,
            "notifyMods",
            &title,
            &format!("{}{more}", names.join(", ")),
        );
    }
}
