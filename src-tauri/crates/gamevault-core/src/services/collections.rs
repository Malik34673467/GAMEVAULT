//! Collections: user-defined groups of games.
//! Deleting a collection never deletes a game.

use rusqlite::{params, OptionalExtension};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::models::Collection;
use crate::services::library::ensure_exists;

const MAX_NAME: usize = 60;

fn clean_name(name: &str) -> CoreResult<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err(CoreError::validation("name", "empty"));
    }
    if n.chars().count() > MAX_NAME {
        return Err(CoreError::validation("name", "too_long"));
    }
    Ok(n)
}

fn map_unique(e: rusqlite::Error) -> CoreError {
    match &e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            CoreError::validation("name", "already_exists")
        }
        _ => CoreError::Database(e),
    }
}

pub fn list(db: &Database) -> CoreResult<Vec<Collection>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.sort_order, c.cover_game_id,
            (SELECT COUNT(*) FROM collection_games cg WHERE cg.collection_id = c.id),
            (SELECT a.file_path FROM artwork a
               WHERE a.kind = 'cover' AND a.game_id = COALESCE(c.cover_game_id,
                 (SELECT cg.game_id FROM collection_games cg JOIN artwork a2
                    ON a2.game_id = cg.game_id AND a2.kind = 'cover'
                  WHERE cg.collection_id = c.id ORDER BY cg.added_at LIMIT 1))
               ORDER BY a.source = 'custom' DESC LIMIT 1)
         FROM collections c ORDER BY c.sort_order, c.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Collection {
            id: r.get(0)?,
            name: r.get(1)?,
            sort_order: r.get(2)?,
            cover_game_id: r.get(3)?,
            game_count: r.get(4)?,
            cover_path: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create(db: &Database, name: &str) -> CoreResult<i64> {
    let name = clean_name(name)?;
    let conn = db.conn()?;
    let next: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM collections",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO collections(name, sort_order) VALUES (?1, ?2)",
        params![name, next],
    )
    .map_err(map_unique)?;
    Ok(conn.last_insert_rowid())
}

pub fn rename(db: &Database, id: i64, name: &str) -> CoreResult<()> {
    let name = clean_name(name)?;
    let conn = db.conn()?;
    let n = conn
        .execute(
            "UPDATE collections SET name = ?2 WHERE id = ?1",
            params![id, name],
        )
        .map_err(map_unique)?;
    if n == 0 {
        return Err(CoreError::not_found("collection", id));
    }
    Ok(())
}

pub fn delete(db: &Database, id: i64) -> CoreResult<()> {
    let conn = db.conn()?;
    // collection_games rows cascade; games themselves are untouched.
    let n = conn.execute("DELETE FROM collections WHERE id = ?1", [id])?;
    if n == 0 {
        return Err(CoreError::not_found("collection", id));
    }
    Ok(())
}

