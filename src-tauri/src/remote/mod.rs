//! GAMEVAULT REMOTE (desktop side): runs the local, encrypted server the Android
//! app connects to, manages pairing and devices, answers the phone's requests and
//! receives the phone's screen.
//!
//! Off by default. Every request checks the device's rights; critical actions
//! (power) are confirmed on the phone and can be cancelled on the PC.

pub mod capture;
mod clip;
mod extra;
pub mod guard;
pub mod mini;
pub mod mirror;
mod photos;
pub mod screen;
pub mod server;
pub mod tls;
pub mod usb;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use gamevault_core::models::GameQuery;
use gamevault_core::services::remote::{self as core_remote, PairingCode, PairingInfo};
use gamevault_core::services::{hardware, launch, library, remote_log, storage};

use crate::background::settings_map;
use crate::state::{payload, ApiResult, AppState};
use server::{AuthedDevice, Backend, Hub, PairWaiters, PairingPhone};

struct Running {
    hub: Arc<Hub>,
    shutdown: tokio::sync::watch::Sender<bool>,
    port: u16,
    fingerprint: String,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
static PAIRING: Mutex<Option<PairingCode>> = Mutex::new(None);
/// The code a phone is using right now (waiting for "allow"). Comes back into
/// [`PAIRING`] when the user does not allow in time, so the phone can simply try again.
static PAIR_TAKEN: Mutex<Option<PairingCode>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
/// Phones that should not get PC notifications (set per device on the PC).
static MUTED: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);

fn refresh_muted(db: &gamevault_core::Database) {
    let set = core_remote::devices(db)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !d.settings.notify)
        .map(|d| d.id)
        .collect();
    *MUTED.lock().unwrap_or_else(|p| p.into_inner()) = Some(set);
}

pub const DEFAULT_PORT: u16 = 47820;

fn hub() -> Option<Arc<Hub>> {
    RUNNING
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|r| r.hub.clone())
}

/// Sends an event to subscribed phones (no-op while REMOTE is off).
pub fn broadcast(topic: &str, perm: &str, d: &Value) {
    if let Some(h) = hub() {
        h.broadcast(topic, perm, d);
    }
}

/// Sends an event to one phone.
pub fn broadcast_to(device: &str, e: &str, d: &Value) {
    if let Some(h) = hub() {
        h.send_to(device, e, d);
    }
}

/// A notification for the phones (they filter by `kind` themselves).
pub fn notify(kind: &str, title: &str, body: &str) {
    let Some(h) = hub() else { return };
    let muted = MUTED
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or_default();
    h.broadcast_except(
        "notify",
        "view",
        &json!({ "kind": kind, "title": title, "body": body, "at": unix_now() }),
        &muted,
    );
}

/// The running games changed (sent to phones that watch the status).
pub fn status_changed() {
    let Some(app) = APP.get() else { return };
    if hub().map(|h| h.has_topic("status")).unwrap_or(false) {
        let s = status_json(app);
        broadcast("status", "view", &s);
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn int(m: &serde_json::Map<String, Value>, k: &str, d: i64) -> i64 {
    m.get(k).and_then(|v| v.as_i64()).unwrap_or(d)
}

fn pc_name() -> String {
    gamevault_core::sysinfo::System::host_name()
        .ok()
        .unwrap_or_else(|| "PC".into())
}

// ----- Lifecycle ------------------------------------------------------------------

/// Starts the server if REMOTE is switched on in the settings.
pub fn start_if_enabled(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(db) = app.state::<AppState>().db.clone() else {
        return;
    };
    if crate::background::flag(&settings_map(&db), "remoteEnabled") {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { start_or_wait(&app).await });
    }
    // Schedule, guests and the clipboard sync.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            look_after(&app).await;
        }
    });
}

/// Remote is on, but outside of its hours: start as soon as they begin.
static WAITING: AtomicBool = AtomicBool::new(false);

async fn start_or_wait(app: &AppHandle) {
    if pause(&app.state::<AppState>()).is_some() {
        WAITING.store(true, Ordering::Relaxed);
        return;
    }
    if let Err(e) = start(app).await {
        log::warn!("remote: could not start: {e}");
        let _ = app.emit("gv://remote-error", e);
    }
}

/// When Remote starts again ("08:00"), if the schedule pauses it right now.
fn pause(state: &AppState) -> Option<String> {
    let db = state.db().ok()?;
    let now = db
        .conn()
        .ok()?
        .query_row(
            "SELECT CAST(strftime('%H', 'now', 'localtime') AS INTEGER) * 60
                  + CAST(strftime('%M', 'now', 'localtime') AS INTEGER)",
            [],
            |r| r.get::<_, u32>(0),
        )
        .ok()?;
    core_remote::paused_until(&settings_map(&db), now)
}

/// Keeps to the schedule, ends the rights of guests and follows the clipboard setting.
async fn look_after(app: &AppHandle) {
    let Ok(db) = app.state::<AppState>().db() else {
        return;
    };
    let settings = settings_map(&db);
    let enabled = crate::background::flag(&settings, "remoteEnabled");
    if let Some(h) = hub() {
        for d in core_remote::expire_guests(&db, unix_now()).unwrap_or_default() {
            log::info!("remote: guest time of {} is over", d.name);
            let _ = remote_log::add(&db, &d.id, &d.name, "guestOver", None, true);
            rights_changed(app, &h, &d.id, &["view".to_string()]);
            let _ = app.emit("gv://remote-devices-changed", ());
        }
        clip::set_on(
            Some(&h),
            crate::background::flag(&settings, "remoteClipSync"),
        );
        if let Some(until) = pause(&app.state::<AppState>()) {
            log::info!("remote: outside of its hours – off until {until}");
            WAITING.store(true, Ordering::Relaxed);
            // The phones know why, so they do not report a lost connection.
            h.send_all("view", None, "pause", &json!({ "until": until }));
            tokio::time::sleep(Duration::from_millis(400)).await;
            stop(app);
        }
    } else if enabled
        && WAITING.load(Ordering::Relaxed)
        && pause(&app.state::<AppState>()).is_none()
    {
        WAITING.store(false, Ordering::Relaxed);
        start_or_wait(app).await;
    }
}

