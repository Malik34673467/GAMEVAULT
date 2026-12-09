//! ProcessMonitoringService + PlaytimeService.
//!
//! The desktop layer lists running processes every few seconds and passes
//! them to [`Tracker::tick`]. The tracker decides which processes belong to
//! which game and keeps one session per running game:
//!
//! * A game counts as running while *any* of its processes runs (launcher +
//!   game or several executables never count twice).
//! * Launchers, updaters, crash reporters and installers are ignored.
//! * The session end is the last moment the process was actually seen, so
//!   time is never counted while the game was not running – also after a
//!   crash or a PC restart ([`recover_sessions`]).

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::models::{RunningGame, Session};
use crate::paths;

/// Sessions shorter than this are discarded (e.g. a launcher stub that exits at once).
pub const MIN_SESSION_SECS: i64 = 10;
/// How often a running session's heartbeat is written to the database.
pub const HEARTBEAT_SECS: i64 = 15;

/// Process name parts that never count as playing.
pub const DEFAULT_EXCLUSIONS: &[&str] = &[
    "crash",
    "unins",
    "setup",
    "redist",
    "dxsetup",
    "updater",
    "reporter",
    "launcher",
    "easyanticheat",
    "cefprocess",
    "webhelper",
    "vc_redist",
    "dotnet",
    "install",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub game_id: i64,
    /// Normalized folders ending with a separator.
    pub dirs: Vec<String>,
    /// Normalized executable paths.
    pub exes: Vec<String>,
    /// Lower-case process names mapped manually.
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub exe: Option<String>,
    pub name: String,
    /// `Some(false)`: the process has no visible window (runs in the background,
    /// e.g. a launcher left in the tray). `None`: unknown – treated as active.
    pub has_window: Option<bool>,
}

/// A game whose processes only run in the background (no visible window) for
/// this long counts as closed. The session ends at the last moment a window was seen.
pub const WINDOWLESS_GRACE_SECS: i64 = 120;

#[derive(Debug, Clone, PartialEq)]
pub enum TrackEvent {
    Started {
        game_id: i64,
        session_id: i64,
    },
    Ended {
        game_id: i64,
        session_id: i64,
        duration_secs: i64,
        discarded: bool,
    },
}

fn with_sep(dir: &str) -> String {
    let n = paths::normalize(dir);
    if n.ends_with('\\') {
        n
    } else {
        format!("{n}\\")
    }
}

/// A folder must be at least two levels deep (`C:\Games\X`), so a drive root or
/// a shared parent folder never makes every program count as a game.
fn specific_enough(norm_dir: &str) -> bool {
    norm_dir
        .trim_end_matches('\\')
        .split('\\')
        .filter(|p| !p.is_empty())
        .count()
        >= 3
}

/// Loads which folders / executables / names belong to which game (tracking enabled only).
pub fn load_targets(db: &Database) -> CoreResult<Vec<Target>> {
    let conn = db.conn()?;
    let mut map: HashMap<i64, Target> = HashMap::new();
    fn add(map: &mut HashMap<i64, Target>, id: i64) -> &mut Target {
        map.entry(id).or_insert_with(|| Target {
            game_id: id,
            dirs: vec![],
            exes: vec![],
            names: vec![],
        })
    }
    let enabled =
        "COALESCE((SELECT tracking_enabled FROM game_personal p WHERE p.game_id = g.id), 1) = 1";

    let mut stmt = conn.prepare(&format!(
        "SELECT g.id, i.install_path, i.executable_path FROM games g JOIN installations i ON i.game_id = g.id
         WHERE i.is_installed = 1 AND {enabled}"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    for row in rows {
        let (id, dir, exe) = row?;
        let t = add(&mut map, id);
        if let Some(d) = dir.filter(|d| !d.trim().is_empty()) {
            let d = with_sep(&d);
            if specific_enough(&d) {
                t.dirs.push(d);
            }
        }
        if let Some(e) = exe {
            t.exes.push(paths::normalize(&e));
        }
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT g.id, lp.target FROM games g JOIN launch_profiles lp ON lp.game_id = g.id
         WHERE lp.kind = 'executable' AND {enabled}"
    ))?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (id, exe) = row?;
        let n = paths::normalize(&exe);
        let t = add(&mut map, id);
        if !t.exes.contains(&n) {
            t.exes.push(n);
        }
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT g.id, pm.process_name FROM games g JOIN process_mappings pm ON pm.game_id = g.id WHERE {enabled}"
    ))?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (id, name) = row?;
        add(&mut map, id).names.push(name.to_lowercase());
    }
    Ok(map.into_values().collect())
}

