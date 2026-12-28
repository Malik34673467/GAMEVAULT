//! Shows the running game in Discord (off by default, needs an Application ID from the
//! user). A small thread keeps the connection to the Discord app on this PC; it only talks
//! to it while a game runs. Closing the connection makes the status disappear.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use gamevault_core::http::Http;
use gamevault_core::integrations::steam_web;
use gamevault_core::models::RunningGame;
use gamevault_core::services::discord::{valid_app_id, Client, DiscordError, Playing};
use gamevault_core::services::library;

use crate::background::{settings_map, text};
use crate::state::{ApiResult, AppState};

use pipe::Pipe;

/// Discord may be opened after the game.
const RETRY: Duration = Duration::from_secs(20);
/// Sent again now and then: notices when Discord was restarted.
const REFRESH: Duration = Duration::from_secs(60);

static WAKE: OnceLock<Sender<()>> = OnceLock::new();
static STATUS: Mutex<Option<DiscordStatus>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscordStatus {
    /// off | noId | badId | ready | shown | closed | refused
    pub state: &'static str,
    /// Discord name of the user.
    pub user: Option<String>,
    pub game: Option<String>,
}

impl DiscordStatus {
    fn new(state: &'static str) -> Self {
        DiscordStatus {
            state,
            user: None,
            game: None,
        }
    }
    fn failed(e: &DiscordError) -> Self {
        Self::new(match e {
            DiscordError::Unavailable(_) => "closed",
            DiscordError::UnknownApp => "badId",
            DiscordError::Refused(_) => "refused",
        })
    }
}

fn report(app: &AppHandle, s: DiscordStatus) {
    let mut last = STATUS.lock().unwrap_or_else(|p| p.into_inner());
    if last.as_ref() != Some(&s) {
        log::info!("discord status: {}", s.state);
        *last = Some(s.clone());
        let _ = app.emit("gv://discord", s);
    }
}

/// Something changed: a game started or ended, or the setting.
pub fn wake() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.send(());
    }
}

/// The Application ID, if the status is wanted at all.
fn app_id(app: &AppHandle) -> Result<String, &'static str> {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else {
        return Err("off");
    };
    let all = settings_map(&db);
    let on = |key| all.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    if !on("discordEnabled") || on("demoMode") {
        return Err("off");
    }
    text(&all, "discordAppId")
        .filter(|id| valid_app_id(id))
        .ok_or("noId")
}

/// The game started last.
fn running(app: &AppHandle) -> Option<RunningGame> {
    app.state::<AppState>()
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .into_iter()
        .max_by_key(|r| r.started_at_unix)
}

fn connect(id: &str) -> Result<Client<Pipe>, DiscordError> {
    let mut last = DiscordError::Unavailable("not open".into());
    for n in 0..10 {
        let Ok(p) = pipe::open(n) else { continue };
        match Client::connect(p, id, std::process::id()) {
            Err(e @ DiscordError::Unavailable(_)) => last = e,
            done => return done,
        }
    }
    Err(last)
}

/// Public address of the cover for Steam games. Looked up once per game.
fn cover(app: &AppHandle, known: &mut HashMap<i64, Option<String>>, game_id: i64) -> Playing {
    let state = app.state::<AppState>();
    let game = state
        .db
        .clone()
        .and_then(|db| library::get_game(&db, game_id).ok());
    let title = game
        .as_ref()
        .map(|g| g.summary.title.clone())
        .unwrap_or_default();
    let http = state.http.clone();
    let cover_url = known
        .entry(game_id)
        .or_insert_with(|| {
            let g = game?;
            let id = g
                .platform_game_id
                .filter(|_| g.summary.platform_id == "steam")?;
            steam_web::artwork_urls(&id, "cover")
                .into_iter()
                .chain(steam_web::artwork_urls(&id, "banner"))
                .find(|u| {
                    http.get(u, 8 * 1024 * 1024)
                        .map(|r| r.ok())
                        .unwrap_or(false)
                })
        })
        .clone();
    Playing {
        title,
        started_at_unix: 0,
        cover_url,
    }
}

pub fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if WAKE.set(tx).is_err() {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-discord".into())
        .spawn(move || {
            let mut client: Option<(String, Client<Pipe>)> = None;
            let mut covers = HashMap::new();
            // An ID Discord does not know: no use in asking again and again.
            let mut bad: Option<String> = None;
            let mut wait = Duration::from_secs(4);
            loop {
                let _ = rx.recv_timeout(wait);
                while rx.try_recv().is_ok() {}
                wait = REFRESH;
                let id = match app_id(&app) {
                    Ok(id) => id,
                    Err(state) => {
                        client = None;
                        bad = None;
                        report(&app, DiscordStatus::new(state));
                        continue;
                    }
                };
                if bad.as_ref() == Some(&id) {
                    continue;
                }
                bad = None;
                let Some(run) = running(&app) else {
                    client = None;
                    report(&app, DiscordStatus::new("ready"));
                    continue;
                };
                if client.as_ref().is_some_and(|(known, _)| *known != id) {
                    client = None;
                }
                if client.is_none() {
                    match connect(&id) {
                        Ok(c) => client = Some((id.clone(), c)),
                        Err(e) => {
                            if e == DiscordError::UnknownApp {
                                bad = Some(id);
                            }
                            report(&app, DiscordStatus::failed(&e));
                            wait = RETRY;
                            continue;
                        }
                    }
                }
                let Some((_, c)) = client.as_mut() else {
                    continue;
                };
                let playing = Playing {
                    started_at_unix: run.started_at_unix,
                    ..cover(&app, &mut covers, run.game_id)
                };
                match c.show(Some(&playing)) {
                    Ok(()) => report(
                        &app,
                        DiscordStatus {
                            state: "shown",
                            user: Some(c.user.name.clone()),
                            game: Some(playing.title),
                        },
                    ),
                    Err(e) => {
                        report(&app, DiscordStatus::failed(&e));
                        client = None;
                        wait = RETRY;
                    }
                }
            }
        });
}

