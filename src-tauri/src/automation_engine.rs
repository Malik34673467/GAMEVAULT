//! Runs GAMEVAULT automations (Phase 11). Events (game start/end, app start,
//! storage low …) arrive through a channel; once a minute the engine checks
//! time rules and – only if a rule needs it – which programs started or ended.
//!
//! Every run is written to the history. Critical actions (closing programs,
//! custom commands) always show a Windows notification.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use gamevault_core::services::automation::{
    self as auto, Action, Context, Event, Rule, RuleBody, Run,
};
use gamevault_core::services::{hardware, launch, storage};
use gamevault_core::sysinfo;
use gamevault_core::Database;

use crate::background::{flag, settings_map};
use crate::state::{payload, ApiResult, AppState};

static BUS: OnceLock<Mutex<Sender<Event>>> = OnceLock::new();

/// Hands an event to the engine (no-op before it started).
pub fn emit(e: Event) {
    if let Some(tx) = BUS.get() {
        let _ = tx.lock().unwrap_or_else(|p| p.into_inner()).send(e);
    }
}

/// Minimum time between two runs of the same rule (no loops, no floods).
const COOLDOWN: Duration = Duration::from_secs(10);

pub fn start(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    if BUS.set(Mutex::new(tx)).is_err() {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-automation".into())
        .spawn(move || run_loop(&app, rx));
}

fn local_minute(db: &Database) -> Option<(String, u8)> {
    db.conn()
        .ok()?
        .query_row("SELECT strftime('%H:%M', 'now', 'localtime'), CAST(strftime('%w', 'now', 'localtime') AS INTEGER)", [], |r| {
            let w: i64 = r.get(1)?;
            Ok((r.get::<_, String>(0)?, if w == 0 { 7 } else { w as u8 }))
        })
        .ok()
}

fn process_names(sys: &mut sysinfo::System) -> HashSet<String> {
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

fn run_loop(app: &AppHandle, rx: Receiver<Event>) {
    let Some(db) = app.state::<AppState>().db.clone() else {
        return;
    };
    let mut sys = sysinfo::System::new().ok();
    let mut last_minute = String::new();
    let mut last_procs: Option<HashSet<String>> = None;
    let mut last_run: HashMap<i64, Instant> = HashMap::new();
    loop {
        let event = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let mut events: Vec<Event> = event.into_iter().collect();
        let rules: Vec<Rule> = auto::list(&db).unwrap_or_default();
        // Time rules: once per minute.
        if let Some((hm, weekday)) = local_minute(&db) {
            if hm != last_minute {
                if !last_minute.is_empty() {
                    events.push(Event::Minute {
                        at: hm.clone(),
                        weekday,
                    });
                }
                last_minute = hm;
            }
        }
        // Programs: only watched while a rule needs them.
        if auto::needs_processes(&rules) {
            if let Some(s) = sys.as_mut() {
                let now = process_names(s);
                if let Some(before) = &last_procs {
                    let watched = auto::watched_processes(&rules);
                    for p in now
                        .difference(before)
                        .filter(|p| watched.iter().any(|w| same(w, p)))
                    {
                        events.push(Event::ProcessStart(p.clone()));
                    }
                    for p in before
                        .difference(&now)
                        .filter(|p| watched.iter().any(|w| same(w, p)))
                    {
                        events.push(Event::ProcessEnd(p.clone()));
                    }
                }
                last_procs = Some(now);
            }
        } else {
            last_procs = None;
        }
        if events.is_empty() || !flag(&settings_map(&db), "automationEnabled") {
            continue;
        }
        for ev in events {
            handle(app, &db, &rules, &ev, &mut last_run, sys.as_mut());
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| s.trim().to_lowercase().trim_end_matches(".exe").to_string();
    n(a) == n(b)
}

fn context(app: &AppHandle, sys: Option<&mut sysinfo::System>, need_hw: bool) -> Context {
    let state = app.state::<AppState>();
    let running_games = state
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .iter()
        .map(|r| r.game_id)
        .collect();
    let (cpu_pct, gpu_pct) = if need_hw {
        let mut guard = hardware::shared().lock().unwrap_or_else(|p| p.into_inner());
        match guard.as_mut() {
            Some(m) => {
                // Two samples: CPU load is the change between them.
                m.sample();
                std::thread::sleep(Duration::from_millis(400));
                let s = m.sample();
                (Some(s.cpu_pct), s.gpus.first().and_then(|g| g.usage_pct))
            }
            None => (None, None),
        }
    } else {
        (None, None)
    };
    let db = state.db.clone();
    Context {
        cpu_pct,
        gpu_pct,
        drives: storage::drives()
            .into_iter()
            .map(|d| (d.mount, d.free))
            .collect(),
        processes: sys.map(process_names).unwrap_or_default(),
        running_games,
        now: db
            .as_deref()
            .and_then(local_minute)
            .map(|m| m.0)
            .unwrap_or_default(),
        downloads_running: crate::downloads_cmds::any_running(),
    }
}

fn needs_hw(rule: &Rule) -> bool {
    use auto::Condition::*;
    rule.body.conditions.iter().any(|c| {
        matches!(
            c,
            CpuAbove { .. } | CpuBelow { .. } | GpuAbove { .. } | GpuBelow { .. }
        )
    })
}

fn handle(
    app: &AppHandle,
    db: &Database,
    rules: &[Rule],
    ev: &Event,
    last_run: &mut HashMap<i64, Instant>,
    mut sys: Option<&mut sysinfo::System>,
) {
    for rule in rules
        .iter()
        .filter(|r| r.enabled && auto::trigger_matches(&r.body.trigger, ev))
    {
        if last_run
            .get(&rule.id)
            .map(|t| t.elapsed() < COOLDOWN)
            .unwrap_or(false)
        {
            continue;
        }
        last_run.insert(rule.id, Instant::now());
        let ctx = context(app, sys.as_deref_mut(), needs_hw(rule));
        match auto::conditions_met(&rule.body.conditions, &ctx) {
            Err(failed) => {
                let _ = auto::log_run(
                    db,
                    rule,
                    &ev.label(),
                    "skipped",
                    &format!("condition:{failed}"),
                );
            }
            Ok(()) => {
                let (ok, msg) = execute(app, rule);
                let _ = auto::log_run(
                    db,
                    rule,
                    &ev.label(),
                    if ok { "ok" } else { "failed" },
                    &msg,
                );
                let _ = app.emit("gv://automation-run", rule.id);
            }
        }
    }
}

#[cfg(windows)]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: no console window flashes up.
    cmd.creation_flags(0x0800_0000)
}

#[cfg(not(windows))]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd
}

fn exe_name(name: &str) -> String {
    let n = name.trim();
    if n.to_lowercase().ends_with(".exe") {
        n.to_string()
    } else {
        format!("{n}.exe")
    }
}

fn de(app: &AppHandle) -> bool {
    crate::shell::is_german(app)
}

/// Runs all actions of a rule. Returns (all ok, what happened).
pub fn execute(app: &AppHandle, rule: &Rule) -> (bool, String) {
    let mut log = Vec::new();
    let mut ok = true;
    for a in &rule.body.actions {
        let r = run_action(app, rule, a);
        match r {
            Ok(m) => log.push(m),
            Err(m) => {
                ok = false;
                log.push(format!("FEHLER {m}"));
            }
        }
    }
    (ok, log.join(" · "))
}

fn run_action(app: &AppHandle, rule: &Rule, a: &Action) -> Result<String, String> {
    let state = app.state::<AppState>();
    match a {
        Action::LaunchApp { path, args }
        | Action::RunCommand {
            program: path,
            args,
        } => {
            if !Path::new(path).is_file() {
                return Err(format!("missing:{path}"));
            }
            std::process::Command::new(path)
                .args(args)
                .current_dir(Path::new(path).parent().unwrap_or(Path::new(".")))
                .spawn()
                .map_err(|e| e.to_string())?;
            let file = Path::new(path)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            if matches!(a, Action::RunCommand { .. }) {
                let (t, b) = if de(app) {
                    (
                        format!("Automatisierung „{}“", rule.name),
                        format!("Eigener Befehl ausgeführt: {file}"),
                    )
                } else {
                    (
                        format!("Automation “{}”", rule.name),
                        format!("Custom command run: {file}"),
                    )
                };
                crate::shell::notify_automation(app, &t, &b);
            }
            Ok(format!("start:{file}"))
        }
        Action::LaunchGame { game_id } => {
            let db = state.db().map_err(|e| e.code)?;
            launch::launch(&db, &state.launch_guard, *game_id).map_err(|e| e.to_string())?;
            Ok(format!("game:{game_id}"))
        }
        Action::CloseApp { name } => {
            let exe = exe_name(name);
            if !auto::valid_process_name(&exe) {
                return Err("name".into());
            }
            // taskkill without /F asks the program to close (like clicking X) – no data loss.
            #[cfg(windows)]
            let status = hidden(std::process::Command::new("taskkill").args(["/IM", exe.as_str()]))
                .status()
                .map_err(|e| e.to_string())?
                .success();
            #[cfg(not(windows))]
            let status = {
                let _ = hidden;
                false
            };
            let (t, b) = if de(app) {
                (
                    format!("Automatisierung „{}“", rule.name),
                    format!("{exe} wurde zum Beenden aufgefordert."),
                )
            } else {
                (
                    format!("Automation “{}”", rule.name),
                    format!("{exe} was asked to close."),
                )
            };
            crate::shell::notify_automation(app, &t, &b);
            if status {
                Ok(format!("close:{exe}"))
            } else {
                Err(format!("close:{exe}"))
            }
        }
        Action::Notify { title, body } => {
            crate::shell::notify_automation(app, title, body);
            Ok("notify".into())
        }
        Action::PowerPlan { guid, name } => {
            if !auto::valid_guid(guid) {
                return Err("guid".into());
            }
            #[cfg(windows)]
            {
                let ok = hidden(
                    std::process::Command::new("powercfg").args(["/setactive", guid.as_str()]),
                )
                .status()
                .map_err(|e| e.to_string())?
                .success();
                if ok {
                    Ok(format!("power:{name}"))
                } else {
                    Err(format!("power:{name}"))
                }
            }
            #[cfg(not(windows))]
            {
                Err(format!("power:{name}:windows_only"))
            }
        }
        Action::GuardianScan { app_id, deep } => {
            let kind = match (app_id, deep) {
                (Some(_), true) => crate::guardian_cmds::ScanKind::Deep,
                (None, true) => crate::guardian_cmds::ScanKind::Full,
                _ => crate::guardian_cmds::ScanKind::Quick,
            };
            if crate::guardian_cmds::start_job(app, crate::guardian_cmds::Job::Scan(*app_id, kind))
            {
                Ok("guardian".into())
            } else {
                Err("guardian:busy".into())
            }
        }
        Action::PauseDownloads => Ok(format!(
            "downloads_paused:{}",
            crate::downloads_cmds::pause_all(app)
        )),
        Action::ResumeDownloads => Ok(format!(
            "downloads_resumed:{}",
            crate::downloads_cmds::resume_all(app)
        )),
        Action::OpenFolder { path } => {
            if !Path::new(path).is_dir() {
                return Err(format!("missing:{path}"));
            }
            app.opener()
                .open_path(path, None::<&str>)
                .map_err(|e| e.to_string())?;
            Ok("folder".into())
        }
    }
}

// ----- Commands -------------------------------------------------------------------------

#[tauri::command]
pub async fn automation_list(state: State<'_, AppState>) -> ApiResult<Vec<Rule>> {
    state.with_db(auto::list).await
}

#[tauri::command]
pub async fn automation_create(
    state: State<'_, AppState>,
    name: String,
    body: RuleBody,
) -> ApiResult<i64> {
    state
        .with_db(move |db| auto::create(db, &name, &body))
        .await
}

#[tauri::command]
pub async fn automation_update(
    state: State<'_, AppState>,
    id: i64,
    name: String,
    body: RuleBody,
) -> ApiResult<()> {
    state
        .with_db(move |db| auto::update(db, id, &name, &body))
        .await
}

#[tauri::command]
pub async fn automation_set_enabled(
    state: State<'_, AppState>,
    id: i64,
    enabled: bool,
) -> ApiResult<()> {
    state
        .with_db(move |db| auto::set_enabled(db, id, enabled))
        .await
}

#[tauri::command]
pub async fn automation_delete(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    state.with_db(move |db| auto::delete(db, id)).await
}

#[tauri::command]
pub async fn automation_duplicate(
    state: State<'_, AppState>,
    id: i64,
    suffix: String,
) -> ApiResult<i64> {
    let suffix: String = suffix.chars().take(20).collect();
    state
        .with_db(move |db| auto::duplicate(db, id, &suffix))
        .await
}

#[tauri::command]
pub async fn automation_runs(
    state: State<'_, AppState>,
    rule_id: Option<i64>,
) -> ApiResult<Vec<Run>> {
    state.with_db(move |db| auto::runs(db, rule_id, 200)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub conditions_met: bool,
    pub failed_condition: Option<String>,
    pub executed: bool,
    pub message: String,
}

/// Checks a rule's conditions right now. With `execute`, the actions run too
/// (the UI asks for confirmation first); the trigger is not needed for a test.
#[tauri::command]
pub async fn automation_test(app: AppHandle, id: i64, execute: bool) -> ApiResult<TestResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<AppState>().db()?;
        let rule = auto::get(&db, id).map_err(|e| gamevault_core::ErrorPayload::from(&e))?;
        let mut sys = sysinfo::System::new().ok();
        let ctx = context(&app, sys.as_mut(), needs_hw(&rule));
        let cond = auto::conditions_met(&rule.body.conditions, &ctx);
        let (executed, message, ok) = if execute {
            let (ok, m) = self::execute(&app, &rule);
            (true, m, ok)
        } else {
            (false, String::new(), true)
        };
        let _ = auto::log_run(
            &db,
            &rule,
            "test",
            if !executed {
                "test"
            } else if ok {
                "ok"
            } else {
                "failed"
            },
            &match &cond {
                Ok(()) => message.clone(),
                Err(c) => format!("condition:{c} {message}"),
            },
        );
        Ok(TestResult {
            conditions_met: cond.is_ok(),
            failed_condition: cond.err(),
            executed,
            message,
        })
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

/// Parses `powercfg /list` (any Windows language): GUID, name in parentheses, `*` = active.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_power_plans(out: &str) -> Vec<PowerPlan> {
    out.lines()
        .filter_map(|l| {
            let guid = l
                .split_whitespace()
                .find(|w| auto::valid_guid(w))?
                .to_lowercase();
            let name = l
                .split_once('(')
                .and_then(|(_, r)| r.rsplit_once(')'))
                .map(|(n, _)| n.trim().to_string())?;
            Some(PowerPlan {
                guid,
                name,
                active: l.trim_end().ends_with('*'),
            })
        })
        .collect()
}

#[tauri::command]
pub async fn automation_power_plans() -> ApiResult<Vec<PowerPlan>> {
    #[cfg(windows)]
    {
        let out = tauri::async_runtime::spawn_blocking(|| {
            hidden(std::process::Command::new("powercfg").arg("/list")).output()
        })
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .map_err(|e| payload("internal", None, e.to_string()))?;
        // powercfg answers in the console code page; names may contain umlauts.
        let text = String::from_utf8(out.stdout.clone())
            .unwrap_or_else(|_| out.stdout.iter().map(|b| *b as char).collect());
        Ok(parse_power_plans(&text))
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

/// Running programs (names), to pick from in the editor.
#[tauri::command]
pub async fn automation_processes() -> ApiResult<Vec<String>> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut sys = sysinfo::System::new().ok();
        let mut v: Vec<String> = sys
            .as_mut()
            .map(process_names)
            .unwrap_or_default()
            .into_iter()
            .collect();
        v.retain(|n| auto::valid_process_name(n));
        v.sort();
        Ok(v)
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_power_plans_in_german_and_english() {
        let de = "Bestehende Energieschemas (* Aktiv)\n-----------------------------------\nGUID des Energieschemas: 381b4222-f694-41f0-9685-ff5bb260df2e  (Ausbalanciert) *\nGUID des Energieschemas: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (Höchstleistung)\n";
        let p = parse_power_plans(de);
        assert_eq!(p.len(), 2);
        assert!(p[0].active && !p[1].active);
        assert_eq!(p[1].name, "Höchstleistung");
        let en = "Power Scheme GUID: a1841308-3541-4fab-bc81-f71556f20b4a  (Power saver)";
        assert_eq!(parse_power_plans(en)[0].name, "Power saver");
    }
}