pub async fn start(app: &AppHandle) -> Result<(), String> {
    let _ = APP.set(app.clone());
    if RUNNING.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let db = state.db().map_err(|e| e.code)?;
    let port = int(&settings_map(&db), "remotePort", DEFAULT_PORT as i64).clamp(1024, 65534) as u16;
    refresh_muted(&db);
    let identity = tls::load_or_create(&state.paths.data_dir.join("remote"))?;
    let fingerprint = identity.fingerprint();
    let cfg = identity.server_config()?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .map_err(|e| format!("port_in_use:{port}:{e}"))?;
    let udp = tokio::net::UdpSocket::bind(("0.0.0.0", port + 1))
        .await
        .ok();
    let hub = Hub::new();
    let waiters = Arc::new(PairWaiters::default());
    let (tx, rx) = tokio::sync::watch::channel(false);
    let backend: Arc<dyn Backend> = Arc::new(TauriBackend {
        app: app.clone(),
        hub: hub.clone(),
        waiters: waiters.clone(),
    });
    tauri::async_runtime::spawn(server::run(
        listener,
        cfg,
        backend,
        hub.clone(),
        waiters,
        rx.clone(),
    ));
    if let Some(u) = udp {
        let reply = json!({ "v": 1, "port": port, "fp": fingerprint, "pc": pc_name() })
            .to_string()
            .into_bytes();
        tauri::async_runtime::spawn(server::discovery(u, reply, rx.clone()));
    }
    if crate::background::flag(&settings_map(&db), "remoteUsb") {
        tauri::async_runtime::spawn(usb::watch(port, rx.clone()));
    }
    clip::set_on(
        None,
        crate::background::flag(&settings_map(&db), "remoteClipSync"),
    );
    clip::watch(hub.clone(), rx.clone());
    tauri::async_runtime::spawn(hw_pusher(hub.clone(), rx));
    *RUNNING.lock().unwrap_or_else(|p| p.into_inner()) = Some(Running {
        hub,
        shutdown: tx,
        port,
        fingerprint,
    });
    log::info!("remote: listening on port {port}");
    let _ = app.emit("gv://remote-devices-changed", ());
    Ok(())
}

pub fn stop(app: &AppHandle) {
    if let Some(r) = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).take() {
        let _ = r.shutdown.send(true);
        r.hub.disconnect_all();
    }
    *PAIRING.lock().unwrap_or_else(|p| p.into_inner()) = None;
    screen::stop(app, None, "stopped");
    mirror::end(app, "stopped");
    let _ = app.emit("gv://remote-devices-changed", ());
}

/// Live hardware values every 2 s – only while a phone watches them.
async fn hw_pusher(hub: Arc<Hub>, mut shutdown: tokio::sync::watch::Receiver<bool>) {
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                if hub.has_topic("hw") {
                    if let Ok(Some(v)) = tokio::task::spawn_blocking(hw_json).await {
                        hub.broadcast("hw", "view", &v);
                    }
                }
            }
            _ = shutdown.changed() => {
                if *shutdown.borrow() { break; }
            }
        }
    }
}

fn hw_json() -> Option<Value> {
    let mut guard = hardware::shared().lock().unwrap_or_else(|p| p.into_inner());
    let m = guard.as_mut()?;
    let s = m.sample();
    serde_json::to_value(s).ok()
}

// ----- Backend -------------------------------------------------------------------

struct TauriBackend {
    app: AppHandle,
    hub: Arc<Hub>,
    waiters: Arc<PairWaiters>,
}