fn file_name_lower(p: &Proc) -> String {
    p.exe
        .as_deref()
        .and_then(|e| e.rsplit(['/', '\\']).next())
        .unwrap_or(&p.name)
        .to_lowercase()
}

pub fn is_excluded(name_lower: &str, user_exclusions: &[String]) -> bool {
    DEFAULT_EXCLUSIONS.iter().any(|x| name_lower.contains(x))
        || user_exclusions
            .iter()
            .any(|x| !x.trim().is_empty() && name_lower.contains(&x.trim().to_lowercase()))
}

/// Which game a process belongs to, if any.
pub fn match_process(targets: &[Target], p: &Proc, user_exclusions: &[String]) -> Option<i64> {
    let name = file_name_lower(p);
    // A manual mapping always wins, even over the exclusion list.
    if let Some(t) = targets.iter().find(|t| t.names.contains(&name)) {
        return Some(t.game_id);
    }
    if is_excluded(&name, user_exclusions) {
        return None;
    }
    let exe = paths::normalize(p.exe.as_deref()?);
    if let Some(t) = targets.iter().find(|t| t.exes.contains(&exe)) {
        return Some(t.game_id);
    }
    // Longest folder match wins (nested installs).
    targets
        .iter()
        .flat_map(|t| t.dirs.iter().map(move |d| (t.game_id, d)))
        .filter(|(_, d)| exe.starts_with(d.as_str()))
        .max_by_key(|(_, d)| d.len())
        .map(|(id, _)| id)
}

#[derive(Debug, Clone)]
struct Active {
    session_id: i64,
    started: i64,
    last_seen: i64,
    last_persist: i64,
}

#[derive(Default)]
pub struct Tracker {
    active: HashMap<i64, Active>,
}

const ISO: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', ?, 'unixepoch')";

impl Tracker {
    pub fn running(&self) -> Vec<RunningGame> {
        let mut v: Vec<_> = self
            .active
            .iter()
            .map(|(g, a)| RunningGame {
                game_id: *g,
                session_id: a.session_id,
                started_at_unix: a.started,
            })
            .collect();
        v.sort_by_key(|r| r.game_id);
        v
    }

