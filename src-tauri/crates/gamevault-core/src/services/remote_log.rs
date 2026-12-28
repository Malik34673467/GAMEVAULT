//! What the phones did on this PC: who, what, when – shown on the Remote page.
//! Never contains contents (clipboard text, file contents), only names.

use rusqlite::params;
use serde::Serialize;
use serde_json::Value;

use crate::db::Database;
use crate::error::CoreResult;

/// Older entries are removed.
pub const KEEP: i64 = 500;
/// A phone that reconnects within this time is not written down again.
const CONNECT_AGAIN_SECS: i64 = 600;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: i64,
    pub at: String,
    pub device_id: String,
    pub device_name: String,
    pub action: String,
    pub detail: Option<String>,
    pub ok: bool,
}

/// Requests that change something or read something private. Everything else (status,
/// lists, covers …) runs all the time and would only hide the interesting entries.
pub fn worth_noting(method: &str, p: &Value) -> bool {
    match method {
        "launchGame" | "launchProgram" | "closeGame" | "power" | "lockPc" | "downloadAdd"
        | "downloadCancel" | "clipboardGet" | "mirrorStart" | "screenStart" | "fileOpen"
        | "uploadFinish" | "settingsSet" | "ruleRun" | "saveBackup" | "guardianScan" => true,
        // The automatic sync would write an entry for every copied word.
        "clipboardSet" => p.get("auto").and_then(Value::as_bool) != Some(true),
        _ => false,
    }
}

pub fn add(
    db: &Database,
    device_id: &str,
    device_name: &str,
    action: &str,
    detail: Option<&str>,
    ok: bool,
) -> CoreResult<()> {
    let detail = detail.map(|d| {
        d.chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect::<String>()
    });
    let detail = detail.filter(|d| !d.is_empty());
    let conn = db.conn()?;
    // The phone repeats a request after a short drop (e.g. to go on sharing its screen).
    let again: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM remote_log
           WHERE id = (SELECT MAX(id) FROM remote_log WHERE device_id = ?1)
             AND action = ?2 AND detail IS ?3 AND ok = ?4
             AND at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-20 seconds'))",
        params![device_id, action, detail, ok],
        |r| r.get(0),
    )?;
    if again {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO remote_log(device_id, device_name, action, detail, ok) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![device_id, device_name, action, detail, ok],
    )?;
    conn.execute(
        "DELETE FROM remote_log WHERE id <= (SELECT MAX(id) FROM remote_log) - ?1",
        [KEEP],
    )?;
    Ok(())
}

/// A phone connected. Short drops are left out. Returns whether something was written.
pub fn connected(db: &Database, device_id: &str, name: &str, route: &str) -> CoreResult<bool> {
    let recent: bool = db.conn()?.query_row(
        "SELECT EXISTS (SELECT 1 FROM remote_log WHERE device_id = ?1 AND action = 'connect'
           AND detail = ?2 AND at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?3))",
        params![device_id, route, format!("-{CONNECT_AGAIN_SECS} seconds")],
        |r| r.get(0),
    )?;
    if !recent {
        add(db, device_id, name, "connect", Some(route), true)?;
    }
    Ok(!recent)
}

/// Newest first; optionally only one phone.
pub fn list(db: &Database, device_id: Option<&str>, limit: u32) -> CoreResult<Vec<Entry>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT id, at, device_id, device_name, action, detail, ok FROM remote_log
         WHERE ?1 IS NULL OR device_id = ?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = st.query_map(params![device_id, limit.min(KEEP as u32)], |r| {
        Ok(Entry {
            id: r.get(0)?,
            at: r.get(1)?,
            device_id: r.get(2)?,
            device_name: r.get(3)?,
            action: r.get(4)?,
            detail: r.get(5)?,
            ok: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn clear(db: &Database) -> CoreResult<()> {
    db.conn()?.execute("DELETE FROM remote_log", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_down_filters_and_forgets() {
        let db = Database::open_in_memory().unwrap();
        add(&db, "a", "S24", "launchGame", Some("Portal\n2"), true).unwrap();
        add(&db, "b", "Pixel", "power", Some("shutdown"), false).unwrap();
        let all = list(&db, None, 50).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].device_name.as_str(), all[0].ok),
            ("Pixel", false),
            "newest first"
        );
        let a = list(&db, Some("a"), 50).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].detail.as_deref(), Some("Portal2"));
        add(&db, "a", "S24", "launchGame", Some("Portal\n2"), true).unwrap();
        assert_eq!(
            list(&db, Some("a"), 50).unwrap().len(),
            1,
            "same thing at once"
        );
        for i in 0..KEEP + 20 {
            add(&db, "a", "S24", "lockPc", Some(&i.to_string()), true).unwrap();
        }
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM remote_log", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, KEEP);
        clear(&db).unwrap();
        assert!(list(&db, None, 50).unwrap().is_empty());
    }

    #[test]
    fn short_drops_are_not_repeated() {
        let db = Database::open_in_memory().unwrap();
        assert!(connected(&db, "a", "S24", "wlan").unwrap());
        assert!(!connected(&db, "a", "S24", "wlan").unwrap());
        assert!(
            connected(&db, "a", "S24", "usb").unwrap(),
            "another way in is worth a line"
        );
    }

    #[test]
    fn everyday_requests_stay_out() {
        assert!(worth_noting("power", &json!({})));
        assert!(worth_noting("clipboardSet", &json!({ "text": "x" })));
        assert!(!worth_noting("clipboardSet", &json!({ "auto": true })));
        for m in ["status", "hw", "cover", "games", "uploadChunk", "fileRead"] {
            assert!(!worth_noting(m, &json!({})), "{m}");
        }
    }
}
