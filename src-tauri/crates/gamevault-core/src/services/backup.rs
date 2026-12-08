//! Vault backups: copies of the GAMEVAULT database (plus custom artwork)
//! stored *outside* the app data folder – by default in
//! `Documents\GAMEVAULT\Backups`. They survive an uninstall, so a fresh
//! install can bring back the whole library.
//!
//! * Backups are written atomically (temp file + rename) with `VACUUM INTO`.
//! * Automatic backups are pruned; manual ones are never deleted automatically.
//! * A restore happens on the next start, before the database is opened:
//!   the current database is backed up first, then replaced.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::db::{migrations, Database};
use crate::error::{CoreError, CoreResult};
use crate::services::media::unix_to_iso;

const PREFIX: &str = "gamevault-";
const SUFFIX: &str = ".db";
const PENDING_FILE: &str = "restore-pending.json";
const RESULT_FILE: &str = "restore-result.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BackupKind {
    Auto,
    Manual,
    PreRestore,
}

impl BackupKind {
    fn as_str(self) -> &'static str {
        match self {
            BackupKind::Auto => "auto",
            BackupKind::Manual => "manual",
            BackupKind::PreRestore => "pre-restore",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(BackupKind::Auto),
            "manual" => Some(BackupKind::Manual),
            "pre-restore" => Some(BackupKind::PreRestore),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub path: String,
    pub kind: BackupKind,
    pub created_at: String,
    pub size_bytes: i64,
    /// `None` if the file could not be read.
    pub game_count: Option<i64>,
    pub session_count: Option<i64>,
    pub schema_version: Option<i64>,
    /// Created by a newer GAMEVAULT – cannot be restored by this version.
    pub too_new: bool,
}

pub fn default_dir(documents: &Path) -> PathBuf {
    documents.join("GAMEVAULT").join("Backups")
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `gamevault-20261208-201500-auto.db` (UTC).
fn file_name_for(kind: BackupKind, unix: i64) -> String {
    let iso = unix_to_iso(unix);
    let stamp = format!(
        "{}{}{}-{}{}{}",
        &iso[0..4],
        &iso[5..7],
        &iso[8..10],
        &iso[11..13],
        &iso[14..16],
        &iso[17..19]
    );
    format!("{PREFIX}{stamp}-{}{SUFFIX}", kind.as_str())
}

/// Reads kind and UTC time from a backup file name.
fn parse_name(name: &str) -> Option<(BackupKind, String)> {
    let core = name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    let (date, rest) = core.split_at_checked(8)?;
    let rest = rest.strip_prefix('-')?;
    let (time, kind) = rest.split_at_checked(6)?;
    let kind = BackupKind::parse(kind.strip_prefix('-')?)?;
    if !date.chars().chain(time.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let iso = format!(
        "{}-{}-{}T{}:{}:{}.000Z",
        &date[0..4],
        &date[4..6],
        &date[6..8],
        &time[0..2],
        &time[2..4],
        &time[4..6]
    );
    Some((kind, iso))
}

/// Opens a backup read-only and reads what is inside.
fn inspect(path: &Path) -> (Option<i64>, Option<i64>, Option<i64>) {
    let Ok(conn) = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return (None, None, None);
    };
    let version: Option<i64> = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).ok();
    let games: Option<i64> = conn
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .ok();
    let sessions: Option<i64> = conn
        .query_row("SELECT COUNT(*) FROM game_sessions", [], |r| r.get(0))
        .ok();
    (games, sessions, version)
}

/// Copies custom artwork next to the backups (only new or changed files).
fn mirror_custom_artwork(db: &Database, dir: &Path) -> CoreResult<usize> {
    let files: Vec<(i64, String)> = {
        let conn = db.conn()?;
        let mut stmt =
            conn.prepare("SELECT game_id, file_path FROM artwork WHERE source = 'custom'")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut copied = 0;
    for (game_id, file) in files {
        let src = Path::new(&file);
        let (Some(name), Ok(meta)) = (src.file_name(), std::fs::metadata(src)) else {
            continue;
        };
        let target_dir = dir.join("artwork").join(game_id.to_string());
        let target = target_dir.join(name);
        if std::fs::metadata(&target)
            .map(|m| m.len() == meta.len())
            .unwrap_or(false)
        {
            continue;
        }
        std::fs::create_dir_all(&target_dir)?;
        let tmp = target.with_extension("part");
        std::fs::copy(src, &tmp)?;
        std::fs::rename(&tmp, &target)?;
        copied += 1;
    }
    Ok(copied)
}

/// Writes a new backup into `dir`.
pub fn create(db: &Database, dir: &Path, kind: BackupKind) -> CoreResult<BackupInfo> {
    std::fs::create_dir_all(dir)?;
    let mut unix = now_unix();
    let mut name = file_name_for(kind, unix);
    // Two backups within the same second get distinct names.
    while dir.join(&name).exists() {
        unix += 1;
        name = file_name_for(kind, unix);
    }
    let target = dir.join(&name);
    let tmp = dir.join(format!("{name}.part"));
    let _ = std::fs::remove_file(&tmp);
    db.conn()?
        .execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
    std::fs::rename(&tmp, &target)?;
    if let Err(e) = mirror_custom_artwork(db, dir) {
        log::warn!("custom artwork could not be copied to the backup folder: {e}");
    }
    log::info!("backup written: {}", target.display());
    info(&target).ok_or(CoreError::validation("backup", "unreadable"))
}

fn info(path: &Path) -> Option<BackupInfo> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let (kind, created_at) = parse_name(&name)?;
    let size = std::fs::metadata(path).ok()?.len() as i64;
    let (games, sessions, version) = inspect(path);
    Some(BackupInfo {
        path: path.to_string_lossy().into_owned(),
        file_name: name,
        kind,
        created_at,
        size_bytes: size,
        game_count: games,
        session_count: sessions,
        schema_version: version,
        too_new: version
            .map(|v| v > migrations::latest_version())
            .unwrap_or(false),
    })
}

/// All backups in `dir`, newest first.
pub fn list(dir: &Path) -> Vec<BackupInfo> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<BackupInfo> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter_map(|e| info(&e.path()))
        .collect();
    out.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then(b.file_name.cmp(&a.file_name))
    });
    out
}