/// Stores the given order. Ids not listed keep their relative order after the listed ones.
pub fn reorder(db: &Database, ordered_ids: &[i64]) -> CoreResult<()> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let existing: Vec<i64> = {
        let mut stmt = tx.prepare("SELECT id FROM collections ORDER BY sort_order, id")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut order: Vec<i64> = ordered_ids
        .iter()
        .copied()
        .filter(|id| existing.contains(id))
        .collect();
    order.dedup();
    for id in existing {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    for (pos, id) in order.iter().enumerate() {
        tx.execute(
            "UPDATE collections SET sort_order = ?2 WHERE id = ?1",
            params![id, pos as i64],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn add_games(db: &Database, collection_id: i64, game_ids: &[i64]) -> CoreResult<()> {
    let mut conn = db.conn()?;
    ensure_collection(&conn, collection_id)?;
    let tx = conn.transaction()?;
    for gid in game_ids {
        ensure_exists(&tx, *gid)?;
        tx.execute(
            "INSERT OR IGNORE INTO collection_games(collection_id, game_id) VALUES (?1, ?2)",
            params![collection_id, gid],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn remove_game(db: &Database, collection_id: i64, game_id: i64) -> CoreResult<()> {
    let conn = db.conn()?;
    ensure_collection(&conn, collection_id)?;
    conn.execute(
        "DELETE FROM collection_games WHERE collection_id = ?1 AND game_id = ?2",
        params![collection_id, game_id],
    )?;
    conn.execute(
        "UPDATE collections SET cover_game_id = NULL WHERE id = ?1 AND cover_game_id = ?2",
        params![collection_id, game_id],
    )?;
    Ok(())
}

/// Chooses which game's cover represents the collection (`None` = automatic).
pub fn set_cover(db: &Database, collection_id: i64, game_id: Option<i64>) -> CoreResult<()> {
    let conn = db.conn()?;
    ensure_collection(&conn, collection_id)?;
    if let Some(gid) = game_id {
        let member: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM collection_games WHERE collection_id = ?1 AND game_id = ?2",
                params![collection_id, gid],
                |r| r.get(0),
            )
            .optional()?;
        if member.is_none() {
            return Err(CoreError::validation("gameId", "not_in_collection"));
        }
    }
    conn.execute(
        "UPDATE collections SET cover_game_id = ?2 WHERE id = ?1",
        params![collection_id, game_id],
    )?;
    Ok(())
}

fn ensure_collection(conn: &rusqlite::Connection, id: i64) -> CoreResult<()> {
    let found: Option<i64> = conn
        .query_row("SELECT id FROM collections WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    found
        .map(|_| ())
        .ok_or_else(|| CoreError::not_found("collection", id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::library::{self, tests::input};

    #[test]
    fn collection_lifecycle_never_deletes_games() {
        let db = Database::open_in_memory().unwrap();
        let g1 = library::add_manual_game(&db, input("Portal 2"), false)
            .unwrap()
            .summary
            .id;
        let g2 = library::add_manual_game(&db, input("It Takes Two"), false)
            .unwrap()
            .summary
            .id;

        let coop = create(&db, "  Koop  ").unwrap();
        let backlog = create(&db, "Backlog").unwrap();
        assert!(matches!(
            create(&db, "koop"),
            Err(CoreError::Validation {
                reason: "already_exists",
                ..
            })
        ));
        assert!(matches!(
            create(&db, " "),
            Err(CoreError::Validation {
                reason: "empty",
                ..
            })
        ));

        add_games(&db, coop, &[g1, g2, g1]).unwrap();
        assert!(add_games(&db, coop, &[999]).is_err());
        let list1 = list(&db).unwrap();
        assert_eq!(list1[0].name, "Koop");
        assert_eq!(list1[0].game_count, 2);

        rename(&db, coop, "Co-op").unwrap();
        reorder(&db, &[backlog]).unwrap();
        let names: Vec<_> = list(&db).unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(names, vec!["Backlog", "Co-op"]);

        set_cover(&db, coop, Some(g2)).unwrap();
        assert!(set_cover(&db, backlog, Some(g2)).is_err());
        remove_game(&db, coop, g2).unwrap();
        let c = list(&db)
            .unwrap()
            .into_iter()
            .find(|c| c.id == coop)
            .unwrap();
        assert_eq!(c.game_count, 1);
        assert_eq!(c.cover_game_id, None);

        delete(&db, coop).unwrap();
        assert_eq!(library::overview(&db).unwrap().total_games, 2);
        assert!(delete(&db, coop).is_err());
    }

    #[test]
    fn removing_a_game_removes_it_from_collections() {
        let db = Database::open_in_memory().unwrap();
        let g = library::add_manual_game(&db, input("Outer Wilds"), false)
            .unwrap()
            .summary
            .id;
        let c = create(&db, "Favoriten").unwrap();
        add_games(&db, c, &[g]).unwrap();
        library::remove_game(&db, g).unwrap();
        assert_eq!(list(&db).unwrap()[0].game_count, 0);
    }
}
