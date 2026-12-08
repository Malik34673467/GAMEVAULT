//! Import of games found by the non-Steam adapters (Epic, Ubisoft, EA, GOG,
//! Xbox, Battle.net). Same rules as the Steam import:
//! * only games the user selected are created,
//! * rescans update install data but never titles, personal data or sessions,
//! * games that disappeared are marked "not installed", never deleted,
//! * manual entries are only linked when the user says so.

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::integrations::{AdapterResult, DetectStatus, DetectedGame};
use crate::launchers;
use crate::paths;
use crate::services::steam::{GameRef, ImportReport};

pub fn existing_game(
    conn: &Connection,
    platform_id: &str,
    external_id: &str,
) -> CoreResult<Option<GameRef>> {
    Ok(conn
        .query_row(
            "SELECT id, title FROM games WHERE platform_id = ?1 AND platform_game_id = ?2",
            params![platform_id, external_id],
            |r| {
                Ok(GameRef {
                    game_id: r.get(0)?,
                    title: r.get(1)?,
                })
            },
        )
        .optional()?)
}

/// A manually added game that is probably the same one.
pub fn possible_match(conn: &Connection, g: &DetectedGame) -> CoreResult<Option<GameRef>> {
    if let Some(uri) = &g.launch_uri {
        let hit = conn
            .query_row(
                "SELECT g.id, g.title FROM launch_profiles lp JOIN games g ON g.id = lp.game_id
                 WHERE g.platform_game_id IS NULL AND lp.kind = 'uri' AND lower(lp.target) = lower(?1) LIMIT 1",
                [uri],
                |r| Ok(GameRef { game_id: r.get(0)?, title: r.get(1)? }),
            )
            .optional()?;
        if hit.is_some() {
            return Ok(hit);
        }
    }
    if let Some(dir) = g.install_dir.as_deref().filter(|d| !d.trim().is_empty()) {
        let dir = paths::normalize(dir);
        let mut stmt = conn.prepare(
            "SELECT g.id, g.title, i.executable_path_norm FROM installations i JOIN games g ON g.id = i.game_id
             WHERE g.platform_game_id IS NULL AND i.executable_path_norm IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (id, title, exe) = row?;
            if exe.starts_with(&format!("{dir}\\")) || exe.starts_with(&format!("{dir}/")) {
                return Ok(Some(GameRef { game_id: id, title }));
            }
        }
    }
    Ok(conn
        .query_row(
            "SELECT id, title FROM games WHERE platform_game_id IS NULL AND sort_title = ?1 LIMIT 1",
            [g.title.trim().to_lowercase()],
            |r| Ok(GameRef { game_id: r.get(0)?, title: r.get(1)? }),
        )
        .optional()?)
}

fn write_install(tx: &Transaction<'_>, game_id: i64, g: &DetectedGame) -> CoreResult<()> {
    // The executable is only stored when no other game uses it (unique per library).
    let exe_norm = match &g.executable {
        Some(exe) => {
            let norm = paths::normalize(exe);
            let taken: Option<i64> = tx
                .query_row(
                    "SELECT game_id FROM installations WHERE executable_path_norm = ?1 AND game_id <> ?2",
                    params![norm, game_id],
                    |r| r.get(0),
                )
                .optional()?;
            taken.is_none().then_some(norm)
        }
        None => None,
    };
    let exe = exe_norm.as_ref().and(g.executable.clone());
    tx.execute(
        "INSERT INTO installations(game_id, install_path, executable_path, executable_path_norm, size_bytes, is_installed)
         VALUES (?1, ?2, ?3, ?4, ?5, 1)
         ON CONFLICT(game_id) DO UPDATE SET install_path = excluded.install_path,
           executable_path = COALESCE(excluded.executable_path, executable_path),
           executable_path_norm = COALESCE(excluded.executable_path_norm, executable_path_norm),
           size_bytes = COALESCE(excluded.size_bytes, size_bytes), is_installed = 1,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![game_id, g.install_dir, exe, exe_norm, g.size_bytes],
    )?;
    Ok(())
}

