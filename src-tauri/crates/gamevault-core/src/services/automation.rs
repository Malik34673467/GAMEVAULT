//! GAMEVAULT Automation: rules of the form TRIGGER → CONDITIONS → ACTIONS.
//!
//! Rules are stored as JSON and validated strictly. Actions are fixed types; a
//! custom command runs one program directly (never through a shell), only if the
//! user confirmed it when saving the rule, and every run is logged and announced.
//! This module decides *whether* a rule runs; the desktop layer performs the actions.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Trigger {
    WindowsStart,
    AppStart,
    GameStart {
        game_id: Option<i64>,
    },
    GameEnd {
        game_id: Option<i64>,
    },
    ProcessStart {
        name: String,
    },
    ProcessEnd {
        name: String,
    },
    StorageLow,
    /// `at` = "HH:MM" local time; `days` = 1 (Monday) … 7 (Sunday), empty = every day.
    Time {
        at: String,
        days: Vec<u8>,
    },
    DownloadDone,
    DownloadFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Condition {
    CpuAbove { pct: f32 },
    CpuBelow { pct: f32 },
    GpuAbove { pct: f32 },
    GpuBelow { pct: f32 },
    FreeSpaceBelow { mount: String, gb: f64 },
    ProcessRunning { name: String },
    ProcessNotRunning { name: String },
    GameRunning { game_id: Option<i64> },
    NoGameRunning,
    TimeBetween { from: String, to: String },
    DownloadRunning,
    NoDownloadRunning,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    LaunchApp { path: String, args: Vec<String> },
    LaunchGame { game_id: i64 },
    CloseApp { name: String },
    Notify { title: String, body: String },
    PowerPlan { guid: String, name: String },
    GuardianScan { app_id: Option<i64>, deep: bool },
    OpenFolder { path: String },
    RunCommand { program: String, args: Vec<String> },
    PauseDownloads,
    ResumeDownloads,
}