fn authed(d: core_remote::Device) -> AuthedDevice {
    AuthedDevice {
        id: d.id,
        name: d.name,
        permissions: d.permissions,
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PairRequest {
    request_id: u64,
    name: String,
    model: Option<String>,
    ip: String,
    /// Name of the existing entry this phone replaces (it was paired before).
    replaces: Option<String>,
}

impl Backend for TauriBackend {
    fn authenticate(&self, device: &str, token: &str, ip: &str) -> Option<AuthedDevice> {
        let db = self.app.state::<AppState>().db().ok()?;
        let d = core_remote::authenticate(&db, device, token)
            .ok()
            .flatten()?;
        let _ = core_remote::touch(&db, &d.id, ip);
        Some(authed(d))
    }

    fn pair_begin(&self, code: &str, phone: &PairingPhone, ip: &str) -> Result<u64, String> {
        {
            let mut p = PAIRING.lock().unwrap_or_else(|x| x.into_inner());
            let Some(c) = p.as_mut() else {
                return Err("pairing_closed".into());
            };
            if !c.check(code) {
                if c.expired() {
                    *p = None;
                }
                return Err("wrong_code".into());
            }
            // One code, one phone – until the user decided (see `pair_cancelled`).
            *PAIR_TAKEN.lock().unwrap_or_else(|x| x.into_inner()) = p.take();
        }
        let (id, rx) = self.hub.new_pair_request();
        self.waiters.put(id, rx);
        // Paired before (app reinstalled)? Then the user sees which entry it replaces.
        let replaces = phone.hw.as_deref().and_then(|h| {
            let db = self.app.state::<AppState>().db().ok()?;
            core_remote::device_by_hw(&db, h)
                .ok()
                .flatten()
                .map(|d| d.name)
        });
        let req = PairRequest {
            request_id: id,
            name: phone
                .name
                .chars()
                .filter(|c| !c.is_control())
                .take(60)
                .collect(),
            model: phone
                .model
                .as_deref()
                .map(|m| m.chars().filter(|c| !c.is_control()).take(60).collect()),
            ip: ip.to_string(),
            replaces,
        };
        let who = req.name.clone();
        log::info!("remote: pairing request from {who} ({ip})");
        let _ = self.app.emit("gv://remote-pair-request", req);
        // The question must not get lost behind a game or in the tray.
        if let Some(w) = self.app.get_webview_window("main") {
            let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
        }
        let de = crate::shell::is_german(&self.app);
        crate::shell::notify_always(
            &self.app,
            if de {
                "Handy möchte sich koppeln"
            } else {
                "Phone wants to pair"
            },
            &if de {
                format!("{who}: In GAMEVAULT auf „Erlauben“ klicken.")
            } else {
                format!("{who}: click \"Allow\" in GAMEVAULT.")
            },
        );
        Ok(id)
    }

    fn pair_cancelled(&self) {
        let taken = PAIR_TAKEN.lock().unwrap_or_else(|x| x.into_inner()).take();
        if let Some(code) = taken.filter(|c| !c.expired()) {
            let mut p = PAIRING.lock().unwrap_or_else(|x| x.into_inner());
            if p.is_none() {
                *p = Some(code);
            }
        }
    }

    fn pair_finish(
        &self,
        phone: &PairingPhone,
        ip: &str,
    ) -> Result<(AuthedDevice, String), String> {
        *PAIR_TAKEN.lock().unwrap_or_else(|x| x.into_inner()) = None;
        let db = self.app.state::<AppState>().db().map_err(|e| e.code)?;
        let (id, token, reused) = core_remote::pair_device(
            &db,
            &phone.name,
            phone.model.as_deref(),
            phone.hw.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        if reused {
            // The old app's connections use the old secret: end them.
            if let Some(h) = hub() {
                h.disconnect(&id);
            }
            refresh_muted(&db);
        }
        let _ = core_remote::touch(&db, &id, ip);
        let d = core_remote::device(&db, &id).map_err(|e| e.to_string())?;
        let _ = self.app.emit("gv://remote-devices-changed", ());
        Ok((authed(d), token))
    }

    fn welcome(&self, dev: &AuthedDevice) -> Value {
        json!({
            "pc": { "name": pc_name(), "version": self.app.package_info().version.to_string(),
                    "os": gamevault_core::sysinfo::System::long_os_version().ok() },
            "device": { "id": dev.id, "name": dev.name },
            "perms": dev.permissions,
            // Current addresses (the phone adds new ones, e.g. Tailscale for mobile data).
            "hosts": tls::local_addresses(),
            "tailscale": tls::tailscale_address(),
            "clipSync": clip::on(),
        })
    }

    fn handle(&self, dev: &AuthedDevice, method: &str, p: Value) -> Result<Value, String> {
        let note = remote_log::worth_noting(method, &p).then(|| p.clone());
        let r = handle(&self.app, &self.hub, dev, method, p);
        if let Some(p) = note {
            self.write_down(dev, method, &p, &r);
        }
        r
    }

    fn on_binary(&self, dev: &AuthedDevice, data: &[u8]) {
        if dev.can("mirror") {
            mirror::frame(&dev.id, data);
        }
    }

    fn on_connect(&self, dev: &AuthedDevice, route: &str) {
        if let Ok(db) = self.app.state::<AppState>().db() {
            if remote_log::connected(&db, &dev.id, &dev.name, route).unwrap_or(false) {
                let _ = self.app.emit("gv://remote-log", ());
            }
        }
        screen::phone_online(&dev.id);
        mirror::phone_online(&dev.id);
        let _ = self.app.emit("gv://remote-devices-changed", ());
    }

    fn on_disconnect(&self, dev: &AuthedDevice) {
        // A lost connection only pauses the screen view; the phone continues when back.
        // (An old connection closing late while a new one runs changes nothing.)
        if !self.hub.connected().contains(&dev.id) {
            screen::phone_offline(&dev.id);
            mirror::phone_offline(&self.app, &dev.id);
        }
        let _ = self.app.emit("gv://remote-devices-changed", ());
    }
}

impl TauriBackend {
    /// "Which phone did what": names only, never contents.
    fn write_down(&self, dev: &AuthedDevice, method: &str, p: &Value, r: &Result<Value, String>) {
        let Ok(db) = self.app.state::<AppState>().db() else {
            return;
        };
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let answer = r.as_ref().ok();
        let detail = match method {
            "launchGame" | "closeGame" | "saveBackup" => p
                .get("id")
                .or_else(|| p.get("gameId"))
                .and_then(Value::as_i64)
                .and_then(|id| library::get_game(&db, id).ok())
                .map(|g| g.summary.title),
            "launchProgram" => p
                .get("id")
                .and_then(Value::as_i64)
                .and_then(|id| core_remote::program(&db, id).ok())
                .map(|x| x.name),
            "power" => text(p, "action"),
            // Only the site: a link can carry a secret.
            "downloadAdd" => text(p, "url").and_then(|u| {
                let rest = u.split_once("://")?.1;
                let host = rest.split(['/', '?', '#']).next()?;
                Some(host.rsplit('@').next()?.to_string())
            }),
            "fileOpen" => text(p, "path"),
            "uploadFinish" => answer.and_then(|a| text(a, "name")),
            "settingsSet" => text(p, "key"),
            "ruleRun" => p
                .get("id")
                .and_then(Value::as_i64)
                .and_then(|id| gamevault_core::services::automation::get(&db, id).ok())
                .map(|x| x.name),
            _ => None,
        };
        let _ = remote_log::add(
            &db,
            &dev.id,
            &dev.name,
            method,
            detail.as_deref(),
            r.is_ok(),
        );
        let _ = self.app.emit("gv://remote-log", ());
    }
}

fn need(dev: &AuthedDevice, perm: &str) -> Result<(), String> {
    if dev.can(perm) {
        Ok(())
    } else {
        Err(format!("forbidden:{perm}"))
    }
}

fn param_i64(p: &Value, k: &str) -> Result<i64, String> {
    p.get(k)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("missing:{k}"))
}

fn param_str<'a>(p: &'a Value, k: &str) -> Result<&'a str, String> {
    p.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing:{k}"))
}

fn err(e: gamevault_core::ErrorPayload) -> String {
    match e.reason {
        Some(r) => format!("{}:{r}", e.code),
        None => e.code,
    }
}

