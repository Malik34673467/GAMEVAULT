//! More phone requests (0.9.0): closing games, locking the PC, file transfers,
//! statistics, achievements, save backups, automation rules, Guardian and a few settings.

use std::path::{Path, PathBuf};

use base64::Engine;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use gamevault_core::services::remote as core_remote;
use gamevault_core::services::{achievements, automation, saves_mods, settings, stats, transfer};

use super::server::{AuthedDevice, Hub};
use super::{need, param_i64, param_str, unix_now};
use crate::state::AppState;

/// Settings a phone may change (nothing that touches Windows itself).
pub const PHONE_SETTINGS: &[&str] = &[
    "trackingEnabled",
    "notifyAchievements",
    "notifySessionEnd",
    "notifyUpdates",
    "notifyBackups",
    "notifyDownloads",
    "saveBackupAuto",
    "backupAuto",
    "achievementsAutoSync",
    "mediaAutoScan",
    "quietWhileGaming",
];

fn docs_root(app: &AppHandle) -> PathBuf {
    let state = app.state::<AppState>();
    state
        .paths
        .default_backup_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.data_dir.clone())
}

/// Files from phones land here.
pub fn inbox_dir(app: &AppHandle) -> PathBuf {
    docs_root(app).join("Vom Handy")
}

/// Phones may browse and download only from here.
pub fn share_dir(app: &AppHandle) -> PathBuf {
    docs_root(app).join("Freigaben")
}

/// Pictures and videos of a shared phone screen.
pub fn captures_dir(app: &AppHandle) -> PathBuf {
    docs_root(app).join("Handy-Aufnahmen")
}

