//! StatisticsService: all numbers come straight from recorded sessions.
//!
//! Time ranges are local calendar days (`YYYY-MM-DD`, inclusive). Sessions
//! count for the day they started. Launcher playtime (Steam) has no daily
//! history, so it only appears in the all-time totals – never in charts.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsRange {
    /// First local day (inclusive). `None` = since the first session.
    #[serde(default)]
    pub from: Option<String>,
    /// Last local day (inclusive). `None` = today.
    #[serde(default)]
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub key: String,
    pub seconds: i64,
    pub sessions: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub key: String,
    pub seconds: i64,
    pub games: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TopGame {
    pub game_id: i64,
    pub title: String,
    pub platform_id: String,
    pub seconds: i64,
    pub sessions: i64,
    pub cover_path: Option<String>,
    pub banner_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastPlayed {
    pub game_id: i64,
    pub title: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryTotals {
    pub total_games: i64,
    pub installed_games: i64,
    pub total_sessions: i64,
    /// Recorded by GAMEVAULT.
    pub tracked_seconds: i64,
    /// Per game the larger of GAMEVAULT and launcher playtime, summed.
    pub effective_seconds: i64,
    /// Sum of launcher playtime (Steam).
    pub external_seconds: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub from: Option<String>,
    pub to: Option<String>,
    pub playtime_seconds: i64,
    pub session_count: i64,
    pub average_session_seconds: i64,
    pub longest_session_seconds: i64,
    pub games_played: i64,
    pub active_days: i64,
    pub most_played: Option<TopGame>,
    pub last_played: Option<LastPlayed>,
    pub library: LibraryTotals,
    pub daily: Vec<Bucket>,
    pub weekly: Vec<Bucket>,
    pub monthly: Vec<Bucket>,
    pub hours: Vec<Bucket>,
    pub platforms: Vec<Share>,
    pub genres: Vec<Share>,
    pub top_games: Vec<TopGame>,
}

fn valid_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && s.chars()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn bounds(range: &StatsRange) -> CoreResult<(String, String)> {
    let from = range.from.clone().unwrap_or_else(|| "0000-01-01".into());
    let to = range.to.clone().unwrap_or_else(|| "9999-12-31".into());
    if !valid_day(&from) || !valid_day(&to) {
        return Err(CoreError::validation("range", "invalid_date"));
    }
    if from > to {
        return Err(CoreError::validation("range", "from_after_to"));
    }
    Ok((from, to))
}

/// Sessions in range: `s` = game_sessions alias.
const IN_RANGE: &str = "s.duration_seconds IS NOT NULL AND s.duration_seconds > 0
    AND date(s.started_at, 'localtime') BETWEEN ?1 AND ?2";

fn buckets(db: &Database, key_expr: &str, from: &str, to: &str) -> CoreResult<Vec<Bucket>> {
    let conn = db.conn()?;
    let sql = format!(
        "SELECT {key_expr} AS k, SUM(s.duration_seconds), COUNT(*) FROM game_sessions s
         WHERE {IN_RANGE} GROUP BY k ORDER BY k"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![from, to], |r| {
        Ok(Bucket {
            key: r.get(0)?,
            seconds: r.get(1)?,
            sessions: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn top_games(db: &Database, from: &str, to: &str, limit: i64) -> CoreResult<Vec<TopGame>> {
    let conn = db.conn()?;
    let sql = format!(
        "SELECT g.id, g.title, g.platform_id, SUM(s.duration_seconds) AS t, COUNT(*),
           (SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind = 'cover' ORDER BY a.source = 'custom' DESC LIMIT 1),
           (SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind = 'banner' ORDER BY a.source = 'custom' DESC LIMIT 1)
         FROM game_sessions s JOIN games g ON g.id = s.game_id
         WHERE {IN_RANGE} GROUP BY g.id ORDER BY t DESC, g.sort_title LIMIT ?3"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![from, to, limit], |r| {
        Ok(TopGame {
            game_id: r.get(0)?,
            title: r.get(1)?,
            platform_id: r.get(2)?,
            seconds: r.get(3)?,
            sessions: r.get(4)?,
            cover_path: r.get(5)?,
            banner_path: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn library_totals(db: &Database) -> CoreResult<LibraryTotals> {
    let conn = db.conn()?;
    Ok(conn.query_row(
        "WITH per_game AS (
           SELECT g.id,
             COALESCE((SELECT SUM(s.duration_seconds) FROM game_sessions s
                       WHERE s.game_id = g.id AND s.duration_seconds IS NOT NULL), 0) AS tracked,
             COALESCE((SELECT MAX(e.minutes) * 60 FROM external_playtime e WHERE e.game_id = g.id), 0) AS ext,
             COALESCE((SELECT is_installed FROM installations i WHERE i.game_id = g.id), 0) AS inst
           FROM games g)
         SELECT COUNT(*), COALESCE(SUM(inst), 0), COALESCE(SUM(tracked), 0),
                COALESCE(SUM(MAX(tracked, ext)), 0), COALESCE(SUM(ext), 0),
                (SELECT COUNT(*) FROM game_sessions WHERE duration_seconds IS NOT NULL)
         FROM per_game",
        [],
        |r| {
            Ok(LibraryTotals {
                total_games: r.get(0)?,
                installed_games: r.get(1)?,
                tracked_seconds: r.get(2)?,
                effective_seconds: r.get(3)?,
                external_seconds: r.get(4)?,
                total_sessions: r.get(5)?,
            })
        },
    )?)
}

fn shares(db: &Database, sql: &str, from: &str, to: &str) -> CoreResult<Vec<Share>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![from, to], |r| {
        Ok(Share {
            key: r.get(0)?,
            seconds: r.get(1)?,
            games: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn dashboard(db: &Database, range: &StatsRange) -> CoreResult<Dashboard> {
    let (from, to) = bounds(range)?;
    let (playtime, count, longest, games, days): (i64, i64, i64, i64, i64) = db.conn()?.query_row(
        &format!(
            "SELECT COALESCE(SUM(s.duration_seconds), 0), COUNT(*), COALESCE(MAX(s.duration_seconds), 0),
                    COUNT(DISTINCT s.game_id), COUNT(DISTINCT date(s.started_at, 'localtime'))
             FROM game_sessions s WHERE {IN_RANGE}"
        ),
        params![from, to],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let last_played = db
        .conn()?
        .query_row(
            &format!(
                "SELECT g.id, g.title, s.started_at FROM game_sessions s JOIN games g ON g.id = s.game_id
                 WHERE {IN_RANGE} ORDER BY s.started_at DESC LIMIT 1"
            ),
            params![from, to],
            |r| Ok(LastPlayed { game_id: r.get(0)?, title: r.get(1)?, at: r.get(2)? }),
        )
        .optional()?;
    let top = top_games(db, &from, &to, 10)?;
    Ok(Dashboard {
        from: range.from.clone(),
        to: range.to.clone(),
        playtime_seconds: playtime,
        session_count: count,
        average_session_seconds: if count > 0 { playtime / count } else { 0 },
        longest_session_seconds: longest,
        games_played: games,
        active_days: days,
        most_played: top.first().cloned(),
        last_played,
        library: library_totals(db)?,
        daily: buckets(db, "date(s.started_at, 'localtime')", &from, &to)?,
        weekly: buckets(
            db,
            "date(s.started_at, 'localtime', 'weekday 0', '-6 days')",
            &from,
            &to,
        )?,
        monthly: buckets(
            db,
            "strftime('%Y-%m', s.started_at, 'localtime')",
            &from,
            &to,
        )?,
        hours: buckets(db, "strftime('%H', s.started_at, 'localtime')", &from, &to)?,
        platforms: shares(
            db,
            &format!(
                "SELECT g.platform_id, SUM(s.duration_seconds) AS t, COUNT(DISTINCT g.id)
                 FROM game_sessions s JOIN games g ON g.id = s.game_id
                 WHERE {IN_RANGE} GROUP BY g.platform_id ORDER BY t DESC"
            ),
            &from,
            &to,
        )?,
        genres: shares(
            db,
            &format!(
                "SELECT ge.name, SUM(s.duration_seconds) AS t, COUNT(DISTINCT s.game_id)
                 FROM game_sessions s JOIN game_genres gg ON gg.game_id = s.game_id
                 JOIN genres ge ON ge.id = gg.genre_id
                 WHERE {IN_RANGE} GROUP BY ge.id ORDER BY t DESC LIMIT 12"
            ),
            &from,
            &to,
        )?,
        top_games: top,
    })
}

/// Seconds played per local day – for the activity calendar.
pub fn calendar(db: &Database, range: &StatsRange) -> CoreResult<Vec<Bucket>> {
    let (from, to) = bounds(range)?;
    buckets(db, "date(s.started_at, 'localtime')", &from, &to)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: i64,
    pub game_id: i64,
    pub title: String,
    pub platform_id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_seconds: Option<i64>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionPage {
    pub rows: Vec<SessionRow>,
    pub total: i64,
}

/// Session history across all games (newest first), optionally for one game.
pub fn sessions(
    db: &Database,
    range: &StatsRange,
    game_id: Option<i64>,
    limit: i64,
    offset: i64,
) -> CoreResult<SessionPage> {
    let (from, to) = bounds(range)?;
    let conn = db.conn()?;
    let filter =
        "date(s.started_at, 'localtime') BETWEEN ?1 AND ?2 AND (?3 IS NULL OR s.game_id = ?3)";
    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM game_sessions s WHERE {filter}"),
        params![from, to, game_id],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(&format!(
        "SELECT s.id, s.game_id, g.title, g.platform_id, s.started_at, s.ended_at, s.duration_seconds, s.status
         FROM game_sessions s JOIN games g ON g.id = s.game_id
         WHERE {filter} ORDER BY s.started_at DESC, s.id DESC LIMIT ?4 OFFSET ?5"
    ))?;
    let rows = stmt.query_map(
        params![from, to, game_id, limit.clamp(1, 500), offset.max(0)],
        |r| {
            Ok(SessionRow {
                id: r.get(0)?,
                game_id: r.get(1)?,
                title: r.get(2)?,
                platform_id: r.get(3)?,
                started_at: r.get(4)?,
                ended_at: r.get(5)?,
                duration_seconds: r.get(6)?,
                status: r.get(7)?,
            })
        },
    )?;
    Ok(SessionPage {
        rows: rows.collect::<Result<_, _>>()?,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(db: &Database) {
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES
                   (1, 'Hades', 'hades', 'manual'), (2, 'Celeste', 'celeste', 'steam'), (3, 'Unplayed', 'unplayed', 'epic');
                 INSERT INTO installations(game_id, is_installed) VALUES (1, 1), (2, 0), (3, 1);
                 INSERT INTO genres(id, name) VALUES (1, 'Roguelike'), (2, 'Platformer');
                 INSERT INTO game_genres VALUES (1, 1), (2, 2);
                 INSERT INTO game_sessions(game_id, started_at, ended_at, duration_seconds, status) VALUES
                   (1, '2026-11-02T10:00:00.000Z', '2026-11-02T11:00:00.000Z', 3600, 'completed'),
                   (1, '2026-11-03T20:00:00.000Z', '2026-11-03T20:30:00.000Z', 1800, 'completed'),
                   (2, '2026-11-03T21:00:00.000Z', '2026-11-03T23:00:00.000Z', 7200, 'completed'),
                   (2, '2026-12-01T09:00:00.000Z', NULL, NULL, 'running');
                 INSERT INTO external_playtime(game_id, source, minutes) VALUES (2, 'steam', 600);",
            )
            .unwrap();
    }

    #[test]
    fn dashboard_uses_real_sessions() {
        let db = Database::open_in_memory().unwrap();
        seed(&db);
        let d = dashboard(&db, &StatsRange::default()).unwrap();
        assert_eq!(d.playtime_seconds, 12_600);
        assert_eq!(d.session_count, 3, "running sessions are not counted");
        assert_eq!(d.average_session_seconds, 4200);
        assert_eq!(d.longest_session_seconds, 7200);
        assert_eq!((d.games_played, d.active_days), (2, 2));
        assert_eq!(d.most_played.as_ref().unwrap().title, "Celeste");
        assert_eq!(d.last_played.as_ref().unwrap().title, "Celeste");
        assert_eq!(d.daily.len(), 2);
        assert_eq!(
            d.daily[1],
            Bucket {
                key: "2026-11-03".into(),
                seconds: 9000,
                sessions: 2
            }
        );
        assert_eq!(
            d.weekly.len(),
            1,
            "Mon 2 Nov and Tue 3 Nov are the same week"
        );
        assert_eq!(d.weekly[0].key, "2026-11-02");
        assert_eq!(d.monthly[0].key, "2026-11");
        assert_eq!(d.platforms[0].key, "steam");
        assert_eq!(d.genres.len(), 2);
        assert_eq!(d.library.total_games, 3);
        assert_eq!(d.library.installed_games, 2);
        assert_eq!(d.library.tracked_seconds, 12_600);
        assert_eq!(d.library.external_seconds, 36_000);
        assert_eq!(d.library.effective_seconds, 5400 + 36_000);
    }

    #[test]
    fn ranges_filter_by_local_day() {
        let db = Database::open_in_memory().unwrap();
        seed(&db);
        let r = StatsRange {
            from: Some("2026-11-03".into()),
            to: Some("2026-11-03".into()),
        };
        let d = dashboard(&db, &r).unwrap();
        assert_eq!(d.session_count, 2);
        let empty = dashboard(
            &db,
            &StatsRange {
                from: Some("2027-01-01".into()),
                to: None,
            },
        )
        .unwrap();
        assert_eq!((empty.playtime_seconds, empty.most_played), (0, None));
        assert!(empty.daily.is_empty());
        assert!(dashboard(
            &db,
            &StatsRange {
                from: Some("2026-13".into()),
                to: None
            }
        )
        .is_err());
        assert!(dashboard(
            &db,
            &StatsRange {
                from: Some("2026-12-02".into()),
                to: Some("2026-12-01".into())
            }
        )
        .is_err());
        assert_eq!(calendar(&db, &StatsRange::default()).unwrap().len(), 2);
    }

    #[test]
    fn session_history_pages() {
        let db = Database::open_in_memory().unwrap();
        seed(&db);
        let p = sessions(&db, &StatsRange::default(), None, 2, 0).unwrap();
        assert_eq!(p.total, 4);
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.rows[0].status, "running");
        let hades = sessions(&db, &StatsRange::default(), Some(1), 50, 0).unwrap();
        assert_eq!(hades.total, 2);
        assert!(hades.rows.iter().all(|r| r.title == "Hades"));
    }
}