    /// Processes one snapshot of running processes.
    pub fn tick(
        &mut self,
        db: &Database,
        targets: &[Target],
        procs: &[Proc],
        user_exclusions: &[String],
        now: i64,
    ) -> CoreResult<Vec<TrackEvent>> {
        // game → (pid, has a visible window)
        let mut seen: HashMap<i64, (u32, bool)> = HashMap::new();
        for p in procs {
            if let Some(g) = match_process(targets, p, user_exclusions) {
                let visible = p.has_window != Some(false);
                let e = seen.entry(g).or_insert((p.pid, visible));
                if visible && !e.1 {
                    *e = (p.pid, true);
                }
            }
        }
        // Only background processes: a new session never starts, a running one
        // survives short gaps (loading screens) and ends after the grace time.
        seen.retain(|g, (_, visible)| {
            *visible
                || self
                    .active
                    .get(g)
                    .map(|a| now - a.last_seen < WINDOWLESS_GRACE_SECS)
                    .unwrap_or(false)
        });
        let conn = db.conn()?;
        let mut events = Vec::new();

        for (&game_id, &(pid, visible)) in &seen {
            match self.active.get_mut(&game_id) {
                Some(a) => {
                    if !visible {
                        continue;
                    }
                    a.last_seen = now;
                    if now - a.last_persist >= HEARTBEAT_SECS {
                        conn.execute(
                            &format!("UPDATE game_sessions SET last_seen_at = {ISO} WHERE id = ?"),
                            params![now, a.session_id],
                        )?;
                        a.last_persist = now;
                    }
                }
                None => {
                    conn.execute(
                        &format!(
                            "INSERT INTO game_sessions(game_id, process_id, started_at, last_seen_at, status)
                             VALUES (?, ?, {ISO}, {ISO}, 'running')"
                        ),
                        params![game_id, pid, now, now],
                    )?;
                    let session_id = conn.last_insert_rowid();
                    self.active.insert(
                        game_id,
                        Active {
                            session_id,
                            started: now,
                            last_seen: now,
                            last_persist: now,
                        },
                    );
                    log::info!(
                        "game {game_id} is running (pid {pid}) – session {session_id} started"
                    );
                    events.push(TrackEvent::Started {
                        game_id,
                        session_id,
                    });
                }
            }
        }

        let ended: Vec<i64> = self
            .active
            .keys()
            .filter(|g| !seen.contains_key(g))
            .copied()
            .collect();
        for game_id in ended {
            if let Some(a) = self.active.remove(&game_id) {
                events.push(end_session(&conn, game_id, &a)?);
            }
        }
        Ok(events)
    }

    /// Closes all running sessions (app shutdown / tracking switched off).
    pub fn stop_all(&mut self, db: &Database) -> CoreResult<Vec<TrackEvent>> {
        let conn = db.conn()?;
        let mut events = Vec::new();
        for (game_id, a) in self.active.drain() {
            events.push(end_session(&conn, game_id, &a)?);
        }
        Ok(events)
    }

    /// Forgets the running state of a game whose session row was deleted by the user.
    pub fn forget_session(&mut self, session_id: i64) {
        self.active.retain(|_, a| a.session_id != session_id);
    }
}

fn end_session(conn: &Connection, game_id: i64, a: &Active) -> CoreResult<TrackEvent> {
    // End = last time the process was really seen.
    let duration = (a.last_seen - a.started).max(0);
    let discarded = duration < MIN_SESSION_SECS;
    if discarded {
        conn.execute("DELETE FROM game_sessions WHERE id = ?1", [a.session_id])?;
    } else {
        conn.execute(
            &format!(
                "UPDATE game_sessions SET ended_at = {ISO}, last_seen_at = {ISO}, duration_seconds = ?,
                   status = 'completed' WHERE id = ?"
            ),
            params![a.last_seen, a.last_seen, duration, a.session_id],
        )?;
    }
    log::info!(
        "game {game_id} stopped – session {} {} ({duration}s)",
        a.session_id,
        if discarded { "discarded" } else { "saved" }
    );
    Ok(TrackEvent::Ended {
        game_id,
        session_id: a.session_id,
        duration_secs: duration,
        discarded,
    })
}

/// After a crash or restart: close open sessions at their last heartbeat.
/// Sessions without any heartbeat or shorter than the minimum are removed.
pub fn recover_sessions(db: &Database) -> CoreResult<usize> {
    let conn = db.conn()?;
    let n = conn.execute(
        "UPDATE game_sessions SET ended_at = last_seen_at, status = 'recovered',
           duration_seconds = MAX(0, CAST(ROUND((julianday(last_seen_at) - julianday(started_at)) * 86400) AS INTEGER))
         WHERE status = 'running' AND last_seen_at IS NOT NULL",
        [],
    )?;
    conn.execute("DELETE FROM game_sessions WHERE status = 'running'", [])?;
    conn.execute(
        "DELETE FROM game_sessions WHERE status = 'recovered' AND duration_seconds < ?1",
        [MIN_SESSION_SECS],
    )?;
    if n > 0 {
        log::info!("recovered {n} unfinished play session(s)");
    }
    Ok(n)
}