fn e(x: gamevault_core::CoreError) -> String {
    super::err(crate::state::to_payload(x))
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

#[cfg(windows)]
pub(super) fn quiet(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}

#[cfg(not(windows))]
pub(super) fn quiet(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd
}

/// Handles the requests added in 0.9.0. `None`: not one of them.
pub fn handle(
    app: &AppHandle,
    hub: &Hub,
    dev: &AuthedDevice,
    method: &str,
    p: &Value,
) -> Option<Result<Value, String>> {
    run(app, hub, dev, method, p)
}

fn run(
    app: &AppHandle,
    hub: &Hub,
    dev: &AuthedDevice,
    method: &str,
    p: &Value,
) -> Option<Result<Value, String>> {
    let state = app.state::<AppState>();
    let db = || state.db().map_err(super::err);
    let r: Result<Value, String> = (|| match method {
        // ----- games & PC -----
        "closeGame" => {
            need(dev, "close")?;
            let id = param_i64(p, "id")?;
            let force = p.get("force").and_then(Value::as_bool).unwrap_or(false);
            let mut src = gamevault_core::tracking::ProcessSource::new().ok_or("unavailable")?;
            let pids = core_remote::game_pids(&*db()?, id, &src.snapshot()).map_err(e)?;
            if pids.is_empty() {
                return Err("not_running".into());
            }
            if !cfg!(windows) {
                return Err("windows_only".into());
            }
            for pid in &pids {
                let pid = pid.to_string();
                let mut args = vec!["/PID", pid.as_str(), "/T"];
                // Without /F Windows asks the game to close (like clicking X) – progress is saved.
                if force {
                    args.push("/F");
                }
                let _ = quiet(std::process::Command::new("taskkill").args(&args)).status();
            }
            log::info!(
                "remote: {} asked to close game {id} ({} processes, force={force})",
                dev.name,
                pids.len()
            );
            let _ = app.emit(
                "gv://remote-action",
                json!({ "kind": "closeGame", "device": dev.name, "gameId": id, "force": force }),
            );
            Ok(json!({ "processes": pids.len(), "force": force }))
        }
        "lockPc" => {
            need(dev, "power")?;
            if !cfg!(windows) {
                return Err("windows_only".into());
            }
            quiet(std::process::Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]))
                .spawn()
                .map_err(|x| x.to_string())?;
            log::info!("remote: {} locked the PC", dev.name);
            Ok(json!(true))
        }

        // ----- modules -----
        "stats" => {
            need(dev, "view")?;
            let (today, week_from): (String, String) = db()?
                .conn()
                .map_err(e)?
                .query_row(
                    "SELECT date('now', 'localtime'), date('now', 'localtime', '-6 days')",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|x| x.to_string())?;
            let range = |from: Option<String>| stats::StatsRange { from, to: None };
            let d = stats::dashboard(&*db()?, &range(Some(today.clone()))).map_err(e)?;
            let w = stats::dashboard(&*db()?, &range(Some(week_from))).map_err(e)?;
            let all = stats::dashboard(&*db()?, &range(None)).map_err(e)?;
            Ok(json!({
                "today": { "seconds": d.playtime_seconds, "sessions": d.session_count },
                "week": { "seconds": w.playtime_seconds, "sessions": w.session_count, "games": w.games_played,
                          "daily": w.daily, "mostPlayed": w.most_played },
                "total": { "seconds": all.playtime_seconds, "sessions": all.session_count, "games": all.games_played,
                           "library": all.library, "longest": all.longest_session_seconds },
            }))
        }
        "achievements" => {
            need(dev, "view")?;
            let o = achievements::overview(&*db()?).map_err(e)?;
            let mut v = serde_json::to_value(o).unwrap_or(Value::Null);
            // Keep the answer small: the phone shows totals and the latest unlocks.
            if let Some(obj) = v.as_object_mut() {
                for (_, list) in obj.iter_mut() {
                    if let Some(a) = list.as_array_mut() {
                        a.truncate(30);
                    }
                }
            }
            Ok(v)
        }
        "saveGames" => {
            need(dev, "view")?;
            let root = docs_root(app).join("Spielstände");
            Ok(json!(saves_mods::save_overview(&*db()?, &root).map_err(e)?))
        }
        "saveBackup" => {
            need(dev, "settings")?;
            let id = param_i64(p, "gameId")?;
            let root = docs_root(app).join("Spielstände");
            let b = saves_mods::create_save_backup(&*db()?, &root, id, "manual").map_err(e)?;
            let _ = app.emit("gv://saves-changed", id);
            Ok(json!(b))
        }
        "rules" => {
            need(dev, "view")?;
            let rules = automation::list(&*db()?).map_err(e)?;
            Ok(json!(rules
                .into_iter()
                .map(|r| json!({
                    "id": r.id, "name": r.name, "enabled": r.enabled, "lastRunAt": r.last_run_at,
                    "phoneAllowed": phone_may_run(&r),
                }))
                .collect::<Vec<_>>()))
        }
        "ruleRun" => {
            need(dev, "settings")?;
            let rule = automation::get(&*db()?, param_i64(p, "id")?).map_err(e)?;
            if !phone_may_run(&rule) {
                return Err("not_from_phone".into());
            }
            let (ok, msg) = crate::automation_engine::execute(app, &rule);
            let _ = automation::log_run(
                &*db()?,
                &rule,
                &format!("Handy: {}", dev.name),
                if ok { "ok" } else { "failed" },
                &msg,
            );
            let _ = app.emit("gv://automation-changed", ());
            Ok(json!({ "ok": ok, "message": msg }))
        }
        "guardianScan" => {
            need(dev, "settings")?;
            let started = crate::guardian_cmds::start_job(
                app,
                crate::guardian_cmds::Job::Scan(None, crate::guardian_cmds::ScanKind::Quick),
            );
            Ok(json!({ "started": started }))
        }
        "settingsGet" => {
            need(dev, "view")?;
            let all = settings::get_all(&*db()?).map_err(e)?;
            Ok(json!(PHONE_SETTINGS
                .iter()
                .map(|k| json!({ "key": k, "value": all.get(*k).cloned().unwrap_or(Value::Null) }))
                .collect::<Vec<_>>()))
        }
        "settingsSet" => {
            need(dev, "settings")?;
            let key = param_str(p, "key")?;
            if !PHONE_SETTINGS.contains(&key) {
                return Err("not_from_phone".into());
            }
            let value = p.get("value").cloned().ok_or("missing:value")?;
            settings::set(&*db()?, key, value.clone()).map_err(e)?;
            let _ = app.emit(
                "gv://settings-changed",
                json!({ "key": key, "value": value }),
            );
            log::info!("remote: {} set {key}", dev.name);
            Ok(json!(true))
        }

        // ----- PC screen on the phone -----
        "screenMonitors" => {
            need(dev, "screen")?;
            Ok(json!(gamevault_core::services::screen::monitors()))
        }
        "screenStart" => {
            need(dev, "screen")?;
            super::screen::start(app, dev, p)
        }
        "screenAck" => {
            let seq = p.get("seq").and_then(Value::as_u64).ok_or("missing:seq")? as u32;
            super::screen::ack(dev, seq)
        }
        "screenSet" => {
            need(dev, "screen")?;
            super::screen::set(dev, p)
        }
        "screenStop" => {
            super::screen::stop(app, Some(&dev.id), "phone");
            Ok(json!(true))
        }

        // ----- control from the PC -----
        "controlState" => {
            // The phone tells whether its owner allowed control (allowed · denied · stopped ·
            // needs_service · no_mirror). Input is only ever sent while it is "allowed".
            let st = param_str(p, "state")?;
            if !["allowed", "denied", "stopped", "needs_service", "no_mirror"].contains(&st) {
                return Err("invalid_state".into());
            }
            set_control(Some((dev.id.clone(), st.to_string())));
            log::info!("remote control on {}: {st}", dev.name);
            let _ = app.emit(
                "gv://remote-control",
                json!({ "deviceId": dev.id, "state": st }),
            );
            Ok(json!(true))
        }

        // ----- files -----
        "filesList" => {
            need(dev, "files")?;
            let rel = p.get("path").and_then(Value::as_str).unwrap_or("");
            Ok(json!(
                transfer::shared_list(&share_dir(app), rel).map_err(e)?
            ))
        }
        "fileOpen" => {
            need(dev, "files")?;
            let path = transfer::shared_path(&share_dir(app), param_str(p, "path")?).map_err(e)?;
            Ok(json!(
                transfer::down_begin(&*db()?, &dev.id, &path).map_err(e)?
            ))
        }
        "fileRead" => {
            need(dev, "files")?;
            let len = p.get("len").and_then(Value::as_u64).unwrap_or(512 * 1024) as usize;
            let data = transfer::down_read(
                &*db()?,
                &dev.id,
                param_str(p, "id")?,
                param_u64(p, "offset")?,
                len,
            )
            .map_err(e)?;
            Ok(json!({ "data": b64().encode(&data), "len": data.len() }))
        }
        "fileHash" => {
            need(dev, "files")?;
            Ok(
                json!({ "sha256": transfer::hash(&*db()?, &dev.id, param_str(p, "id")?).map_err(e)? }),
            )
        }
        "uploadBegin" => {
            need(dev, "files")?;
            let t = transfer::up_begin(
                &*db()?,
                &inbox_dir(app),
                &dev.id,
                param_str(p, "name")?,
                param_u64(p, "size")?,
                param_str(p, "sha256")?,
            )
            .map_err(e)?;
            let _ = app.emit("gv://transfers-changed", ());
            Ok(json!(t))
        }
        "uploadChunk" => {
            need(dev, "files")?;
            let data = b64()
                .decode(param_str(p, "data")?)
                .map_err(|_| "invalid_data".to_string())?;
            let done = transfer::up_chunk(
                &*db()?,
                &dev.id,
                param_str(p, "id")?,
                param_u64(p, "offset")?,
                &data,
            )
            .map_err(e)?;
            Ok(json!({ "done": done }))
        }
        "uploadFinish" => {
            need(dev, "files")?;
            let t = transfer::up_finish(&*db()?, &dev.id, param_str(p, "id")?, &inbox_dir(app))
                .map_err(e)?;
            let _ = app.emit("gv://transfers-changed", ());
            let de = crate::shell::is_german(app);
            crate::shell::notify(
                app,
                "notifyDownloads",
                if de {
                    "Datei vom Handy"
                } else {
                    "File from the phone"
                },
                &format!("{} – {}", t.name, dev.name),
            );
            Ok(json!(t))
        }
        "transfers" => {
            need(dev, "files")?;
            Ok(json!(transfer::list(&*db()?, Some(&dev.id)).map_err(e)?))
        }
        "transferCancel" => {
            need(dev, "files")?;
            transfer::cancel(&*db()?, Some(&dev.id), param_str(p, "id")?).map_err(e)?;
            let _ = app.emit("gv://transfers-changed", ());
            Ok(json!(true))
        }
        _ => Err("__unknown".into()),
    })();
    match r {
        Err(x) if x == "__unknown" => {
            let _ = (hub, unix_now);
            None
        }
        other => Some(other),
    }
}

