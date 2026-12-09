//! GAMEVAULT Guardian: a compact file inventory per registered application,
//! change detection, snapshots and safe recovery.
//!
//! * Only metadata is stored by default (relative path, size, change time, SHA-256).
//! * A file is only hashed again when its size or change time differs – unless a
//!   deep scan is requested.
//! * Nothing is changed in the application folder by a scan. Restoring a file needs
//!   the user's confirmation in the UI and moves the current file to the Recycle Bin.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GuardianApp {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub game_id: Option<i64>,
    pub platform_id: Option<String>,
    pub platform_game_id: Option<String>,
    pub version: Option<String>,
    pub created_at: String,
    pub last_scan_at: Option<String>,
    pub state: String,
    pub files: i64,
    pub bytes: i64,
    pub pending: i64,
    pub snapshots: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ScanMode {
    /// Compares size and change time; only differing files are hashed.
    Quick,
    /// Hashes every file again.
    Deep,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanOutcome {
    pub app_id: i64,
    pub verdict: String,
    pub reasons: Vec<String>,
    pub files: usize,
    pub hashed: usize,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub cancelled: bool,
    /// First entries of each list (the complete lists stay in the database).
    pub sample: Diff,
}

/// Files that change by themselves and say nothing about the program's health.
const IGNORED_EXT: &[&str] = &[
    "log",
    "tmp",
    "temp",
    "dmp",
    "etl",
    "bak",
    "old",
    "lock",
    "crdownload",
    "part",
];
const IGNORED_DIRS: &[&str] = &[
    "logs",
    "log",
    "cache",
    "caches",
    "shadercache",
    "shadercache.bin",
    "crashes",
    "crashdumps",
    "temp",
    "tmp",
    "gpucache",
    "code cache",
    "dawncache",
    "__pycache__",
];
/// Program files: changes here matter most.
const CORE_EXT: &[&str] = &["exe", "dll", "sys", "ocx", "cpl", "drv", "efi", "msi"];
/// Small text configuration files that may be backed up with a snapshot.
const CONFIG_EXT: &[&str] = &[
    "ini",
    "cfg",
    "conf",
    "json",
    "xml",
    "toml",
    "yaml",
    "yml",
    "txt",
    "vdf",
    "lua",
    "properties",
];
const MAX_BACKUP_FILE: u64 = 5 * 1024 * 1024;
const MAX_BACKUP_TOTAL: u64 = 200 * 1024 * 1024;
const SAMPLE: usize = 30;

pub fn file_kind(rel: &str) -> &'static str {
    let ext = Path::new(rel)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if CORE_EXT.contains(&ext.as_str()) {
        "program"
    } else if CONFIG_EXT.contains(&ext.as_str()) {
        "config"
    } else {
        "data"
    }
}

fn ignored(rel: &str) -> bool {
    let lower = rel.to_lowercase();
    let mut parts: Vec<&str> = lower.split(['\\', '/']).collect();
    let file = parts.pop().unwrap_or("");
    if parts.iter().any(|p| IGNORED_DIRS.contains(p)) {
        return true;
    }
    Path::new(file)
        .extension()
        .map(|e| IGNORED_EXT.contains(&e.to_string_lossy().as_ref()))
        .unwrap_or(false)
}