fn status_json(app: &AppHandle) -> Value {
    let state = app.state::<AppState>();
    let running = state
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running();
    let db = state.db.clone();
    let games: Vec<Value> = running
        .iter()
        .map(|r| {
            let title = db
                .as_deref()
                .and_then(|db| library::get_game(db, r.game_id).ok())
                .map(|g| g.summary.title)
                .unwrap_or_default();
            json!({ "gameId": r.game_id, "title": title, "startedAt": r.started_at_unix })
        })
        .collect();
    json!({
        "pc": pc_name(),
        "os": gamevault_core::sysinfo::System::long_os_version().ok(),
        "uptime": gamevault_core::sysinfo::System::uptime().ok(),
        "version": app.package_info().version.to_string(),
        "runningGames": games,
        "downloadsActive": crate::downloads_cmds::manager().map(|m| m.active_count()).unwrap_or(0),
        "mirroring": mirror::device().is_some(),
        "now": unix_now(),
    })
}

fn handle(
    app: &AppHandle,
    hub: &Hub,
    dev: &AuthedDevice,
    method: &str,
    p: Value,
) -> Result<Value, String> {
    let state = app.state::<AppState>();
    let db = || state.db().map_err(err);
    match method {
        "status" => {
            need(dev, "view")?;
            Ok(status_json(app))
        }
        "hw" => {
            need(dev, "view")?;
            let info = {
                let guard = hardware::shared().lock().unwrap_or_else(|x| x.into_inner());
                guard.as_ref().map(|m| m.info())
            };
            Ok(json!({ "info": info, "sample": hw_json() }))
        }
        "drives" => {
            need(dev, "view")?;
            Ok(json!(storage::drives()))
        }
        "processes" => {
            need(dev, "view")?;
            let mut src = gamevault_core::tracking::ProcessSource::new().ok_or("unavailable")?;
            let mut names: Vec<String> = src
                .snapshot()
                .into_iter()
                .filter(|p| p.has_window.unwrap_or(true))
                .map(|p| p.name)
                .filter(|n| !n.is_empty())
                .collect();
            names.sort_by_key(|n| n.to_lowercase());
            names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
            // Without window information (not Windows) the list would be every system process.
            let windows_known = cfg!(windows);
            Ok(
                json!({ "programs": names.into_iter().take(80).collect::<Vec<_>>(), "windowsOnly": windows_known }),
            )
        }
        "games" => {
            need(dev, "view")?;
            // "all": also games that are not installed (with their install state).
            let all = p.get("all").and_then(Value::as_bool).unwrap_or(false);
            let q: GameQuery = serde_json::from_value(if all {
                json!({})
            } else {
                json!({ "installed": true })
            })
            .map_err(|e| e.to_string())?;
            let running: Vec<i64> = state
                .tracker
                .lock()
                .unwrap_or_else(|x| x.into_inner())
                .running()
                .iter()
                .map(|r| r.game_id)
                .collect();
            let list = library::query_games(&*db()?, &q).map_err(|e| e.to_string())?;
            Ok(json!(list
                .into_iter()
                .map(|g| json!({
                    "id": g.id, "title": g.title, "platformId": g.platform_id,
                    "playtimeSeconds": g.playtime_seconds, "lastPlayedAt": g.last_played_at,
                    "hasCover": g.cover_path.is_some() || g.banner_path.is_some(),
                    "running": running.contains(&g.id), "favorite": g.is_favorite,
                    "installed": g.is_installed,
                }))
                .collect::<Vec<_>>()))
        }
        "cover" => {
            need(dev, "view")?;
            let id = param_i64(&p, "id")?;
            let g = library::get_game(&*db()?, id).map_err(|e| e.to_string())?;
            let path = g
                .summary
                .cover_path
                .or(g.summary.banner_path)
                .ok_or("no_cover")?;
            let jpg = core_remote::cover_thumbnail(Path::new(&path), 240).ok_or("no_cover")?;
            Ok(json!({ "id": id, "jpeg": base64::engine::general_purpose::STANDARD.encode(jpg) }))
        }
        "launchGame" => {
            need(dev, "launch")?;
            let id = param_i64(&p, "id")?;
            let r = launch::launch(&*db()?, &state.launch_guard, id).map_err(|e| e.to_string())?;
            let _ = app.emit(
                "gv://remote-action",
                json!({ "kind": "launchGame", "device": dev.name, "gameId": id }),
            );
            Ok(serde_json::to_value(r).unwrap_or(Value::Null))
        }
        "programs" => {
            need(dev, "launch")?;
            Ok(json!(core_remote::programs(&*db()?)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|p| json!({ "id": p.id, "name": p.name }))
                .collect::<Vec<_>>()))
        }
        "launchProgram" => {
            need(dev, "launch")?;
            let prog =
                core_remote::program(&*db()?, param_i64(&p, "id")?).map_err(|e| e.to_string())?;
            let path = Path::new(&prog.path);
            if !path.is_file() {
                return Err("program_missing".into());
            }
            std::process::Command::new(path)
                .args(&prog.args)
                .current_dir(path.parent().unwrap_or(Path::new(".")))
                .spawn()
                .map_err(|e| e.to_string())?;
            let _ = app.emit(
                "gv://remote-action",
                json!({ "kind": "launchProgram", "device": dev.name, "name": prog.name }),
            );
            Ok(json!({ "started": prog.name }))
        }
        "power" => {
            need(dev, "power")?;
            power(app, param_str(&p, "action")?, &dev.name)
        }
        "downloads" => {
            need(dev, "view")?;
            Ok(json!(crate::downloads_cmds::list_view(&*db()?)))
        }
        "downloadAdd" => {
            need(dev, "downloads")?;
            let id = crate::downloads_cmds::add(app, param_str(&p, "url")?, None).map_err(err)?;
            Ok(json!({ "id": id }))
        }
        "downloadPause" | "downloadResume" | "downloadCancel" => {
            need(dev, "downloads")?;
            let id = param_i64(&p, "id")?;
            match method {
                "downloadPause" => crate::downloads_cmds::pause(app, id),
                "downloadResume" => crate::downloads_cmds::resume(app, id),
                _ => crate::downloads_cmds::cancel(app, id),
            }
            .map_err(err)?;
            Ok(json!(true))
        }
        "downloadsPauseAll" => {
            need(dev, "downloads")?;
            Ok(json!(crate::downloads_cmds::pause_all(app)))
        }
        "downloadsResumeAll" => {
            need(dev, "downloads")?;
            Ok(json!(crate::downloads_cmds::resume_all(app)))
        }
        "clipboardGet" => {
            need(dev, "clipboard")?;
            let text = arboard::Clipboard::new()
                .and_then(|mut c| c.get_text())
                .unwrap_or_default();
            Ok(json!({ "text": text.chars().take(100_000).collect::<String>() }))
        }
        "clipboardSet" => {
            need(dev, "clipboard")?;
            let text = param_str(&p, "text")?;
            if text.chars().count() > clip::MAX_CHARS {
                return Err("too_long".into());
            }
            // "auto": sent by the sync, not by a tap – then without a message on the PC.
            let auto = p.get("auto").and_then(Value::as_bool) == Some(true);
            if auto && !clip::on() {
                return Err("sync_off".into());
            }
            clip::write(text)?;
            if clip::on() {
                hub.send_all("clipboard", Some(&dev.id), "clip", &json!({ "text": text }));
            }
            if !auto {
                let _ = app.emit(
                    "gv://remote-clipboard",
                    json!({ "device": dev.name, "chars": text.chars().count() }),
                );
            }
            Ok(json!(true))
        }
        "photosReply" => {
            need(dev, "view")?;
            Ok(json!(photos::reply(&dev.id, &p)))
        }
        "mirrorStart" => {
            need(dev, "mirror")?;
            let limits = core_remote::device(&*db()?, &dev.id)
                .map(|d| d.settings)
                .unwrap_or_default();
            mirror::start(app, dev, &p, &limits)
        }
        "deviceInfo" => {
            need(dev, "view")?;
            let info: core_remote::DeviceInfo =
                serde_json::from_value(p).map_err(|_| "invalid_info".to_string())?;
            if core_remote::set_info(&*db()?, &dev.id, &info).map_err(|e| e.to_string())? {
                let _ = app.emit("gv://remote-devices-changed", ());
            }
            Ok(json!(true))
        }
        "mirrorStop" => {
            if mirror::device() == Some(dev.id.clone()) {
                mirror::end(app, "phone");
            }
            Ok(json!(true))
        }
        "notifyTest" => {
            need(dev, "view")?;
            let de = crate::shell::is_german(app);
            hub.send_to(
                &dev.id,
                "notify",
                &json!({ "kind": "test", "title": "GAMEVAULT",
                         "body": if de { "Benachrichtigungen kommen an." } else { "Notifications arrive." },
                         "at": unix_now() }),
            );
            Ok(json!(true))
        }
        _ => {
            extra::handle(app, hub, dev, method, &p).unwrap_or_else(|| Err("unknown_method".into()))
        }
    }
}