// ----- System process list ----------------------------------------------------

/// Reads the current process list (name + executable path) from the OS.
pub struct ProcessSource {
    sys: sysinfo::System,
}

impl ProcessSource {
    /// `None` if the process list is not available on this system.
    pub fn new() -> Option<Self> {
        match sysinfo::System::new() {
            Ok(sys) => Some(Self { sys }),
            Err(e) => {
                log::error!("process list unavailable: {e:?}");
                None
            }
        }
    }
}

impl ProcessSource {
    pub fn snapshot(&mut self) -> Vec<Proc> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
        );
        let windows = visible_window_pids();
        self.sys
            .processes()
            .iter()
            .map(|(pid, p)| Proc {
                pid: pid.as_u32(),
                exe: p.exe().map(|e| e.to_string_lossy().into_owned()),
                name: p.name().to_string_lossy().into_owned(),
                has_window: windows.as_ref().map(|w| w.contains(&pid.as_u32())),
            })
            .collect()
    }
}

/// Process IDs that own a visible top-level window (not a tool/tray window).
/// `None` where this cannot be determined (non-Windows systems).
#[cfg(windows)]
fn visible_window_pids() -> Option<std::collections::HashSet<u32>> {
    use std::collections::HashSet;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowThreadProcessId, IsWindowVisible,
        GWL_EXSTYLE, GW_OWNER, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the address of the HashSet below, alive during EnumWindows.
        let set = unsafe { &mut *(lparam as *mut HashSet<u32>) };
        unsafe {
            let tool = (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOOLWINDOW != 0;
            if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() && !tool {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    set.insert(pid);
                }
            }
        }
        1
    }

    let mut set: HashSet<u32> = HashSet::new();
    // SAFETY: the callback only touches `set`, which outlives the call.
    let ok = unsafe { EnumWindows(Some(collect), &mut set as *mut HashSet<u32> as LPARAM) };
    (ok != 0).then_some(set)
}

#[cfg(not(windows))]
fn visible_window_pids() -> Option<std::collections::HashSet<u32>> {
    None
}

// ----- Session history ------------------------------------------------------