#[tauri::command]
pub async fn discord_status(state: State<'_, AppState>) -> ApiResult<DiscordStatus> {
    let _ = state;
    Ok(STATUS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or(DiscordStatus::new("off")))
}

/// Tries the connection right now, without showing anything to friends.
#[tauri::command]
pub async fn discord_test(app: AppHandle) -> ApiResult<DiscordStatus> {
    tauri::async_runtime::spawn_blocking(move || match app_id(&app) {
        Err(state) => DiscordStatus::new(state),
        Ok(id) => match connect(&id) {
            Ok(c) => DiscordStatus {
                user: Some(c.user.name.clone()),
                ..DiscordStatus::new("ready")
            },
            Err(e) => DiscordStatus::failed(&e),
        },
    })
    .await
    .map_err(|e| crate::state::payload("internal", None, e.to_string()))
}

/// Opens the page where the user creates the Application ID.
#[tauri::command]
pub async fn discord_portal(app: AppHandle) -> ApiResult<()> {
    crate::commands::open_url(&app, "https://discord.com/developers/applications")
}

/// The local connection. Reading gives up after a few seconds.
mod pipe {
    use std::io;
    use std::time::Duration;

    pub const TIMEOUT: Duration = Duration::from_secs(4);

    #[cfg(windows)]
    pub use win::Pipe;

    #[cfg(windows)]
    pub fn open(n: u32) -> io::Result<Pipe> {
        win::open(&format!(r"\\?\pipe\discord-ipc-{n}"))
    }

    #[cfg(windows)]
    mod win {
        use std::fs::{File, OpenOptions};
        use std::io::{self, Read, Write};
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        use std::time::{Duration, Instant};

        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Pipes::PeekNamedPipe;

        /// The other side may learn who we are, but not act in our name.
        const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;

        pub struct Pipe(File);

        pub fn open(path: &str) -> io::Result<Pipe> {
            OpenOptions::new()
                .read(true)
                .write(true)
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(path)
                .map(Pipe)
        }

        impl Read for Pipe {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if buf.is_empty() {
                    return Ok(0);
                }
                let end = Instant::now() + super::TIMEOUT;
                loop {
                    let mut ready = 0u32;
                    // SAFETY: the handle belongs to the open file; only `ready` is written.
                    unsafe {
                        PeekNamedPipe(
                            HANDLE(self.0.as_raw_handle()),
                            None,
                            0,
                            None,
                            Some(&mut ready),
                            None,
                        )
                    }
                    .map_err(|e| io::Error::other(e.message()))?;
                    if ready > 0 {
                        let n = buf.len().min(ready as usize);
                        return self.0.read(&mut buf[..n]);
                    }
                    if Instant::now() > end {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
        }

        impl Write for Pipe {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.write(buf)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
    }

    #[cfg(not(windows))]
    pub type Pipe = std::os::unix::net::UnixStream;

    #[cfg(not(windows))]
    pub fn open(n: u32) -> io::Result<Pipe> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        open_at(&dir.join(format!("discord-ipc-{n}")))
    }

    #[cfg(not(windows))]
    pub fn open_at(path: &std::path::Path) -> io::Result<Pipe> {
        let s = Pipe::connect(path)?;
        s.set_read_timeout(Some(TIMEOUT))?;
        s.set_write_timeout(Some(TIMEOUT))?;
        Ok(s)
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;

    /// A stand-in for the Discord app on a real socket.
    #[test]
    fn talks_to_a_local_discord() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("discord-ipc-0");
        let server = UnixListener::bind(&path).unwrap();
        let seen = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let mut got = Vec::new();
            for _ in 0..2 {
                let mut head = [0u8; 8];
                s.read_exact(&mut head).unwrap();
                let len = u32::from_le_bytes(head[4..8].try_into().unwrap());
                let mut body = vec![0u8; len as usize];
                s.read_exact(&mut body).unwrap();
                let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                let back = if v["cmd"].is_null() {
                    serde_json::json!({ "evt": "READY", "data": { "user": { "username": "malik" } } })
                } else {
                    serde_json::json!({ "cmd": "SET_ACTIVITY", "nonce": v["nonce"] })
                }
                .to_string();
                got.push(v);
                s.write_all(&1u32.to_le_bytes()).unwrap();
                s.write_all(&(back.len() as u32).to_le_bytes()).unwrap();
                s.write_all(back.as_bytes()).unwrap();
            }
            got
        });
        let mut c =
            Client::connect(pipe::open_at(&path).unwrap(), "123456789012345678", 4).unwrap();
        assert_eq!(c.user.name, "malik");
        c.show(Some(&Playing {
            title: "Hades".into(),
            started_at_unix: 100,
            cover_url: None,
        }))
        .unwrap();
        drop(c);
        let got = seen.join().unwrap();
        assert_eq!(got[1]["args"]["activity"]["details"], "Hades");
        assert!(pipe::open_at(&tmp.path().join("discord-ipc-1")).is_err());
    }
}