#[cfg(windows)]
fn shutdown_cmd(args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let ok = std::process::Command::new("shutdown")
        .args(args)
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if ok {
        Ok(())
    } else {
        Err("shutdown_failed".into())
    }
}

#[cfg(not(windows))]
fn shutdown_cmd(_args: &[&str]) -> Result<(), String> {
    Err("windows_only".into())
}

pub const POWER_DELAY: u32 = 30;

/// Counts shutdown requests and cancels: the "close programs" step only runs for the
/// newest request that was not cancelled.
static POWER_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 5 s before the shutdown: ask all programs to close normally (they can still save),
/// then let Windows finish. Only if the shutdown is really still pending.
fn close_apps_before(action: &str, comment: String) {
    use gamevault_core::services::power;
    use std::sync::atomic::Ordering;
    let gen = POWER_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let flag = if action == "shutdown" { "/s" } else { "/r" };
    let _ = std::thread::Builder::new()
        .name("gv-power-close".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(
                (POWER_DELAY - power::CLOSE_BEFORE_SECS) as u64,
            ));
            if POWER_GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            // "shutdown /a" only succeeds while a shutdown is pending – cancelled in
            // Windows meanwhile → leave the programs alone.
            if shutdown_cmd(&["/a"]).is_err() {
                log::info!("power: no shutdown pending any more – programs stay open");
                return;
            }
            let pids = gamevault_core::tracking::ProcessSource::new()
                .map(|mut s| power::apps_to_close(&s.snapshot(), std::process::id()))
                .unwrap_or_default();
            log::info!("power: asking {} programs to close", pids.len());
            for args in power::taskkill_batches(&pids) {
                let _ = extra::quiet(std::process::Command::new("taskkill").args(&args)).status();
            }
            let left = power::CLOSE_BEFORE_SECS.to_string();
            // Windows ends whatever is still open (a delay > 0 implies "force").
            if shutdown_cmd(&[flag, "/t", &left, "/c", &comment]).is_err() {
                let _ = shutdown_cmd(&[flag, "/t", "1"]);
            }
        });
}

/// Shutdown/restart after 30 s (cancellable on the PC and the phone).
fn power(app: &AppHandle, action: &str, by: &str) -> Result<Value, String> {
    let de = crate::shell::is_german(app);
    let delay = POWER_DELAY.to_string();
    let comment = format!("GAMEVAULT REMOTE ({by})");
    match action {
        "shutdown" | "restart" => {
            let flag = if action == "shutdown" { "/s" } else { "/r" };
            shutdown_cmd(&[flag, "/t", &delay, "/c", &comment])?;
            close_apps_before(action, comment.clone());
            let _ = app.emit(
                "gv://power-pending",
                json!({ "action": action, "seconds": POWER_DELAY, "device": by }),
            );
            let (t, b) = match (action, de) {
                ("shutdown", true) => (
                    "PC fährt herunter",
                    format!("In {POWER_DELAY} Sekunden – ausgelöst von {by}. 5 Sekunden vorher werden alle Programme geschlossen."),
                ),
                ("shutdown", false) => (
                    "PC is shutting down",
                    format!("In {POWER_DELAY} seconds – started by {by}. All programs are closed 5 seconds before."),
                ),
                (_, true) => (
                    "PC startet neu",
                    format!("In {POWER_DELAY} Sekunden – ausgelöst von {by}."),
                ),
                (_, false) => (
                    "PC is restarting",
                    format!("In {POWER_DELAY} seconds – started by {by}."),
                ),
            };
            notify(
                if action == "shutdown" {
                    "pcShutdown"
                } else {
                    "pcRestart"
                },
                t,
                &b,
            );
            Ok(json!({ "action": action, "seconds": POWER_DELAY }))
        }
        "cancel" => {
            POWER_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            shutdown_cmd(&["/a"])?;
            let _ = app.emit("gv://power-pending", json!({ "action": "cancel" }));
            notify(
                "pcShutdown",
                if de { "Abgebrochen" } else { "Cancelled" },
                if de {
                    "Der PC bleibt an."
                } else {
                    "The PC stays on."
                },
            );
            Ok(json!({ "action": "cancel" }))
        }
        _ => Err("invalid_action".into()),
    }
}