/// True if the newest automatic backup is older than `hours` (or none exists).
pub fn auto_due(dir: &Path, hours: i64) -> bool {
    let newest = list(dir).into_iter().find(|b| b.kind == BackupKind::Auto);
    match newest {
        None => true,
        Some(b) => b.created_at < unix_to_iso(now_unix() - hours * 3600),
    }
}

/// Keeps the newest `keep` automatic backups. Manual backups stay.
pub fn prune(dir: &Path, keep: usize) -> usize {
    let mut removed = 0;
    for (i, b) in list(dir)
        .into_iter()
        .filter(|b| b.kind != BackupKind::Manual)
        .enumerate()
    {
        if i >= keep && std::fs::remove_file(&b.path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Resolves a backup by its file name – only files inside `dir` that look like backups.
pub fn resolve(dir: &Path, file_name: &str) -> CoreResult<PathBuf> {
    if file_name.contains(['/', '\\']) || parse_name(file_name).is_none() {
        return Err(CoreError::validation("fileName", "invalid_backup"));
    }
    let p = dir.join(file_name);
    if !p.is_file() {
        return Err(CoreError::not_found("backup", file_name));
    }
    Ok(p)
}

pub fn delete(dir: &Path, file_name: &str) -> CoreResult<()> {
    std::fs::remove_file(resolve(dir, file_name)?)?;
    Ok(())
}

/// Checks that a backup is a readable GAMEVAULT database this version can use.
pub fn validate(path: &Path) -> CoreResult<i64> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| CoreError::validation("backup", "unreadable"))?;
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|_| CoreError::validation("backup", "unreadable"))?;
    if check != "ok" {
        return Err(CoreError::validation("backup", "damaged"));
    }
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > migrations::latest_version() {
        return Err(CoreError::SchemaTooNew {
            found: version,
            supported: migrations::latest_version(),
        });
    }
    if version < 1 {
        return Err(CoreError::validation("backup", "not_a_backup"));
    }
    conn.query_row("SELECT COUNT(*) FROM games", [], |r| r.get::<_, i64>(0))
        .map_err(|_| CoreError::validation("backup", "not_a_backup"))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PendingRestore {
    pub source: String,
    pub backup_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOutcome {
    pub ok: bool,
    pub source: String,
    /// Reason key when it failed.
    pub error: Option<String>,
    pub safety_backup: Option<String>,
}

/// Schedules a restore for the next start (after validating the backup).
pub fn request_restore(data_dir: &Path, backup: &Path, backup_dir: &Path) -> CoreResult<()> {
    validate(backup)?;
    std::fs::create_dir_all(data_dir)?;
    let pending = PendingRestore {
        source: backup.to_string_lossy().into_owned(),
        backup_dir: backup_dir.to_string_lossy().into_owned(),
    };
    std::fs::write(data_dir.join(PENDING_FILE), serde_json::to_vec(&pending)?)?;
    Ok(())
}

fn copy_dir_missing(src: &Path, dst: &Path) -> std::io::Result<()> {
    for e in std::fs::read_dir(src)?.flatten() {
        let from = e.path();
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            std::fs::create_dir_all(&to)?;
            copy_dir_missing(&from, &to)?;
        } else if !to.exists() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Runs a scheduled restore. Call at startup *before* opening the database.
pub fn apply_pending_restore(
    data_dir: &Path,
    db_file: &Path,
    artwork_dir: &Path,
) -> Option<RestoreOutcome> {
    let pending_path = data_dir.join(PENDING_FILE);
    let raw = std::fs::read(&pending_path).ok()?;
    // Remove first, so a failing restore can never loop.
    let _ = std::fs::remove_file(&pending_path);
    let pending: PendingRestore = match serde_json::from_slice(&raw) {
        Ok(p) => p,
        Err(_) => {
            return Some(RestoreOutcome {
                ok: false,
                source: String::new(),
                error: Some("unreadable".into()),
                safety_backup: None,
            })
        }
    };
    let outcome = (|| -> CoreResult<Option<String>> {
        let source = Path::new(&pending.source);
        validate(source)?;
        let backup_dir = Path::new(&pending.backup_dir);
        // 1. Keep the current state as a backup.
        let mut safety = None;
        if db_file.exists() {
            let current = Connection::open(db_file)?;
            std::fs::create_dir_all(backup_dir)?;
            let name = file_name_for(BackupKind::PreRestore, now_unix());
            let target = backup_dir.join(&name);
            current.execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
            drop(current);
            safety = Some(name);
        }
        // 2. Replace the database atomically.
        let tmp = db_file.with_extension("db.restore");
        std::fs::copy(source, &tmp)?;
        for ext in ["db-wal", "db-shm"] {
            let _ = std::fs::remove_file(db_file.with_extension(ext));
        }
        std::fs::rename(&tmp, db_file)?;
        // 3. Bring back custom artwork kept next to the backups.
        let art = backup_dir.join("artwork");
        if art.is_dir() {
            std::fs::create_dir_all(artwork_dir)?;
            if let Err(e) = copy_dir_missing(&art, artwork_dir) {
                log::warn!("artwork could not be restored completely: {e}");
            }
        }
        Ok(safety)
    })();
    let result = match outcome {
        Ok(safety) => {
            log::info!("database restored from {}", pending.source);
            RestoreOutcome {
                ok: true,
                source: pending.source,
                error: None,
                safety_backup: safety,
            }
        }
        Err(e) => {
            log::error!("restore failed: {e}");
            RestoreOutcome {
                ok: false,
                source: pending.source,
                error: Some(e.code().to_string()),
                safety_backup: None,
            }
        }
    };
    let _ = std::fs::write(
        data_dir.join(RESULT_FILE),
        serde_json::to_vec(&result).unwrap_or_default(),
    );
    Some(result)
}

/// Result of the last restore (shown once by the UI, then cleared).
pub fn take_restore_result(data_dir: &Path) -> Option<RestoreOutcome> {
    let path = data_dir.join(RESULT_FILE);
    let raw = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice(&raw).ok()
}

/// After a restore or a move of the data folder: points artwork records to
/// files in the current artwork folder; drops records whose file is gone
/// (Steam images are downloaded again automatically).
pub fn repair_artwork_paths(db: &Database, artwork_dir: &Path) -> CoreResult<usize> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let rows: Vec<(i64, i64, String)> = {
        let mut stmt = tx.prepare("SELECT id, game_id, file_path FROM artwork")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut changed = 0;
    for (id, game_id, file) in rows {
        if Path::new(&file).is_file() {
            continue;
        }
        let name = Path::new(&file.replace('\\', "/"))
            .file_name()
            .map(|n| n.to_os_string());
        let candidate = name.map(|n| artwork_dir.join(game_id.to_string()).join(n));
        match candidate.filter(|c| c.is_file()) {
            Some(c) => {
                tx.execute(
                    "UPDATE artwork SET file_path = ?2 WHERE id = ?1",
                    rusqlite::params![id, c.to_string_lossy()],
                )?;
            }
            None => {
                tx.execute("DELETE FROM artwork WHERE id = ?1", [id])?;
                tx.execute(
                    "DELETE FROM provider_fetches WHERE game_id = ?1 AND what = 'artwork'",
                    [game_id],
                )?;
            }
        }
        changed += 1;
    }
    tx.commit()?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::library;

    fn seeded(path: &Path) -> Database {
        let db = Database::open(path).unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'Hades', 'hades', 'manual'), (2, 'Celeste', 'celeste', 'manual');
                 INSERT INTO game_personal(game_id) VALUES (1), (2);",
            )
            .unwrap();
        db
    }

    #[test]
    fn names_round_trip() {
        let n = file_name_for(BackupKind::PreRestore, 1_764_000_000);
        assert_eq!(n, "gamevault-20251124-160000-pre-restore.db");
        assert_eq!(
            parse_name(&n),
            Some((BackupKind::PreRestore, "2025-11-24T16:00:00.000Z".into()))
        );
        assert_eq!(parse_name("gamevault-2025-x.db"), None);
        assert_eq!(parse_name("other.db"), None);
    }

    #[test]
    fn creates_lists_prunes_and_protects_manual_backups() {
        let tmp = tempfile::tempdir().unwrap();
        let db = seeded(&tmp.path().join("data").join("gamevault.db"));
        let dir = tmp.path().join("Backups");
        let manual = create(&db, &dir, BackupKind::Manual).unwrap();
        assert_eq!(manual.game_count, Some(2));
        assert!(!manual.too_new);
        for _ in 0..4 {
            create(&db, &dir, BackupKind::Auto).unwrap();
        }
        assert_eq!(list(&dir).len(), 5);
        assert!(!auto_due(&dir, 24));
        assert_eq!(prune(&dir, 2), 2);
        let left = list(&dir);
        assert_eq!(left.len(), 3);
        assert!(left.iter().any(|b| b.kind == BackupKind::Manual));
        assert!(resolve(&dir, "../gamevault.db").is_err());
        assert!(resolve(&dir, "x.db").is_err());
        delete(&dir, &manual.file_name).unwrap();
        assert_eq!(list(&dir).len(), 2);
        assert!(auto_due(&tmp.path().join("empty"), 24));
    }

    #[test]
    fn restore_after_reinstall_brings_everything_back() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let db_file = data.join("gamevault.db");
        let art = data.join("artwork");
        let backups = tmp
            .path()
            .join("Documents")
            .join("GAMEVAULT")
            .join("Backups");

        // old install with custom cover
        let db = seeded(&db_file);
        std::fs::create_dir_all(art.join("1")).unwrap();
        let cover = art.join("1").join("custom-cover.png");
        std::fs::write(&cover, [0x89, b'P', b'N', b'G']).unwrap();
        db.conn()
            .unwrap()
            .execute(
                "INSERT INTO artwork(game_id, kind, source, file_path) VALUES (1, 'cover', 'custom', ?1)",
                [cover.to_string_lossy()],
            )
            .unwrap();
        let backup = create(&db, &backups, BackupKind::Auto).unwrap();
        drop(db);

        // uninstall deletes the app data, reinstall starts empty
        std::fs::remove_dir_all(&data).unwrap();
        let fresh = Database::open(&db_file).unwrap();
        assert_eq!(library::overview(&fresh).unwrap().total_games, 0);
        drop(fresh);

        request_restore(&data, Path::new(&backup.path), &backups).unwrap();
        let outcome = apply_pending_restore(&data, &db_file, &art).unwrap();
        assert!(outcome.ok, "{outcome:?}");
        assert!(
            outcome.safety_backup.is_some(),
            "the empty state was kept as well"
        );
        assert!(
            apply_pending_restore(&data, &db_file, &art).is_none(),
            "runs only once"
        );
        assert!(take_restore_result(&data).unwrap().ok);

        let restored = Database::open(&db_file).unwrap();
        assert_eq!(library::overview(&restored).unwrap().total_games, 2);
        assert_eq!(
            repair_artwork_paths(&restored, &art).unwrap(),
            0,
            "same paths still valid"
        );
        assert!(
            cover.is_file(),
            "custom artwork came back from the backup folder"
        );
        assert!(library::get_game(&restored, 1)
            .unwrap()
            .summary
            .cover_path
            .is_some());
    }

    #[test]
    fn broken_or_foreign_files_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = tmp.path().join("gamevault-20260101-000000-manual.db");
        std::fs::write(&bad, b"not a database").unwrap();
        assert!(validate(&bad).is_err());
        assert!(request_restore(tmp.path(), &bad, tmp.path()).is_err());
        let info = list(tmp.path());
        assert_eq!(info[0].game_count, None);

        let newer = tmp.path().join("gamevault-20260102-000000-manual.db");
        let c = Connection::open(&newer).unwrap();
        c.execute_batch("PRAGMA user_version = 99; CREATE TABLE games(id INTEGER);")
            .unwrap();
        drop(c);
        assert_eq!(validate(&newer).unwrap_err().code(), "schema_too_new");
        assert!(list(tmp.path())[0].too_new);
    }

    #[test]
    fn repairs_moved_artwork_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let db = seeded(&tmp.path().join("gamevault.db"));
        let art = tmp.path().join("artwork");
        std::fs::create_dir_all(art.join("1")).unwrap();
        std::fs::write(art.join("1").join("steam-cover.jpg"), [0xFF, 0xD8, 0xFF]).unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO artwork(game_id, kind, source, file_path) VALUES
                   (1, 'cover', 'provider', 'C:\\Users\\Old\\AppData\\artwork\\1\\steam-cover.jpg'),
                   (2, 'cover', 'provider', 'C:\\Users\\Old\\AppData\\artwork\\2\\steam-cover.jpg');",
            )
            .unwrap();
        assert_eq!(repair_artwork_paths(&db, &art).unwrap(), 2);
        assert!(library::get_game(&db, 1)
            .unwrap()
            .summary
            .cover_path
            .unwrap()
            .starts_with(&*art.to_string_lossy()));
        assert_eq!(library::get_game(&db, 2).unwrap().summary.cover_path, None);
    }
}
