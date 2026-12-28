//! Versioned schema migrations.
//!
//! The schema version is stored in `PRAGMA user_version`. Each migration runs
//! inside its own transaction: if it fails, nothing of it is applied and the
//! database stays at the previous version. Migrations never drop user data.

use rusqlite::Connection;

use crate::error::{CoreError, CoreResult};

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial",
        sql: include_str!("../../migrations/0001_initial.sql"),
    },
    Migration {
        version: 2,
        name: "tracking",
        sql: include_str!("../../migrations/0002_tracking.sql"),
    },
    Migration {
        version: 3,
        name: "platforms_stats_media",
        sql: include_str!("../../migrations/0003_platforms_stats_media.sql"),
    },
    Migration {
        version: 4,
        name: "roblox_mods_saves",
        sql: include_str!("../../migrations/0004_roblox_mods_saves.sql"),
    },
    Migration {
        version: 5,
        name: "mod_detection",
        sql: include_str!("../../migrations/0005_mod_detection.sql"),
    },
    Migration {
        version: 6,
        name: "cleanup_dlc",
        sql: include_str!("../../migrations/0006_cleanup_dlc.sql"),
    },
    Migration {
        version: 7,
        name: "hardware_storage",
        sql: include_str!("../../migrations/0007_hardware_storage.sql"),
    },
    Migration {
        version: 8,
        name: "guardian_automation",
        sql: include_str!("../../migrations/0008_guardian_automation.sql"),
    },
    Migration {
        version: 9,
        name: "downloads_remote",
        sql: include_str!("../../migrations/0009_downloads_remote.sql"),
    },
    Migration {
        version: 10,
        name: "remote_device_settings",
        sql: include_str!("../../migrations/0010_remote_device_settings.sql"),
    },
    Migration {
        version: 11,
        name: "remote_device_identity",
        sql: include_str!("../../migrations/0011_remote_device_identity.sql"),
    },
    Migration {
        version: 12,
        name: "mod_inbox",
        sql: include_str!("../../migrations/0012_mod_inbox.sql"),
    },
    Migration {
        version: 13,
        name: "minecraft_dirs",
        sql: include_str!("../../migrations/0013_minecraft_dirs.sql"),
    },
    Migration {
        version: 14,
        name: "remote_transfers",
        sql: include_str!("../../migrations/0014_remote_transfers.sql"),
    },
    Migration {
        version: 15,
        name: "more_statuses",
        sql: include_str!("../../migrations/0015_more_statuses.sql"),
    },
    Migration {
        version: 16,
        name: "one_zero",
        sql: include_str!("../../migrations/0016_one_zero.sql"),
    },
    Migration {
        version: 17,
        name: "remote_log",
        sql: include_str!("../../migrations/0017_remote_log.sql"),
    },
];

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map(|m| m.version).unwrap_or(0)
}

pub fn current_version(conn: &Connection) -> CoreResult<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub fn has_pending(conn: &Connection) -> CoreResult<bool> {
    Ok(current_version(conn)? < latest_version())
}

pub fn migrate(conn: &mut Connection) -> CoreResult<()> {
    migrate_with(conn, MIGRATIONS)
}