impl Action {
    /// Actions that change other programs or run something: extra confirmation.
    pub fn critical(&self) -> bool {
        matches!(self, Action::CloseApp { .. } | Action::RunCommand { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RuleBody {
    pub trigger: Trigger,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    pub actions: Vec<Action>,
    /// The user confirmed the critical actions of this rule.
    #[serde(default)]
    pub confirmed_critical: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    #[serde(flatten)]
    pub body: RuleBody,
    pub critical: bool,
    pub created_at: String,
    pub updated_at: String,
    pub last_run_at: Option<String>,
}

// ----- Validation ---------------------------------------------------------------------

pub fn valid_process_name(n: &str) -> bool {
    let n = n.trim();
    !n.is_empty()
        && n.len() <= 64
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-()+".contains(c))
        && !n.starts_with('.')
}

pub fn valid_time(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && t[..2].parse::<u32>().map(|h| h < 24).unwrap_or(false)
        && t[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false)
}

pub fn valid_guid(g: &str) -> bool {
    let parts: Vec<&str> = g.split('-').collect();
    parts.len() == 5
        && [8, 4, 4, 4, 12]
            .iter()
            .zip(&parts)
            .all(|(n, p)| p.len() == *n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

fn valid_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= max
        && !s.chars().any(|c| c.is_control() && c != '\n')
}

fn valid_args(args: &[String]) -> bool {
    args.len() <= 20 && args.iter().all(|a| a.len() <= 500 && !a.contains('\0'))
}

/// Only Windows programs (`.exe`) can be started – no scripts, no shortcuts.
fn program(p: &str) -> bool {
    absolute(p) && p.to_lowercase().ends_with(".exe")
}

fn absolute(p: &str) -> bool {
    let path = Path::new(p);
    path.is_absolute() && !p.contains('\0') && p.len() <= 500
}

pub fn validate(body: &RuleBody) -> CoreResult<()> {
    let bad = |reason: &'static str| Err(CoreError::validation("rule", reason));
    match &body.trigger {
        Trigger::ProcessStart { name } | Trigger::ProcessEnd { name }
            if !valid_process_name(name) =>
        {
            return bad("process_name")
        }
        Trigger::Time { at, days }
            if !valid_time(at) || days.iter().any(|d| !(1..=7).contains(d)) =>
        {
            return bad("time")
        }
        _ => {}
    }
    if body.conditions.len() > 10 {
        return bad("too_many_conditions");
    }
    for c in &body.conditions {
        let ok = match c {
            Condition::CpuAbove { pct }
            | Condition::CpuBelow { pct }
            | Condition::GpuAbove { pct }
            | Condition::GpuBelow { pct } => (0.0..=100.0).contains(pct),
            Condition::FreeSpaceBelow { mount, gb } => {
                !mount.trim().is_empty() && mount.len() <= 260 && *gb > 0.0 && *gb < 100_000.0
            }
            Condition::ProcessRunning { name } | Condition::ProcessNotRunning { name } => {
                valid_process_name(name)
            }
            Condition::TimeBetween { from, to } => valid_time(from) && valid_time(to),
            Condition::GameRunning { .. }
            | Condition::NoGameRunning
            | Condition::DownloadRunning
            | Condition::NoDownloadRunning => true,
        };
        if !ok {
            return bad("condition");
        }
    }
    if body.actions.is_empty() {
        return bad("no_actions");
    }
    if body.actions.len() > 10 {
        return bad("too_many_actions");
    }
    for a in &body.actions {
        let ok = match a {
            Action::LaunchApp { path, args } => program(path) && valid_args(args),
            Action::RunCommand { program: p, args } => program(p) && valid_args(args),
            Action::OpenFolder { path } => absolute(path),
            Action::CloseApp { name } => valid_process_name(name),
            Action::Notify { title, body } => valid_text(title, 80) && body.chars().count() <= 300,
            Action::PowerPlan { guid, name } => valid_guid(guid) && name.chars().count() <= 100,
            Action::LaunchGame { .. }
            | Action::GuardianScan { .. }
            | Action::PauseDownloads
            | Action::ResumeDownloads => true,
        };
        if !ok {
            return bad("action");
        }
    }
    if body.actions.iter().any(Action::critical) && !body.confirmed_critical {
        return bad("critical_not_confirmed");
    }
    Ok(())
}

// ----- Storage ------------------------------------------------------------------------

/// id, name, enabled, JSON, created, updated, last run.
type RuleRow = (i64, String, bool, String, String, String, Option<String>);

fn row_to_rule(r: &rusqlite::Row) -> rusqlite::Result<RuleRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get::<_, i64>(2)? == 1,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
    ))
}

pub fn list(db: &Database) -> CoreResult<Vec<Rule>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT id, name, enabled, rule, created_at, updated_at, last_run_at FROM automation_rules ORDER BY name COLLATE NOCASE, id",
    )?;
    let rows = st.query_map([], row_to_rule)?;
    let mut out = Vec::new();
    for r in rows {
        let (id, name, enabled, json, created_at, updated_at, last_run_at) = r?;
        // A rule that no longer parses (should not happen) is skipped, not fatal.
        let Ok(body) = serde_json::from_str::<RuleBody>(&json) else {
            log::warn!("automation rule {id} could not be read");
            continue;
        };
        out.push(Rule {
            id,
            name,
            enabled,
            critical: body.actions.iter().any(Action::critical),
            body,
            created_at,
            updated_at,
            last_run_at,
        });
    }
    Ok(out)
}

pub fn get(db: &Database, id: i64) -> CoreResult<Rule> {
    list(db)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| CoreError::not_found("rule", id))
}

fn check_name(name: &str) -> CoreResult<&str> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 {
        return Err(CoreError::validation("name", "invalid"));
    }
    Ok(n)
}

