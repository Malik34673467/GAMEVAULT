//! StorageService: owns the SQLite connection.

pub mod migrations;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use crate::error::{CoreError, CoreResult};

pub struct Database {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
}

impl Database {
    /// Opens (or creates) the database file and applies pending migrations.
    /// Before migrating an existing database, a copy is written next to it.
    pub fn open(path: &Path) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let existed = path.exists();
        let mut conn = Connection::open(path)?;
        configure(&conn)?;

        if existed && migrations::has_pending(&conn)? {
            let backup = backup_path(path, migrations::current_version(&conn)?);
            log::info!(
                "pending migrations – backing up database to {}",
                backup.display()
            );
            conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])?;
        }
        migrations::migrate(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            path: Some(path.to_path_buf()),
        })
    }

    /// In-memory database for tests.
    pub fn open_in_memory() -> CoreResult<Self> {
        let mut conn = Connection::open_in_memory()?;
        configure(&conn)?;
        migrations::migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: None,
        })
    }

    pub fn conn(&self) -> CoreResult<MutexGuard<'_, Connection>> {
        // A poisoned lock means a panic happened mid-operation; the SQLite
        // transaction was rolled back, so the connection itself is still usable.
        Ok(self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn schema_version(&self) -> CoreResult<i64> {
        migrations::current_version(&*self.conn()?)
    }

    /// Writes a consistent copy of the database to `target` (used by export).
    pub fn backup_to(&self, target: &Path) -> CoreResult<()> {
        if target.exists() {
            return Err(CoreError::validation("target", "already_exists"));
        }
        self.conn()?
            .execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
        Ok(())
    }
}

fn configure(conn: &Connection) -> CoreResult<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5000)?;
    // WAL keeps the UI responsive while background writers are active.
    // In-memory databases report "memory" and ignore this – that is fine.
    let _mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

fn backup_path(db: &Path, version: i64) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = format!(
        "{}.v{}-{}.bak",
        db.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "gamevault.db".into()),
        version,
        stamp
    );
    db.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_file_database_and_reopens_without_data_loss() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data").join("gamevault.db");
        {
            let db = Database::open(&path).unwrap();
            db.conn()
                .unwrap()
                .execute(
                    "INSERT INTO settings(key, value) VALUES ('language', '\"de\"')",
                    [],
                )
                .unwrap();
        }
        let db = Database::open(&path).unwrap();
        let v: String = db
            .conn()
            .unwrap()
            .query_row("SELECT value FROM settings WHERE key='language'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, "\"de\"");
        assert_eq!(db.schema_version().unwrap(), migrations::latest_version());
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let db = Database::open_in_memory().unwrap();
        let err = db
            .conn()
            .unwrap()
            .execute("INSERT INTO game_personal(game_id) VALUES (999)", []);
        assert!(err.is_err());
    }
}