fn write_launch(tx: &Transaction<'_>, game_id: i64, g: &DetectedGame) -> CoreResult<()> {
    if let Some(uri) = &g.launch_uri {
        let uri = launchers::validate_uri(uri)?;
        tx.execute(
            "DELETE FROM launch_profiles WHERE game_id = ?1 AND kind = 'uri'",
            [game_id],
        )?;
        tx.execute(
            "UPDATE launch_profiles SET is_default = 0 WHERE game_id = ?1 AND kind = 'executable'",
            [game_id],
        )?;
        tx.execute(
            "INSERT INTO launch_profiles(game_id, name, kind, target, is_default, sort_order)
             VALUES (?1, ?2, 'uri', ?3, 1, 0)",
            params![game_id, g.platform_id, uri],
        )?;
    } else if let Some(exe) = &g.executable {
        tx.execute(
            "DELETE FROM launch_profiles WHERE game_id = ?1 AND kind = 'executable'",
            [game_id],
        )?;
        tx.execute(
            "INSERT INTO launch_profiles(game_id, name, kind, target, working_dir, is_default, sort_order)
             VALUES (?1, ?2, 'executable', ?3, ?4, 1, 0)",
            params![game_id, g.platform_id, exe, g.working_dir],
        )?;
    }
    Ok(())
}

