//! GameLaunchService (Phase 2 scope): starts manually added games from their
//! configured executable. No shell is involved – the executable is started
//! directly with an argument list. Process tracking follows in Phase 3.

use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::paths;

/// Time in which a second launch request for the same game is ignored.
const DEBOUNCE: Duration = Duration::from_secs(8);

/// How long the started process is watched for an immediate exit.
/// Many games quit right away when they must be started through their launcher.
pub const EARLY_EXIT_WINDOW: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct LaunchGuard {
    recent: Mutex<HashMap<i64, Instant>>,
}

impl LaunchGuard {
    fn try_acquire(&self, game_id: i64) -> bool {
        let mut map = self.recent.lock().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        map.retain(|_, t| now.duration_since(*t) < DEBOUNCE);
        if map.contains_key(&game_id) {
            return false;
        }
        map.insert(game_id, now);
        true
    }

    fn release(&self, game_id: i64) {
        self.recent
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&game_id);
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub game_id: i64,
    pub process_id: u32,
    /// The process ended within the watch window – the game most likely did not start.
    pub exited_early: bool,
    /// Started through a launcher link (Steam, Epic …); the launcher opens the game.
    pub via_launcher: bool,
    /// The .exe ended early but belongs to a Steam game: it most likely handed the
    /// start over to Steam (normal for many games), so this is not an error.
    pub handed_off: bool,
    pub exit_code: Option<i32>,
}

/// Splits an argument string like `-windowed "C:\My Mods\x.ini"` into
/// separate arguments. Quotes group; they are not passed through.
pub fn split_arguments(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    args.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        args.push(cur);
    }
    args
}

pub fn launch(db: &Database, guard: &LaunchGuard, game_id: i64) -> CoreResult<LaunchResult> {
    launch_with(db, guard, game_id, EARLY_EXIT_WINDOW, &system_open_uri)
}

/// Hands a validated launcher link to Windows, which passes it to the
/// registered launcher (Steam, Epic, Roblox …). No command line is involved.
///
/// `ShellExecuteW` is used instead of `explorer.exe <link>`: Explorer treats links
/// with `?`, `&` or `%3A` (Epic, Roblox) like a path and just opens a folder window.
#[cfg(windows)]
pub fn system_open_uri(uri: &str) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |s: &str| -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let op = wide("open");
    let file = wide(uri);
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that live until the call returns.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Values up to 32 are error codes (e.g. 31 = no program registered for this link).
    let code = result as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "ShellExecuteW failed ({code})"
        )))
    }
}

#[cfg(not(windows))]
pub fn system_open_uri(uri: &str) -> std::io::Result<()> {
    Command::new("xdg-open").arg(uri).spawn().map(|_| ())
}

/// Launch with a custom watch window and URI opener (used by tests).
pub fn launch_with(
    db: &Database,
    guard: &LaunchGuard,
    game_id: i64,
    watch: Duration,
    open_uri: &dyn Fn(&str) -> std::io::Result<()>,
) -> CoreResult<LaunchResult> {
    let uri: Option<String> = {
        let conn = db.conn()?;
        crate::services::library::ensure_exists(&conn, game_id)?;
        conn.query_row(
            "SELECT target FROM launch_profiles WHERE game_id = ?1 AND kind = 'uri'
             ORDER BY is_default DESC, sort_order LIMIT 1",
            [game_id],
            |r| r.get(0),
        )
        .optional()?
    };
    let Some(uri) = uri else {
        return launch_watching(db, guard, game_id, watch);
    };
    // Re-check the stored link before handing it to the system.
    let uri =
        crate::launchers::validate_uri(&uri).map_err(|_| CoreError::Launch("invalid_link"))?;
    if !guard.try_acquire(game_id) {
        return Err(CoreError::Busy);
    }
    log::info!("launching game {game_id} via launcher link {uri}");
    open_uri(&uri).map_err(|e| {
        guard.release(game_id);
        log::error!("could not open launcher link for game {game_id}: {e}");
        CoreError::Launch("launcher_unavailable")
    })?;
    Ok(LaunchResult {
        game_id,
        process_id: 0,
        exited_early: false,
        via_launcher: true,
        handed_off: false,
        exit_code: None,
    })
}

