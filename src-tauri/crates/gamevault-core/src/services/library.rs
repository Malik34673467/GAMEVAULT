//! GameLibraryService: games, personal data, genres, tags and library queries.
//!
//! Removing a game only removes the library record. Game files on disk are
//! never touched by this service.

use std::path::Path;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row, Transaction};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::launchers;
use crate::models::*;
use crate::paths;
use crate::services::notifications;

const MAX_TITLE: usize = 200;
const MAX_SHORT: usize = 200;
const MAX_DESCRIPTION: usize = 10_000;
const MAX_NOTES: usize = 20_000;
const MAX_ARGS: usize = 2_000;
const MAX_LABEL: usize = 40;
const MAX_GENRES: usize = 10;
const MAX_TAGS: usize = 20;
/// Separator for aggregated names (ASCII unit separator, never typed by users).
const SEP: char = '\u{1f}';

/// Shared projection for all library queries. Every column the list, the
/// filters and the search need lives here, so filters stay simple.
const LIBRARY_CTE: &str = "
WITH lib AS (
  SELECT
    g.id, g.title, g.sort_title, g.platform_id, g.developer, g.publisher, g.created_at,
    COALESCE(i.is_installed, 0) AS is_installed,
    COALESCE(p.is_favorite, 0) AS is_favorite,
    COALESCE(p.completion_status, 'none') AS completion_status,
    p.notes AS notes,
    (g.platform_id = 'roblox' AND g.platform_game_id = 'app') AS is_roblox_app,
    -- Effective playtime: GAMEVAULT sessions or the launcher's own value,
    -- whichever is larger (the launcher already counts tracked sessions).
    MAX(
      COALESCE((SELECT SUM(s.duration_seconds) FROM game_sessions s
                WHERE s.game_id = g.id AND s.duration_seconds IS NOT NULL), 0),
      COALESCE((SELECT MAX(e.minutes) * 60 FROM external_playtime e WHERE e.game_id = g.id), 0)
    ) AS playtime,
    (SELECT MAX(x) FROM (
       SELECT MAX(s.started_at) AS x FROM game_sessions s WHERE s.game_id = g.id
       UNION ALL
       SELECT MAX(e.last_played_at) FROM external_playtime e WHERE e.game_id = g.id)) AS last_played,
    (SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind = 'cover'
       ORDER BY a.source = 'custom' DESC LIMIT 1) AS cover_path,
    (SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind = 'banner'
       ORDER BY a.source = 'custom' DESC LIMIT 1) AS banner_path,
    (SELECT group_concat(name, char(31)) FROM (
       SELECT ge.name FROM game_genres gg JOIN genres ge ON ge.id = gg.genre_id
       WHERE gg.game_id = g.id ORDER BY ge.name COLLATE NOCASE)) AS genre_names,
    (SELECT group_concat(name, char(31)) FROM (
       SELECT t.name FROM game_tags gt JOIN tags t ON t.id = gt.tag_id
       WHERE gt.game_id = g.id ORDER BY t.name COLLATE NOCASE)) AS tag_names,
    COALESCE((SELECT m.active FROM mod_state m WHERE m.game_id = g.id), 0) AS mods_active,
    (SELECT b.main_minutes FROM game_times b WHERE b.game_id = g.id) AS beat_minutes
  FROM games g
  LEFT JOIN installations i ON i.game_id = g.id
  LEFT JOIN game_personal p ON p.game_id = g.id
)";

const SUMMARY_COLUMNS: &str =
    "id, title, platform_id, is_installed, is_favorite, playtime, last_played,
    created_at, cover_path, genre_names, completion_status, banner_path, is_roblox_app,
    mods_active, beat_minutes";

fn split_names(s: Option<String>) -> Vec<String> {
    s.map(|s| s.split(SEP).map(str::to_string).collect())
        .unwrap_or_default()
}

