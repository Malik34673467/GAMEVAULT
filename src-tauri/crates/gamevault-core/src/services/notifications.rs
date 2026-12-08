//! NotificationService: in-app notification history.
//! Notifications store a `kind` and parameters; the UI translates them.

use rusqlite::{params, Connection};
use serde_json::Value;

use crate::db::Database;
use crate::error::CoreResult;
use crate::models::Notification;

const MAX_STORED: i64 = 200;

/// Adds a notification. Identical unread notifications are not repeated.
pub fn push(conn: &Connection, kind: &str, params_json: Value) -> CoreResult<()> {
    let params_str = serde_json::to_string(&params_json)?;
    let duplicate: i64 = conn.query_row(
        "SELECT COUNT(*) FROM notifications WHERE kind = ?1 AND params = ?2 AND is_read = 0",
        params![kind, params_str],
        |r| r.get(0),
    )?;
    if duplicate > 0 {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO notifications(kind, params) VALUES (?1, ?2)",
        params![kind, params_str],
    )?;
    // Keep the history bounded.
    conn.execute(
        "DELETE FROM notifications WHERE id NOT IN (SELECT id FROM notifications ORDER BY id DESC LIMIT ?1)",
        [MAX_STORED],
    )?;
    Ok(())
}

pub fn list(db: &Database) -> CoreResult<Vec<Notification>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, kind, params, is_read, created_at FROM notifications ORDER BY id DESC LIMIT 100",
    )?;
    let rows = stmt.query_map([], |r| {
        let raw: String = r.get(2)?;
        Ok(Notification {
            id: r.get(0)?,
            kind: r.get(1)?,
            params: serde_json::from_str(&raw).unwrap_or(Value::Null),
            is_read: r.get::<_, i64>(3)? == 1,
            created_at: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// `None` marks all as read.
pub fn mark_read(db: &Database, id: Option<i64>) -> CoreResult<()> {
    let conn = db.conn()?;
    match id {
        Some(id) => conn.execute("UPDATE notifications SET is_read = 1 WHERE id = ?1", [id])?,
        None => conn.execute("UPDATE notifications SET is_read = 1", [])?,
    };
    Ok(())
}

/// `None` clears all.
pub fn clear(db: &Database, id: Option<i64>) -> CoreResult<()> {
    let conn = db.conn()?;
    match id {
        Some(id) => conn.execute("DELETE FROM notifications WHERE id = ?1", [id])?,
        None => conn.execute("DELETE FROM notifications", [])?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn push_list_read_clear() {
        let db = Database::open_in_memory().unwrap();
        {
            let c = db.conn().unwrap();
            push(&c, "game_added", json!({"gameId": 1, "title": "A"})).unwrap();
            push(&c, "game_added", json!({"gameId": 1, "title": "A"})).unwrap(); // repeated -> ignored
            push(&c, "game_added", json!({"gameId": 2, "title": "B"})).unwrap();
        }
        let all = list(&db).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].params["title"], "B");
        mark_read(&db, Some(all[0].id)).unwrap();
        assert!(list(&db).unwrap()[0].is_read);
        mark_read(&db, None).unwrap();
        assert!(list(&db).unwrap().iter().all(|n| n.is_read));
        clear(&db, Some(all[0].id)).unwrap();
        assert_eq!(list(&db).unwrap().len(), 1);
        clear(&db, None).unwrap();
        assert!(list(&db).unwrap().is_empty());
    }
}