/// Imports one detected game: new, linked to a manual entry, or updated.
pub fn import_one(
    tx: &Transaction<'_>,
    g: &DetectedGame,
    link_to: Option<i64>,
    report: &mut ImportReport,
) -> CoreResult<i64> {
    let game_id = if let Some(existing) = existing_game(tx, &g.platform_id, &g.external_id)? {
        report.updated += 1;
        existing.game_id
    } else if let Some(link) = link_to {
        let n = tx.execute(
            "UPDATE games SET platform_id = ?2, platform_game_id = ?3,
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1 AND platform_game_id IS NULL",
            params![link, g.platform_id, g.external_id],
        )?;
        if n == 0 {
            return Err(CoreError::not_found("game", link));
        }
        report.linked += 1;
        link
    } else {
        tx.execute(
            "INSERT INTO games(title, sort_title, platform_id, platform_game_id) VALUES (?1, ?2, ?3, ?4)",
            params![g.title, g.title.trim().to_lowercase(), g.platform_id, g.external_id],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute("INSERT INTO game_personal(game_id) VALUES (?1)", [id])?;
        report.imported += 1;
        id
    };
    write_install(tx, game_id, g)?;
    write_launch(tx, game_id, g)?;
    Ok(game_id)
}

/// Updates install state of known games of every platform that was read successfully.
pub fn refresh(db: &Database, results: &[AdapterResult]) -> CoreResult<ImportReport> {
    let mut report = ImportReport::default();
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    for result in results.iter().filter(|r| r.status == DetectStatus::Found) {
        let known: Vec<(i64, String)> = {
            let mut stmt = tx.prepare(
                "SELECT id, platform_game_id FROM games WHERE platform_id = ?1 AND platform_game_id IS NOT NULL",
            )?;
            let rows = stmt.query_map([&result.platform_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        for (game_id, external_id) in known {
            match result.games.iter().find(|g| g.external_id == external_id) {
                Some(g) => {
                    write_install(&tx, game_id, g)?;
                    report.updated += 1;
                }
                None => {
                    report.marked_uninstalled += tx.execute(
                        "UPDATE installations SET is_installed = 0, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                         WHERE game_id = ?1 AND is_installed = 1",
                        [game_id],
                    )?;
                }
            }
        }
        record_scan(&tx, result)?;
    }
    tx.commit()?;
    Ok(report)
}

pub fn record_scan(conn: &Connection, r: &AdapterResult) -> CoreResult<()> {
    let status = match r.status {
        DetectStatus::Found => "ok",
        DetectStatus::NotInstalled => "not_found",
        DetectStatus::Unsupported => "unsupported",
        DetectStatus::Error => "error",
        DetectStatus::Disabled => "disabled",
    };
    let details = serde_json::json!({ "games": r.games.len(), "skipped": r.skipped });
    conn.execute(
        "INSERT INTO integration_states(platform_id, enabled, last_scan_at, status, details)
         VALUES (?1, 1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?2, ?3)
         ON CONFLICT(platform_id) DO UPDATE SET last_scan_at = excluded.last_scan_at,
           status = excluded.status, details = excluded.details",
        params![r.platform_id, status, details.to_string()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::library;

    pub fn detected(platform: &str, id: &str, title: &str, dir: Option<&str>) -> DetectedGame {
        DetectedGame {
            platform_id: platform.into(),
            external_id: id.into(),
            title: title.into(),
            install_dir: dir.map(str::to_string),
            executable: None,
            working_dir: None,
            launch_uri: Some(format!("uplay://launch/{id}/0")),
            size_bytes: None,
        }
    }

    #[test]
    fn imports_updates_and_marks_missing_games() {
        let db = Database::open_in_memory().unwrap();
        let g = detected(
            "ubisoft",
            "13504",
            "Assassin's Creed Valhalla",
            Some("D:\\Ubisoft\\ACV"),
        );
        {
            let mut conn = db.conn().unwrap();
            let tx = conn.transaction().unwrap();
            let mut report = ImportReport::default();
            import_one(&tx, &g, None, &mut report).unwrap();
            import_one(&tx, &g, None, &mut report).unwrap();
            tx.commit().unwrap();
            assert_eq!((report.imported, report.updated), (1, 1));
        }
        let all = library::query_games(&db, &Default::default()).unwrap();
        assert_eq!(all.len(), 1);
        let d = library::get_game(&db, all[0].id).unwrap();
        assert_eq!(d.launch_uri.as_deref(), Some("uplay://launch/13504/0"));
        assert_eq!(d.platform_game_id.as_deref(), Some("13504"));
        assert_eq!(d.summary.platform_id, "ubisoft");

        // a failed read changes nothing; a successful read without the game marks it
        let failed = AdapterResult::new("ubisoft", DetectStatus::Error);
        assert_eq!(refresh(&db, &[failed]).unwrap(), ImportReport::default());
        let empty = AdapterResult::found("ubisoft", vec![], 0);
        assert_eq!(refresh(&db, &[empty]).unwrap().marked_uninstalled, 1);
        assert!(
            !library::get_game(&db, all[0].id)
                .unwrap()
                .summary
                .is_installed
        );
        let back = AdapterResult::found("ubisoft", vec![g], 0);
        refresh(&db, &[back]).unwrap();
        assert!(
            library::get_game(&db, all[0].id)
                .unwrap()
                .summary
                .is_installed
        );
    }

    #[test]
    fn executables_are_never_shared_between_games() {
        let db = Database::open_in_memory().unwrap();
        let mut a = detected("gog", "1", "Game A", Some("C:\\GOG\\A"));
        a.launch_uri = None;
        a.executable = Some("C:\\GOG\\A\\a.exe".into());
        let mut b = a.clone();
        b.external_id = "2".into();
        b.title = "Game A (copy)".into();
        let mut conn = db.conn().unwrap();
        let tx = conn.transaction().unwrap();
        let mut report = ImportReport::default();
        let ida = import_one(&tx, &a, None, &mut report).unwrap();
        let idb = import_one(&tx, &b, None, &mut report).unwrap();
        tx.commit().unwrap();
        drop(conn);
        assert!(library::get_game(&db, ida).unwrap().launch.is_some());
        assert_eq!(report.imported, 2);
        let conn = db.conn().unwrap();
        let norm: Option<String> = conn
            .query_row(
                "SELECT executable_path_norm FROM installations WHERE game_id = ?1",
                [idb],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(norm, None);
    }

    #[test]
    fn suggests_manual_entries_with_same_title() {
        let db = Database::open_in_memory().unwrap();
        let manual = library::add_manual_game(
            &db,
            crate::models::GameInput {
                title: "Far Cry 6".into(),
                launch_uri: Some("uplay://launch/5266/0".into()),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let g = detected("ubisoft", "5266", "Far Cry 6", None);
        let conn = db.conn().unwrap();
        assert_eq!(
            possible_match(&conn, &g).unwrap().unwrap().game_id,
            manual.summary.id
        );
        let other = detected("ubisoft", "1", "Something else", None);
        assert_eq!(possible_match(&conn, &other).unwrap(), None);
    }
}