pub fn create(db: &Database, name: &str, body: &RuleBody) -> CoreResult<i64> {
    let name = check_name(name)?;
    validate(body)?;
    let conn = db.conn()?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM automation_rules", [], |r| r.get(0))?;
    if count >= 200 {
        return Err(CoreError::validation("rule", "too_many_rules"));
    }
    conn.execute(
        "INSERT INTO automation_rules(name, rule) VALUES (?1, ?2)",
        params![name, serde_json::to_string(body)?],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(db: &Database, id: i64, name: &str, body: &RuleBody) -> CoreResult<()> {
    let name = check_name(name)?;
    validate(body)?;
    let n = db.conn()?.execute(
        "UPDATE automation_rules SET name = ?2, rule = ?3, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![id, name, serde_json::to_string(body)?],
    )?;
    if n == 0 {
        return Err(CoreError::not_found("rule", id));
    }
    Ok(())
}

pub fn set_enabled(db: &Database, id: i64, enabled: bool) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE automation_rules SET enabled = ?2 WHERE id = ?1",
        params![id, enabled as i64],
    )?;
    Ok(())
}

pub fn delete(db: &Database, id: i64) -> CoreResult<()> {
    db.conn()?
        .execute("DELETE FROM automation_rules WHERE id = ?1", [id])?;
    Ok(())
}

/// A copy of a rule, switched off (so it never runs twice by accident).
pub fn duplicate(db: &Database, id: i64, suffix: &str) -> CoreResult<i64> {
    let r = get(db, id)?;
    let name: String = format!("{} {}", r.name, suffix).chars().take(80).collect();
    let new_id = create(db, &name, &r.body)?;
    set_enabled(db, new_id, false)?;
    Ok(new_id)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub rule_id: Option<i64>,
    pub rule_name: String,
    pub at: String,
    pub trigger: String,
    pub result: String,
    pub message: Option<String>,
}

pub fn log_run(
    db: &Database,
    rule: &Rule,
    trigger: &str,
    result: &str,
    message: &str,
) -> CoreResult<()> {
    let conn = db.conn()?;
    conn.execute(
        "INSERT INTO automation_runs(rule_id, rule_name, trigger, result, message) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![rule.id, rule.name, trigger, result, message.chars().take(500).collect::<String>()],
    )?;
    if result == "ok" || result == "failed" {
        conn.execute(
            "UPDATE automation_rules SET last_run_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            [rule.id],
        )?;
    }
    // Keep the history small.
    conn.execute(
        "DELETE FROM automation_runs WHERE id NOT IN (SELECT id FROM automation_runs ORDER BY id DESC LIMIT 1000)",
        [],
    )?;
    Ok(())
}