// ----- Commands --------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteStatus {
    pub running: bool,
    pub port: Option<u16>,
    pub fingerprint: Option<String>,
    pub addresses: Vec<String>,
    pub connected: Vec<String>,
    /// The PC's Tailscale address (for connecting over mobile data), if Tailscale runs.
    pub tailscale: Option<String>,
    /// Paused by the schedule: starts again at this time ("08:00").
    pub paused_until: Option<String>,
}

#[tauri::command]
pub fn remote_status(state: State<'_, AppState>) -> RemoteStatus {
    status_of(&state)
}

fn status_of(state: &AppState) -> RemoteStatus {
    let paused_until = pause(state);
    let r = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    RemoteStatus {
        running: r.is_some(),
        port: r.as_ref().map(|r| r.port),
        fingerprint: r.as_ref().map(|r| r.fingerprint.clone()),
        addresses: tls::local_addresses(),
        connected: r.as_ref().map(|r| r.hub.connected()).unwrap_or_default(),
        tailscale: tls::tailscale_address(),
        paused_until: paused_until.filter(|_| r.is_none()),
    }
}

/// Settings of the Remote page changed (schedule, clipboard sync): apply them now.
#[tauri::command]
pub async fn remote_refresh(app: AppHandle) -> RemoteStatus {
    look_after(&app).await;
    status_of(&app.state::<AppState>())
}

/// How the phones are connected; asks them for a new delay at the same time.
#[tauri::command]
pub fn remote_links() -> Vec<server::LinkView> {
    let Some(h) = hub() else { return Vec::new() };
    let l = h.links();
    h.ping();
    l
}

#[tauri::command]
pub async fn remote_log_list(
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> ApiResult<Vec<remote_log::Entry>> {
    state
        .with_db(move |db| remote_log::list(db, device_id.as_deref(), 200))
        .await
}

#[tauri::command]
pub async fn remote_log_clear(state: State<'_, AppState>) -> ApiResult<()> {
    state.with_db(remote_log::clear).await
}

/// Rights with one click: `view`, `guest` (one hour) or `all`.
#[tauri::command]
pub async fn remote_device_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    preset: String,
) -> ApiResult<Vec<String>> {
    let i = id.clone();
    let perms = state
        .with_db(move |db| core_remote::apply_preset(db, &i, &preset, unix_now()))
        .await?;
    if let Some(h) = hub() {
        rights_changed(&app, &h, &id, &perms);
    }
    let _ = app.emit("gv://remote-devices-changed", ());
    Ok(perms)
}

/// New rights count at once; whatever is no longer allowed ends.
fn rights_changed(app: &AppHandle, hub: &Hub, id: &str, perms: &[String]) {
    hub.update_permissions(id, perms);
    let can = |p: &str| perms.iter().any(|x| x == p);
    if !can("screen") {
        screen::stop(app, Some(id), "permission");
    }
    if !can("mirror") && mirror::device().as_deref() == Some(id) {
        mirror::end(app, "permission");
    }
}

fn photo_error(e: String) -> gamevault_core::ErrorPayload {
    let reason: &'static str = match e.as_str() {
        "off" => "photos_off",
        "no_permission" => "photos_permission",
        "gone" => "photo_gone",
        "device_offline" => "device_offline",
        "no_answer" => "photos_no_answer",
        _ => "photos_failed",
    };
    payload("validation", Some(reason), e)
}

/// The newest photos of a phone as small previews (its owner allowed it in the app).
#[tauri::command]
pub async fn remote_photos(id: String, offset: u32) -> ApiResult<photos::Page> {
    let h = online_or_err(&id)?;
    tauri::async_runtime::spawn_blocking(move || photos::list(&h, &id, offset))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .map_err(photo_error)
}

/// Lets the phone send one of those photos (lands in "Vom Handy").
#[tauri::command]
pub async fn remote_photo_get(
    state: State<'_, AppState>,
    id: String,
    photo: String,
) -> ApiResult<()> {
    let i = id.clone();
    let dev = state.with_db(move |db| core_remote::device(db, &i)).await?;
    if !dev.can("files") {
        return Err(payload("validation", Some("no_files_right"), "no right"));
    }
    let h = online_or_err(&id)?;
    tauri::async_runtime::spawn_blocking(move || photos::fetch(&h, &id, &photo))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .map_err(photo_error)
}

/// Asks the sharing phone for control (`request`) or ends it (`stop`).
#[tauri::command]
pub fn remote_control(action: String) -> ApiResult<Option<String>> {
    let dev = mirror::device().ok_or_else(|| {
        payload(
            "validation",
            Some("not_mirroring"),
            "no phone shares its screen",
        )
    })?;
    let hub = hub().ok_or_else(|| payload("validation", Some("remote_off"), "remote is off"))?;
    match action.as_str() {
        "request" => {
            hub.send_to(&dev, "control", &json!({ "action": "request" }));
        }
        "stop" => {
            hub.send_to(&dev, "control", &json!({ "action": "stop" }));
            extra::set_control(None);
        }
        _ => return Err(payload("validation", Some("invalid"), "unknown action")),
    }
    Ok(extra::control_state())
}

/// One mouse/keyboard event for the sharing phone (only while its owner allowed control).
#[tauri::command]
pub fn remote_control_input(event: Value) -> ApiResult<()> {
    if extra::control_state().as_deref() != Some("allowed") {
        return Err(payload(
            "validation",
            Some("control_off"),
            "control not allowed",
        ));
    }
    let dev = mirror::device()
        .ok_or_else(|| payload("validation", Some("not_mirroring"), "no sharing"))?;
    let mut e = extra::clean_input(&event)
        .ok_or_else(|| payload("validation", Some("invalid"), "unknown input"))?;
    e["action"] = json!("input");
    if let Some(h) = hub() {
        h.send_to(&dev, "control", &e);
    }
    Ok(())
}

