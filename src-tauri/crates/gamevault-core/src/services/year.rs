//! Year in review ("Jahresrückblick"): the year's play sessions, achievements and records.
//!
//! Only counts what GAMEVAULT recorded itself. Steam's total play time has no dates, so it
//! is never mixed in – `tracked_since` tells the reader from when on the numbers count.

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::services::stats::{Bucket, Share, TopGame};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LongestSession {
    pub game_id: i64,
    pub title: String,
    pub seconds: i64,
    pub started_at: String,
    pub cover_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RareAchievement {
    pub title: String,
    pub game_title: String,
    pub percent: f64,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YearReview {
    pub year: i64,
    /// Years with recorded sessions or achievements (newest first).
    pub years: Vec<i64>,
    /// First local day GAMEVAULT recorded anything.
    pub tracked_since: Option<String>,
    pub seconds: i64,
    pub sessions: i64,
    pub games_played: i64,
    pub active_days: i64,
    pub longest: Option<LongestSession>,
    pub top_games: Vec<TopGame>,
    /// Always twelve entries, `01` … `12`.
    pub months: Vec<Bucket>,
    pub busiest_day: Option<Bucket>,
    /// Most days in a row with at least one session.
    pub streak_days: i64,
    /// `00` … `23`, the hour with the most play time.
    pub favorite_hour: Option<i64>,
    /// 0 = Sunday … 6 = Saturday.
    pub favorite_weekday: Option<i64>,
    pub top_genre: Option<Share>,
    pub top_platform: Option<Share>,
    pub achievements: i64,
    /// Games whose last achievement was unlocked this year.
    pub perfect_games: i64,
    pub rarest: Option<RareAchievement>,
    /// Games played this year that are marked as completed.
    pub completed_games: i64,
    pub screenshots: i64,
}

const IN_YEAR: &str = "s.duration_seconds IS NOT NULL AND s.duration_seconds > 0
    AND strftime('%Y', s.started_at, 'localtime') = ?1";

const COVER: &str = "(SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind = 'cover'
    ORDER BY a.source = 'custom' DESC LIMIT 1)";
const BANNER: &str =
    "(SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind = 'banner'
    ORDER BY a.source = 'custom' DESC LIMIT 1)";

/// Days since 0000-03-01, good enough to compare neighbouring days.
fn day_number(day: &str) -> Option<i64> {
    let mut p = day.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1)
}

fn longest_streak(days: &[String]) -> i64 {
    let (mut best, mut run, mut last) = (0, 0, None);
    for n in days.iter().filter_map(|d| day_number(d)) {
        run = if last == Some(n - 1) { run + 1 } else { 1 };
        last = Some(n);
        best = best.max(run);
    }
    best
}