#[cfg(windows)]
fn is_reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_reparse(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

fn mtime(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub rel: String,
    pub size: u64,
    pub mtime: i64,
}

/// All files of a folder (relative paths with `\`), without ignored files and links.
pub fn walk(root: &Path, cancel: &AtomicBool) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if is_reparse(&meta) {
                continue;
            }
            let path = e.path();
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let Ok(rel) = path.strip_prefix(root) else {
                    continue;
                };
                let rel = rel.to_string_lossy().replace('/', "\\");
                if ignored(&rel) {
                    continue;
                }
                out.push(Entry {
                    rel,
                    size: meta.len(),
                    mtime: mtime(&meta),
                });
            }
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// SHA-256 of a file (hex). `None` if it cannot be read or the scan was cancelled.
pub fn sha256(path: &Path, cancel: &AtomicBool) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Absolute path of an inventory entry (`\` separators work on every OS).
fn abs(root: &Path, rel: &str) -> PathBuf {
    root.join(rel.replace('\\', std::path::MAIN_SEPARATOR_STR))
}

/// A relative path that stays inside the application folder.
pub fn safe_rel(rel: &str) -> Option<PathBuf> {
    let p = PathBuf::from(rel.replace('\\', "/"));
    let ok = !rel.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)));
    ok.then_some(p)
}

// ----- Version ------------------------------------------------------------------------

/// The program file of an application folder: the largest `.exe` in the folder or
/// one level below, skipping installers, uninstallers and crash reporters.
pub fn main_exe(dir: &Path) -> Option<PathBuf> {
    const SKIP: &[&str] = &[
        "unins", "setup", "install", "crash", "report", "redist", "vc_", "dxsetup", "prereq",
        "helper", "update",
    ];
    let mut best: Option<(u64, PathBuf)> = None;
    let mut dirs = vec![(dir.to_path_buf(), 0)];
    while let Some((d, depth)) = dirs.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            let p = e.path();
            if m.is_dir() && depth < 2 {
                dirs.push((p, depth + 1));
            } else if m.is_file() {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if name.ends_with(".exe")
                    && !SKIP.iter().any(|s| name.contains(s))
                    && best.as_ref().map(|b| m.len() > b.0).unwrap_or(true)
                {
                    best = Some((m.len(), p));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// File version of a Windows program (`1.2.3.4`), if it has one.
#[cfg(windows)]
pub fn exe_version(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: all buffers are owned here and outlive the calls; sizes come from the API.
    unsafe {
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(wide.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let root: [u16; 2] = [b'\\' as u16, 0];
        if VerQueryValueW(buf.as_ptr().cast(), root.as_ptr(), &mut ptr, &mut len) == 0
            || ptr.is_null()
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = std::ptr::read_unaligned(ptr as *const VS_FIXEDFILEINFO);
        let (ms, ls) = (info.dwFileVersionMS, info.dwFileVersionLS);
        if ms == 0 && ls == 0 {
            return None;
        }
        Some(format!(
            "{}.{}.{}.{}",
            ms >> 16,
            ms & 0xffff,
            ls >> 16,
            ls & 0xffff
        ))
    }
}

#[cfg(not(windows))]
pub fn exe_version(_path: &Path) -> Option<String> {
    None
}

/// Version of an application folder (from its main program), if Windows knows one.
pub fn folder_version(dir: &Path) -> Option<String> {
    main_exe(dir).and_then(|p| exe_version(&p))
}

// ----- Registration -------------------------------------------------------------------

fn validate_folder(path: &str) -> CoreResult<PathBuf> {
    let p = PathBuf::from(path.trim());
    if path.trim().is_empty() || !p.is_absolute() || !p.is_dir() {
        return Err(CoreError::validation("path", "folder_missing"));
    }
    // A whole drive or the Windows folder is far too big and full of system files.
    let parent_count = p
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count();
    let lower = p.to_string_lossy().to_lowercase();
    if parent_count == 0
        || lower.ends_with(":\\windows")
        || lower.contains(":\\windows\\")
        || lower.ends_with(":\\users")
    {
        return Err(CoreError::validation("path", "folder_too_broad"));
    }
    Ok(p)
}

pub fn register(
    db: &Database,
    name: &str,
    path: &str,
    game_id: Option<i64>,
    version: Option<String>,
) -> CoreResult<i64> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(CoreError::validation("name", "invalid"));
    }
    let p = validate_folder(path)?;
    let conn = db.conn()?;
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM guardian_apps WHERE path = ?1",
            [p.to_string_lossy()],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_some() {
        return Err(CoreError::validation("path", "already_registered"));
    }
    conn.execute(
        "INSERT INTO guardian_apps(name, path, game_id, version) VALUES (?1, ?2, ?3, ?4)",
        params![name, p.to_string_lossy(), game_id, version],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn unregister(db: &Database, app_id: i64) -> CoreResult<()> {
    db.conn()?
        .execute("DELETE FROM guardian_apps WHERE id = ?1", [app_id])?;
    Ok(())
}

pub fn set_version(db: &Database, app_id: i64, version: Option<&str>) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE guardian_apps SET version = ?2 WHERE id = ?1",
        params![app_id, version],
    )?;
    Ok(())
}

pub fn list(db: &Database) -> CoreResult<Vec<GuardianApp>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT a.id, a.name, a.path, a.game_id, g.platform_id, g.platform_game_id, a.version, a.created_at,
                a.last_scan_at, a.state, a.files, a.bytes,
                (SELECT COUNT(*) FROM guardian_pending p WHERE p.app_id = a.id),
                (SELECT COUNT(*) FROM guardian_snapshots s WHERE s.app_id = a.id)
         FROM guardian_apps a LEFT JOIN games g ON g.id = a.game_id ORDER BY a.name COLLATE NOCASE",
    )?;
    let rows = st.query_map([], |r| {
        Ok(GuardianApp {
            id: r.get(0)?,
            name: r.get(1)?,
            path: r.get(2)?,
            game_id: r.get(3)?,
            platform_id: r.get(4)?,
            platform_game_id: r.get(5)?,
            version: r.get(6)?,
            created_at: r.get(7)?,
            last_scan_at: r.get(8)?,
            state: r.get(9)?,
            files: r.get(10)?,
            bytes: r.get(11)?,
            pending: r.get(12)?,
            snapshots: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(db: &Database, app_id: i64) -> CoreResult<GuardianApp> {
    list(db)?
        .into_iter()
        .find(|a| a.id == app_id)
        .ok_or_else(|| CoreError::not_found("guardian_app", app_id))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub game_id: i64,
    pub title: String,
    pub path: String,
}

/// Installed library games that are not registered yet.
pub fn suggestions(db: &Database) -> CoreResult<Vec<Suggestion>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT g.id, g.title, i.install_path FROM games g JOIN installations i ON i.game_id = g.id
         WHERE i.is_installed = 1 AND i.install_path IS NOT NULL AND i.install_path <> ''
           AND NOT EXISTS (SELECT 1 FROM guardian_apps a WHERE a.game_id = g.id OR a.path = i.install_path)
         ORDER BY g.sort_title",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Suggestion {
            game_id: r.get(0)?,
            title: r.get(1)?,
            path: r.get(2)?,
        })
    })?;
    Ok(rows
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|s| Path::new(&s.path).is_dir())
        .collect())
}

/// True when automatic quick scans are due: some application was not checked for `days`.
pub fn auto_due(db: &Database, days: i64) -> CoreResult<bool> {
    let n: i64 = db.conn()?.query_row(
        "SELECT COUNT(*) FROM guardian_apps WHERE last_scan_at IS NULL
           OR last_scan_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)",
        [format!("-{} days", days.max(1))],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

// ----- Inventory & scans ---------------------------------------------------------------

fn app_root(db: &Database, app_id: i64) -> CoreResult<PathBuf> {
    let path: String = db
        .conn()?
        .query_row(
            "SELECT path FROM guardian_apps WHERE id = ?1",
            [app_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("guardian_app", app_id))?;
    Ok(PathBuf::from(path))
}

pub fn record_event(
    db: &Database,
    app_id: i64,
    kind: &str,
    verdict: &str,
    d: (usize, usize, usize),
    details: &serde_json::Value,
) -> CoreResult<()> {
    db.conn()?.execute(
        "INSERT INTO guardian_events(app_id, kind, verdict, added, removed, changed, details)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            app_id,
            kind,
            verdict,
            d.0 as i64,
            d.1 as i64,
            d.2 as i64,
            details.to_string()
        ],
    )?;
    Ok(())
}

/// Creates the known-good state: every file with its SHA-256.
pub fn baseline(
    db: &Database,
    app_id: i64,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> CoreResult<ScanOutcome> {
    let root = app_root(db, app_id)?;
    if !root.is_dir() {
        mark_missing(db, app_id)?;
        return Err(CoreError::validation("path", "folder_missing"));
    }
    let entries = walk(&root, cancel);
    let mut rows = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        if i % 25 == 0 {
            progress(i, entries.len());
        }
        let Some(h) = sha256(&abs(&root, &e.rel), cancel) else {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            continue;
        };
        rows.push((e, h));
    }
    let cancelled = cancel.load(Ordering::Relaxed);
    if cancelled {
        return Ok(ScanOutcome {
            app_id,
            verdict: "unknown".into(),
            reasons: vec![],
            files: 0,
            hashed: rows.len(),
            added: 0,
            removed: 0,
            changed: 0,
            cancelled: true,
            sample: Diff::default(),
        });
    }
    let bytes: u64 = rows.iter().map(|(e, _)| e.size).sum();
    {
        let mut conn = db.conn()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM guardian_files WHERE app_id = ?1", [app_id])?;
        tx.execute("DELETE FROM guardian_pending WHERE app_id = ?1", [app_id])?;
        {
            let mut ins = tx.prepare(
                "INSERT INTO guardian_files(app_id, rel_path, size, mtime, sha256, kind) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (e, h) in &rows {
                ins.execute(params![
                    app_id,
                    e.rel,
                    e.size as i64,
                    e.mtime,
                    h,
                    file_kind(&e.rel)
                ])?;
            }
        }
        tx.execute(
            "UPDATE guardian_apps SET files = ?2, bytes = ?3, state = 'ok',
               last_scan_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            params![app_id, rows.len() as i64, bytes as i64],
        )?;
        tx.commit()?;
    }
    record_event(
        db,
        app_id,
        "baseline",
        "ok",
        (0, 0, 0),
        &serde_json::json!({ "files": rows.len() }),
    )?;
    progress(entries.len(), entries.len());
    Ok(ScanOutcome {
        app_id,
        verdict: "ok".into(),
        reasons: vec![],
        files: rows.len(),
        hashed: rows.len(),
        added: 0,
        removed: 0,
        changed: 0,
        cancelled: false,
        sample: Diff::default(),
    })
}

fn mark_missing(db: &Database, app_id: i64) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE guardian_apps SET state = 'missing', last_scan_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        [app_id],
    )?;
    record_event(
        db,
        app_id,
        "quick",
        "missing",
        (0, 0, 0),
        &serde_json::json!({}),
    )
}

struct Known {
    size: u64,
    mtime: i64,
    sha: Option<String>,
}

/// Decides whether a set of changes looks like a normal update or like a problem.
pub fn classify(
    total: usize,
    added: &[String],
    removed: &[String],
    changed: &[String],
) -> (String, Vec<String>) {
    let n = added.len() + removed.len() + changed.len();
    if n == 0 {
        return ("ok".into(), vec![]);
    }
    let core = |l: &[String]| l.iter().filter(|r| file_kind(r) == "program").count();
    let (core_added, core_removed, core_changed) = (core(added), core(removed), core(changed));
    // Updates touch many files at once, usually including the program files.
    let many = n >= 20.max(total / 20);
    let mut reasons = Vec::new();
    if many && (core_changed + core_added) > 0 {
        reasons.push("many_changes_with_programs".into());
        return ("update".into(), reasons);
    }
    if core_removed > 0 {
        reasons.push("program_files_missing".into());
    }
    if core_changed > 0 {
        reasons.push("program_files_changed".into());
    }
    if core_added > 0 && !many {
        reasons.push("program_files_added".into());
    }
    if !reasons.is_empty() {
        return ("suspicious".into(), reasons);
    }
    if !removed.is_empty() {
        reasons.push("files_missing".into());
    }
    ("changed".into(), reasons)
}

/// Compares the folder with the known-good state.
pub fn scan(
    db: &Database,
    app_id: i64,
    mode: ScanMode,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> CoreResult<ScanOutcome> {
    let root = app_root(db, app_id)?;
    if !root.is_dir() {
        mark_missing(db, app_id)?;
        return Ok(ScanOutcome {
            app_id,
            verdict: "missing".into(),
            reasons: vec!["folder_missing".into()],
            files: 0,
            hashed: 0,
            added: 0,
            removed: 0,
            changed: 0,
            cancelled: false,
            sample: Diff::default(),
        });
    }
    let known: HashMap<String, Known> = {
        let conn = db.conn()?;
        let mut st = conn.prepare(
            "SELECT rel_path, size, mtime, sha256 FROM guardian_files WHERE app_id = ?1",
        )?;
        let rows = st.query_map([app_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Known {
                    size: r.get::<_, i64>(1)? as u64,
                    mtime: r.get(2)?,
                    sha: r.get(3)?,
                },
            ))
        })?;
        rows.collect::<Result<_, _>>()?
    };
    if known.is_empty() {
        return baseline(db, app_id, cancel, progress);
    }
    let entries = walk(&root, cancel);
    let mut added: Vec<(String, Entry, Option<String>)> = Vec::new();
    let mut changed: Vec<(String, Entry, Option<String>)> = Vec::new();
    let mut touched: Vec<(String, i64)> = Vec::new();
    let mut hashed = 0;
    let seen: HashSet<&str> = entries.iter().map(|e| e.rel.as_str()).collect();
    for (i, e) in entries.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if i % 25 == 0 {
            progress(i, entries.len());
        }
        let path = abs(&root, &e.rel);
        match known.get(&e.rel) {
            None => {
                let h = sha256(&path, cancel);
                hashed += 1;
                added.push((e.rel.clone(), e.clone(), h));
            }
            Some(k) => {
                let meta_differs = k.size != e.size || k.mtime != e.mtime;
                if !meta_differs && mode == ScanMode::Quick {
                    continue;
                }
                if k.size != e.size {
                    let h = sha256(&path, cancel);
                    hashed += 1;
                    changed.push((e.rel.clone(), e.clone(), h));
                    continue;
                }
                let h = sha256(&path, cancel);
                hashed += 1;
                match (&h, &k.sha) {
                    (Some(a), Some(b)) if a == b => {
                        if meta_differs {
                            touched.push((e.rel.clone(), e.mtime));
                        }
                    }
                    (None, _) => {}
                    _ => changed.push((e.rel.clone(), e.clone(), h)),
                }
            }
        }
    }
    let cancelled = cancel.load(Ordering::Relaxed);
    let removed: Vec<String> = if cancelled {
        Vec::new()
    } else {
        let mut r: Vec<String> = known
            .keys()
            .filter(|k| !seen.contains(k.as_str()))
            .cloned()
            .collect();
        r.sort();
        r
    };
    let added_names: Vec<String> = added.iter().map(|a| a.0.clone()).collect();
    let changed_names: Vec<String> = changed.iter().map(|a| a.0.clone()).collect();
    let (verdict, reasons) = if cancelled {
        ("unknown".to_string(), vec![])
    } else {
        classify(known.len(), &added_names, &removed, &changed_names)
    };
    if !cancelled {
        let mut conn = db.conn()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM guardian_pending WHERE app_id = ?1", [app_id])?;
        {
            let mut ins = tx.prepare(
                "INSERT INTO guardian_pending(app_id, rel_path, op, size, mtime, sha256, kind) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (op, list) in [("added", &added), ("changed", &changed)] {
                for (rel, e, h) in list.iter() {
                    ins.execute(params![
                        app_id,
                        rel,
                        op,
                        e.size as i64,
                        e.mtime,
                        h,
                        file_kind(rel)
                    ])?;
                }
            }
            for rel in &removed {
                ins.execute(params![
                    app_id,
                    rel,
                    "removed",
                    None::<i64>,
                    None::<i64>,
                    None::<String>,
                    file_kind(rel)
                ])?;
            }
            // Same content, only a new change time: remember it so the next quick scan is fast.
            let mut up = tx.prepare(
                "UPDATE guardian_files SET mtime = ?3 WHERE app_id = ?1 AND rel_path = ?2",
            )?;
            for (rel, m) in &touched {
                up.execute(params![app_id, rel, m])?;
            }
        }
        tx.execute(
            "UPDATE guardian_apps SET state = ?2, last_scan_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            params![app_id, verdict],
        )?;
        tx.commit()?;
        drop(conn);
        let take = |l: &[String]| l.iter().take(SAMPLE).cloned().collect::<Vec<_>>();
        record_event(
            db,
            app_id,
            if mode == ScanMode::Deep {
                "deep"
            } else {
                "quick"
            },
            &verdict,
            (added.len(), removed.len(), changed.len()),
            &serde_json::json!({
                "reasons": reasons,
                "hashed": hashed,
                "added": take(&added_names),
                "removed": take(&removed),
                "changed": take(&changed_names),
            }),
        )?;
    }
    progress(entries.len(), entries.len());
    let take = |l: &[String]| l.iter().take(SAMPLE).cloned().collect::<Vec<_>>();
    Ok(ScanOutcome {
        app_id,
        verdict,
        reasons,
        files: entries.len(),
        hashed,
        added: added.len(),
        removed: removed.len(),
        changed: changed.len(),
        cancelled,
        sample: Diff {
            added: take(&added_names),
            removed: take(&removed),
            changed: take(&changed_names),
        },
    })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PendingChange {
    pub rel_path: String,
    pub op: String,
    pub kind: String,
    pub size: Option<i64>,
}

/// The differences found by the last scan (not yet accepted).
pub fn pending(db: &Database, app_id: i64, limit: i64) -> CoreResult<Vec<PendingChange>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT rel_path, op, COALESCE(kind, 'data'), size FROM guardian_pending WHERE app_id = ?1
         ORDER BY CASE kind WHEN 'program' THEN 0 WHEN 'config' THEN 1 ELSE 2 END, op, rel_path LIMIT ?2",
    )?;
    let rows = st.query_map(params![app_id, limit], |r| {
        Ok(PendingChange {
            rel_path: r.get(0)?,
            op: r.get(1)?,
            kind: r.get(2)?,
            size: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Takes the last scan's differences over as the new known-good state.
pub fn accept(db: &Database, app_id: i64) -> CoreResult<usize> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let n = tx.execute(
        "INSERT INTO guardian_files(app_id, rel_path, size, mtime, sha256, kind)
         SELECT app_id, rel_path, size, mtime, sha256, kind FROM guardian_pending
         WHERE app_id = ?1 AND op IN ('added', 'changed') AND sha256 IS NOT NULL
         ON CONFLICT(app_id, rel_path) DO UPDATE SET size = excluded.size, mtime = excluded.mtime,
           sha256 = excluded.sha256, kind = excluded.kind",
        [app_id],
    )?;
    let r = tx.execute(
        "DELETE FROM guardian_files WHERE app_id = ?1 AND rel_path IN
           (SELECT rel_path FROM guardian_pending WHERE app_id = ?1 AND op = 'removed')",
        [app_id],
    )?;
    tx.execute("DELETE FROM guardian_pending WHERE app_id = ?1", [app_id])?;
    tx.execute(
        "UPDATE guardian_apps SET state = 'ok',
           files = (SELECT COUNT(*) FROM guardian_files WHERE app_id = ?1),
           bytes = (SELECT COALESCE(SUM(size), 0) FROM guardian_files WHERE app_id = ?1)
         WHERE id = ?1",
        [app_id],
    )?;
    tx.commit()?;
    drop(conn);
    record_event(
        db,
        app_id,
        "accept",
        "info",
        (n, r, 0),
        &serde_json::json!({}),
    )?;
    Ok(n + r)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GuardianEvent {
    pub id: i64,
    pub app_id: i64,
    pub app_name: String,
    pub at: String,
    pub kind: String,
    pub verdict: String,
    pub added: i64,
    pub removed: i64,
    pub changed: i64,
    pub details: serde_json::Value,
}

pub fn events(db: &Database, app_id: Option<i64>, limit: i64) -> CoreResult<Vec<GuardianEvent>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT e.id, e.app_id, a.name, e.at, e.kind, e.verdict, e.added, e.removed, e.changed, e.details
         FROM guardian_events e JOIN guardian_apps a ON a.id = e.app_id
         WHERE ?1 IS NULL OR e.app_id = ?1 ORDER BY e.at DESC, e.id DESC LIMIT ?2",
    )?;
    let rows = st.query_map(params![app_id, limit], |r| {
        let d: Option<String> = r.get(9)?;
        Ok(GuardianEvent {
            id: r.get(0)?,
            app_id: r.get(1)?,
            app_name: r.get(2)?,
            at: r.get(3)?,
            kind: r.get(4)?,
            verdict: r.get(5)?,
            added: r.get(6)?,
            removed: r.get(7)?,
            changed: r.get(8)?,
            details: d
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(serde_json::Value::Null),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// ----- Snapshots ----------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: i64,
    pub app_id: i64,
    pub created_at: String,
    pub label: Option<String>,
    pub files: i64,
    pub bytes: i64,
    pub backed_up: i64,
}

pub fn snapshots(db: &Database, app_id: i64) -> CoreResult<Vec<Snapshot>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT id, app_id, created_at, label, files, bytes, backed_up FROM guardian_snapshots
         WHERE app_id = ?1 ORDER BY created_at DESC, id DESC",
    )?;
    let rows = st.query_map([app_id], |r| {
        Ok(Snapshot {
            id: r.get(0)?,
            app_id: r.get(1)?,
            created_at: r.get(2)?,
            label: r.get(3)?,
            files: r.get(4)?,
            bytes: r.get(5)?,
            backed_up: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Saves the known-good state. With `backup_dir`, small configuration files are copied too.
pub fn create_snapshot(
    db: &Database,
    app_id: i64,
    label: Option<&str>,
    backup_dir: Option<&Path>,
) -> CoreResult<Snapshot> {
    let root = app_root(db, app_id)?;
    let label = label
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| l.chars().take(80).collect::<String>());
    let files: Vec<(String, i64, i64, Option<String>, String)> = {
        let conn = db.conn()?;
        let mut st = conn.prepare(
            "SELECT rel_path, size, mtime, sha256, kind FROM guardian_files WHERE app_id = ?1",
        )?;
        let rows = st.query_map([app_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?;
        rows.collect::<Result<_, _>>()?
    };
    if files.is_empty() {
        return Err(CoreError::validation("app", "no_baseline"));
    }
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO guardian_snapshots(app_id, label, files, bytes) VALUES (?1, ?2, ?3, ?4)",
        params![
            app_id,
            label,
            files.len() as i64,
            files.iter().map(|f| f.1).sum::<i64>()
        ],
    )?;
    let sid = tx.last_insert_rowid();
    let mut backed = 0i64;
    let mut total = 0u64;
    {
        let mut ins = tx.prepare(
            "INSERT INTO guardian_snapshot_files(snapshot_id, rel_path, size, mtime, sha256, backed_up) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (rel, size, mt, sha, kind) in &files {
            let mut ok = false;
            if let (Some(dir), "config") = (backup_dir, kind.as_str()) {
                let size = *size as u64;
                if size <= MAX_BACKUP_FILE && total + size <= MAX_BACKUP_TOTAL {
                    if let Some(relp) = safe_rel(rel) {
                        let src = root.join(&relp);
                        let dst = dir
                            .join(app_id.to_string())
                            .join(sid.to_string())
                            .join(&relp);
                        // Only back up a file that still matches the known-good state.
                        let same =
                            sha.as_deref() == sha256(&src, &AtomicBool::new(false)).as_deref();
                        if same {
                            if let Some(parent) = dst.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            if fs::copy(&src, &dst).is_ok() {
                                ok = true;
                                total += size;
                                backed += 1;
                            }
                        }
                    }
                }
            }
            ins.execute(params![sid, rel, size, mt, sha, ok as i64])?;
        }
    }
    tx.execute(
        "UPDATE guardian_snapshots SET backed_up = ?2 WHERE id = ?1",
        params![sid, backed],
    )?;
    tx.commit()?;
    drop(conn);
    snapshots(db, app_id)?
        .into_iter()
        .find(|s| s.id == sid)
        .ok_or_else(|| CoreError::not_found("snapshot", sid))
}

pub fn delete_snapshot(
    db: &Database,
    snapshot_id: i64,
    backup_dir: Option<&Path>,
) -> CoreResult<()> {
    let app_id: Option<i64> = db
        .conn()?
        .query_row(
            "SELECT app_id FROM guardian_snapshots WHERE id = ?1",
            [snapshot_id],
            |r| r.get(0),
        )
        .optional()?;
    db.conn()?.execute(
        "DELETE FROM guardian_snapshots WHERE id = ?1",
        [snapshot_id],
    )?;
    if let (Some(dir), Some(app)) = (backup_dir, app_id) {
        let d = dir.join(app.to_string()).join(snapshot_id.to_string());
        if d.is_dir() {
            let _ = fs::remove_dir_all(d);
        }
    }
    Ok(())
}

type FileMap = HashMap<String, (i64, Option<String>)>;

fn snapshot_map(db: &Database, snapshot_id: Option<i64>, app_id: i64) -> CoreResult<FileMap> {
    let conn = db.conn()?;
    let (sql, id) = match snapshot_id {
        Some(s) => (
            "SELECT rel_path, size, sha256 FROM guardian_snapshot_files WHERE snapshot_id = ?1",
            s,
        ),
        None => (
            "SELECT rel_path, size, sha256 FROM guardian_files WHERE app_id = ?1",
            app_id,
        ),
    };
    let mut st = conn.prepare(sql)?;
    let rows = st.query_map([id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            (r.get::<_, i64>(1)?, r.get::<_, Option<String>>(2)?),
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn diff_maps(a: &FileMap, b: &FileMap) -> Diff {
    let mut d = Diff::default();
    for (k, v) in b {
        match a.get(k) {
            None => d.added.push(k.clone()),
            Some(o) if o != v => d.changed.push(k.clone()),
            _ => {}
        }
    }
    d.removed = a.keys().filter(|k| !b.contains_key(*k)).cloned().collect();
    d.added.sort();
    d.removed.sort();
    d.changed.sort();
    d
}

/// Differences between two snapshots (`None` = the current known-good state).
pub fn compare(db: &Database, app_id: i64, from: Option<i64>, to: Option<i64>) -> CoreResult<Diff> {
    let a = snapshot_map(db, from, app_id)?;
    let b = snapshot_map(db, to, app_id)?;
    Ok(diff_maps(&a, &b))
}

/// Files of a snapshot that have a backup copy.
pub fn backed_up_files(db: &Database, snapshot_id: i64) -> CoreResult<Vec<String>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT rel_path FROM guardian_snapshot_files WHERE snapshot_id = ?1 AND backed_up = 1 ORDER BY rel_path",
    )?;
    let rows = st.query_map([snapshot_id], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Puts the backed-up copy of one file back. The current file goes to the Recycle Bin first.
pub fn restore_file(
    db: &Database,
    snapshot_id: i64,
    rel: &str,
    backup_dir: &Path,
) -> CoreResult<()> {
    let (app_id, backed): (i64, i64) = db
        .conn()?
        .query_row(
            "SELECT s.app_id, f.backed_up FROM guardian_snapshot_files f JOIN guardian_snapshots s ON s.id = f.snapshot_id
             WHERE f.snapshot_id = ?1 AND f.rel_path = ?2",
            params![snapshot_id, rel],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| CoreError::validation("file", "not_in_snapshot"))?;
    if backed != 1 {
        return Err(CoreError::validation("file", "no_backup"));
    }
    let relp = safe_rel(rel).ok_or_else(|| CoreError::validation("file", "invalid_path"))?;
    let root = app_root(db, app_id)?;
    let src = backup_dir
        .join(app_id.to_string())
        .join(snapshot_id.to_string())
        .join(&relp);
    if !src.is_file() {
        return Err(CoreError::validation("file", "no_backup"));
    }
    let dst = root.join(&relp);
    if dst.exists() {
        trash::delete(&dst).map_err(|e| {
            log::info!("restore: could not move the current file to the recycle bin: {e}");
            CoreError::validation("file", "in_use")
        })?;
    }
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    fs::copy(&src, &dst)?;
    record_event(
        db,
        app_id,
        "restore",
        "info",
        (0, 0, 1),
        &serde_json::json!({ "file": rel, "snapshot": snapshot_id }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, content: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
    }

    fn app(db: &Database, dir: &Path) -> i64 {
        write(&dir.join("game.exe"), b"exe v1");
        write(&dir.join("engine.dll"), b"dll v1");
        write(&dir.join("settings.ini"), b"[video]\nres=1080");
        write(&dir.join("data").join("level1.pak"), b"level data");
        write(&dir.join("logs").join("today.log"), b"ignored");
        register(db, "Test Game", &dir.to_string_lossy(), None, None).unwrap()
    }

    #[test]
    fn baseline_ignores_logs_and_detects_nothing_when_unchanged() {
        let db = Database::open_in_memory().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let id = app(&db, tmp.path());
        let c = AtomicBool::new(false);
        let b = baseline(&db, id, &c, &|_, _| {}).unwrap();
        assert_eq!(b.files, 4, "log files are not part of the inventory");
        write(
            &tmp.path().join("logs").join("today.log"),
            b"changes all the time",
        );
        let s = scan(&db, id, ScanMode::Quick, &c, &|_, _| {}).unwrap();
        assert_eq!(s.verdict, "ok");
        assert_eq!(s.hashed, 0, "quick scan does not hash unchanged files");
        assert_eq!(
            scan(&db, id, ScanMode::Deep, &c, &|_, _| {})
                .unwrap()
                .hashed,
            4
        );
    }

    #[test]
    fn missing_program_file_is_suspicious_and_accept_takes_it_over() {
        let db = Database::open_in_memory().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let id = app(&db, tmp.path());
        let c = AtomicBool::new(false);
        baseline(&db, id, &c, &|_, _| {}).unwrap();
        fs::remove_file(tmp.path().join("engine.dll")).unwrap();
        write(&tmp.path().join("data").join("level2.pak"), b"new level");
        let s = scan(&db, id, ScanMode::Quick, &c, &|_, _| {}).unwrap();
        assert_eq!(s.verdict, "suspicious");
        assert!(s.reasons.contains(&"program_files_missing".to_string()));
        assert_eq!((s.added, s.removed), (1, 1));
        assert_eq!(get(&db, id).unwrap().pending, 2);
        assert_eq!(accept(&db, id).unwrap(), 2);
        let a = get(&db, id).unwrap();
        assert_eq!((a.state.as_str(), a.files, a.pending), ("ok", 4, 0));
        assert_eq!(
            scan(&db, id, ScanMode::Quick, &c, &|_, _| {})
                .unwrap()
                .verdict,
            "ok"
        );
    }

    #[test]
    fn same_size_content_change_is_found_and_classified() {
        let db = Database::open_in_memory().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let id = app(&db, tmp.path());
        let c = AtomicBool::new(false);
        baseline(&db, id, &c, &|_, _| {}).unwrap();
        // Same size, different content and time → hashed and reported.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        write(&tmp.path().join("game.exe"), b"exe v2");
        let s = scan(&db, id, ScanMode::Quick, &c, &|_, _| {}).unwrap();
        assert_eq!(s.changed, 1);
        assert_eq!(s.verdict, "suspicious");
        let p = pending(&db, id, 10).unwrap();
        assert_eq!(p[0].kind, "program");
        // Many files incl. the program → looks like an update.
        let many: Vec<String> = (0..30).map(|i| format!("data\\f{i}.pak")).collect();
        assert_eq!(classify(100, &many, &[], &["game.exe".into()]).0, "update");
        assert_eq!(
            classify(100, &[], &[], &["settings.ini".into()]).0,
            "changed"
        );
    }

    #[test]
    fn snapshots_compare_and_restore_backed_up_config() {
        let db = Database::open_in_memory().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let backups = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Game");
        let id = app(&db, &dir);
        let c = AtomicBool::new(false);
        baseline(&db, id, &c, &|_, _| {}).unwrap();
        let s1 = create_snapshot(&db, id, Some("vor Mod"), Some(backups.path())).unwrap();
        assert_eq!(s1.files, 4);
        assert_eq!(s1.backed_up, 1, "only the config file is backed up");
        write(&dir.join("mods").join("cool.pak"), b"mod");
        scan(&db, id, ScanMode::Quick, &c, &|_, _| {}).unwrap();
        accept(&db, id).unwrap();
        let d = compare(&db, id, Some(s1.id), None).unwrap();
        assert_eq!(d.added, vec!["mods\\cool.pak".to_string()]);
        // Broken config → restore from the snapshot.
        write(&dir.join("settings.ini"), b"garbage");
        let files = backed_up_files(&db, s1.id).unwrap();
        assert_eq!(files, vec!["settings.ini".to_string()]);
        // The original goes to the Recycle Bin – not available in every test environment.
        match restore_file(&db, s1.id, "settings.ini", backups.path()) {
            Ok(()) => assert_eq!(
                fs::read(dir.join("settings.ini")).unwrap(),
                b"[video]\nres=1080"
            ),
            Err(e) => assert!(e.to_string().contains("in_use"), "{e}"),
        }
        assert!(restore_file(&db, s1.id, "..\\..\\evil.ini", backups.path()).is_err());
        assert!(
            restore_file(&db, s1.id, "game.exe", backups.path()).is_err(),
            "no backup of program files"
        );
        delete_snapshot(&db, s1.id, Some(backups.path())).unwrap();
        assert!(snapshots(&db, id).unwrap().is_empty());
    }

    #[test]
    fn registration_rules() {
        let db = Database::open_in_memory().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        assert!(register(&db, "x", "relative\\path", None, None).is_err());
        assert!(register(&db, "", &tmp.path().to_string_lossy(), None, None).is_err());
        let id = register(
            &db,
            "App",
            &tmp.path().to_string_lossy(),
            None,
            Some("1.2".into()),
        )
        .unwrap();
        assert!(
            register(&db, "App2", &tmp.path().to_string_lossy(), None, None).is_err(),
            "no duplicates"
        );
        assert_eq!(get(&db, id).unwrap().version.as_deref(), Some("1.2"));
        assert!(safe_rel("a\\b.ini").is_some());
        assert!(safe_rel("..\\x").is_none() && safe_rel("C:\\x").is_none() || cfg!(not(windows)));
        let exe_dir = tmp.path().join("exe");
        write(&exe_dir.join("unins000.exe"), &[0u8; 5000]);
        write(&exe_dir.join("bin").join("Game.exe"), &[0u8; 3000]);
        assert!(main_exe(&exe_dir).unwrap().ends_with("Game.exe"));
        assert!(
            ignored("Saved\\Logs\\x.txt") && ignored("bin\\crash.dmp") && !ignored("bin\\game.exe")
        );
        assert!(auto_due(&db, 7).unwrap(), "never scanned");
        unregister(&db, id).unwrap();
        assert!(!auto_due(&db, 7).unwrap(), "nothing registered");
        assert!(list(&db).unwrap().is_empty());
    }
}