/// Which phone watches the PC screen right now (for the banner).
#[tauri::command]
pub fn remote_screen_status() -> Option<Value> {
    screen::viewer()
        .map(|(id, name, secs)| json!({ "deviceId": id, "deviceName": name, "seconds": secs }))
}

/// Phones on the USB cable (adb) – for the Remote page.
#[tauri::command]
pub fn remote_usb_status() -> usb::UsbStatus {
    usb::status()
}

/// Help for "on the go" (mobile data via Tailscale): `download` opens the Tailscale
/// download page, `firewall` lets connections from the Tailscale network through the
/// Windows firewall (only addresses 100.64.0.0/10, only the Remote port; Windows asks
/// for admin rights).
#[tauri::command]
pub fn remote_tailscale(app: AppHandle, action: String) -> ApiResult<bool> {
    use tauri_plugin_opener::OpenerExt;
    match action.as_str() {
        "download" => app
            .opener()
            .open_url("https://tailscale.com/download/windows", None::<&str>)
            .map(|_| true)
            .map_err(|e| payload("io", None, e.to_string())),
        "firewall" => {
            let port = RUNNING
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .map(|r| r.port)
                .unwrap_or(DEFAULT_PORT);
            tailscale_firewall(port).map_err(|e| payload("io", Some("firewall"), e))?;
            Ok(true)
        }
        _ => Err(payload("validation", Some("action"), "unknown action")),
    }
}

/// The netsh call for [`remote_tailscale`] (pure text, tested).
#[cfg_attr(not(windows), allow(dead_code))]
fn firewall_args(port: u16) -> String {
    let rule = "name=GAMEVAULT-Remote-Tailscale";
    format!(
        "/c netsh advfirewall firewall delete rule {rule} & netsh advfirewall firewall add rule {rule} dir=in action=allow protocol=TCP localport={port} remoteip=100.64.0.0/10 profile=any"
    )
}

#[cfg(windows)]
fn tailscale_firewall(port: u16) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let ps = format!(
        "Start-Process -FilePath cmd.exe -Verb RunAs -WindowStyle Hidden -Wait -ArgumentList '{}'",
        firewall_args(port)
    );
    let st = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps.as_str()])
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err("cancelled".into())
    }
}

#[cfg(not(windows))]
fn tailscale_firewall(_port: u16) -> Result<(), String> {
    Err("windows_only".into())
}

/// Ends the PC screen view from the PC.
#[tauri::command]
pub fn remote_screen_stop(app: AppHandle) {
    screen::stop(&app, None, "pc");
}

/// File transfers with phones (newest first).
#[tauri::command]
pub async fn remote_transfers(
    state: State<'_, AppState>,
) -> ApiResult<Vec<gamevault_core::services::transfer::Transfer>> {
    state
        .with_db(|db| gamevault_core::services::transfer::list(db, None))
        .await
}

#[tauri::command]
pub async fn remote_transfer_cancel(state: State<'_, AppState>, id: String) -> ApiResult<()> {
    state
        .with_db(move |db| gamevault_core::services::transfer::cancel(db, None, &id))
        .await
}

/// Sends files the user picked on the PC to a phone (the phone downloads them).
#[tauri::command]
pub async fn remote_send_files(
    app: AppHandle,
    device_id: String,
    paths: Vec<String>,
) -> ApiResult<usize> {
    tauri::async_runtime::spawn_blocking(move || extra::offer_files(&app, &device_id, &paths))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .map(|v| v.len())
        .map_err(|e| {
            let (code, reason) = e.split_once(':').unwrap_or(("internal", e.as_str()));
            payload(code, Some(reason), e.clone())
        })
}

/// Opens "Vom Handy" (received files) or "Freigaben" (what phones may download).
#[tauri::command]
pub fn remote_open_folder(app: AppHandle, which: String) -> ApiResult<()> {
    let dir = match which.as_str() {
        "inbox" => extra::inbox_dir(&app),
        "share" => extra::share_dir(&app),
        "captures" => extra::captures_dir(&app),
        _ => return Err(payload("validation", Some("invalid"), "unknown folder")),
    };
    std::fs::create_dir_all(&dir).map_err(|e| payload("io", None, e.to_string()))?;
    crate::commands::open_path(&app, &dir.to_string_lossy())
}

