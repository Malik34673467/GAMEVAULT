//! Special moments: the summary after playing ("Abspann") and milestones
//! (100 hours, finished, all achievements).

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::models::GameSummary;
use crate::services::achievements::{self, Achievement};
use crate::services::library;
use crate::services::media::{self, MediaItem};

// ----- After playing -------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub session_id: i64,
    pub game: GameSummary,
    pub background_path: Option<String>,
    pub started_at: String,
    pub ended_at: String,
    pub seconds: i64,
    /// This was session number …
    pub session_count: i64,
    /// The longest session of this game so far.
    pub record: bool,
    pub achievements: Vec<Achievement>,
    pub achievements_unlocked: i64,
    pub achievements_total: i64,
    /// Newest first, a handful.
    pub media: Vec<MediaItem>,
    pub media_total: i64,
}

const MAX_MEDIA: usize = 8;

pub fn session_summary(db: &Database, session_id: i64) -> CoreResult<SessionSummary> {
    let (game_id, started_at, ended_at, seconds): (i64, String, String, i64) = db
        .conn()?
        .query_row(
            "SELECT game_id, started_at, ended_at, duration_seconds FROM game_sessions
             WHERE id = ?1 AND ended_at IS NOT NULL AND duration_seconds IS NOT NULL",
            [session_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|_| CoreError::not_found("session", session_id))?;
    let game = library::get_game(db, game_id)?;
    let (session_count, longest_before): (i64, i64) = db.conn()?.query_row(
        "SELECT COUNT(*), COALESCE(MAX(CASE WHEN id <> ?2 THEN duration_seconds END), 0)
         FROM game_sessions WHERE game_id = ?1 AND duration_seconds IS NOT NULL",
        params![game_id, session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // Steam writes the time of an achievement a little off now and then.
    let inside = |at: &str| -> CoreResult<bool> {
        Ok(db.conn()?.query_row(
            "SELECT julianday(?1) BETWEEN julianday(?2, '-2 minutes') AND julianday(?3, '+5 minutes')",
            params![at, started_at, ended_at],
            |r| r.get::<_, Option<bool>>(0),
        )?
        .unwrap_or(false))
    };
    let all = achievements::for_game(db, game_id)?;
    let achievements_unlocked = all.iter().filter(|a| a.unlocked).count() as i64;
    let achievements_total = all.len() as i64;
    let mut fresh = Vec::new();
    for a in all {
        if a.unlocked && a.unlocked_at.as_deref().map(&inside).transpose()? == Some(true) {
            fresh.push(a);
        }
    }
    fresh.sort_by(|a, b| {
        let r = |x: &Achievement| x.rarity_percent.unwrap_or(100.0);
        r(a).total_cmp(&r(b))
    });
    let ids: Vec<i64> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id FROM media WHERE missing = 0 AND (game_id = ?1 OR game_id IS NULL)
               AND julianday(taken_at) BETWEEN julianday(?2) AND julianday(?3, '+2 minutes')
             ORDER BY taken_at DESC",
        )?;
        let rows = stmt.query_map(params![game_id, started_at, ended_at], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let media_total = ids.len() as i64;
    let media = ids
        .into_iter()
        .take(MAX_MEDIA)
        .filter_map(|id| media::get(db, id).ok())
        .collect();
    Ok(SessionSummary {
        session_id,
        background_path: game.background_path.clone(),
        game: game.summary,
        started_at,
        ended_at,
        seconds,
        session_count,
        record: session_count > 3 && seconds > longest_before,
        achievements: fresh,
        achievements_unlocked,
        achievements_total,
        media,
        media_total,
    })
}

// ----- Milestones --------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Milestone {
    pub game: GameSummary,
    /// hours100 | completed | perfect
    pub kind: String,
    pub reached_at: String,
    pub achievements: i64,
}

/// More at once come from an import or a first sync, not from playing.
const TOO_MANY: usize = 3;

/// Notes newly reached milestones and returns those not celebrated yet.
pub fn milestones(db: &Database) -> CoreResult<Vec<Milestone>> {
    {
        let mut conn = db.conn()?;
        let tx = conn.transaction()?;
        let new: Vec<(i64, String, bool)> = {
            let mut stmt = tx.prepare(
                "WITH reached AS (
                   SELECT g.id AS game_id, 'hours100' AS kind FROM games g
                   WHERE MAX(
                     COALESCE((SELECT SUM(s.duration_seconds) FROM game_sessions s WHERE s.game_id = g.id), 0),
                     COALESCE((SELECT MAX(e.minutes) * 60 FROM external_playtime e WHERE e.game_id = g.id), 0)
                   ) >= 360000
                   UNION ALL
                   SELECT game_id, 'completed' FROM game_personal WHERE completion_status = 'completed'
                   UNION ALL
                   SELECT game_id, 'perfect' FROM achievements GROUP BY game_id HAVING SUM(unlocked = 0) = 0)
                 SELECT r.game_id, r.kind,
                   -- Just imported: reached long ago.
                   COALESCE(julianday('now') - julianday(g.created_at) < 1.0, 0) AND r.kind <> 'completed'
                 FROM reached r JOIN games g ON g.id = r.game_id
                 LEFT JOIN game_milestones m ON m.game_id = r.game_id AND m.kind = r.kind
                 WHERE m.game_id IS NULL",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        let silent = new.len() > TOO_MANY;
        for (id, kind, old) in &new {
            tx.execute(
                "INSERT OR IGNORE INTO game_milestones(game_id, kind, shown) VALUES (?1, ?2, ?3)",
                params![id, kind, silent || *old],
            )?;
        }
        tx.commit()?;
    }
    let open: Vec<(i64, String, String, i64)> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT game_id, kind, reached_at,
               (SELECT COUNT(*) FROM achievements a WHERE a.game_id = m.game_id AND a.unlocked = 1)
             FROM game_milestones m WHERE shown = 0 ORDER BY reached_at",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    open.into_iter()
        .map(|(id, kind, reached_at, achievements)| {
            Ok(Milestone {
                game: library::get_game(db, id)?.summary,
                kind,
                reached_at,
                achievements,
            })
        })
        .collect()
}

pub fn milestone_seen(db: &Database, game_id: i64, kind: &str) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE game_milestones SET shown = 1 WHERE game_id = ?1 AND kind = ?2",
        params![game_id, kind],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Database {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id, created_at) VALUES
                   (1, 'Hades', 'hades', 'steam', '2026-01-01T00:00:00.000Z'),
                   (2, 'Tunic', 'tunic', 'steam', '2026-01-01T00:00:00.000Z');
                 INSERT INTO game_sessions(id, game_id, started_at, ended_at, duration_seconds, status) VALUES
                   (1, 1, '2026-05-02T12:00:00.000Z', '2026-05-02T14:00:00.000Z', 7200, 'completed'),
                   (2, 1, '2026-05-03T12:00:00.000Z', '2026-05-03T13:00:00.000Z', 3600, 'completed'),
                   (3, 1, '2026-05-04T12:00:00.000Z', '2026-05-04T13:00:00.000Z', 3600, 'completed'),
                   (4, 1, '2026-05-05T12:00:00.000Z', '2026-05-05T15:00:00.000Z', 10800, 'completed');
                 INSERT INTO achievements(game_id, api_name, title, unlocked, unlocked_at, rarity_percent) VALUES
                   (1, 'a', 'Before', 1, '2026-05-02T13:00:00.000Z', 80.0),
                   (1, 'b', 'Common', 1, '2026-05-05T12:30:00.000Z', 40.0),
                   (1, 'c', 'Rare', 1, '2026-05-05T15:03:00.000Z', 2.0),
                   (1, 'd', 'Open', 0, NULL, 1.0);
                 INSERT INTO media(path, path_norm, kind, game_id, source, taken_at) VALUES
                   ('a.png', 'a.png', 'image', 1, 'scan', '2026-05-05T13:00:00.000Z'),
                   ('b.png', 'b.png', 'image', 2, 'scan', '2026-05-05T13:00:00.000Z'),
                   ('c.png', 'c.png', 'image', NULL, 'scan', '2026-05-05T14:00:00.000Z'),
                   ('d.png', 'd.png', 'image', 1, 'scan', '2026-05-04T13:00:00.000Z');",
            )
            .unwrap();
        db
    }

    #[test]
    fn summary_only_holds_this_session() {
        let db = db();
        let s = session_summary(&db, 4).unwrap();
        assert_eq!((s.seconds, s.session_count, s.record), (10_800, 4, true));
        let titles: Vec<&str> = s.achievements.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(titles, ["Rare", "Common"], "rarest first");
        assert_eq!((s.achievements_unlocked, s.achievements_total), (3, 4));
        assert_eq!(s.media_total, 2, "not the ones of another game or day");
        assert!(!session_summary(&db, 2).unwrap().record);
        assert!(session_summary(&db, 99).is_err());
    }

    #[test]
    fn milestones_come_once() {
        let db = db();
        assert!(milestones(&db).unwrap().is_empty());
        {
            let c = db.conn().unwrap();
            c.execute(
                "INSERT INTO external_playtime(game_id, source, minutes) VALUES (1, 'steam', 6000)",
                [],
            )
            .unwrap();
            c.execute("UPDATE achievements SET unlocked = 1", [])
                .unwrap();
        }
        let m = milestones(&db).unwrap();
        let mut kinds: Vec<&str> = m.iter().map(|m| m.kind.as_str()).collect();
        kinds.sort();
        assert_eq!(kinds, ["hours100", "perfect"]);
        milestone_seen(&db, 1, "hours100").unwrap();
        assert_eq!(
            milestones(&db).unwrap().len(),
            1,
            "waits until it was shown"
        );
        milestone_seen(&db, 1, "perfect").unwrap();
        assert!(milestones(&db).unwrap().is_empty());
    }

    #[test]
    fn imports_are_not_celebrated() {
        let db = db();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES (9, 'Old love', 'old', 'steam');
                 INSERT INTO external_playtime(game_id, source, minutes) VALUES (9, 'steam', 90000);",
            )
            .unwrap();
        assert!(milestones(&db).unwrap().is_empty());
    }
}