pub fn review(db: &Database, year: i64) -> CoreResult<YearReview> {
    if !(2000..=2200).contains(&year) {
        return Err(CoreError::validation("year", "out_of_range"));
    }
    let y = year.to_string();
    let conn = db.conn()?;

    let years: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT CAST(strftime('%Y', at, 'localtime') AS INTEGER) AS y FROM (
               SELECT started_at AS at FROM game_sessions WHERE duration_seconds > 0
               UNION ALL SELECT unlocked_at FROM achievements WHERE unlocked = 1 AND unlocked_at IS NOT NULL)
             WHERE y BETWEEN 2000 AND 2200 ORDER BY y DESC",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let tracked_since: Option<String> = conn.query_row(
        "SELECT MIN(date(started_at, 'localtime')) FROM game_sessions WHERE duration_seconds > 0",
        [],
        |r| r.get(0),
    )?;
    let (seconds, sessions, games_played): (i64, i64, i64) = conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(s.duration_seconds), 0), COUNT(*), COUNT(DISTINCT s.game_id)
             FROM game_sessions s WHERE {IN_YEAR}"
        ),
        [&y],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let buckets = |key: &str| -> CoreResult<Vec<Bucket>> {
        let mut stmt = conn.prepare(&format!(
            "SELECT {key} AS k, SUM(s.duration_seconds), COUNT(*) FROM game_sessions s
             WHERE {IN_YEAR} GROUP BY k ORDER BY k"
        ))?;
        let rows = stmt.query_map([&y], |r| {
            Ok(Bucket {
                key: r.get(0)?,
                seconds: r.get(1)?,
                sessions: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    };
    let most = |list: &[Bucket]| list.iter().max_by_key(|b| b.seconds).cloned();
    let days = buckets("date(s.started_at, 'localtime')")?;
    let by_month = buckets("strftime('%m', s.started_at, 'localtime')")?;
    let months = (1..=12)
        .map(|m| {
            let key = format!("{m:02}");
            by_month
                .iter()
                .find(|b| b.key == key)
                .cloned()
                .unwrap_or(Bucket {
                    key,
                    seconds: 0,
                    sessions: 0,
                })
        })
        .collect();
    let number = |b: Option<Bucket>| b.and_then(|b| b.key.parse::<i64>().ok());
    let favorite_hour = number(most(&buckets("strftime('%H', s.started_at, 'localtime')")?));
    let favorite_weekday = number(most(&buckets("strftime('%w', s.started_at, 'localtime')")?));

    let longest = conn
        .query_row(
            &format!(
                "SELECT g.id, g.title, s.duration_seconds, s.started_at, COALESCE({COVER}, {BANNER})
                 FROM game_sessions s JOIN games g ON g.id = s.game_id
                 WHERE {IN_YEAR} ORDER BY s.duration_seconds DESC LIMIT 1"
            ),
            [&y],
            |r| {
                Ok(LongestSession {
                    game_id: r.get(0)?,
                    title: r.get(1)?,
                    seconds: r.get(2)?,
                    started_at: r.get(3)?,
                    cover_path: r.get(4)?,
                })
            },
        )
        .optional()?;
    let top_games = {
        let mut stmt = conn.prepare(&format!(
            "SELECT g.id, g.title, g.platform_id, SUM(s.duration_seconds) AS t, COUNT(*), {COVER}, {BANNER}
             FROM game_sessions s JOIN games g ON g.id = s.game_id
             WHERE {IN_YEAR} GROUP BY g.id ORDER BY t DESC, g.sort_title LIMIT 5"
        ))?;
        let rows = stmt.query_map([&y], |r| {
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
        rows.collect::<Result<_, _>>()?
    };
    let share = |sql: String| -> CoreResult<Option<Share>> {
        Ok(conn
            .query_row(&sql, [&y], |r| {
                Ok(Share {
                    key: r.get(0)?,
                    seconds: r.get(1)?,
                    games: r.get(2)?,
                })
            })
            .optional()?)
    };
    let top_genre = share(format!(
        "SELECT ge.name, SUM(s.duration_seconds) AS t, COUNT(DISTINCT s.game_id)
         FROM game_sessions s JOIN game_genres gg ON gg.game_id = s.game_id
         JOIN genres ge ON ge.id = gg.genre_id
         WHERE {IN_YEAR} GROUP BY ge.id ORDER BY t DESC LIMIT 1"
    ))?;
    let top_platform = share(format!(
        "SELECT g.platform_id, SUM(s.duration_seconds) AS t, COUNT(DISTINCT g.id)
         FROM game_sessions s JOIN games g ON g.id = s.game_id
         WHERE {IN_YEAR} GROUP BY g.platform_id ORDER BY t DESC LIMIT 1"
    ))?;
    let achievements: i64 = conn.query_row(
        "SELECT COUNT(*) FROM achievements WHERE unlocked = 1
           AND strftime('%Y', unlocked_at, 'localtime') = ?1",
        [&y],
        |r| r.get(0),
    )?;
    let perfect_games: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (
           SELECT game_id FROM achievements GROUP BY game_id
           HAVING SUM(unlocked = 0) = 0 AND strftime('%Y', MAX(unlocked_at), 'localtime') = ?1)",
        [&y],
        |r| r.get(0),
    )?;
    let rarest = conn
        .query_row(
            "SELECT a.title, g.title, a.rarity_percent, a.icon_url
             FROM achievements a JOIN games g ON g.id = a.game_id
             WHERE a.unlocked = 1 AND a.rarity_percent > 0
               AND strftime('%Y', a.unlocked_at, 'localtime') = ?1
             ORDER BY a.rarity_percent LIMIT 1",
            [&y],
            |r| {
                Ok(RareAchievement {
                    title: r.get(0)?,
                    game_title: r.get(1)?,
                    percent: r.get(2)?,
                    icon_url: r.get(3)?,
                })
            },
        )
        .optional()?;
    let completed_games: i64 = conn.query_row(
        &format!(
            "SELECT COUNT(DISTINCT s.game_id) FROM game_sessions s
             JOIN game_personal p ON p.game_id = s.game_id AND p.completion_status = 'completed'
             WHERE {IN_YEAR}"
        ),
        [&y],
        |r| r.get(0),
    )?;
    let screenshots: i64 = conn.query_row(
        "SELECT COUNT(*) FROM media WHERE missing = 0 AND kind = 'image'
           AND strftime('%Y', taken_at, 'localtime') = ?1",
        params![y],
        |r| r.get(0),
    )?;
    let names: Vec<String> = days.iter().map(|d| d.key.clone()).collect();
    Ok(YearReview {
        year,
        years,
        tracked_since,
        seconds,
        sessions,
        games_played,
        active_days: days.len() as i64,
        longest,
        top_games,
        months,
        busiest_day: most(&days),
        streak_days: longest_streak(&names),
        favorite_hour,
        favorite_weekday,
        top_genre,
        top_platform,
        achievements,
        perfect_games,
        rarest,
        completed_games,
        screenshots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaks_cross_months_and_leap_days() {
        let d = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(longest_streak(&d(&[])), 0);
        assert_eq!(longest_streak(&d(&["2026-03-05"])), 1);
        assert_eq!(
            longest_streak(&d(&[
                "2026-01-30",
                "2026-01-31",
                "2026-02-01",
                "2026-02-03"
            ])),
            3
        );
        assert_eq!(
            longest_streak(&d(&["2028-02-28", "2028-02-29", "2028-03-01"])),
            3
        );
        assert_eq!(longest_streak(&d(&["2026-02-28", "2026-03-01"])), 2);
    }

    #[test]
    fn counts_only_the_chosen_year() {
        let db = Database::open_in_memory().unwrap();
        {
            let c = db.conn().unwrap();
            c.execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES
                   (1, 'Hades', 'hades', 'steam'), (2, 'Tunic', 'tunic', 'gog');
                 INSERT INTO game_personal(game_id, completion_status) VALUES (2, 'completed');
                 INSERT INTO game_sessions(game_id, started_at, ended_at, duration_seconds, status) VALUES
                   (1, '2026-05-02T12:00:00.000Z', '2026-05-02T14:00:00.000Z', 7200, 'completed'),
                   (1, '2026-05-03T12:00:00.000Z', '2026-05-03T13:00:00.000Z', 3600, 'completed'),
                   (2, '2026-11-20T12:00:00.000Z', '2026-11-20T17:00:00.000Z', 18000, 'completed'),
                   (2, '2025-11-20T12:00:00.000Z', '2025-11-20T21:00:00.000Z', 32400, 'completed'),
                   (2, '2026-11-21T12:00:00.000Z', NULL, NULL, 'running');
                 INSERT INTO achievements(game_id, api_name, title, unlocked, unlocked_at, rarity_percent) VALUES
                   (1, 'a', 'First', 1, '2026-05-02T13:00:00.000Z', 80.0),
                   (1, 'b', 'Rare', 1, '2026-05-03T12:30:00.000Z', 1.4),
                   (2, 'c', 'Old', 1, '2025-11-20T13:00:00.000Z', 0.2);",
            )
            .unwrap();
        }
        let r = review(&db, 2026).unwrap();
        assert_eq!(r.years, [2026, 2025]);
        assert_eq!((r.seconds, r.sessions, r.games_played), (28_800, 3, 2));
        assert_eq!(r.active_days, 3);
        assert_eq!(r.streak_days, 2);
        assert_eq!(r.top_games[0].title, "Tunic");
        assert_eq!(r.longest.as_ref().unwrap().seconds, 18_000);
        assert_eq!(r.months.len(), 12);
        assert_eq!(r.months[4].seconds, 10_800);
        assert_eq!(r.busiest_day.as_ref().unwrap().key, "2026-11-20");
        assert_eq!((r.achievements, r.perfect_games), (2, 1));
        assert_eq!(r.rarest.as_ref().unwrap().title, "Rare");
        assert_eq!(r.completed_games, 1);
        assert_eq!(r.tracked_since.as_deref(), Some("2025-11-20"));

        let empty = review(&db, 2024).unwrap();
        assert_eq!(empty.seconds, 0);
        assert!(empty.longest.is_none() && empty.busiest_day.is_none());
        assert!(review(&db, 1).is_err());
    }
}