pub fn runs(db: &Database, rule_id: Option<i64>, limit: i64) -> CoreResult<Vec<Run>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT id, rule_id, rule_name, at, trigger, result, message FROM automation_runs
         WHERE ?1 IS NULL OR rule_id = ?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = st.query_map(params![rule_id, limit], |r| {
        Ok(Run {
            id: r.get(0)?,
            rule_id: r.get(1)?,
            rule_name: r.get(2)?,
            at: r.get(3)?,
            trigger: r.get(4)?,
            result: r.get(5)?,
            message: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn last_run_of(db: &Database, rule_id: i64) -> CoreResult<Option<String>> {
    Ok(db
        .conn()?
        .query_row(
            "SELECT last_run_at FROM automation_rules WHERE id = ?1",
            [rule_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}

// ----- Evaluation ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    WindowsStart,
    AppStart,
    GameStart(i64),
    GameEnd(i64),
    ProcessStart(String),
    ProcessEnd(String),
    StorageLow(String),
    /// A minute has passed: local "HH:MM" and weekday 1 (Monday) … 7 (Sunday).
    Minute {
        at: String,
        weekday: u8,
    },
    DownloadDone(String),
    DownloadFailed(String),
}

impl Event {
    pub fn label(&self) -> String {
        match self {
            Event::WindowsStart => "windowsStart".into(),
            Event::AppStart => "appStart".into(),
            Event::GameStart(id) => format!("gameStart:{id}"),
            Event::GameEnd(id) => format!("gameEnd:{id}"),
            Event::ProcessStart(n) => format!("processStart:{n}"),
            Event::ProcessEnd(n) => format!("processEnd:{n}"),
            Event::StorageLow(m) => format!("storageLow:{m}"),
            Event::Minute { at, .. } => format!("time:{at}"),
            Event::DownloadDone(n) => format!("downloadDone:{n}"),
            Event::DownloadFailed(n) => format!("downloadFailed:{n}"),
        }
    }
}

fn same_process(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        let s = s.trim().to_lowercase();
        s.strip_suffix(".exe").map(str::to_string).unwrap_or(s)
    };
    norm(a) == norm(b)
}

pub fn trigger_matches(t: &Trigger, e: &Event) -> bool {
    match (t, e) {
        (Trigger::WindowsStart, Event::WindowsStart) | (Trigger::AppStart, Event::AppStart) => true,
        (Trigger::GameStart { game_id }, Event::GameStart(g))
        | (Trigger::GameEnd { game_id }, Event::GameEnd(g)) => {
            game_id.map(|x| x == *g).unwrap_or(true)
        }
        (Trigger::ProcessStart { name }, Event::ProcessStart(p))
        | (Trigger::ProcessEnd { name }, Event::ProcessEnd(p)) => same_process(name, p),
        (Trigger::StorageLow, Event::StorageLow(_))
        | (Trigger::DownloadDone, Event::DownloadDone(_))
        | (Trigger::DownloadFailed, Event::DownloadFailed(_)) => true,
        (Trigger::Time { at, days }, Event::Minute { at: now, weekday }) => {
            at == now && (days.is_empty() || days.contains(weekday))
        }
        _ => false,
    }
}

/// What the conditions are checked against. `None` = value not available.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub cpu_pct: Option<f32>,
    pub gpu_pct: Option<f32>,
    /// (mount, free bytes)
    pub drives: Vec<(String, u64)>,
    /// Lower-case process names.
    pub processes: HashSet<String>,
    pub running_games: Vec<i64>,
    /// Local "HH:MM".
    pub now: String,
    pub downloads_running: bool,
}

impl Context {
    pub fn process_running(&self, name: &str) -> bool {
        self.processes.iter().any(|p| same_process(p, name))
    }
}

fn minutes(t: &str) -> u32 {
    t[..2].parse::<u32>().unwrap_or(0) * 60 + t[3..].parse::<u32>().unwrap_or(0)
}

/// Checks every condition. Returns the first one that is not met (as text for the history).
pub fn conditions_met(conds: &[Condition], ctx: &Context) -> Result<(), String> {
    for c in conds {
        let ok = match c {
            // A value that cannot be measured never counts as met.
            Condition::CpuAbove { pct } => ctx.cpu_pct.map(|v| v > *pct).unwrap_or(false),
            Condition::CpuBelow { pct } => ctx.cpu_pct.map(|v| v < *pct).unwrap_or(false),
            Condition::GpuAbove { pct } => ctx.gpu_pct.map(|v| v > *pct).unwrap_or(false),
            Condition::GpuBelow { pct } => ctx.gpu_pct.map(|v| v < *pct).unwrap_or(false),
            Condition::FreeSpaceBelow { mount, gb } => ctx
                .drives
                .iter()
                .find(|(m, _)| m.eq_ignore_ascii_case(mount))
                .map(|(_, free)| (*free as f64) < gb * 1e9)
                .unwrap_or(false),
            Condition::ProcessRunning { name } => ctx.process_running(name),
            Condition::ProcessNotRunning { name } => !ctx.process_running(name),
            Condition::GameRunning { game_id } => match game_id {
                Some(g) => ctx.running_games.contains(g),
                None => !ctx.running_games.is_empty(),
            },
            Condition::NoGameRunning => ctx.running_games.is_empty(),
            Condition::DownloadRunning => ctx.downloads_running,
            Condition::NoDownloadRunning => !ctx.downloads_running,
            Condition::TimeBetween { from, to } => {
                if !valid_time(&ctx.now) {
                    false
                } else {
                    let (n, f, t) = (minutes(&ctx.now), minutes(from), minutes(to));
                    // "22:00 – 06:00" spans midnight.
                    if f <= t {
                        n >= f && n < t
                    } else {
                        n >= f || n < t
                    }
                }
            }
        };
        if !ok {
            return Err(serde_json::to_value(c)
                .ok()
                .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(str::to_string))
                .unwrap_or_default());
        }
    }
    Ok(())
}

/// Process names the engine has to watch (triggers and conditions).
pub fn watched_processes(rules: &[Rule]) -> HashSet<String> {
    let mut out = HashSet::new();
    for r in rules.iter().filter(|r| r.enabled) {
        if let Trigger::ProcessStart { name } | Trigger::ProcessEnd { name } = &r.body.trigger {
            out.insert(name.to_lowercase());
        }
    }
    out
}

pub fn needs_processes(rules: &[Rule]) -> bool {
    rules.iter().filter(|r| r.enabled).any(|r| {
        matches!(
            r.body.trigger,
            Trigger::ProcessStart { .. } | Trigger::ProcessEnd { .. }
        ) || r.body.conditions.iter().any(|c| {
            matches!(
                c,
                Condition::ProcessRunning { .. } | Condition::ProcessNotRunning { .. }
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn body(v: serde_json::Value) -> RuleBody {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn parses_the_json_the_ui_sends() {
        let b = body(json!({
            "trigger": {"type": "gameStart", "gameId": null},
            "conditions": [{"type": "timeBetween", "from": "18:00", "to": "23:30"}],
            "actions": [{"type": "launchApp", "path": if cfg!(windows) { "C:\\Discord\\Update.exe" } else { "/opt/Discord/Update.exe" }, "args": ["--processStart", "Discord.exe"]},
                        {"type": "powerPlan", "guid": "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "name": "Höchstleistung"}]
        }));
        validate(&b).unwrap();
        assert!(!b.actions.iter().any(Action::critical));
    }

    #[test]
    fn rejects_bad_rules() {
        let critical = body(json!({
            "trigger": {"type": "appStart"},
            "actions": [{"type": "closeApp", "name": "OneDrive.exe"}]
        }));
        assert!(
            validate(&critical).is_err(),
            "critical actions need confirmation"
        );
        let mut ok = critical.clone();
        ok.confirmed_critical = true;
        validate(&ok).unwrap();
        let bad = [
            json!({"trigger": {"type": "time", "at": "25:00", "days": []}, "actions": [{"type": "notify", "title": "x", "body": ""}]}),
            json!({"trigger": {"type": "processStart", "name": "evil & del"}, "actions": [{"type": "notify", "title": "x", "body": ""}]}),
            json!({"trigger": {"type": "appStart"}, "actions": []}),
            json!({"trigger": {"type": "appStart"}, "actions": [{"type": "openFolder", "path": "relative\\dir"}]}),
            json!({"trigger": {"type": "appStart"}, "confirmedCritical": true, "actions": [{"type": "runCommand", "program": if cfg!(windows) { "C:\\x\\script.bat" } else { "/x/script.bat" }, "args": []}]}),
            json!({"trigger": {"type": "appStart"}, "actions": [{"type": "powerPlan", "guid": "not-a-guid", "name": "x"}]}),
            json!({"trigger": {"type": "appStart"}, "conditions": [{"type": "cpuAbove", "pct": 150}], "actions": [{"type": "notify", "title": "x", "body": ""}]}),
        ];
        for b in bad {
            assert!(validate(&body(b.clone())).is_err(), "{b}");
        }
    }

    #[test]
    fn triggers_and_conditions() {
        assert!(trigger_matches(
            &Trigger::GameStart { game_id: None },
            &Event::GameStart(7)
        ));
        assert!(!trigger_matches(
            &Trigger::GameStart { game_id: Some(3) },
            &Event::GameStart(7)
        ));
        assert!(trigger_matches(
            &Trigger::ProcessStart {
                name: "obs64".into()
            },
            &Event::ProcessStart("OBS64.EXE".into())
        ));
        let sunday = Event::Minute {
            at: "20:00".into(),
            weekday: 7,
        };
        assert!(trigger_matches(
            &Trigger::Time {
                at: "20:00".into(),
                days: vec![6, 7]
            },
            &sunday
        ));
        assert!(!trigger_matches(
            &Trigger::Time {
                at: "20:00".into(),
                days: vec![1]
            },
            &sunday
        ));
        let ctx = Context {
            cpu_pct: Some(85.0),
            gpu_pct: None,
            drives: vec![("C:\\".into(), 15_000_000_000)],
            processes: ["discord.exe".to_string()].into_iter().collect(),
            running_games: vec![4],
            now: "23:15".into(),
            downloads_running: true,
        };
        assert!(trigger_matches(
            &Trigger::DownloadDone,
            &Event::DownloadDone("a.zip".into())
        ));
        assert!(conditions_met(&[Condition::DownloadRunning], &ctx).is_ok());
        assert!(conditions_met(&[Condition::NoDownloadRunning], &ctx).is_err());
        let c = |v: serde_json::Value| -> Condition { serde_json::from_value(v).unwrap() };
        assert!(conditions_met(&[c(json!({"type": "cpuAbove", "pct": 80}))], &ctx).is_ok());
        assert!(
            conditions_met(&[c(json!({"type": "gpuBelow", "pct": 50}))], &ctx).is_err(),
            "unknown GPU value is never met"
        );
        assert!(conditions_met(
            &[c(
                json!({"type": "freeSpaceBelow", "mount": "c:\\", "gb": 20})
            )],
            &ctx
        )
        .is_ok());
        assert!(conditions_met(
            &[c(json!({"type": "processRunning", "name": "Discord"}))],
            &ctx
        )
        .is_ok());
        assert!(conditions_met(
            &[c(
                json!({"type": "timeBetween", "from": "22:00", "to": "06:00"})
            )],
            &ctx
        )
        .is_ok());
        assert_eq!(
            conditions_met(&[c(json!({"type": "noGameRunning"}))], &ctx),
            Err("noGameRunning".into())
        );
    }

    #[test]
    fn crud_duplicate_and_history() {
        let db = Database::open_in_memory().unwrap();
        let b = body(
            json!({"trigger": {"type": "storageLow"}, "actions": [{"type": "notify", "title": "Speicher", "body": "voll"}]}),
        );
        let id = create(&db, "Warnung", &b).unwrap();
        let copy = duplicate(&db, id, "(Kopie)").unwrap();
        let all = list(&db).unwrap();
        assert_eq!(all.len(), 2);
        assert!(
            !get(&db, copy).unwrap().enabled,
            "copies start switched off"
        );
        update(&db, id, "Warnung 2", &b).unwrap();
        let r = get(&db, id).unwrap();
        log_run(&db, &r, "storageLow:C:\\", "ok", "notify").unwrap();
        assert_eq!(runs(&db, Some(id), 10).unwrap().len(), 1);
        assert!(last_run_of(&db, id).unwrap().is_some());
        delete(&db, id).unwrap();
        assert_eq!(
            runs(&db, None, 10).unwrap()[0].rule_id,
            None,
            "history stays after deleting"
        );
        assert!(create(&db, "", &b).is_err());
    }
}