pub fn migrate_with(conn: &mut Connection, migrations: &[Migration]) -> CoreResult<()> {
    let current = current_version(conn)?;
    let latest = migrations.last().map(|m| m.version).unwrap_or(0);
    if current > latest {
        return Err(CoreError::SchemaTooNew {
            found: current,
            supported: latest,
        });
    }
    for m in migrations.iter().filter(|m| m.version > current) {
        log::info!("applying migration {} ({})", m.version, m.name);
        let tx = conn.transaction()?;
        tx.execute_batch(m.sql).map_err(|e| {
            log::error!("migration {} ({}) failed: {e}", m.version, m.name);
            CoreError::Migration(format!("{} ({}): {e}", m.version, m.name))
        })?;
        // user_version cannot be bound as a parameter; the value is a trusted integer.
        tx.execute_batch(&format!("PRAGMA user_version = {}", m.version))?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_fresh_database_to_latest() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), latest_version());
        let platforms: i64 = conn
            .query_row("SELECT COUNT(*) FROM platforms", [], |r| r.get(0))
            .unwrap();
        assert_eq!(platforms, 10);
    }

    #[test]
    fn migrating_twice_is_a_no_op() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        migrate(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), latest_version());
    }

    #[test]
    fn failed_migration_rolls_back_and_keeps_data() {
        let mut conn = Connection::open_in_memory().unwrap();
        let good = [Migration {
            version: 1,
            name: "a",
            sql: "CREATE TABLE t(x INTEGER); INSERT INTO t VALUES (1);",
        }];
        migrate_with(&mut conn, &good).unwrap();

        let broken = [
            Migration {
                version: 1,
                name: "a",
                sql: "",
            },
            Migration {
                version: 2,
                name: "b",
                sql: "CREATE TABLE u(y); THIS IS NOT SQL;",
            },
        ];
        let err = migrate_with(&mut conn, &broken).unwrap_err();
        assert_eq!(err.code(), "migration");
        assert_eq!(current_version(&conn).unwrap(), 1);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        let u_exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='u'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(u_exists, 0, "partial migration must be rolled back");
    }

    #[test]
    fn upgrading_from_v1_keeps_existing_data() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate_with(&mut conn, &MIGRATIONS[..1]).unwrap();
        conn.execute_batch(
            "INSERT INTO games(title, sort_title, platform_id) VALUES ('Hades', 'hades', 'manual');
             INSERT INTO game_sessions(game_id, started_at, ended_at, duration_seconds, status)
               VALUES (1, '2026-12-01T10:00:00.000Z', '2026-12-01T11:00:00.000Z', 3600, 'completed');",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), latest_version());
        let (title, secs): (String, i64) = conn
            .query_row(
                "SELECT g.title, s.duration_seconds FROM games g JOIN game_sessions s ON s.game_id = g.id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((title.as_str(), secs), ("Hades", 3600));
        conn.execute("UPDATE game_sessions SET last_seen_at = ended_at", [])
            .unwrap();
        conn.execute(
            "INSERT INTO process_mappings(game_id, process_name) VALUES (1, 'hades.exe')",
            [],
        )
        .unwrap();
        // v3 tables accept data for the old game
        conn.execute_batch(
            "INSERT INTO external_playtime(game_id, source, minutes) VALUES (1, 'steam', 90);
             INSERT INTO challenges(game_id, title, kind, target_minutes) VALUES (1, 'Escape', 'playtime', 600);",
        )
        .unwrap();
    }

    #[test]
    fn new_statuses_keep_personal_data() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate_with(&mut conn, &MIGRATIONS[..14]).unwrap();
        conn.execute_batch(
            "INSERT INTO games(title, sort_title, platform_id) VALUES ('Hades', 'hades', 'manual');
             INSERT INTO game_personal(game_id, is_favorite, rating, notes, completion_status, tracking_enabled)
               VALUES (1, 1, 9, 'Hydra down', 'playing', 0);",
        )
        .unwrap();
        assert!(conn
            .execute("UPDATE game_personal SET completion_status = 'endless'", [])
            .is_err());
        migrate(&mut conn).unwrap();
        let row: (i64, i64, String, String, i64) = conn
            .query_row(
                "SELECT is_favorite, rating, notes, completion_status, tracking_enabled FROM game_personal WHERE game_id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(row, (1, 9, "Hydra down".into(), "playing".into(), 0));
        for s in ["unfinished", "endless", "backlog"] {
            conn.execute("UPDATE game_personal SET completion_status = ?1", [s])
                .unwrap();
        }
        assert!(conn
            .execute(
                "UPDATE game_personal SET completion_status = 'nonsense'",
                []
            )
            .is_err());
        // Deleting the game still removes its personal values.
        conn.execute_batch("PRAGMA foreign_keys = ON; DELETE FROM games WHERE id = 1;")
            .unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM game_personal", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn one_zero_does_not_celebrate_what_was_reached_before() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate_with(&mut conn, &MIGRATIONS[..15]).unwrap();
        conn.execute_batch(
            "INSERT INTO games(id, title, sort_title, platform_id) VALUES
               (1, 'Tracked', 'tracked', 'manual'), (2, 'Steam hours', 'steam hours', 'steam'),
               (3, 'Finished', 'finished', 'manual'), (4, 'Perfect', 'perfect', 'steam'),
               (5, 'Just started', 'just started', 'manual');
             INSERT INTO game_sessions(game_id, started_at, ended_at, duration_seconds, status) VALUES
               (1, '2026-01-01T10:00:00.000Z', '2026-01-04T10:00:00.000Z', 259200, 'completed'),
               (1, '2026-02-01T10:00:00.000Z', '2026-02-03T10:00:00.000Z', 172800, 'completed'),
               (5, '2026-02-01T10:00:00.000Z', '2026-02-01T11:00:00.000Z', 3600, 'completed');
             INSERT INTO external_playtime(game_id, source, minutes) VALUES (2, 'steam', 6000);
             INSERT INTO game_personal(game_id, completion_status) VALUES (3, 'completed'), (5, 'playing');
             INSERT INTO achievements(game_id, api_name, title, unlocked) VALUES
               (4, 'a', 'A', 1), (4, 'b', 'B', 1), (5, 'a', 'A', 1), (5, 'b', 'B', 0);",
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let mut st = conn
            .prepare("SELECT game_id, kind, shown FROM game_milestones ORDER BY game_id")
            .unwrap();
        let rows: Vec<(i64, String, i64)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(
            rows,
            [
                (1, "hours100".into(), 1),
                (2, "hours100".into(), 1),
                (3, "completed".into(), 1),
                (4, "perfect".into(), 1)
            ]
        );
    }

    #[test]
    fn refuses_database_from_newer_version() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA user_version = 99").unwrap();
        let err = migrate(&mut conn).unwrap_err();
        assert_eq!(err.code(), "schema_too_new");
    }
}
