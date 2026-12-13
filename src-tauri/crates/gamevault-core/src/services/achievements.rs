//! AchievementService: official platform achievements (read-only copies).
//!
//! Currently Steam is the only platform that offers achievements through a
//! permitted API (with the user's own key). Other platforms are reported as
//! "not available" – GAMEVAULT never pretends to know them.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::db::Database;
use crate::error::CoreResult;
use crate::http::Http;
use crate::integrations::steam::OwnedGame;
use crate::integrations::steam_web::{self, WebAchievement, WebError};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Achievement {
    pub id: i64,
    pub game_id: i64,
    pub api_name: String,
    pub title: String,
    pub description: Option<String>,
    pub icon_url: Option<String>,
    pub icon_locked_url: Option<String>,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlocked_at: Option<String>,
    pub rarity_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecentAchievement {
    #[serde(flatten)]
    pub achievement: Achievement,
    pub game_title: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameProgress {
    pub game_id: i64,
    pub title: String,
    pub platform_id: String,
    pub unlocked: i64,
    pub total: i64,
    pub last_unlocked_at: Option<String>,
    pub cover_path: Option<String>,
    pub banner_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub unlocked: i64,
    pub total: i64,
    pub games_with_achievements: i64,
    pub perfect_games: i64,
    pub recent: Vec<RecentAchievement>,
    pub games: Vec<GameProgress>,
    pub last_sync_at: Option<String>,
}

const COLUMNS: &str =
    "a.id, a.game_id, a.api_name, a.title, a.description, a.icon_url, a.icon_locked_url,
    a.hidden, a.unlocked, a.unlocked_at, a.rarity_percent";

fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Achievement> {
    Ok(Achievement {
        id: r.get(0)?,
        game_id: r.get(1)?,
        api_name: r.get(2)?,
        title: r.get(3)?,
        description: r.get(4)?,
        icon_url: r.get(5)?,
        icon_locked_url: r.get(6)?,
        hidden: r.get::<_, i64>(7)? == 1,
        unlocked: r.get::<_, i64>(8)? == 1,
        unlocked_at: r.get(9)?,
        rarity_percent: r.get(10)?,
    })
}

/// Replaces the stored achievements of a game with a fresh list from the platform.
pub fn store(conn: &mut Connection, game_id: i64, list: &[WebAchievement]) -> CoreResult<usize> {
    let tx = conn.transaction()?;
    let before: i64 = tx.query_row(
        "SELECT COUNT(*) FROM achievements WHERE game_id = ?1 AND unlocked = 1",
        [game_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "CREATE TEMP TABLE IF NOT EXISTS keep_ach(name TEXT PRIMARY KEY)",
        [],
    )?;
    tx.execute("DELETE FROM keep_ach", [])?;
    for a in list {
        tx.execute(
            "INSERT OR IGNORE INTO keep_ach(name) VALUES (?1)",
            [&a.api_name],
        )?;
        tx.execute(
            "INSERT INTO achievements(game_id, api_name, title, description, icon_url, icon_locked_url,
                                      hidden, unlocked, unlocked_at, rarity_percent)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                     CASE WHEN ?9 IS NULL THEN NULL ELSE strftime('%Y-%m-%dT%H:%M:%fZ', ?9, 'unixepoch') END, ?10)
             ON CONFLICT(game_id, api_name) DO UPDATE SET title = excluded.title,
               description = excluded.description, icon_url = excluded.icon_url,
               icon_locked_url = excluded.icon_locked_url, hidden = excluded.hidden,
               unlocked = excluded.unlocked, unlocked_at = excluded.unlocked_at,
               rarity_percent = COALESCE(excluded.rarity_percent, rarity_percent),
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                game_id,
                a.api_name,
                a.title,
                a.description,
                a.icon_url,
                a.icon_locked_url,
                a.hidden as i64,
                a.unlocked as i64,
                a.unlocked_at,
                a.rarity_percent
            ],
        )?;
    }
    tx.execute(
        "DELETE FROM achievements WHERE game_id = ?1 AND api_name NOT IN (SELECT name FROM keep_ach)",
        [game_id],
    )?;
    let after: i64 = tx.query_row(
        "SELECT COUNT(*) FROM achievements WHERE game_id = ?1 AND unlocked = 1",
        [game_id],
        |r| r.get(0),
    )?;
    record(&tx, game_id, true)?;
    tx.commit()?;
    Ok((after - before).max(0) as usize)
}

