//! ChallengeService: personal goals, kept apart from official achievements.
//!
//! * `playtime` – reach N minutes in a game (checked automatically),
//! * `complete` – mark the game as completed (checked automatically),
//! * `custom`   – any personal goal, ticked off by the user.
//!
//! Once reached, a challenge stays completed.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

const MAX_TITLE: usize = 100;
const MAX_NOTES: usize = 1000;
const MAX_TARGET_MINUTES: i64 = 100_000 * 60;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ChallengeKind {
    Complete,
    Playtime,
    Custom,
}

impl ChallengeKind {
    fn as_str(self) -> &'static str {
        match self {
            ChallengeKind::Complete => "complete",
            ChallengeKind::Playtime => "playtime",
            ChallengeKind::Custom => "custom",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "complete" => ChallengeKind::Complete,
            "playtime" => ChallengeKind::Playtime,
            _ => ChallengeKind::Custom,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub id: i64,
    pub game_id: Option<i64>,
    pub game_title: Option<String>,
    pub title: String,
    pub kind: ChallengeKind,
    pub target_minutes: Option<i64>,
    pub notes: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    /// Current playtime in minutes (playtime challenges).
    pub progress_minutes: Option<i64>,
    /// 0.0 – 1.0
    pub progress: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeInput {
    #[serde(default)]
    pub game_id: Option<i64>,
    pub title: String,
    pub kind: ChallengeKind,
    #[serde(default)]
    pub target_minutes: Option<i64>,
    #[serde(default)]
    pub notes: Option<String>,
}

struct Clean {
    game_id: Option<i64>,
    title: String,
    kind: ChallengeKind,
    target: Option<i64>,
    notes: Option<String>,
}

fn clean(conn: &Connection, i: ChallengeInput) -> CoreResult<Clean> {
    let title = i.title.trim().to_string();
    if title.is_empty() {
        return Err(CoreError::validation("title", "title_empty"));
    }
    if title.chars().count() > MAX_TITLE {
        return Err(CoreError::validation("title", "too_long"));
    }
    let notes = i
        .notes
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    if notes
        .as_ref()
        .map(|n| n.chars().count() > MAX_NOTES)
        .unwrap_or(false)
    {
        return Err(CoreError::validation("notes", "too_long"));
    }
    if let Some(g) = i.game_id {
        crate::services::library::ensure_exists(conn, g)?;
    }
    let target = match i.kind {
        ChallengeKind::Playtime => {
            let t = i
                .target_minutes
                .ok_or(CoreError::validation("targetMinutes", "required"))?;
            if !(1..=MAX_TARGET_MINUTES).contains(&t) {
                return Err(CoreError::validation("targetMinutes", "out_of_range"));
            }
            Some(t)
        }
        _ => None,
    };
    if i.kind != ChallengeKind::Custom && i.game_id.is_none() {
        return Err(CoreError::validation("gameId", "required"));
    }
    Ok(Clean {
        game_id: i.game_id,
        title,
        kind: i.kind,
        target,
        notes,
    })
}

fn effective_minutes(conn: &Connection, game_id: i64) -> CoreResult<i64> {
    Ok(conn.query_row(
        "SELECT MAX(
           COALESCE((SELECT SUM(duration_seconds) FROM game_sessions WHERE game_id = ?1 AND duration_seconds IS NOT NULL), 0),
           COALESCE((SELECT MAX(minutes) * 60 FROM external_playtime WHERE game_id = ?1), 0)) / 60",
        [game_id],
        |r| r.get(0),
    )?)
}

/// Marks automatically reached challenges as completed.
fn evaluate(conn: &Connection) -> CoreResult<()> {
    let open: Vec<(i64, String, Option<i64>, Option<i64>)> = {
        let mut stmt = conn.prepare(
            "SELECT id, kind, game_id, target_minutes FROM challenges WHERE completed_at IS NULL AND kind <> 'custom'",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (id, kind, game_id, target) in open {
        let Some(game_id) = game_id else { continue };
        let reached = match kind.as_str() {
            "playtime" => effective_minutes(conn, game_id)? >= target.unwrap_or(i64::MAX),
            "complete" => conn
                .query_row(
                    "SELECT completion_status = 'completed' FROM game_personal WHERE game_id = ?1",
                    [game_id],
                    |r| r.get::<_, bool>(0),
                )
                .optional()?
                .unwrap_or(false),
            _ => false,
        };
        if reached {
            conn.execute(
                "UPDATE challenges SET completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
                [id],
            )?;
        }
    }
    Ok(())
}

fn read(conn: &Connection, where_sql: &str, arg: Option<i64>) -> CoreResult<Vec<Challenge>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT c.id, c.game_id, g.title, c.title, c.kind, c.target_minutes, c.notes, c.completed_at, c.created_at
         FROM challenges c LEFT JOIN games g ON g.id = c.game_id
         WHERE {where_sql}
         ORDER BY c.completed_at IS NOT NULL, c.completed_at DESC, c.created_at DESC"
    ))?;
    let rows: Vec<_> = stmt
        .query_map([arg], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, String>(8)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for (id, game_id, game_title, title, kind, target, notes, completed_at, created_at) in rows {
        let kind = ChallengeKind::parse(&kind);
        let progress_minutes = match (kind, game_id) {
            (ChallengeKind::Playtime, Some(g)) => Some(effective_minutes(conn, g)?),
            _ => None,
        };
        let progress = if completed_at.is_some() {
            1.0
        } else {
            match (progress_minutes, target) {
                (Some(p), Some(t)) if t > 0 => (p as f64 / t as f64).min(1.0),
                _ => 0.0,
            }
        };
        out.push(Challenge {
            id,
            game_id,
            game_title,
            title,
            kind,
            target_minutes: target,
            notes,
            completed_at,
            created_at,
            progress_minutes,
            progress,
        });
    }
    Ok(out)
}

pub fn list(db: &Database, game_id: Option<i64>) -> CoreResult<Vec<Challenge>> {
    let conn = db.conn()?;
    evaluate(&conn)?;
    read(&conn, "(?1 IS NULL OR c.game_id = ?1)", game_id)
}

fn get(conn: &Connection, id: i64) -> CoreResult<Challenge> {
    read(conn, "c.id = ?1", Some(id))?
        .pop()
        .ok_or_else(|| CoreError::not_found("challenge", id))
}

pub fn create(db: &Database, input: ChallengeInput) -> CoreResult<Challenge> {
    let conn = db.conn()?;
    let c = clean(&conn, input)?;
    conn.execute(
        "INSERT INTO challenges(game_id, title, kind, target_minutes, notes) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![c.game_id, c.title, c.kind.as_str(), c.target, c.notes],
    )?;
    let id = conn.last_insert_rowid();
    evaluate(&conn)?;
    get(&conn, id)
}

pub fn update(db: &Database, id: i64, input: ChallengeInput) -> CoreResult<Challenge> {
    let conn = db.conn()?;
    let c = clean(&conn, input)?;
    let n = conn.execute(
        "UPDATE challenges SET game_id = ?2, title = ?3, kind = ?4, target_minutes = ?5, notes = ?6 WHERE id = ?1",
        params![id, c.game_id, c.title, c.kind.as_str(), c.target, c.notes],
    )?;
    if n == 0 {
        return Err(CoreError::not_found("challenge", id));
    }
    evaluate(&conn)?;
    get(&conn, id)
}

/// Ticks a challenge off by hand (or reopens it).
pub fn set_done(db: &Database, id: i64, done: bool) -> CoreResult<Challenge> {
    let conn = db.conn()?;
    let n = conn.execute(
        "UPDATE challenges SET completed_at = CASE WHEN ?2 THEN COALESCE(completed_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) ELSE NULL END
         WHERE id = ?1",
        params![id, done],
    )?;
    if n == 0 {
        return Err(CoreError::not_found("challenge", id));
    }
    get(&conn, id)
}

pub fn delete(db: &Database, id: i64) -> CoreResult<()> {
    let n = db
        .conn()?
        .execute("DELETE FROM challenges WHERE id = ?1", [id])?;
    if n == 0 {
        return Err(CoreError::not_found("challenge", id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(kind: ChallengeKind, game: Option<i64>, target: Option<i64>) -> ChallengeInput {
        ChallengeInput {
            game_id: game,
            title: "Ziel".into(),
            kind,
            target_minutes: target,
            notes: None,
        }
    }

    #[test]
    fn playtime_and_completion_are_checked_automatically() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'Hades', 'hades', 'manual');
                 INSERT INTO game_personal(game_id) VALUES (1);
                 INSERT INTO game_sessions(game_id, started_at, duration_seconds, status)
                   VALUES (1, '2026-11-01T10:00:00Z', 3000, 'completed');",
            )
            .unwrap();
        let p = create(&db, input(ChallengeKind::Playtime, Some(1), Some(100))).unwrap();
        assert_eq!(p.progress_minutes, Some(50));
        assert!((p.progress - 0.5).abs() < 1e-9);
        assert!(p.completed_at.is_none());
        let c = create(&db, input(ChallengeKind::Complete, Some(1), None)).unwrap();
        assert!(c.completed_at.is_none());

        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO external_playtime(game_id, source, minutes) VALUES (1, 'steam', 120);
                 UPDATE game_personal SET completion_status = 'completed' WHERE game_id = 1;",
            )
            .unwrap();
        let all = list(&db, Some(1)).unwrap();
        assert!(all.iter().all(|c| c.completed_at.is_some()));
        assert!(all.iter().all(|c| (c.progress - 1.0).abs() < 1e-9));
    }

    #[test]
    fn custom_challenges_and_validation() {
        let db = Database::open_in_memory().unwrap();
        let c = create(&db, input(ChallengeKind::Custom, None, None)).unwrap();
        assert_eq!(c.progress, 0.0);
        let done = set_done(&db, c.id, true).unwrap();
        assert!(done.completed_at.is_some());
        assert!(set_done(&db, c.id, false).unwrap().completed_at.is_none());

        assert!(
            create(&db, input(ChallengeKind::Playtime, None, Some(10))).is_err(),
            "game required"
        );
        db.conn()
            .unwrap()
            .execute("INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'X', 'x', 'manual')", [])
            .unwrap();
        assert!(
            create(&db, input(ChallengeKind::Playtime, Some(1), None)).is_err(),
            "target required"
        );
        assert!(create(&db, input(ChallengeKind::Playtime, Some(1), Some(0))).is_err());
        assert!(
            create(&db, input(ChallengeKind::Custom, Some(99), None)).is_err(),
            "unknown game"
        );
        let mut blank = input(ChallengeKind::Custom, None, None);
        blank.title = "  ".into();
        assert!(create(&db, blank).is_err());
        delete(&db, c.id).unwrap();
        assert!(delete(&db, c.id).is_err());
    }
}