fn param_u64(p: &Value, k: &str) -> Result<u64, String> {
    p.get(k)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("missing:{k}"))
}

/// Rules with "run command" stay on the PC: a phone may never run arbitrary programs.
pub fn phone_may_run(r: &automation::Rule) -> bool {
    r.enabled
        && !r
            .body
            .actions
            .iter()
            .any(|a| matches!(a, automation::Action::RunCommand { .. }))
        && (!r.critical || r.body.confirmed_critical)
}

/// Offers PC files to a phone (the user picked them on the PC).
pub fn offer_files(
    app: &AppHandle,
    device: &str,
    paths: &[String],
) -> Result<Vec<transfer::Transfer>, String> {
    let state = app.state::<AppState>();
    let db = state.db().map_err(super::err)?;
    let dev = core_remote::device(&db, device).map_err(e)?;
    if !dev.permissions.iter().any(|x| x == "files") {
        return Err("validation:no_files_right".into());
    }
    let hub = super::hub().ok_or("validation:remote_off")?;
    let mut out = Vec::new();
    for p in paths {
        let t = transfer::down_begin(&db, device, Path::new(p)).map_err(e)?;
        hub.send_to(
            device,
            "fileOffer",
            &json!({ "id": t.id, "name": t.name, "size": t.size }),
        );
        out.push(t);
    }
    let _ = app.emit("gv://transfers-changed", ());
    Ok(out)
}