fn record(conn: &Connection, game_id: i64, ok: bool) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO provider_fetches(game_id, what, ok) VALUES (?1, 'achievements', ?2)
         ON CONFLICT(game_id, what) DO UPDATE SET ok = excluded.ok,
           attempted_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![game_id, ok as i64],
    )?;
    Ok(())
}

pub fn for_game(db: &Database, game_id: i64) -> CoreResult<Vec<Achievement>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM achievements a WHERE a.game_id = ?1
         ORDER BY a.unlocked DESC, a.unlocked_at DESC, a.rarity_percent DESC, a.title"
    ))?;
    let rows = stmt.query_map([game_id], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn overview(db: &Database) -> CoreResult<Overview> {
    let conn = db.conn()?;
    let (unlocked, total): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(unlocked), 0), COUNT(*) FROM achievements",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let recent = {
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS}, g.title FROM achievements a JOIN games g ON g.id = a.game_id
             WHERE a.unlocked = 1 AND a.unlocked_at IS NOT NULL ORDER BY a.unlocked_at DESC LIMIT 12"
        ))?;
        let rows = stmt.query_map([], |r| {
            Ok(RecentAchievement {
                achievement: from_row(r)?,
                game_title: r.get(11)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    let games = {
        let mut stmt = conn.prepare(
            "SELECT g.id, g.title, g.platform_id, SUM(a.unlocked), COUNT(*), MAX(a.unlocked_at),
               (SELECT x.file_path FROM artwork x WHERE x.game_id = g.id AND x.kind = 'cover' ORDER BY x.source = 'custom' DESC LIMIT 1),
               (SELECT x.file_path FROM artwork x WHERE x.game_id = g.id AND x.kind = 'banner' ORDER BY x.source = 'custom' DESC LIMIT 1)
             FROM achievements a JOIN games g ON g.id = a.game_id
             GROUP BY g.id
             ORDER BY CAST(SUM(a.unlocked) AS REAL) / COUNT(*) DESC, SUM(a.unlocked) DESC, g.sort_title",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(GameProgress {
                game_id: r.get(0)?,
                title: r.get(1)?,
                platform_id: r.get(2)?,
                unlocked: r.get(3)?,
                total: r.get(4)?,
                last_unlocked_at: r.get(5)?,
                cover_path: r.get(6)?,
                banner_path: r.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    let last_sync_at: Option<String> = conn.query_row(
        "SELECT MAX(attempted_at) FROM provider_fetches WHERE what = 'achievements'",
        [],
        |r| r.get(0),
    )?;
    Ok(Overview {
        unlocked,
        total,
        games_with_achievements: games.len() as i64,
        perfect_games: games
            .iter()
            .filter(|g| g.total > 0 && g.unlocked == g.total)
            .count() as i64,
        recent,
        games,
        last_sync_at,
    })
}

/// Steam games due for a sync: played games once a day, the rest once a week.
/// Played games come first.
pub fn sync_pending(db: &Database, game_id: Option<i64>) -> CoreResult<Vec<(i64, String)>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "WITH played AS (
           SELECT g.id,
             (EXISTS (SELECT 1 FROM game_sessions s WHERE s.game_id = g.id)
              OR EXISTS (SELECT 1 FROM external_playtime e WHERE e.game_id = g.id AND e.minutes > 0)) AS played,
             (SELECT MAX(x) FROM (
                SELECT MAX(s.started_at) AS x FROM game_sessions s WHERE s.game_id = g.id
                UNION ALL SELECT MAX(e.last_played_at) FROM external_playtime e WHERE e.game_id = g.id)) AS last
           FROM games g WHERE g.platform_id = 'steam' AND g.platform_game_id IS NOT NULL)
         SELECT g.id, g.platform_game_id FROM games g
         JOIN played p ON p.id = g.id
         LEFT JOIN provider_fetches f ON f.game_id = g.id AND f.what = 'achievements'
         WHERE (?1 IS NOT NULL AND g.id = ?1)
            OR (?1 IS NULL AND (f.attempted_at IS NULL
                OR f.attempted_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now',
                     CASE WHEN p.played THEN '-1 day' ELSE '-7 days' END)))
         ORDER BY p.played DESC, p.last DESC, g.sort_title",
    )?;
    let rows = stmt.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissingGame {
    pub app_id: String,
    pub name: String,
    pub playtime_minutes: Option<i64>,
}

/// Comparison of the Steam account with GAMEVAULT: why numbers can differ.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    /// Owned games with Steam achievements/stats.
    pub owned_with_stats: usize,
    /// … of which are in the library.
    pub in_library: usize,
    /// Owned games with achievements that are not in the library (played first).
    pub missing: Vec<MissingGame>,
    /// Library games whose last sync failed.
    pub failed: Vec<String>,
    /// Library games never synced yet.
    pub never_synced: usize,
}

pub fn coverage(
    db: &Database,
    owned: &[OwnedGame],
    stats: &HashSet<String>,
) -> CoreResult<Coverage> {
    let conn = db.conn()?;
    let lib: HashSet<String> = {
        let mut st = conn.prepare("SELECT platform_game_id FROM games WHERE platform_id = 'steam' AND platform_game_id IS NOT NULL")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let with_stats: Vec<&OwnedGame> = owned.iter().filter(|g| stats.contains(&g.app_id)).collect();
    let mut missing: Vec<MissingGame> = with_stats
        .iter()
        .filter(|g| !lib.contains(&g.app_id))
        .map(|g| MissingGame {
            app_id: g.app_id.clone(),
            name: g.name.clone(),
            playtime_minutes: g.playtime_minutes,
        })
        .collect();
    missing.sort_by(|a, b| {
        b.playtime_minutes
            .unwrap_or(0)
            .cmp(&a.playtime_minutes.unwrap_or(0))
            .then(a.name.cmp(&b.name))
    });
    let failed: Vec<String> = {
        let mut st = conn.prepare(
            "SELECT g.title FROM provider_fetches f JOIN games g ON g.id = f.game_id
             WHERE f.what = 'achievements' AND f.ok = 0 ORDER BY g.sort_title LIMIT 50",
        )?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let never_synced: i64 = conn.query_row(
        "SELECT COUNT(*) FROM games g WHERE g.platform_id = 'steam' AND g.platform_game_id IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM provider_fetches f WHERE f.game_id = g.id AND f.what = 'achievements')",
        [],
        |r| r.get(0),
    )?;
    Ok(Coverage {
        owned_with_stats: with_stats.len(),
        in_library: with_stats.len() - missing.len(),
        missing,
        failed,
        never_synced: never_synced as usize,
    })
}

/// Forgets when games were last synced, so the next sync loads everything again.
pub fn reset_sync(db: &Database, game_id: Option<i64>) -> CoreResult<usize> {
    Ok(db.conn()?.execute(
        "DELETE FROM provider_fetches WHERE what = 'achievements' AND (?1 IS NULL OR game_id = ?1)",
        [game_id],
    )?)
}

// ----- Steam level & badges ----------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BadgeRow {
    pub badge_id: i64,
    pub app_id: Option<String>,
    pub game_id: Option<i64>,
    pub game_title: Option<String>,
    pub level: i64,
    pub xp: i64,
    pub completed_at: Option<String>,
    pub foil: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SteamProfile {
    pub level: i64,
    pub xp: i64,
    pub xp_to_next: i64,
    pub xp_current_level: i64,
    pub badges: Vec<BadgeRow>,
    pub updated_at: String,
}

pub fn store_badges(db: &Database, b: &steam_web::WebBadges) -> CoreResult<()> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO steam_profile(id, level, xp, xp_to_next, xp_current_level) VALUES (1, ?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET level = excluded.level, xp = excluded.xp,
           xp_to_next = excluded.xp_to_next, xp_current_level = excluded.xp_current_level,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![b.level, b.xp, b.xp_to_next, b.xp_current_level],
    )?;
    tx.execute("DELETE FROM steam_badges", [])?;
    for x in &b.badges {
        tx.execute(
            "INSERT OR REPLACE INTO steam_badges(badge_id, app_id, level, xp, completed_at, foil)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                x.badge_id,
                x.app_id.clone().unwrap_or_default(),
                x.level,
                x.xp,
                x.completed_at.map(crate::services::media::unix_to_iso),
                x.foil as i64
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn steam_profile(db: &Database) -> CoreResult<Option<SteamProfile>> {
    let conn = db.conn()?;
    let head: Option<(i64, i64, i64, i64, String)> = conn
        .query_row(
            "SELECT level, xp, xp_to_next, xp_current_level, updated_at FROM steam_profile WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((level, xp, xp_to_next, xp_current_level, updated_at)) = head else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT b.badge_id, NULLIF(b.app_id, ''), g.id, g.title, b.level, b.xp, b.completed_at, b.foil
         FROM steam_badges b
         LEFT JOIN games g ON g.platform_id = 'steam' AND g.platform_game_id = b.app_id AND b.app_id <> ''
         ORDER BY b.completed_at DESC, b.xp DESC",
    )?;
    let badges = stmt
        .query_map([], |r| {
            Ok(BadgeRow {
                badge_id: r.get(0)?,
                app_id: r.get(1)?,
                game_id: r.get(2)?,
                game_title: r.get(3)?,
                level: r.get(4)?,
                xp: r.get(5)?,
                completed_at: r.get(6)?,
                foil: r.get::<_, i64>(7)? == 1,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Some(SteamProfile {
        level,
        xp,
        xp_to_next,
        xp_current_level,
        badges,
        updated_at,
    }))
}

/// Steam badges of one game (trading-card badge levels 1–5 and the foil badge).
///
/// Steam keeps badges only on its servers – there are no local files with badge data –
/// so the source is the Steam Web API sync (needs the user's own key).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameBadges {
    /// Only Steam games can have badges.
    pub is_steam: bool,
    pub app_id: Option<String>,
    /// Has the profile ever been synced? (Without a sync nothing can be said.)
    pub synced: bool,
    pub synced_at: Option<String>,
    pub badges: Vec<BadgeRow>,
}

pub fn game_badges(db: &Database, game_id: i64) -> CoreResult<GameBadges> {
    let conn = db.conn()?;
    let app_id: Option<String> = conn
        .query_row(
            "SELECT platform_game_id FROM games WHERE id = ?1 AND platform_id = 'steam'",
            [game_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let synced_at: Option<String> = conn
        .query_row(
            "SELECT updated_at FROM steam_profile WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let mut badges = Vec::new();
    if let Some(app) = &app_id {
        let mut stmt = conn.prepare(
            "SELECT badge_id, app_id, level, xp, completed_at, foil FROM steam_badges
             WHERE app_id = ?1 ORDER BY foil, level DESC",
        )?;
        badges = stmt
            .query_map([app], |r| {
                Ok(BadgeRow {
                    badge_id: r.get(0)?,
                    app_id: r.get(1)?,
                    game_id: Some(game_id),
                    game_title: None,
                    level: r.get(2)?,
                    xp: r.get(3)?,
                    completed_at: r.get(4)?,
                    foil: r.get::<_, i64>(5)? == 1,
                })
            })?
            .collect::<Result<_, _>>()?;
    }
    Ok(GameBadges {
        is_steam: app_id.is_some(),
        app_id,
        synced: synced_at.is_some(),
        synced_at,
        badges,
    })
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub games: usize,
    pub newly_unlocked: usize,
    /// Newly unlocked in games that were synced before (for notifications;
    /// the very first sync of a game is not "new" for the player).
    pub newly_unlocked_known: usize,
    pub failed: usize,
    /// Stop reason, if the run ended early (`private_profile`, `bad_key`, `rate_limited`, `network`).
    pub stopped: Option<String>,
}

pub struct SyncOptions<'a> {
    pub key: &'a str,
    pub steam_id: &'a str,
    pub lang: &'a str,
    pub max_games: usize,
    pub delay: Duration,
    pub game_id: Option<i64>,
}

pub fn run_sync(
    db: &Database,
    http: &dyn Http,
    opts: &SyncOptions<'_>,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(usize, usize),
) -> CoreResult<SyncReport> {
    let mut report = SyncReport::default();
    if opts.game_id.is_none() {
        match steam_web::badges(http, opts.key, opts.steam_id) {
            Ok(b) => store_badges(db, &b)?,
            Err(e) => log::info!("steam badges: {}", e.reason()),
        }
    }
    let mut todo = sync_pending(db, opts.game_id)?;
    let mut private_in_row = 0;
    todo.truncate(opts.max_games);
    let total = todo.len();
    for (i, (game_id, app_id)) in todo.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        on_progress(i, total);
        match steam_web::achievements(http, opts.key, opts.steam_id, &app_id, opts.lang) {
            Ok(Some(list)) => {
                private_in_row = 0;
                let known: i64 = db.conn()?.query_row(
                    "SELECT COUNT(*) FROM achievements WHERE game_id = ?1",
                    [game_id],
                    |r| r.get(0),
                )?;
                let n = store(&mut *db.conn()?, game_id, &list)?;
                report.newly_unlocked += n;
                if known > 0 {
                    report.newly_unlocked_known += n;
                }
                report.games += 1;
            }
            Ok(None) => {
                // The game has no achievements – remember that, don't ask again today.
                store(&mut *db.conn()?, game_id, &[])?;
            }
            // A single game can refuse its stats; only a series means a private profile.
            Err(WebError::Private) if private_in_row < 2 => {
                private_in_row += 1;
                report.failed += 1;
                record(&*db.conn()?, game_id, false)?;
            }
            Err(
                e @ (WebError::Private
                | WebError::BadKey
                | WebError::RateLimited
                | WebError::Network),
            ) => {
                report.stopped = Some(e.reason().to_string());
                break;
            }
            Err(_) => {
                report.failed += 1;
                record(&*db.conn()?, game_id, false)?;
            }
        }
        std::thread::sleep(opts.delay);
    }
    on_progress(total, total);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::MockHttp;
    use serde_json::json;

    #[test]
    fn badges_per_game() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id, platform_game_id) VALUES (1, 'Portal 2', 'p', 'steam', '620');
                 INSERT INTO games(id, title, sort_title, platform_id) VALUES (2, 'Own Game', 'o', 'manual');",
            )
            .unwrap();
        let empty = game_badges(&db, 1).unwrap();
        assert!(empty.is_steam && !empty.synced && empty.badges.is_empty());
        let b = |app: Option<&str>, level, foil| steam_web::WebBadge {
            badge_id: 1,
            app_id: app.map(str::to_string),
            level,
            xp: 100 * level,
            completed_at: Some(1_700_000_000),
            foil,
        };
        store_badges(
            &db,
            &steam_web::WebBadges {
                level: 10,
                badges: vec![
                    b(Some("620"), 3, false),
                    b(Some("620"), 1, true),
                    b(Some("400"), 5, false),
                    b(None, 1, false),
                ],
                ..Default::default()
            },
        )
        .unwrap();
        let g = game_badges(&db, 1).unwrap();
        assert!(g.synced);
        assert_eq!(g.badges.len(), 2);
        assert_eq!((g.badges[0].level, g.badges[0].foil), (3, false));
        assert!(g.badges[1].foil);
        assert!(!game_badges(&db, 2).unwrap().is_steam);
    }

    fn ach(name: &str, unlocked: bool, at: Option<i64>) -> WebAchievement {
        WebAchievement {
            api_name: name.into(),
            title: name.into(),
            description: None,
            icon_url: None,
            icon_locked_url: None,
            hidden: false,
            unlocked,
            unlocked_at: at,
            rarity_percent: Some(10.0),
        }
    }

    fn seed(db: &Database) {
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id, platform_game_id) VALUES
                   (1, 'Portal 2', 'portal 2', 'steam', '620'), (2, 'Never played', 'never played', 'steam', '70'),
                   (3, 'Epic game', 'epic game', 'epic', 'X');
                 INSERT INTO external_playtime(game_id, source, minutes) VALUES (1, 'steam', 300);",
            )
            .unwrap();
    }

    #[test]
    fn stores_and_summarizes() {
        let db = Database::open_in_memory().unwrap();
        seed(&db);
        let n = store(
            &mut db.conn().unwrap(),
            1,
            &[ach("A", true, Some(1_700_000_000)), ach("B", false, None)],
        )
        .unwrap();
        assert_eq!(n, 1);
        let o = overview(&db).unwrap();
        assert_eq!(
            (
                o.unlocked,
                o.total,
                o.games_with_achievements,
                o.perfect_games
            ),
            (1, 2, 1, 0)
        );
        assert_eq!(o.recent[0].game_title, "Portal 2");
        assert!(o.recent[0]
            .achievement
            .unlocked_at
            .as_deref()
            .unwrap()
            .starts_with("2023-11-14"));

        // a later sync unlocks B and drops an achievement the game no longer has
        let n = store(
            &mut db.conn().unwrap(),
            1,
            &[ach("B", true, Some(1_700_000_100))],
        )
        .unwrap();
        assert_eq!(
            n, 0,
            "A disappeared, B unlocked: net unlocked count unchanged"
        );
        let list = for_game(&db, 1).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(overview(&db).unwrap().perfect_games, 1);
    }

    #[test]
    fn sync_all_steam_games_played_first_and_stop_on_private_profile() {
        let db = Database::open_in_memory().unwrap();
        seed(&db);
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id, platform_game_id) VALUES
                   (8, 'Z1', 'z1', 'steam', '8'), (9, 'Z2', 'z2', 'steam', '9');",
            )
            .unwrap();
        let pending = sync_pending(&db, None).unwrap();
        assert_eq!(pending[0], (1, "620".into()), "played game first");
        assert_eq!(pending.len(), 4, "unplayed Steam games are included too");
        assert_eq!(
            sync_pending(&db, Some(2)).unwrap(),
            vec![(2, "70".into())],
            "explicit request"
        );

        let http = MockHttp::default();
        http.route(
            "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame",
            200,
            json!({"game": {"availableGameStats": {"achievements": [{"name": "A", "displayName": "A"}]}}}).to_string(),
        );
        http.route(
            "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements",
            403,
            "",
        );
        let opts = SyncOptions {
            key: "0123456789abcdef0123456789abcdef",
            steam_id: "76561198000000001",
            lang: "de",
            max_games: 10,
            delay: Duration::ZERO,
            game_id: None,
        };
        let r = run_sync(&db, &http, &opts, &AtomicBool::new(false), &|_, _| {}).unwrap();
        assert_eq!(
            r.stopped.as_deref(),
            Some("private_profile"),
            "three refusals in a row"
        );
        assert_eq!(r.failed, 2);
        assert_eq!(sync_pending(&db, None).unwrap().len(), 2, "not tried yet");
        db.conn()
            .unwrap()
            .execute("DELETE FROM provider_fetches", [])
            .unwrap();

        http.route(
            "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements",
            200,
            json!({"playerstats": {"achievements": [{"apiname": "A", "achieved": 1, "unlocktime": 1700000000}]}}).to_string(),
        );
        let r = run_sync(&db, &http, &opts, &AtomicBool::new(false), &|_, _| {}).unwrap();
        assert_eq!((r.games, r.newly_unlocked, r.stopped), (4, 4, None));
        assert!(sync_pending(&db, None).unwrap().is_empty(), "synced today");
    }

    #[test]
    fn coverage_lists_owned_games_with_achievements_missing_from_the_library() {
        let db = Database::open_in_memory().unwrap();
        let owned = vec![
            OwnedGame {
                app_id: "10".into(),
                name: "In Library".into(),
                playtime_minutes: Some(5),
                last_played: None,
            },
            OwnedGame {
                app_id: "20".into(),
                name: "Missing".into(),
                playtime_minutes: Some(600),
                last_played: None,
            },
            OwnedGame {
                app_id: "30".into(),
                name: "No Stats".into(),
                playtime_minutes: None,
                last_played: None,
            },
        ];
        crate::services::steam::import_owned(&db, &owned, &["10".into()]).unwrap();
        let stats: HashSet<String> = ["10", "20"].iter().map(|s| s.to_string()).collect();
        let c = coverage(&db, &owned, &stats).unwrap();
        assert_eq!((c.owned_with_stats, c.in_library), (2, 1));
        assert_eq!(c.missing.len(), 1);
        assert_eq!(c.missing[0].name, "Missing");
        assert_eq!(c.never_synced, 1);
        // Importing twice adds nothing; unknown App IDs are ignored.
        assert_eq!(
            crate::services::steam::import_owned(
                &db,
                &owned,
                &["20".into(), "20".into(), "999".into()]
            )
            .unwrap(),
            1
        );
        assert!(coverage(&db, &owned, &stats).unwrap().missing.is_empty());
        let v = json!({"response": {"games": [
            {"appid": 10, "name": "A", "has_community_visible_stats": true},
            {"appid": 30, "name": "B"}]}});
        assert_eq!(steam_web::parse_stats_ids(&v).len(), 1);
    }
}