/// Maps an OS error from starting a process to a stable reason key.
fn spawn_error_reason(e: &std::io::Error) -> &'static str {
    match e.raw_os_error() {
        // ERROR_ELEVATION_REQUIRED: the .exe demands administrator rights.
        Some(740) if cfg!(windows) => "needs_admin",
        // ERROR_FILE_NOT_FOUND / ERROR_PATH_NOT_FOUND
        Some(2) | Some(3) if cfg!(windows) => "executable_missing",
        // ERROR_BAD_EXE_FORMAT (not a valid program for this system)
        Some(193) if cfg!(windows) => "bad_executable",
        _ if e.kind() == std::io::ErrorKind::PermissionDenied => "access_denied",
        _ => "spawn_failed",
    }
}

pub fn launch_watching(
    db: &Database,
    guard: &LaunchGuard,
    game_id: i64,
    watch: Duration,
) -> CoreResult<LaunchResult> {
    let profile: Option<(String, Option<String>, Option<String>)> = {
        let conn = db.conn()?;
        crate::services::library::ensure_exists(&conn, game_id)?;
        conn.query_row(
            "SELECT target, arguments, working_dir FROM launch_profiles
             WHERE game_id = ?1 AND kind = 'executable' ORDER BY is_default DESC, sort_order LIMIT 1",
            [game_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
    };
    let (target, arguments, working_dir) = profile.ok_or(CoreError::Launch("no_launch_profile"))?;

    // Re-validate at launch time: the file may have been moved or deleted.
    let exe =
        paths::validate_executable(&target).map_err(|_| CoreError::Launch("executable_missing"))?;
    let cwd = match working_dir {
        Some(d) if !d.trim().is_empty() => paths::validate_directory(&d, "workingDir")
            .map_err(|_| CoreError::Launch("working_dir_missing"))?,
        _ => exe
            .parent()
            .map(|p| p.to_path_buf())
            .ok_or(CoreError::Launch("working_dir_missing"))?,
    };

    if !guard.try_acquire(game_id) {
        return Err(CoreError::Busy);
    }
    let mut cmd = Command::new(&exe);
    cmd.current_dir(&cwd)
        .args(split_arguments(arguments.as_deref().unwrap_or("")));
    log::info!(
        "launching game {game_id}: {} (cwd {})",
        exe.display(),
        cwd.display()
    );
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            guard.release(game_id);
            log::error!(
                "launch of game {game_id} failed: {e} (os error {:?})",
                e.raw_os_error()
            );
            return Err(CoreError::Launch(spawn_error_reason(&e)));
        }
    };
    let pid = child.id();
    log::info!("game {game_id} started (pid {pid})");

    // Watch briefly: a process that ends right away means the game did not really start
    // (typical for games that must be launched through Steam, Epic, Rockstar, Ubisoft, EA …).
    let started = Instant::now();
    while started.elapsed() < watch {
        match child.try_wait() {
            Ok(Some(status)) => {
                log::warn!(
                    "game {game_id} (pid {pid}) exited after {:.1}s with {status}",
                    started.elapsed().as_secs_f32()
                );
                guard.release(game_id);
                return Ok(LaunchResult {
                    game_id,
                    process_id: pid,
                    exited_early: true,
                    via_launcher: false,
                    handed_off: crate::launchers::find_steam_app(&exe).is_some(),
                    exit_code: status.code(),
                });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => {
                log::warn!("could not watch game process {pid}: {e}");
                break;
            }
        }
    }
    Ok(LaunchResult {
        game_id,
        process_id: pid,
        exited_early: false,
        via_launcher: false,
        handed_off: false,
        exit_code: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GameInput, LaunchSettings};
    use crate::services::library;

    #[test]
    fn launcher_link_is_opened_instead_of_executable() {
        use std::cell::RefCell;
        let db = Database::open_in_memory().unwrap();
        let mut i = library::tests::input("Siege");
        i.launch_uri = Some("steam://rungameid/359550".into());
        let g = library::add_manual_game(&db, i, false).unwrap();

        let opened = RefCell::new(Vec::<String>::new());
        let opener = |u: &str| {
            opened.borrow_mut().push(u.to_string());
            Ok(())
        };
        let guard = LaunchGuard::default();
        let res = launch_with(&db, &guard, g.summary.id, Duration::ZERO, &opener).unwrap();
        assert!(res.via_launcher);
        assert!(!res.exited_early);
        assert_eq!(opened.borrow().as_slice(), ["steam://rungameid/359550"]);
        assert!(matches!(
            launch_with(&db, &guard, g.summary.id, Duration::ZERO, &opener),
            Err(CoreError::Busy)
        ));

        // A missing launcher is reported, and the guard is released for a retry.
        let failing = |_: &str| Err(std::io::Error::other("no handler"));
        let guard = LaunchGuard::default();
        assert!(matches!(
            launch_with(&db, &guard, g.summary.id, Duration::ZERO, &failing),
            Err(CoreError::Launch("launcher_unavailable"))
        ));
        assert!(launch_with(&db, &guard, g.summary.id, Duration::ZERO, &opener).is_ok());
    }

    /// A Steam game's .exe that exits at once (hand-off to Steam) is not treated as a failure.
    #[cfg(unix)]
    #[test]
    fn early_exit_inside_steam_library_counts_as_hand_off() {
        let lib = tempfile::tempdir().unwrap();
        let steamapps = lib.path().join("steamapps");
        let game_dir = steamapps.join("common").join("Siege");
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::write(
            steamapps.join("appmanifest_359550.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"359550\"\n\t\"installdir\"\t\t\"Siege\"\n}\n",
        )
        .unwrap();
        let exe = library::tests::fake_exe(&game_dir, "RainbowSix");
        let db = Database::open_in_memory().unwrap();
        let g = library::add_manual_game(
            &db,
            GameInput {
                title: "Siege".into(),
                launch: Some(LaunchSettings {
                    executable_path: exe,
                    arguments: None,
                    working_dir: None,
                }),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let res = launch_watching(
            &db,
            &LaunchGuard::default(),
            g.summary.id,
            Duration::from_secs(3),
        )
        .unwrap();
        assert!(res.exited_early);
        assert!(res.handed_off);
    }

    #[test]
    fn maps_os_errors_to_reasons() {
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(spawn_error_reason(&denied), "access_denied");
        assert_eq!(
            spawn_error_reason(&std::io::Error::other("x")),
            "spawn_failed"
        );
        let elevation = std::io::Error::from_raw_os_error(740);
        let expected = if cfg!(windows) {
            "needs_admin"
        } else {
            "spawn_failed"
        };
        assert_eq!(spawn_error_reason(&elevation), expected);
    }

    #[test]
    fn splits_arguments_with_quotes() {
        assert_eq!(split_arguments(""), Vec::<String>::new());
        assert_eq!(
            split_arguments("  -windowed   -fps 144 "),
            vec!["-windowed", "-fps", "144"]
        );
        assert_eq!(
            split_arguments(r#"-config "C:\My Mods\x.ini" -x"#),
            vec!["-config", r"C:\My Mods\x.ini", "-x"]
        );
        assert_eq!(split_arguments(r#""""#), vec![""]);
    }

    #[test]
    fn game_without_executable_cannot_launch() {
        let db = Database::open_in_memory().unwrap();
        let g = library::add_manual_game(&db, library::tests::input("No Exe"), false).unwrap();
        let err = launch(&db, &LaunchGuard::default(), g.summary.id).unwrap_err();
        assert!(matches!(err, CoreError::Launch("no_launch_profile")));
        assert!(matches!(
            launch(&db, &LaunchGuard::default(), 4242),
            Err(CoreError::NotFound { .. })
        ));
    }

    /// Uses a harmless test script created by the test itself – never a user program.
    #[cfg(unix)]
    #[test]
    fn launches_safe_test_executable_once_and_reports_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let exe = library::tests::fake_exe(dir.path(), "safe-test-game");
        let db = Database::open_in_memory().unwrap();
        let g = library::add_manual_game(
            &db,
            GameInput {
                title: "Safe Test".into(),
                launch: Some(LaunchSettings {
                    executable_path: exe.clone(),
                    arguments: Some("-a \"b c\"".into()),
                    working_dir: None,
                }),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        // The test script exits immediately -> reported as early exit, guard released.
        let guard = LaunchGuard::default();
        let res = launch_watching(&db, &guard, g.summary.id, Duration::from_secs(3)).unwrap();
        assert!(res.process_id > 0);
        assert!(res.exited_early);
        assert_eq!(res.exit_code, Some(0));

        // A process that keeps running is not an early exit, and a second click is blocked.
        std::fs::write(&exe, b"#!/bin/sh\nsleep 3\n").unwrap();
        let res = launch_watching(&db, &guard, g.summary.id, Duration::from_millis(600)).unwrap();
        assert!(!res.exited_early);
        assert!(
            matches!(
                launch_watching(&db, &guard, g.summary.id, Duration::ZERO),
                Err(CoreError::Busy)
            ),
            "duplicate launch blocked"
        );

        std::fs::remove_file(&exe).unwrap();
        let err = launch(&db, &LaunchGuard::default(), g.summary.id).unwrap_err();
        assert!(matches!(err, CoreError::Launch("executable_missing")));
    }
}