pub fn list_sessions(db: &Database, game_id: i64, limit: i64) -> CoreResult<Vec<Session>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, game_id, started_at, ended_at, duration_seconds, status FROM game_sessions
         WHERE game_id = ?1 ORDER BY started_at DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![game_id, limit.clamp(1, 1000)], |r| {
        Ok(Session {
            id: r.get(0)?,
            game_id: r.get(1)?,
            started_at: r.get(2)?,
            ended_at: r.get(3)?,
            duration_seconds: r.get(4)?,
            status: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn session_status(conn: &Connection, id: i64) -> CoreResult<String> {
    conn.query_row(
        "SELECT status FROM game_sessions WHERE id = ?1",
        [id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| CoreError::not_found("session", id))
}

pub fn delete_session(db: &Database, id: i64) -> CoreResult<()> {
    let conn = db.conn()?;
    session_status(&conn, id)?;
    conn.execute("DELETE FROM game_sessions WHERE id = ?1", [id])?;
    Ok(())
}

/// Corrects the length of a finished session (e.g. the PC was left running).
pub fn correct_session(db: &Database, id: i64, minutes: i64) -> CoreResult<()> {
    if !(1..=24 * 60).contains(&minutes) {
        return Err(CoreError::validation("minutes", "out_of_range"));
    }
    let conn = db.conn()?;
    if session_status(&conn, id)? == "running" {
        return Err(CoreError::validation("session", "still_running"));
    }
    conn.execute(
        "UPDATE game_sessions SET duration_seconds = ?2, status = 'corrected',
           ended_at = strftime('%Y-%m-%dT%H:%M:%fZ', julianday(started_at) + ?2 / 86400.0)
         WHERE id = ?1",
        params![id, minutes * 60],
    )?;
    Ok(())
}

/// Ids of games that currently have tracking targets – helps the UI explain tracking.
pub fn tracked_game_ids(targets: &[Target]) -> HashSet<i64> {
    targets
        .iter()
        .filter(|t| !t.dirs.is_empty() || !t.exes.is_empty() || !t.names.is_empty())
        .map(|t| t.game_id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GameInput, LaunchSettings, PersonalUpdate};
    use crate::services::library;

    fn proc(pid: u32, exe: &str) -> Proc {
        Proc {
            has_window: None,
            pid,
            exe: Some(exe.into()),
            name: exe.rsplit(['/', '\\']).next().unwrap().into(),
        }
    }

    fn target(id: i64, dir: &str) -> Target {
        Target {
            game_id: id,
            dirs: vec![with_sep(dir)],
            exes: vec![],
            names: vec![],
        }
    }

    #[test]
    fn matches_processes_to_games() {
        let targets = vec![
            target(1, r"D:\SteamLibrary\steamapps\common\Cyberpunk 2077"),
            target(2, r"D:\Games\Outer"),
            target(3, r"D:\Games\Outer\DLC Game"),
            Target {
                game_id: 4,
                dirs: vec![],
                exes: vec![],
                names: vec!["gta5.exe".into()],
            },
        ];
        let no = Vec::<String>::new();
        let m = |exe: &str| match_process(&targets, &proc(1, exe), &no);
        assert_eq!(
            m(r"D:\SteamLibrary\steamapps\common\Cyberpunk 2077\bin\x64\Cyberpunk2077.exe"),
            Some(1)
        );
        assert_eq!(
            m(r"d:\steamlibrary\STEAMAPPS\common\cyberpunk 2077\bin\x64\cyberpunk2077.exe"),
            if cfg!(windows) { Some(1) } else { None }
        );
        assert_eq!(
            m(r"D:\Games\Outer\DLC Game\game.exe"),
            Some(3),
            "longest folder wins"
        );
        assert_eq!(m(r"D:\Games\Outer\Outer.exe"), Some(2));
        assert_eq!(m(r"D:\Games\Other\x.exe"), None);
        assert_eq!(
            m(r"D:\Games\Outer\UnityCrashHandler64.exe"),
            None,
            "crash handler ignored"
        );
        assert_eq!(
            m(r"D:\Games\Outer\GameLauncher.exe"),
            None,
            "launcher ignored"
        );
        assert_eq!(m(r"C:\Rockstar\GTA5.exe"), Some(4), "manual mapping");
        assert_eq!(
            match_process(
                &targets,
                &proc(1, r"D:\Games\Outer\Outer.exe"),
                &["outer".into()]
            ),
            None,
            "user exclusion"
        );
        // drive roots are never targets
        assert!(!specific_enough(&with_sep(r"D:\")));
        assert!(!specific_enough(&with_sep(r"D:\Games")));
        assert!(specific_enough(&with_sep(r"D:\Games\X")));
    }

    #[cfg(unix)]
    fn db_with_game(dir: &std::path::Path) -> (Database, i64) {
        use std::os::unix::fs::PermissionsExt;
        let db = Database::open_in_memory().unwrap();
        let exe = dir.join("game.bin");
        std::fs::write(&exe, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let g = library::add_manual_game(
            &db,
            GameInput {
                title: "Tracked".into(),
                launch: Some(LaunchSettings {
                    executable_path: exe.to_string_lossy().into(),
                    arguments: None,
                    working_dir: None,
                }),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        (db, g.summary.id)
    }

    #[cfg(unix)]
    #[test]
    fn records_sessions_from_snapshots() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Games").join("Tracked");
        std::fs::create_dir_all(&dir).unwrap();
        let (db, gid) = db_with_game(&dir);
        let targets = load_targets(&db).unwrap();
        assert_eq!(tracked_game_ids(&targets), HashSet::from([gid]));
        let game = proc(42, &dir.join("game.bin").to_string_lossy());
        let helper = proc(43, &dir.join("helper.exe").to_string_lossy());
        let mut t = Tracker::default();
        let no = vec![];
        let t0 = 1_800_000_000;

        let ev = t
            .tick(&db, &targets, std::slice::from_ref(&game), &no, t0)
            .unwrap();
        assert!(matches!(ev[..], [TrackEvent::Started { .. }]));
        assert_eq!(t.running().len(), 1);
        // two processes of the same game -> still one session
        assert!(t
            .tick(&db, &targets, &[game.clone(), helper.clone()], &no, t0 + 30)
            .unwrap()
            .is_empty());
        assert!(t
            .tick(&db, &targets, &[helper], &no, t0 + 90)
            .unwrap()
            .is_empty());
        // game closed -> ends at last time seen (t0+90), not at t0+120
        let ev = t.tick(&db, &targets, &[], &no, t0 + 120).unwrap();
        assert_eq!(
            ev,
            vec![TrackEvent::Ended {
                game_id: gid,
                session_id: 1,
                duration_secs: 90,
                discarded: false
            }]
        );

        let sessions = list_sessions(&db, gid, 10).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].duration_seconds, Some(90));
        assert_eq!(sessions[0].status, "completed");
        let g = library::get_game(&db, gid).unwrap();
        assert_eq!(g.summary.playtime_seconds, 90);
        assert_eq!(
            g.summary.last_played_at.as_deref(),
            Some("2027-01-15T08:00:00.000Z")
        );

        // a 3-second blip is discarded
        t.tick(&db, &targets, std::slice::from_ref(&game), &no, t0 + 1000)
            .unwrap();
        let ev = t.tick(&db, &targets, &[], &no, t0 + 1003).unwrap();
        assert!(matches!(
            ev[..],
            [TrackEvent::Ended {
                discarded: true,
                ..
            }]
        ));
        assert_eq!(list_sessions(&db, gid, 10).unwrap().len(), 1);

        // corrections
        correct_session(&db, sessions[0].id, 30).unwrap();
        assert_eq!(
            library::get_game(&db, gid)
                .unwrap()
                .summary
                .playtime_seconds,
            1800
        );
        assert!(correct_session(&db, sessions[0].id, 0).is_err());
        delete_session(&db, sessions[0].id).unwrap();
        assert_eq!(
            library::get_game(&db, gid)
                .unwrap()
                .summary
                .playtime_seconds,
            0
        );
    }

    #[cfg(unix)]
    #[test]
    fn tracking_can_be_disabled_per_game() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Games").join("Tracked");
        std::fs::create_dir_all(&dir).unwrap();
        let (db, gid) = db_with_game(&dir);
        library::update_personal(
            &db,
            gid,
            PersonalUpdate {
                tracking_enabled: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(load_targets(&db).unwrap().is_empty());
        library::update_personal(
            &db,
            gid,
            PersonalUpdate {
                process_names: Some(vec!["Game.exe".into()]),
                tracking_enabled: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let t = load_targets(&db).unwrap();
        assert_eq!(t[0].names, vec!["game.exe"]);
        assert!(library::update_personal(
            &db,
            gid,
            PersonalUpdate {
                process_names: Some(vec![r"C:\x.exe".into()]),
                ..Default::default()
            }
        )
        .is_err());
    }

    #[cfg(unix)]
    #[test]
    fn recovers_sessions_after_a_crash() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Games").join("Tracked");
        std::fs::create_dir_all(&dir).unwrap();
        let (db, gid) = db_with_game(&dir);
        let targets = load_targets(&db).unwrap();
        let game = proc(42, &dir.join("game.bin").to_string_lossy());
        let mut t = Tracker::default();
        let t0 = 1_800_000_000;
        t.tick(&db, &targets, std::slice::from_ref(&game), &[], t0)
            .unwrap();
        t.tick(&db, &targets, std::slice::from_ref(&game), &[], t0 + 600)
            .unwrap(); // heartbeat written
        t.tick(&db, &targets, &[game], &[], t0 + 610).unwrap(); // not yet persisted
        drop(t); // GAMEVAULT crashes

        // another session that never got a heartbeat
        db.conn().unwrap().execute(
            "INSERT INTO game_sessions(game_id, started_at, status) VALUES (?1, '2027-01-01T00:00:00.000Z', 'running')",
            [gid],
        ).unwrap();

        assert_eq!(recover_sessions(&db).unwrap(), 1);
        let s = list_sessions(&db, gid, 10).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].status, "recovered");
        assert_eq!(
            s[0].duration_seconds,
            Some(600),
            "only time up to the last heartbeat counts"
        );
    }

    #[test]
    fn reads_the_real_process_list() {
        let procs = ProcessSource::new().unwrap().snapshot();
        let me = std::process::id();
        assert!(
            procs.iter().any(|p| p.pid == me),
            "own test process must be listed"
        );
    }

    #[cfg(unix)]
    #[test]
    fn stop_all_closes_running_sessions() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Games").join("Tracked");
        std::fs::create_dir_all(&dir).unwrap();
        let (db, gid) = db_with_game(&dir);
        let targets = load_targets(&db).unwrap();
        let mut t = Tracker::default();
        t.tick(
            &db,
            &targets,
            &[proc(1, &dir.join("game.bin").to_string_lossy())],
            &[],
            100,
        )
        .unwrap();
        t.tick(
            &db,
            &targets,
            &[proc(1, &dir.join("game.bin").to_string_lossy())],
            &[],
            160,
        )
        .unwrap();
        t.stop_all(&db).unwrap();
        assert!(t.running().is_empty());
        assert_eq!(
            list_sessions(&db, gid, 10).unwrap()[0].duration_seconds,
            Some(60)
        );
    }

    #[cfg(unix)]
    #[test]
    fn background_processes_do_not_count_as_playing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Games").join("Roblox");
        std::fs::create_dir_all(&dir).unwrap();
        let (db, _gid) = db_with_game(&dir);
        let targets = load_targets(&db).unwrap();
        let mut hidden = proc(7, &dir.join("RobloxPlayerBeta.exe").to_string_lossy());
        hidden.has_window = Some(false);
        let mut shown = hidden.clone();
        shown.has_window = Some(true);
        let mut t = Tracker::default();
        let no = vec![];
        let t0 = 1_800_000_000;
        // only in the background → no session at all
        assert!(t
            .tick(&db, &targets, std::slice::from_ref(&hidden), &no, t0)
            .unwrap()
            .is_empty());
        // window visible → playing
        let ev = t
            .tick(&db, &targets, std::slice::from_ref(&shown), &no, t0 + 10)
            .unwrap();
        assert!(matches!(ev[..], [TrackEvent::Started { .. }]));
        t.tick(&db, &targets, std::slice::from_ref(&shown), &no, t0 + 1000)
            .unwrap();
        // window closed, process stays in the background: short gaps are fine …
        assert!(t
            .tick(&db, &targets, std::slice::from_ref(&hidden), &no, t0 + 1060)
            .unwrap()
            .is_empty());
        // … but after the grace time the session ends at the last visible moment
        let ev = t
            .tick(
                &db,
                &targets,
                std::slice::from_ref(&hidden),
                &no,
                t0 + 1000 + WINDOWLESS_GRACE_SECS + 5,
            )
            .unwrap();
        match &ev[..] {
            [TrackEvent::Ended { duration_secs, .. }] => assert_eq!(*duration_secs, 990),
            other => panic!("{other:?}"),
        }
        assert!(t.running().is_empty());
    }
}