fn summary_from_row(r: &Row<'_>) -> rusqlite::Result<GameSummary> {
    Ok(GameSummary {
        id: r.get(0)?,
        title: r.get(1)?,
        platform_id: r.get(2)?,
        is_installed: r.get::<_, i64>(3)? == 1,
        is_favorite: r.get::<_, i64>(4)? == 1,
        playtime_seconds: r.get(5)?,
        last_played_at: r.get(6)?,
        added_at: r.get(7)?,
        cover_path: r.get(8)?,
        genres: split_names(r.get(9)?),
        completion_status: CompletionStatus::parse(&r.get::<_, String>(10)?),
        banner_path: r.get(11)?,
        is_roblox_app: r.get::<_, Option<bool>>(12)?.unwrap_or(false),
        mods_active: r.get(13)?,
        beat_minutes: r.get(14)?,
    })
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

pub fn platforms(db: &Database) -> CoreResult<Vec<Platform>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare("SELECT id, name FROM platforms ORDER BY sort_order")?;
    let rows = stmt.query_map([], |r| {
        Ok(Platform {
            id: r.get(0)?,
            name: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn query_games(db: &Database, q: &GameQuery) -> CoreResult<Vec<GameSummary>> {
    let mut where_parts: Vec<String> = Vec::new();
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    use rusqlite::types::Value as V;

    if let Some(search) = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(search));
        where_parts.push(
            "(title LIKE ? ESCAPE '\\' OR developer LIKE ? ESCAPE '\\' OR publisher LIKE ? ESCAPE '\\'
              OR genre_names LIKE ? ESCAPE '\\' OR tag_names LIKE ? ESCAPE '\\' OR notes LIKE ? ESCAPE '\\')"
                .into(),
        );
        for _ in 0..6 {
            args.push(V::Text(pattern.clone()));
        }
    }
    if let Some(installed) = q.installed {
        where_parts.push("is_installed = ?".into());
        args.push(V::Integer(installed as i64));
    }
    if q.favorites_only {
        where_parts.push("is_favorite = 1".into());
    }
    if q.recently_played {
        where_parts.push("last_played >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-14 days')".into());
    }
    if q.recently_added {
        where_parts.push("created_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-14 days')".into());
    }
    let searching = q
        .search
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if q.group_roblox && !searching && !q.platforms.iter().any(|p| p == "roblox") {
        where_parts.push(
            // Only when the Roblox app itself is in the library – otherwise they would vanish.
            "(NOT EXISTS (SELECT 1 FROM games WHERE platform_id = 'roblox' AND platform_game_id = 'app')
              OR id NOT IN (SELECT id FROM games WHERE platform_id = 'roblox' AND COALESCE(platform_game_id, '') <> 'app'))"
                .into(),
        );
    }
    if !q.platforms.is_empty() {
        where_parts.push(format!(
            "platform_id IN ({})",
            vec!["?"; q.platforms.len()].join(",")
        ));
        args.extend(q.platforms.iter().cloned().map(V::Text));
    }
    // Multiple genres / tags: a game must have *all* selected ones.
    for genre in &q.genre_ids {
        where_parts.push(
            "EXISTS (SELECT 1 FROM game_genres x WHERE x.game_id = lib.id AND x.genre_id = ?)"
                .into(),
        );
        args.push(V::Integer(*genre));
    }
    for tag in &q.tag_ids {
        where_parts.push(
            "EXISTS (SELECT 1 FROM game_tags x WHERE x.game_id = lib.id AND x.tag_id = ?)".into(),
        );
        args.push(V::Integer(*tag));
    }
    if !q.statuses.is_empty() {
        where_parts.push(format!(
            "completion_status IN ({})",
            vec!["?"; q.statuses.len()].join(",")
        ));
        args.extend(q.statuses.iter().map(|s| V::Text(s.as_str().to_string())));
    }
    if let Some(c) = q.collection_id {
        where_parts.push("EXISTS (SELECT 1 FROM collection_games x WHERE x.game_id = lib.id AND x.collection_id = ?)".into());
        args.push(V::Integer(c));
    }
    if let Some(min) = q.min_playtime_minutes {
        where_parts.push("playtime >= ?".into());
        args.push(V::Integer(min.max(0) * 60));
    }
    if let Some(max) = q.max_playtime_minutes {
        where_parts.push("playtime <= ?".into());
        args.push(V::Integer(max.max(0) * 60));
    }

    let dir = match q.sort_dir {
        SortDir::Asc => "ASC",
        SortDir::Desc => "DESC",
    };
    let order = match q.sort {
        SortField::Title => format!("sort_title {dir}"),
        SortField::LastPlayed => format!("last_played IS NULL, last_played {dir}, sort_title ASC"),
        SortField::Playtime => format!("playtime {dir}, sort_title ASC"),
        SortField::Added => format!("created_at {dir}, id {dir}"),
        SortField::Platform => format!("platform_id {dir}, sort_title ASC"),
        SortField::Installed => format!("is_installed {dir}, sort_title ASC"),
    };

    let mut sql = format!("{LIBRARY_CTE} SELECT {SUMMARY_COLUMNS} FROM lib");
    if !where_parts.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&where_parts.join(" AND "));
    }
    sql.push_str(&format!(" ORDER BY {order}"));
    if let Some(limit) = q.limit {
        sql.push_str(" LIMIT ?");
        args.push(V::Integer(limit.clamp(1, 10_000)));
    }

    let conn = db.conn()?;
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args), summary_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn overview(db: &Database) -> CoreResult<LibraryOverview> {
    let conn = db.conn()?;
    let (total_games, installed_games, favorite_games): (i64, i64, i64) = conn.query_row(
        "SELECT COUNT(*),
                COALESCE(SUM(COALESCE(i.is_installed, 0)), 0),
                COALESCE(SUM(COALESCE(p.is_favorite, 0)), 0)
         FROM games g
         LEFT JOIN installations i ON i.game_id = g.id
         LEFT JOIN game_personal p ON p.game_id = g.id",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let total_playtime_seconds: i64 = conn.query_row(
        &format!("{LIBRARY_CTE} SELECT COALESCE(SUM(playtime), 0) FROM lib"),
        [],
        |r| r.get(0),
    )?;
    let games_played_this_week: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT game_id) FROM game_sessions
         WHERE started_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-7 days')",
        [],
        |r| r.get(0),
    )?;
    let most_played = conn
        .query_row(
            &format!(
                "{LIBRARY_CTE} SELECT id, title, playtime FROM lib WHERE playtime > 0
             ORDER BY playtime DESC, sort_title LIMIT 1"
            ),
            [],
            |r| {
                Ok(MostPlayed {
                    game_id: r.get(0)?,
                    title: r.get(1)?,
                    playtime_seconds: r.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(LibraryOverview {
        total_games,
        installed_games,
        favorite_games,
        total_playtime_seconds,
        games_played_this_week,
        most_played,
    })
}

pub fn get_game(db: &Database, id: i64) -> CoreResult<GameDetails> {
    let conn = db.conn()?;
    get_game_conn(&conn, id)
}

fn get_game_conn(conn: &Connection, id: i64) -> CoreResult<GameDetails> {
    let summary = conn
        .query_row(
            &format!("{LIBRARY_CTE} SELECT {SUMMARY_COLUMNS} FROM lib WHERE id = ?1"),
            [id],
            summary_from_row,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("game", id))?;

    #[allow(clippy::type_complexity)]
    let (
        description,
        developer,
        publisher,
        release_date,
        updated_at,
        install_path,
        size_bytes,
        rating,
        notes,
    ): (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
        Option<i64>,
        Option<i64>,
        Option<String>,
    ) = conn.query_row(
        "SELECT g.description, g.developer, g.publisher, g.release_date, g.updated_at,
                i.install_path, i.size_bytes, p.rating, p.notes
         FROM games g
         LEFT JOIN installations i ON i.game_id = g.id
         LEFT JOIN game_personal p ON p.game_id = g.id
         WHERE g.id = ?1",
        [id],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            ))
        },
    )?;

    let launch = conn
        .query_row(
            "SELECT target, arguments, working_dir FROM launch_profiles
             WHERE game_id = ?1 AND kind = 'executable' ORDER BY is_default DESC, sort_order LIMIT 1",
            [id],
            |r| Ok(LaunchSettings { executable_path: r.get(0)?, arguments: r.get(1)?, working_dir: r.get(2)? }),
        )
        .optional()?;

    let launch_uri: Option<String> = conn
        .query_row(
            "SELECT target FROM launch_profiles WHERE game_id = ?1 AND kind = 'uri'
             ORDER BY is_default DESC, sort_order LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;

    let tags: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT t.name FROM game_tags gt JOIN tags t ON t.id = gt.tag_id
             WHERE gt.game_id = ?1 ORDER BY t.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([id], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let collection_ids: Vec<i64> = {
        let mut stmt =
            conn.prepare("SELECT collection_id FROM collection_games WHERE game_id = ?1")?;
        let rows = stmt.query_map([id], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let background_path: Option<String> = conn
        .query_row(
            "SELECT file_path FROM artwork WHERE game_id = ?1 AND kind = 'background'
             ORDER BY source = 'custom' DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let logo_path: Option<String> = conn
        .query_row(
            "SELECT file_path FROM artwork WHERE game_id = ?1 AND kind = 'logo'
             ORDER BY source = 'custom' DESC LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let tracking_enabled: bool = conn
        .query_row(
            "SELECT tracking_enabled FROM game_personal WHERE game_id = ?1",
            [id],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .map(|v| v == 1)
        .unwrap_or(true);
    let process_names: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT process_name FROM process_mappings WHERE game_id = ?1 ORDER BY process_name",
        )?;
        let rows = stmt.query_map([id], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let session_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM game_sessions WHERE game_id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let tracked_seconds: i64 = conn.query_row(
        "SELECT COALESCE(SUM(duration_seconds), 0) FROM game_sessions
         WHERE game_id = ?1 AND duration_seconds IS NOT NULL",
        [id],
        |r| r.get(0),
    )?;
    let (external_playtime_seconds, external_last_played_at): (Option<i64>, Option<String>) = conn
        .query_row(
            "SELECT MAX(minutes) * 60, MAX(last_played_at) FROM external_playtime WHERE game_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
    let platform_game_id: Option<String> = conn.query_row(
        "SELECT platform_game_id FROM games WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;

    Ok(GameDetails {
        summary,
        description,
        developer,
        publisher,
        release_date,
        install_path,
        size_bytes,
        launch,
        launch_uri,
        tags,
        rating,
        notes,
        background_path,
        logo_path,
        collection_ids,
        tracking_enabled,
        process_names,
        session_count,
        updated_at,
        tracked_seconds,
        external_playtime_seconds,
        external_last_played_at,
        platform_game_id,
    })
}

pub fn genres(db: &Database) -> CoreResult<Vec<NamedItem>> {
    named_items(
        db,
        "SELECT ge.id, ge.name, COUNT(gg.game_id) FROM genres ge
        JOIN game_genres gg ON gg.genre_id = ge.id GROUP BY ge.id ORDER BY ge.name COLLATE NOCASE",
    )
}

pub fn tags(db: &Database) -> CoreResult<Vec<NamedItem>> {
    named_items(
        db,
        "SELECT t.id, t.name, COUNT(gt.game_id) FROM tags t
        JOIN game_tags gt ON gt.tag_id = t.id GROUP BY t.id ORDER BY t.name COLLATE NOCASE",
    )
}

fn named_items(db: &Database, sql: &str) -> CoreResult<Vec<NamedItem>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok(NamedItem {
            id: r.get(0)?,
            name: r.get(1)?,
            game_count: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// ---------------------------------------------------------------------------
// Validation helpers
// ---------------------------------------------------------------------------

fn clean_opt(v: Option<String>, max: usize, field: &'static str) -> CoreResult<Option<String>> {
    match v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > max => Err(CoreError::validation(field, "too_long")),
        other => Ok(other),
    }
}

fn clean_labels(
    values: &[String],
    max_count: usize,
    field: &'static str,
) -> CoreResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
        if v.is_empty() {
            continue;
        }
        if v.chars().count() > MAX_LABEL {
            return Err(CoreError::validation(field, "too_long"));
        }
        if !out.iter().any(|o| o.to_lowercase() == v.to_lowercase()) {
            out.push(v);
        }
    }
    if out.len() > max_count {
        return Err(CoreError::validation(field, "too_many"));
    }
    Ok(out)
}

fn valid_release_date(s: &str) -> bool {
    let digits = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let parts: Vec<&str> = s.split('-').collect();
    match parts.as_slice() {
        [y] => y.len() == 4 && digits(y),
        [y, m, d] => {
            y.len() == 4
                && digits(y)
                && m.len() == 2
                && digits(m)
                && d.len() == 2
                && digits(d)
                && (1..=12).contains(&m.parse::<u32>().unwrap_or(0))
                && (1..=31).contains(&d.parse::<u32>().unwrap_or(0))
        }
        _ => false,
    }
}

struct CleanInput {
    title: String,
    description: Option<String>,
    developer: Option<String>,
    publisher: Option<String>,
    release_date: Option<String>,
    genres: Vec<String>,
    launch: Option<CleanLaunch>,
    launch_uri: Option<String>,
}

struct CleanLaunch {
    executable_path: String,
    executable_norm: String,
    arguments: Option<String>,
    working_dir: String,
}

fn clean_input(input: GameInput) -> CoreResult<CleanInput> {
    let title = input.title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(CoreError::validation("title", "empty"));
    }
    if title.chars().count() > MAX_TITLE {
        return Err(CoreError::validation("title", "too_long"));
    }
    let release_date = clean_opt(input.release_date, 10, "releaseDate")?;
    if let Some(d) = &release_date {
        if !valid_release_date(d) {
            return Err(CoreError::validation("releaseDate", "invalid_date"));
        }
    }
    let launch = match input.launch {
        None => None,
        Some(l) if l.executable_path.trim().is_empty() => None,
        Some(l) => {
            let exe = paths::validate_executable(&l.executable_path)?;
            let arguments = clean_opt(l.arguments, MAX_ARGS, "arguments")?;
            let working_dir = match clean_opt(l.working_dir, 1024, "workingDir")? {
                Some(dir) => paths::validate_directory(&dir, "workingDir")?,
                None => exe.parent().map(Path::to_path_buf).unwrap_or_default(),
            };
            let exe_str = exe.to_string_lossy().into_owned();
            Some(CleanLaunch {
                executable_norm: paths::normalize(&exe_str),
                executable_path: exe_str,
                arguments,
                working_dir: working_dir.to_string_lossy().into_owned(),
            })
        }
    };
    Ok(CleanInput {
        title,
        description: clean_opt(input.description, MAX_DESCRIPTION, "description")?,
        developer: clean_opt(input.developer, MAX_SHORT, "developer")?,
        publisher: clean_opt(input.publisher, MAX_SHORT, "publisher")?,
        release_date,
        genres: clean_labels(&input.genres, MAX_GENRES, "genres")?,
        launch,
        launch_uri: match input
            .launch_uri
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
        {
            Some(u) => Some(launchers::validate_uri(u)?),
            None => None,
        },
    })
}

fn sort_title(title: &str) -> String {
    title.trim().to_lowercase()
}

fn find_by_executable(
    conn: &Connection,
    norm: &str,
    except: Option<i64>,
) -> CoreResult<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT g.id, g.title FROM installations i JOIN games g ON g.id = i.game_id
             WHERE i.executable_path_norm = ?1 AND (?2 IS NULL OR g.id <> ?2)",
            params![norm, except],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn find_by_title(
    conn: &Connection,
    title: &str,
    except: Option<i64>,
) -> CoreResult<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, title FROM games WHERE sort_title = ?1 AND (?2 IS NULL OR id <> ?2) LIMIT 1",
            params![sort_title(title), except],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn set_names(tx: &Transaction<'_>, game_id: i64, names: &[String], kind: &str) -> CoreResult<()> {
    let (table, link, col) = match kind {
        "genre" => ("genres", "game_genres", "genre_id"),
        _ => ("tags", "game_tags", "tag_id"),
    };
    tx.execute(&format!("DELETE FROM {link} WHERE game_id = ?1"), [game_id])?;
    for name in names {
        tx.execute(
            &format!("INSERT OR IGNORE INTO {table}(name) VALUES (?1)"),
            [name],
        )?;
        let id: i64 = tx.query_row(
            &format!("SELECT id FROM {table} WHERE name = ?1"),
            [name],
            |r| r.get(0),
        )?;
        tx.execute(
            &format!("INSERT OR IGNORE INTO {link}(game_id, {col}) VALUES (?1, ?2)"),
            [game_id, id],
        )?;
    }
    Ok(())
}

fn write_launch(
    tx: &Transaction<'_>,
    game_id: i64,
    launch: &Option<CleanLaunch>,
    launch_uri: &Option<String>,
) -> CoreResult<()> {
    tx.execute(
        "DELETE FROM launch_profiles WHERE game_id = ?1 AND kind IN ('executable', 'uri')",
        [game_id],
    )?;
    // Platform games (e.g. Steam) keep the install folder their adapter detected.
    let platform: String = tx.query_row(
        "SELECT platform_id FROM games WHERE id = ?1",
        [game_id],
        |r| r.get(0),
    )?;
    let is_manual = platform == "manual";
    if let Some(uri) = launch_uri {
        // A launcher link is the preferred way to start (Steam, Epic, Ubisoft …).
        tx.execute(
            "INSERT INTO launch_profiles(game_id, name, kind, target, is_default, sort_order)
             VALUES (?1, 'Launcher', 'uri', ?2, 1, 0)",
            params![game_id, uri],
        )?;
    }
    match launch {
        Some(l) => {
            tx.execute(
                "INSERT INTO launch_profiles(game_id, name, kind, target, arguments, working_dir, is_default, sort_order)
                 VALUES (?1, 'Standard', 'executable', ?2, ?3, ?4, ?5, 1)",
                params![game_id, l.executable_path, l.arguments, l.working_dir, launch_uri.is_none() as i64],
            )?;
            tx.execute(
                "INSERT INTO installations(game_id, install_path, executable_path, executable_path_norm, is_installed)
                 VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT(game_id) DO UPDATE SET
                   install_path = CASE WHEN ?5 THEN excluded.install_path ELSE installations.install_path END,
                   executable_path = excluded.executable_path,
                   executable_path_norm = excluded.executable_path_norm, is_installed = 1,
                   updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                params![game_id, l.working_dir, l.executable_path, l.executable_norm, is_manual],
            )?;
        }
        None => {
            if !is_manual {
                tx.execute(
                    "UPDATE installations SET executable_path = NULL, executable_path_norm = NULL WHERE game_id = ?1",
                    [game_id],
                )?;
            } else if launch_uri.is_some() {
                // Startable through its launcher, but no local path known.
                tx.execute(
                    "INSERT INTO installations(game_id, install_path, executable_path, executable_path_norm, is_installed)
                     VALUES (?1, NULL, NULL, NULL, 1)
                     ON CONFLICT(game_id) DO UPDATE SET install_path = NULL, executable_path = NULL,
                       executable_path_norm = NULL, is_installed = 1,
                       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                    [game_id],
                )?;
            } else {
                tx.execute("DELETE FROM installations WHERE game_id = ?1", [game_id])?;
            }
        }
    }
    Ok(())
}

fn find_by_uri(
    conn: &Connection,
    uri: &str,
    except: Option<i64>,
) -> CoreResult<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT g.id, g.title FROM launch_profiles lp JOIN games g ON g.id = lp.game_id
             WHERE lp.kind = 'uri' AND lower(lp.target) = lower(?1) AND (?2 IS NULL OR g.id <> ?2) LIMIT 1",
            params![uri, except],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn ensure_unique_launch(conn: &Connection, c: &CleanInput, except: Option<i64>) -> CoreResult<()> {
    let existing = match (&c.launch, &c.launch_uri) {
        (Some(l), _) => find_by_executable(conn, &l.executable_norm, except)?,
        _ => None,
    }
    .or(match &c.launch_uri {
        Some(u) => find_by_uri(conn, u, except)?,
        None => None,
    });
    if let Some((existing_id, existing_title)) = existing {
        return Err(CoreError::Duplicate {
            existing_id,
            existing_title,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Mutations
// ---------------------------------------------------------------------------

/// Validates an executable chosen in the "add game" dialog and suggests defaults.
pub fn check_executable(db: &Database, path: &str) -> CoreResult<ExecutableCheck> {
    let exe = paths::validate_executable(path)?;
    let exe_str = exe.to_string_lossy().into_owned();
    let conn = db.conn()?;
    let existing = find_by_executable(&conn, &paths::normalize(&exe_str), None)?;
    let steam = launchers::find_steam_app(&exe);
    Ok(ExecutableCheck {
        suggested_title: paths::title_from_executable(&exe_str),
        working_dir: exe.parent().map(|p| p.to_string_lossy().into_owned()),
        path: exe_str,
        existing_game_id: existing.map(|(id, _)| id),
        suggested_uri: steam.as_ref().map(|a| a.launch_uri()),
        launcher_title: steam.and_then(|a| a.name),
    })
}

/// Adds a manually configured game.
/// * identical executable already in the library -> `Duplicate` (always refused)
/// * same title already in the library -> `PossibleDuplicate` unless the user confirmed
pub fn add_manual_game(
    db: &Database,
    input: GameInput,
    allow_possible_duplicate: bool,
) -> CoreResult<GameDetails> {
    let c = clean_input(input)?;
    let mut conn = db.conn()?;
    ensure_unique_launch(&conn, &c, None)?;
    if !allow_possible_duplicate {
        if let Some((existing_id, existing_title)) = find_by_title(&conn, &c.title, None)? {
            return Err(CoreError::PossibleDuplicate {
                existing_id,
                existing_title,
            });
        }
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO games(title, sort_title, platform_id, description, developer, publisher, release_date)
         VALUES (?1, ?2, 'manual', ?3, ?4, ?5, ?6)",
        params![c.title, sort_title(&c.title), c.description, c.developer, c.publisher, c.release_date],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute("INSERT INTO game_personal(game_id) VALUES (?1)", [id])?;
    set_names(&tx, id, &c.genres, "genre")?;
    write_launch(&tx, id, &c.launch, &c.launch_uri)?;
    notifications::push(
        &tx,
        "game_added",
        serde_json::json!({ "gameId": id, "title": c.title }),
    )?;
    tx.commit()?;
    log::info!("added manual game {id}");
    get_game_conn(&conn, id)
}

/// Updates library data (title, metadata, launch settings) of a game.
pub fn update_game(db: &Database, id: i64, input: GameInput) -> CoreResult<GameDetails> {
    let c = clean_input(input)?;
    let mut conn = db.conn()?;
    ensure_unique_launch(&conn, &c, Some(id))?;
    let tx = conn.transaction()?;
    let changed = tx.execute(
        "UPDATE games SET title = ?2, sort_title = ?3, description = ?4, developer = ?5, publisher = ?6,
            release_date = ?7, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1",
        params![id, c.title, sort_title(&c.title), c.description, c.developer, c.publisher, c.release_date],
    )?;
    if changed == 0 {
        return Err(CoreError::not_found("game", id));
    }
    set_names(&tx, id, &c.genres, "genre")?;
    write_launch(&tx, id, &c.launch, &c.launch_uri)?;
    tx.commit()?;
    get_game_conn(&conn, id)
}

pub fn set_favorite(db: &Database, id: i64, favorite: bool) -> CoreResult<()> {
    let conn = db.conn()?;
    ensure_exists(&conn, id)?;
    conn.execute(
        "INSERT INTO game_personal(game_id, is_favorite) VALUES (?1, ?2)
         ON CONFLICT(game_id) DO UPDATE SET is_favorite = excluded.is_favorite",
        params![id, favorite as i64],
    )?;
    Ok(())
}

pub fn update_personal(db: &Database, id: i64, upd: PersonalUpdate) -> CoreResult<GameDetails> {
    let mut conn = db.conn()?;
    ensure_exists(&conn, id)?;
    if let Some(Some(r)) = upd.rating {
        if !(1..=10).contains(&r) {
            return Err(CoreError::validation("rating", "out_of_range"));
        }
    }
    let notes = match upd.notes {
        Some(n) => Some(clean_opt(n, MAX_NOTES, "notes")?),
        None => None,
    };
    let tags = match &upd.tags {
        Some(t) => Some(clean_labels(t, MAX_TAGS, "tags")?),
        None => None,
    };
    let process_names = match &upd.process_names {
        Some(names) => Some(clean_process_names(names)?),
        None => None,
    };

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO game_personal(game_id) VALUES (?1)",
        [id],
    )?;
    if let Some(rating) = upd.rating {
        tx.execute(
            "UPDATE game_personal SET rating = ?2 WHERE game_id = ?1",
            params![id, rating],
        )?;
    }
    if let Some(notes) = notes {
        tx.execute(
            "UPDATE game_personal SET notes = ?2 WHERE game_id = ?1",
            params![id, notes],
        )?;
    }
    if let Some(status) = upd.completion_status {
        tx.execute(
            "UPDATE game_personal SET completion_status = ?2 WHERE game_id = ?1",
            params![id, status.as_str()],
        )?;
    }
    if let Some(tags) = tags {
        set_names(&tx, id, &tags, "tag")?;
    }
    if let Some(enabled) = upd.tracking_enabled {
        tx.execute(
            "UPDATE game_personal SET tracking_enabled = ?2 WHERE game_id = ?1",
            params![id, enabled as i64],
        )?;
    }
    if let Some(names) = process_names {
        tx.execute("DELETE FROM process_mappings WHERE game_id = ?1", [id])?;
        for n in names {
            tx.execute(
                "INSERT OR IGNORE INTO process_mappings(game_id, process_name) VALUES (?1, ?2)",
                params![id, n],
            )?;
        }
    }
    tx.commit()?;
    get_game_conn(&conn, id)
}

/// How long a game takes, in minutes (`None` = unknown).
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BeatTimes {
    #[serde(default)]
    pub main: Option<i64>,
    #[serde(default)]
    pub extra: Option<i64>,
    #[serde(default)]
    pub full: Option<i64>,
}

pub fn beat_times(db: &Database, id: i64) -> CoreResult<BeatTimes> {
    Ok(db
        .conn()?
        .query_row(
            "SELECT main_minutes, extra_minutes, full_minutes FROM game_times WHERE game_id = ?1",
            [id],
            |r| {
                Ok(BeatTimes {
                    main: r.get(0)?,
                    extra: r.get(1)?,
                    full: r.get(2)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

pub fn set_beat_times(db: &Database, id: i64, t: BeatTimes) -> CoreResult<()> {
    let conn = db.conn()?;
    ensure_exists(&conn, id)?;
    for v in [t.main, t.extra, t.full].into_iter().flatten() {
        if !(1..=600_000).contains(&v) {
            return Err(CoreError::validation("minutes", "out_of_range"));
        }
    }
    if t == BeatTimes::default() {
        conn.execute("DELETE FROM game_times WHERE game_id = ?1", [id])?;
        return Ok(());
    }
    conn.execute(
        "INSERT INTO game_times(game_id, main_minutes, extra_minutes, full_minutes) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(game_id) DO UPDATE SET main_minutes = excluded.main_minutes,
           extra_minutes = excluded.extra_minutes, full_minutes = excluded.full_minutes,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![id, t.main, t.extra, t.full],
    )?;
    Ok(())
}

/// Process names like `GTA5.exe` – file names only, no paths.
fn clean_process_names(names: &[String]) -> CoreResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let n = n.trim();
        if n.is_empty() {
            continue;
        }
        if n.len() > 100 || n.contains(['/', '\\', ':', '"', '*', '?', '<', '>', '|']) {
            return Err(CoreError::validation(
                "processNames",
                "invalid_process_name",
            ));
        }
        if !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            out.push(n.to_string());
        }
    }
    if out.len() > 10 {
        return Err(CoreError::validation("processNames", "too_many"));
    }
    Ok(out)
}

/// Removes the game from the library database. Game files are not touched.
/// Returns the paths of app-owned custom artwork copies so the caller can
/// delete those files from the artwork folder.
pub fn remove_game(db: &Database, id: i64) -> CoreResult<Vec<String>> {
    let mut conn = db.conn()?;
    ensure_exists(&conn, id)?;
    let tx = conn.transaction()?;
    let artwork: Vec<String> = {
        let mut stmt = tx.prepare("SELECT file_path FROM artwork WHERE game_id = ?1")?;
        let rows = stmt.query_map([id], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    tx.execute("DELETE FROM games WHERE id = ?1", [id])?;
    // Drop labels no game uses anymore.
    tx.execute(
        "DELETE FROM genres WHERE id NOT IN (SELECT genre_id FROM game_genres)",
        [],
    )?;
    tx.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM game_tags)",
        [],
    )?;
    tx.commit()?;
    log::info!("removed game {id} from library (files untouched)");
    Ok(artwork)
}

pub(crate) fn ensure_exists(conn: &Connection, id: i64) -> CoreResult<()> {
    let found: Option<i64> = conn
        .query_row("SELECT id FROM games WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    found
        .map(|_| ())
        .ok_or_else(|| CoreError::not_found("game", id))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn input(title: &str) -> GameInput {
        GameInput {
            title: title.into(),
            ..Default::default()
        }
    }

    #[cfg(unix)]
    pub fn fake_exe(dir: &Path, name: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join(name);
        std::fs::write(&p, b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn adds_and_reads_a_manual_game() {
        let db = Database::open_in_memory().unwrap();
        let g = add_manual_game(
            &db,
            GameInput {
                title: "  Hollow   Knight ".into(),
                developer: Some("Team Cherry".into()),
                release_date: Some("2017-02-24".into()),
                genres: vec![
                    "Metroidvania".into(),
                    "metroidvania".into(),
                    "Action".into(),
                ],
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert_eq!(g.summary.title, "Hollow Knight");
        assert_eq!(g.summary.platform_id, "manual");
        assert_eq!(g.summary.genres, vec!["Action", "Metroidvania"]);
        assert!(!g.summary.is_installed);
        assert_eq!(g.developer.as_deref(), Some("Team Cherry"));
        assert_eq!(overview(&db).unwrap().total_games, 1);
    }

    #[test]
    fn rejects_invalid_input() {
        let db = Database::open_in_memory().unwrap();
        assert!(matches!(
            add_manual_game(&db, input("   "), false),
            Err(CoreError::Validation { field: "title", .. })
        ));
        let mut i = input("X");
        i.release_date = Some("2017-13-01".into());
        assert!(matches!(
            add_manual_game(&db, i, false),
            Err(CoreError::Validation {
                field: "releaseDate",
                ..
            })
        ));
        let mut i = input("X");
        i.genres = (0..11).map(|n| format!("g{n}")).collect();
        assert!(matches!(
            add_manual_game(&db, i, false),
            Err(CoreError::Validation {
                reason: "too_many",
                ..
            })
        ));
        assert_eq!(overview(&db).unwrap().total_games, 0);
    }

    #[test]
    fn same_title_needs_confirmation() {
        let db = Database::open_in_memory().unwrap();
        let first = add_manual_game(&db, input("Celeste"), false).unwrap();
        match add_manual_game(&db, input("celeste"), false) {
            Err(CoreError::PossibleDuplicate { existing_id, .. }) => {
                assert_eq!(existing_id, first.summary.id)
            }
            other => panic!("expected PossibleDuplicate, got {other:?}"),
        }
        assert!(add_manual_game(&db, input("celeste"), true).is_ok());
        assert_eq!(overview(&db).unwrap().total_games, 2);
    }

    #[cfg(unix)]
    #[test]
    fn same_executable_is_always_refused() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_exe(dir.path(), "game.bin");
        let db = Database::open_in_memory().unwrap();
        let mut a = input("Game A");
        a.launch = Some(LaunchSettings {
            executable_path: exe.clone(),
            arguments: None,
            working_dir: None,
        });
        let first = add_manual_game(&db, a, false).unwrap();
        assert!(first.summary.is_installed);
        assert_eq!(
            first.install_path.as_deref(),
            Some(dir.path().to_string_lossy().as_ref())
        );

        let mut b = input("Game B");
        b.launch = Some(LaunchSettings {
            executable_path: exe.clone(),
            arguments: None,
            working_dir: None,
        });
        assert!(matches!(
            add_manual_game(&db, b, true),
            Err(CoreError::Duplicate { .. })
        ));
        let check = check_executable(&db, &exe).unwrap();
        assert_eq!(check.existing_game_id, Some(first.summary.id));
    }

    #[test]
    fn filters_by_status() {
        let db = Database::open_in_memory().unwrap();
        let a = add_manual_game(&db, input("Minecraft"), false).unwrap();
        let b = add_manual_game(&db, input("Hades"), false).unwrap();
        add_manual_game(&db, input("Celeste"), false).unwrap();
        for (g, st) in [
            (&a, CompletionStatus::Endless),
            (&b, CompletionStatus::Unfinished),
        ] {
            update_personal(
                &db,
                g.summary.id,
                PersonalUpdate {
                    completion_status: Some(st),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let titles = |statuses: Vec<CompletionStatus>| -> Vec<String> {
            query_games(
                &db,
                &GameQuery {
                    statuses,
                    ..Default::default()
                },
            )
            .unwrap()
            .into_iter()
            .map(|g| g.title)
            .collect()
        };
        assert_eq!(titles(vec![CompletionStatus::Endless]), vec!["Minecraft"]);
        assert_eq!(
            titles(vec![CompletionStatus::Unfinished, CompletionStatus::None]),
            vec!["Celeste", "Hades"]
        );
        assert_eq!(titles(vec![]).len(), 3);
        let g = get_game(&db, a.summary.id).unwrap();
        assert_eq!(g.summary.completion_status, CompletionStatus::Endless);
    }

    #[test]
    fn updates_game_and_keeps_personal_data() {
        let db = Database::open_in_memory().unwrap();
        let g = add_manual_game(&db, input("Hades"), false).unwrap();
        set_favorite(&db, g.summary.id, true).unwrap();
        update_personal(
            &db,
            g.summary.id,
            PersonalUpdate {
                rating: Some(Some(9)),
                notes: Some(Some("Run 12: Hydra down".into())),
                completion_status: Some(CompletionStatus::Playing),
                tags: Some(vec!["Roguelike".into(), "Couch".into()]),
                ..Default::default()
            },
        )
        .unwrap();

        let mut upd = input("Hades (2020)");
        upd.genres = vec!["Action".into()];
        let after = update_game(&db, g.summary.id, upd).unwrap();
        assert_eq!(after.summary.title, "Hades (2020)");
        assert!(after.summary.is_favorite);
        assert_eq!(after.rating, Some(9));
        assert_eq!(after.notes.as_deref(), Some("Run 12: Hydra down"));
        assert_eq!(after.tags, vec!["Couch", "Roguelike"]);
        assert_eq!(after.summary.completion_status, CompletionStatus::Playing);

        // clearing a value with explicit null
        let cleared = update_personal(
            &db,
            g.summary.id,
            PersonalUpdate {
                rating: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cleared.rating, None);
        assert_eq!(cleared.notes.as_deref(), Some("Run 12: Hydra down"));
        assert!(matches!(
            update_personal(
                &db,
                g.summary.id,
                PersonalUpdate {
                    rating: Some(Some(11)),
                    ..Default::default()
                }
            ),
            Err(CoreError::Validation { .. })
        ));
    }

    #[test]
    fn remove_deletes_record_but_reports_artwork() {
        let db = Database::open_in_memory().unwrap();
        let g = add_manual_game(&db, input("Inside"), false).unwrap();
        db.conn().unwrap().execute(
            "INSERT INTO artwork(game_id, kind, source, file_path) VALUES (?1, 'cover', 'custom', '/art/x.png')",
            [g.summary.id],
        ).unwrap();
        let art = remove_game(&db, g.summary.id).unwrap();
        assert_eq!(art, vec!["/art/x.png"]);
        assert!(matches!(
            get_game(&db, g.summary.id),
            Err(CoreError::NotFound { .. })
        ));
        assert!(matches!(
            remove_game(&db, g.summary.id),
            Err(CoreError::NotFound { .. })
        ));
    }

    #[test]
    fn filters_sorts_and_searches() {
        let db = Database::open_in_memory().unwrap();
        let a = add_manual_game(
            &db,
            GameInput {
                title: "Alan Wake 2".into(),
                genres: vec!["Horror".into()],
                developer: Some("Remedy".into()),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let b = add_manual_game(
            &db,
            GameInput {
                title: "Celeste".into(),
                genres: vec!["Platformer".into()],
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let c = add_manual_game(
            &db,
            GameInput {
                title: "Control".into(),
                genres: vec!["Action".into(), "Horror".into()],
                developer: Some("Remedy".into()),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        set_favorite(&db, b.summary.id, true).unwrap();
        // one finished session for Control: 90 minutes, played now
        db.conn().unwrap().execute(
            "INSERT INTO game_sessions(game_id, started_at, ended_at, duration_seconds, status)
             VALUES (?1, strftime('%Y-%m-%dT%H:%M:%fZ','now','-2 hours'), strftime('%Y-%m-%dT%H:%M:%fZ','now','-30 minutes'), 5400, 'completed')",
            [c.summary.id],
        ).unwrap();

        let titles = |q: GameQuery| {
            query_games(&db, &q)
                .unwrap()
                .into_iter()
                .map(|g| g.title)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            titles(GameQuery::default()),
            vec!["Alan Wake 2", "Celeste", "Control"]
        );
        assert_eq!(
            titles(GameQuery {
                sort_dir: SortDir::Desc,
                ..Default::default()
            }),
            vec!["Control", "Celeste", "Alan Wake 2"]
        );
        assert_eq!(
            titles(GameQuery {
                search: Some("remedy".into()),
                ..Default::default()
            }),
            vec!["Alan Wake 2", "Control"]
        );
        assert_eq!(
            titles(GameQuery {
                search: Some("horr".into()),
                ..Default::default()
            }),
            vec!["Alan Wake 2", "Control"]
        );
        assert_eq!(
            titles(GameQuery {
                search: Some("100%".into()),
                ..Default::default()
            }),
            Vec::<String>::new()
        );
        assert_eq!(
            titles(GameQuery {
                favorites_only: true,
                ..Default::default()
            }),
            vec!["Celeste"]
        );
        assert_eq!(
            titles(GameQuery {
                recently_played: true,
                ..Default::default()
            }),
            vec!["Control"]
        );
        assert_eq!(
            titles(GameQuery {
                min_playtime_minutes: Some(60),
                ..Default::default()
            }),
            vec!["Control"]
        );
        assert_eq!(
            titles(GameQuery {
                max_playtime_minutes: Some(0),
                ..Default::default()
            }),
            vec!["Alan Wake 2", "Celeste"]
        );
        assert_eq!(
            titles(GameQuery {
                sort: SortField::Playtime,
                sort_dir: SortDir::Desc,
                limit: Some(1),
                ..Default::default()
            }),
            vec!["Control"]
        );

        let genres = genres(&db).unwrap();
        let horror = genres.iter().find(|g| g.name == "Horror").unwrap();
        assert_eq!(horror.game_count, 2);
        let action = genres.iter().find(|g| g.name == "Action").unwrap();
        assert_eq!(
            titles(GameQuery {
                genre_ids: vec![horror.id, action.id],
                ..Default::default()
            }),
            vec!["Control"]
        );
        assert_eq!(
            titles(GameQuery {
                platforms: vec!["steam".into()],
                ..Default::default()
            }),
            Vec::<String>::new()
        );

        let ov = overview(&db).unwrap();
        assert_eq!(ov.total_games, 3);
        assert_eq!(ov.favorite_games, 1);
        assert_eq!(ov.total_playtime_seconds, 5400);
        assert_eq!(ov.games_played_this_week, 1);
        assert_eq!(ov.most_played.unwrap().game_id, c.summary.id);
        let _ = a;
    }

    #[test]
    fn launcher_link_games() {
        let db = Database::open_in_memory().unwrap();
        let mut i = input("Rainbow Six Siege");
        i.launch_uri = Some(" steam://rungameid/359550 ".into());
        let g = add_manual_game(&db, i, false).unwrap();
        assert_eq!(g.launch_uri.as_deref(), Some("steam://rungameid/359550"));
        assert!(g.summary.is_installed, "startable through its launcher");
        assert!(g.launch.is_none());

        // same link twice -> duplicate
        let mut dup = input("Siege again");
        dup.launch_uri = Some("STEAM://rungameid/359550".into());
        assert!(matches!(
            add_manual_game(&db, dup, true),
            Err(CoreError::Duplicate { .. })
        ));

        // invalid scheme -> validation
        let mut bad = input("Bad");
        bad.launch_uri = Some("https://evil.example".into());
        assert!(matches!(
            add_manual_game(&db, bad, true),
            Err(CoreError::Validation {
                reason: "unsupported_uri",
                ..
            })
        ));

        // removing the link makes the game not startable again
        let upd = update_game(&db, g.summary.id, input("Rainbow Six Siege")).unwrap();
        assert_eq!(upd.launch_uri, None);
        assert!(!upd.summary.is_installed);
    }

    #[test]
    fn handles_a_large_library() {
        let db = Database::open_in_memory().unwrap();
        for n in 0..2000 {
            add_manual_game(
                &db,
                GameInput {
                    title: format!("Game {n:04}"),
                    genres: vec![format!("Genre {}", n % 12)],
                    ..Default::default()
                },
                true,
            )
            .unwrap();
        }
        let start = std::time::Instant::now();
        let all = query_games(
            &db,
            &GameQuery {
                search: Some("game 1".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(all.len(), 1000);
        assert!(
            start.elapsed().as_millis() < 2000,
            "query too slow: {:?}",
            start.elapsed()
        );
    }
}