// ----- control of the phone from the PC (during screen sharing) -----

static CONTROL: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn set_control(v: Option<(String, String)>) {
    *CONTROL.lock().unwrap_or_else(|p| p.into_inner()) = v;
}

/// State of control for the phone that is sharing its screen right now.
pub fn control_state() -> Option<String> {
    let dev = super::mirror::device()?;
    CONTROL
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .filter(|(d, _)| *d == dev)
        .map(|(_, s)| s.clone())
}

/// Only these input events go to the phone; numbers are clamped.
pub fn clean_input(e: &Value) -> Option<Value> {
    let t = e.get("type")?.as_str()?;
    let num = |k: &str, lo: f64, hi: f64| e.get(k).and_then(Value::as_f64).map(|v| v.clamp(lo, hi));
    let out = match t {
        "tap" => json!({ "type": t, "x": num("x", 0.0, 1.0)?, "y": num("y", 0.0, 1.0)? }),
        "long" => {
            json!({ "type": t, "x": num("x", 0.0, 1.0)?, "y": num("y", 0.0, 1.0)?, "ms": num("ms", 0.0, 5000.0).unwrap_or(700.0) })
        }
        "scroll" => {
            json!({ "type": t, "x": num("x", 0.0, 1.0)?, "y": num("y", 0.0, 1.0)?, "dy": num("dy", -3.0, 3.0)? })
        }
        "pinch" => {
            json!({ "type": t, "x": num("x", 0.0, 1.0)?, "y": num("y", 0.0, 1.0)?, "scale": num("scale", 0.3, 3.0)? })
        }
        "swipe" => {
            let pts: Vec<Value> = e
                .get("points")?
                .as_array()?
                .iter()
                .take(400)
                .filter_map(|p| {
                    let a = p.as_array()?;
                    Some(json!([
                        a.first()?.as_f64()?.clamp(0.0, 1.0),
                        a.get(1)?.as_f64()?.clamp(0.0, 1.0),
                        a.get(2)?.as_f64()?.clamp(0.0, 60_000.0)
                    ]))
                })
                .collect();
            if pts.len() < 2 {
                return None;
            }
            json!({ "type": t, "points": pts })
        }
        "key" => {
            let k = e.get("key")?.as_str()?;
            if ![
                "back",
                "home",
                "recents",
                "notifications",
                "enter",
                "backspace",
            ]
            .contains(&k)
            {
                return None;
            }
            json!({ "type": t, "key": k })
        }
        "text" => {
            let s: String = e
                .get("text")?
                .as_str()?
                .chars()
                .filter(|c| !c.is_control())
                .take(500)
                .collect();
            if s.is_empty() {
                return None;
            }
            json!({ "type": t, "text": s })
        }
        _ => return None,
    };
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_inputs_pass() {
        assert_eq!(
            clean_input(&json!({ "type": "tap", "x": 2.0, "y": -1 })).unwrap(),
            json!({ "type": "tap", "x": 1.0, "y": 0.0 })
        );
        assert!(clean_input(&json!({ "type": "key", "key": "power" })).is_none());
        assert!(clean_input(&json!({ "type": "shell", "cmd": "rm" })).is_none());
        assert_eq!(
            clean_input(&json!({ "type": "text", "text": "a\u{7}b" })).unwrap()["text"],
            "ab"
        );
        assert!(clean_input(&json!({ "type": "swipe", "points": [[0.1, 0.1, 0]] })).is_none());
        assert_eq!(
            clean_input(&json!({ "type": "swipe", "points": [[0.1, 0.1, 0], [0.2, 0.9, 300]] }))
                .unwrap()["points"][1][1],
            0.9
        );
    }
}