/// Switches REMOTE on or off (and remembers it).
#[tauri::command]
pub async fn remote_set_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> ApiResult<RemoteStatus> {
    state
        .with_db(move |db| {
            gamevault_core::services::settings::set(db, "remoteEnabled", json!(enabled))
        })
        .await?;
    WAITING.store(enabled && pause(&state).is_some(), Ordering::Relaxed);
    if !enabled {
        stop(&app);
    } else if !WAITING.load(Ordering::Relaxed) {
        start(&app)
            .await
            .map_err(|e| payload("remote_start_failed", None, e))?;
    }
    Ok(status_of(&state))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingView {
    pub uri: String,
    pub svg: String,
    pub code: String,
    pub expires_in: u64,
    pub addresses: Vec<String>,
    pub port: u16,
}

/// Creates a new one-time pairing code and its QR.
#[tauri::command]
pub fn remote_pairing_start() -> ApiResult<PairingView> {
    let (port, fp) = {
        let r = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        let r = r
            .as_ref()
            .ok_or_else(|| payload("validation", Some("remote_off"), "remote not running"))?;
        r.hub.guard.forgive_all();
        (r.port, r.fingerprint.clone())
    };
    let addresses = tls::local_addresses();
    if addresses.is_empty() {
        return Err(payload(
            "validation",
            Some("no_network"),
            "no local network address",
        ));
    }
    let code = PairingCode::new();
    let info = PairingInfo {
        v: 1,
        pc: pc_name(),
        hosts: addresses.clone(),
        port,
        fp,
        code: code.code.clone(),
    };
    let uri = core_remote::pairing_uri(&info);
    let svg = qrcode::QrCode::with_error_correction_level(uri.as_bytes(), qrcode::EcLevel::M)
        .map_err(|e| payload("internal", None, e.to_string()))?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .dark_color(qrcode::render::svg::Color("#000000"))
        .light_color(qrcode::render::svg::Color("#ffffff"))
        .build();
    let view = PairingView {
        uri,
        svg,
        code: code.code.clone(),
        expires_in: code.remaining().as_secs(),
        addresses,
        port,
    };
    *PAIRING.lock().unwrap_or_else(|p| p.into_inner()) = Some(code);
    Ok(view)
}

#[tauri::command]
pub fn remote_pairing_cancel() {
    *PAIRING.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// The user's answer to "Allow this phone?".
#[tauri::command]
pub fn remote_pair_answer(request_id: u64, allow: bool) -> bool {
    hub()
        .map(|h| h.answer_pair(request_id, allow))
        .unwrap_or(false)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    #[serde(flatten)]
    pub device: core_remote::Device,
    pub online: bool,
}

#[tauri::command]
pub async fn remote_devices(state: State<'_, AppState>) -> ApiResult<Vec<DeviceView>> {
    let online = hub().map(|h| h.connected()).unwrap_or_default();
    let list = state.with_db(core_remote::devices).await?;
    Ok(list
        .into_iter()
        .map(|d| DeviceView {
            online: online.contains(&d.id),
            device: d,
        })
        .collect())
}

#[tauri::command]
pub async fn remote_device_permissions(
    state: State<'_, AppState>,
    id: String,
    permissions: Vec<String>,
) -> ApiResult<()> {
    let (i, p) = (id.clone(), permissions.clone());
    state
        .with_db(move |db| core_remote::set_permissions(db, &i, &p))
        .await?;
    if let (Some(h), Some(app)) = (hub(), APP.get()) {
        rights_changed(app, &h, &id, &permissions);
    }
    Ok(())
}

#[tauri::command]
pub async fn remote_device_rename(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> ApiResult<()> {
    state
        .with_db(move |db| core_remote::rename_device(db, &id, &name))
        .await
}

#[tauri::command]
pub async fn remote_device_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> ApiResult<()> {
    let i = id.clone();
    state
        .with_db(move |db| core_remote::remove_device(db, &i))
        .await?;
    if let Some(h) = hub() {
        h.send_to(&id, "goodbye", &json!({ "reason": "removed" }));
        h.disconnect(&id);
    }
    if mirror::device() == Some(id) {
        mirror::end(&app, "removed");
    }
    let _ = app.emit("gv://remote-devices-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn remote_device_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    settings: core_remote::DeviceSettings,
) -> ApiResult<()> {
    state
        .with_db(move |db| {
            core_remote::set_settings(db, &id, &settings)?;
            refresh_muted(db);
            Ok(())
        })
        .await?;
    let _ = app.emit("gv://remote-devices-changed", ());
    Ok(())
}

fn online_or_err(id: &str) -> ApiResult<Arc<Hub>> {
    let h = hub().ok_or_else(|| payload("validation", Some("remote_off"), "remote off"))?;
    if !h.connected().iter().any(|d| d == id) {
        return Err(payload(
            "validation",
            Some("device_offline"),
            "device offline",
        ));
    }
    Ok(h)
}

/// "Find my phone": the phone rings at full volume until it is touched (max 30 s).
#[tauri::command]
pub fn remote_device_ring(id: String) -> ApiResult<()> {
    online_or_err(&id)?.send_to(&id, "ring", &json!({ "seconds": 30 }));
    Ok(())
}

/// Ends the connection; the phone stays away until its app is opened again.
#[tauri::command]
pub fn remote_device_disconnect(app: AppHandle, id: String) -> ApiResult<()> {
    let h = online_or_err(&id)?;
    h.send_to(&id, "goodbye", &json!({ "reason": "pc" }));
    h.disconnect(&id);
    if mirror::device() == Some(id) {
        mirror::end(&app, "disconnected");
    }
    let _ = app.emit("gv://remote-devices-changed", ());
    Ok(())
}

/// Sends a text or link to the phone (it lands in the phone's clipboard; links can be opened).
#[tauri::command]
pub fn remote_device_send_text(id: String, text: String) -> ApiResult<()> {
    let text: String = text.chars().take(100_000).collect();
    if text.trim().is_empty() {
        return Err(payload("validation", Some("empty"), "empty text"));
    }
    online_or_err(&id)?.send_to(&id, "text", &json!({ "text": text, "from": pc_name() }));
    Ok(())
}

#[tauri::command]
pub async fn remote_programs(state: State<'_, AppState>) -> ApiResult<Vec<core_remote::Program>> {
    state.with_db(core_remote::programs).await
}

#[tauri::command]
pub async fn remote_program_add(
    state: State<'_, AppState>,
    name: String,
    path: String,
    args: Vec<String>,
) -> ApiResult<i64> {
    state
        .with_db(move |db| core_remote::add_program(db, &name, &path, &args))
        .await
}

#[tauri::command]
pub async fn remote_program_remove(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    state
        .with_db(move |db| core_remote::remove_program(db, id))
        .await
}

/// Cancels a shutdown/restart that is counting down.
#[tauri::command]
pub fn remote_power_cancel(app: AppHandle) -> ApiResult<()> {
    power(&app, "cancel", "PC")
        .map(|_| ())
        .map_err(|e| payload("power_failed", None, e))
}

#[tauri::command]
pub fn remote_send_test(app: AppHandle) {
    let de = crate::shell::is_german(&app);
    notify(
        "test",
        "GAMEVAULT",
        if de {
            "Test vom PC – Benachrichtigungen kommen an."
        } else {
            "Test from the PC – notifications arrive."
        },
    );
}

#[cfg(test)]
mod tailscale_tests {
    #[test]
    fn tailscale_firewall_rule_is_narrow() {
        let a = super::firewall_args(47820);
        assert!(a.contains("localport=47820"));
        assert!(a.contains("remoteip=100.64.0.0/10"));
        assert!(a.contains("protocol=TCP"));
        assert!(
            !a.contains('\''),
            "no quotes that would break the PowerShell call"
        );
    }
}
