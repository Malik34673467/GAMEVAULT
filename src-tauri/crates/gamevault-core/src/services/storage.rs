//! Storage Manager: drives, folder analysis, game sizes, safe cleanup and alerts.
//!
//! Safety rules: the scanner only reads. Cleanup never deletes on its own – it
//! moves files the user selected into the Recycle Bin, and only from known
//! temporary folders that the caller passes as allowed roots.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime};

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub free: u64,
    pub used: u64,
    pub used_pct: f32,
    pub file_system: String,
    /// "ssd", "hdd" or "unknown"
    pub kind: String,
    pub removable: bool,
}

pub fn drives() -> Vec<Drive> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut out: Vec<Drive> = disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| {
            let total = d.total_space();
            let free = d.available_space().min(total);
            Drive {
                name: d.name().to_string_lossy().into_owned(),
                mount: d.mount_point().to_string_lossy().into_owned(),
                total,
                free,
                used: total - free,
                used_pct: (total - free) as f32 / total as f32 * 100.0,
                file_system: d.file_system().to_string_lossy().into_owned(),
                kind: match d.kind() {
                    sysinfo::DiskKind::SSD => "ssd",
                    sysinfo::DiskKind::HDD => "hdd",
                    _ => "unknown",
                }
                .into(),
                removable: d.is_removable(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out.dedup_by(|a, b| a.mount == b.mount);
    out
}

/// The drive a path lives on (longest matching mount point).
pub fn drive_of<'a>(drives: &'a [Drive], path: &str) -> Option<&'a Drive> {
    let p = path.to_lowercase().replace('/', "\\");
    drives
        .iter()
        .filter(|d| {
            let m = d.mount.to_lowercase().replace('/', "\\");
            p.starts_with(&m) || (m == "\\" && path.starts_with('/')) || path.starts_with(&d.mount)
        })
        .max_by_key(|d| d.mount.len())
}

// ----- Folder analysis ----------------------------------------------------------------

pub const CATEGORIES: &[&str] = &[
    "games",
    "programs",
    "videos",
    "images",
    "documents",
    "downloads",
    "temp",
    "other",
];

#[derive(Debug, Clone, Default)]
pub struct ScanContext {
    /// Install folders of library games (lower-case).
    pub game_dirs: Vec<String>,
    pub download_dirs: Vec<String>,
    pub temp_dirs: Vec<String>,
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('/', "\\")
}

fn starts_with_any(p: &str, roots: &[String]) -> bool {
    roots.iter().any(|r| {
        let r = r.to_lowercase().replace('/', "\\");
        !r.is_empty() && (p == r || p.starts_with(&format!("{}\\", r.trim_end_matches('\\'))))
    })
}

/// Category of one file, from where it is and what it is.
pub fn category(path: &Path, ctx: &ScanContext) -> &'static str {
    let p = lower(path);
    if starts_with_any(&p, &ctx.game_dirs) || p.contains("\\steamapps\\common\\") {
        return "games";
    }
    if starts_with_any(&p, &ctx.temp_dirs) {
        return "temp";
    }
    if starts_with_any(&p, &ctx.download_dirs) {
        return "downloads";
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" | "m4v" | "ts" => "videos",
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "raw"
        | "psd" | "svg" => "images",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "odt" | "ods"
        | "rtf" | "csv" => "documents",
        "tmp" | "temp" | "dmp" | "log" | "etl" => "temp",
        "exe" | "dll" | "msi" | "sys" | "cab" => "programs",
        _ if p.contains("\\program files") => "programs",
        _ => "other",
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SizeEntry {
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CategorySize {
    pub category: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub root: String,
    pub total_bytes: u64,
    pub files: u64,
    pub dirs: u64,
    /// Folders that could not be read (no permission, in use).
    pub skipped: u64,
    pub cancelled: bool,
    pub duration_ms: u64,
    /// Direct sub-folders and files of the root, largest first.
    pub children: Vec<SizeEntry>,
    pub largest_dirs: Vec<SizeEntry>,
    pub largest_files: Vec<SizeEntry>,
    pub categories: Vec<CategorySize>,
}

const TOP: usize = 50;
/// Folder sizes are kept up to this depth below the root (memory stays small).
const DIR_DEPTH: usize = 4;

#[cfg(windows)]
fn is_reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_reparse(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

fn push_top(list: &mut Vec<SizeEntry>, e: SizeEntry) {
    if list.len() < TOP {
        list.push(e);
        list.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    } else if e.bytes > list.last().map(|x| x.bytes).unwrap_or(0) {
        list.pop();
        list.push(e);
        list.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    }
}

/// Reads a folder tree (no changes). Links/junctions are not followed, so nothing
/// is counted twice and the scan cannot loop.
pub fn scan(
    root: &Path,
    ctx: &ScanContext,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, u64, &str),
) -> CoreResult<ScanResult> {
    if !root.is_dir() {
        return Err(CoreError::validation("path", "folder_missing"));
    }
    let started = Instant::now();
    let mut dir_sizes: HashMap<PathBuf, u64> = HashMap::new();
    let mut cats: HashMap<&'static str, (u64, u64)> = HashMap::new();
    let mut largest_files: Vec<SizeEntry> = Vec::new();
    let (mut files, mut dirs, mut skipped, mut total) = (0u64, 0u64, 0u64, 0u64);
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut cancelled = false;
    let mut last_report = Instant::now();
    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            skipped += 1;
            continue;
        };
        dirs += 1;
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else {
                skipped += 1;
                continue;
            };
            if is_reparse(&meta) {
                continue;
            }
            let path = e.path();
            if meta.is_dir() {
                stack.push((path, depth + 1));
            } else if meta.is_file() {
                let size = meta.len();
                files += 1;
                total += size;
                let c = cats.entry(category(&path, ctx)).or_insert((0, 0));
                c.0 += size;
                c.1 += 1;
                // Add the size to every ancestor up to DIR_DEPTH below the root.
                if let Ok(rel) = path.strip_prefix(root) {
                    let mut acc = root.to_path_buf();
                    let comps: Vec<_> = rel.components().collect();
                    for comp in comps
                        .iter()
                        .take(comps.len().saturating_sub(1))
                        .take(DIR_DEPTH)
                    {
                        acc.push(comp);
                        *dir_sizes.entry(acc.clone()).or_insert(0) += size;
                    }
                    if comps.len() == 1 {
                        *dir_sizes.entry(path.clone()).or_insert(0) += size;
                    }
                }
                push_top(
                    &mut largest_files,
                    SizeEntry {
                        path: path.to_string_lossy().into_owned(),
                        bytes: size,
                    },
                );
            }
        }
        if last_report.elapsed().as_millis() > 250 {
            last_report = Instant::now();
            progress(files, total, &dir.to_string_lossy());
        }
    }
    let mut children: Vec<SizeEntry> = dir_sizes
        .iter()
        .filter(|(p, _)| p.parent() == Some(root))
        .map(|(p, b)| SizeEntry {
            path: p.to_string_lossy().into_owned(),
            bytes: *b,
        })
        .collect();
    children.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    children.truncate(200);
    let mut largest_dirs: Vec<SizeEntry> = dir_sizes
        .iter()
        .filter(|(p, _)| p.is_dir())
        .map(|(p, b)| SizeEntry {
            path: p.to_string_lossy().into_owned(),
            bytes: *b,
        })
        .collect();
    largest_dirs.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    largest_dirs.truncate(TOP);
    let mut categories: Vec<CategorySize> = CATEGORIES
        .iter()
        .map(|c| {
            let (bytes, files) = cats.get(c).copied().unwrap_or((0, 0));
            CategorySize {
                category: c.to_string(),
                bytes,
                files,
            }
        })
        .collect();
    categories.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    progress(files, total, "");
    Ok(ScanResult {
        root: root.to_string_lossy().into_owned(),
        total_bytes: total,
        files,
        dirs,
        skipped,
        cancelled,
        duration_ms: started.elapsed().as_millis() as u64,
        children,
        largest_dirs,
        largest_files,
        categories,
    })
}

/// Size of one folder (files, bytes) – used for game install folders.
pub fn folder_size(dir: &Path, cancel: &AtomicBool) -> (u64, u64) {
    let mut stack = vec![dir.to_path_buf()];
    let (mut files, mut bytes) = (0u64, 0u64);
    while let Some(d) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if is_reparse(&m) {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else if m.is_file() {
                files += 1;
                bytes += m.len();
            }
        }
    }
    (files, bytes)
}

// ----- Games --------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameStorage {
    pub game_id: i64,
    pub title: String,
    pub platform_id: String,
    pub install_path: Option<String>,
    pub installed: bool,
    pub drive: Option<String>,
    pub bytes: Option<u64>,
    pub measured_at: Option<String>,
}

pub fn game_storage(db: &Database, drives: &[Drive]) -> CoreResult<Vec<GameStorage>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, g.platform_id, i.install_path, COALESCE(i.is_installed, 0),
                COALESCE(s.bytes, i.size_bytes), s.measured_at
         FROM games g
         LEFT JOIN installations i ON i.game_id = g.id
         LEFT JOIN game_sizes s ON s.game_id = g.id
         WHERE i.install_path IS NOT NULL AND i.install_path <> ''
         ORDER BY COALESCE(s.bytes, i.size_bytes, 0) DESC, g.sort_title",
    )?;
    let rows = stmt.query_map([], |r| {
        let path: Option<String> = r.get(3)?;
        Ok(GameStorage {
            game_id: r.get(0)?,
            title: r.get(1)?,
            platform_id: r.get(2)?,
            drive: path
                .as_deref()
                .and_then(|p| drive_of(drives, p))
                .map(|d| d.mount.clone()),
            install_path: path,
            installed: r.get::<_, i64>(4)? == 1,
            bytes: r.get::<_, Option<i64>>(5)?.map(|b| b.max(0) as u64),
            measured_at: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Measures the install folders of all installed games (or one game).
pub fn measure_games(
    db: &Database,
    game_id: Option<i64>,
    cancel: &AtomicBool,
    progress: &dyn Fn(usize, usize),
) -> CoreResult<usize> {
    let todo: Vec<(i64, String)> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT g.id, i.install_path FROM games g JOIN installations i ON i.game_id = g.id
             WHERE i.is_installed = 1 AND i.install_path IS NOT NULL AND i.install_path <> ''
               AND (?1 IS NULL OR g.id = ?1)",
        )?;
        let rows = stmt.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut done = 0;
    for (i, (id, path)) in todo.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        progress(i, todo.len());
        let p = Path::new(path);
        if !p.is_dir() {
            continue;
        }
        let (files, bytes) = folder_size(p, cancel);
        db.conn()?.execute(
            "INSERT INTO game_sizes(game_id, bytes, files) VALUES (?1, ?2, ?3)
             ON CONFLICT(game_id) DO UPDATE SET bytes = excluded.bytes, files = excluded.files,
               measured_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![id, bytes as i64, files as i64],
        )?;
        done += 1;
    }
    progress(todo.len(), todo.len());
    Ok(done)
}

// ----- Cleanup ------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItem {
    pub path: String,
    pub bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CleanupGroup {
    pub id: String,
    pub root: String,
    pub items: Vec<CleanupItem>,
    pub bytes: u64,
}

fn age_secs(m: &fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What could be cleaned in one allowed folder: top-level entries older than `min_age_secs`.
pub fn cleanup_candidates(id: &str, root: &Path, min_age_secs: u64) -> CleanupGroup {
    let mut items = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if is_reparse(&m) || age_secs(&m) < min_age_secs {
                continue;
            }
            let bytes = if m.is_dir() {
                folder_size(&e.path(), &AtomicBool::new(false)).1
            } else {
                m.len()
            };
            items.push(CleanupItem {
                path: e.path().to_string_lossy().into_owned(),
                bytes,
                is_dir: m.is_dir(),
            });
        }
    }
    items.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    CleanupGroup {
        id: id.to_string(),
        root: root.to_string_lossy().into_owned(),
        bytes: items.iter().map(|i| i.bytes).sum(),
        items,
    }
}

/// True if `path` is a direct child of one of the allowed cleanup folders.
pub fn is_cleanable(path: &Path, allowed_roots: &[PathBuf]) -> bool {
    let Ok(canon) = path.canonicalize() else {
        return false;
    };
    let Some(parent) = canon.parent() else {
        return false;
    };
    allowed_roots
        .iter()
        .filter_map(|r| r.canonicalize().ok())
        .any(|r| r == parent)
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub moved: usize,
    pub bytes: u64,
    /// Entries that were skipped (in use, not allowed or already gone).
    pub skipped: usize,
}

/// Moves the selected entries into the Recycle Bin – nothing is deleted for good.
pub fn cleanup(paths: &[String], allowed_roots: &[PathBuf]) -> CleanupReport {
    let mut report = CleanupReport::default();
    for p in paths {
        let path = Path::new(p);
        if !is_cleanable(path, allowed_roots) {
            report.skipped += 1;
            continue;
        }
        let bytes = match fs::metadata(path) {
            Ok(m) if m.is_dir() => folder_size(path, &AtomicBool::new(false)).1,
            Ok(m) => m.len(),
            Err(_) => {
                report.skipped += 1;
                continue;
            }
        };
        match trash::delete(path) {
            Ok(()) => {
                report.moved += 1;
                report.bytes += bytes;
            }
            Err(e) => {
                log::info!("cleanup skipped one entry: {e}");
                report.skipped += 1;
            }
        }
    }
    report
}

// ----- Alerts -------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StorageAlert {
    pub mount: String,
    /// "low_free", "low_pct" or "fast_growth"
    pub kind: String,
    pub free: u64,
    pub detail: u64,
}

/// Remembers today's free space per drive (for growth alerts).
pub fn record_drives(db: &Database, drives: &[Drive], day: &str) -> CoreResult<()> {
    let conn = db.conn()?;
    for d in drives {
        conn.execute(
            "INSERT INTO drive_history(mount, day, total_bytes, free_bytes) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(mount, day) DO UPDATE SET total_bytes = excluded.total_bytes, free_bytes = excluded.free_bytes",
            params![d.mount, day, d.total as i64, d.free as i64],
        )?;
    }
    conn.execute(
        "DELETE FROM drive_history WHERE day < date(?1, '-90 days')",
        [day],
    )?;
    Ok(())
}

/// Alerts for full drives and drives that lost a lot of space since the day before.
pub fn alerts(
    db: &Database,
    drives: &[Drive],
    min_free_gb: u64,
    min_free_pct: f32,
    day: &str,
) -> CoreResult<Vec<StorageAlert>> {
    let conn = db.conn()?;
    let mut out = Vec::new();
    for d in drives.iter().filter(|d| !d.removable) {
        if d.free < min_free_gb * 1_000_000_000 {
            out.push(StorageAlert {
                mount: d.mount.clone(),
                kind: "low_free".into(),
                free: d.free,
                detail: min_free_gb,
            });
        } else if 100.0 - d.used_pct < min_free_pct {
            out.push(StorageAlert {
                mount: d.mount.clone(),
                kind: "low_pct".into(),
                free: d.free,
                detail: min_free_pct as u64,
            });
        }
        let before: Option<i64> = conn
            .query_row(
                "SELECT free_bytes FROM drive_history WHERE mount = ?1 AND day < ?2 ORDER BY day DESC LIMIT 1",
                params![d.mount, day],
                |r| r.get(0),
            )
            .ok();
        if let Some(b) = before {
            let lost = (b.max(0) as u64).saturating_sub(d.free);
            // "Unusually high": more than 20 GB or 10 % of the drive within a day.
            if lost > 20_000_000_000 || lost > d.total / 10 {
                out.push(StorageAlert {
                    mount: d.mount.clone(),
                    kind: "fast_growth".into(),
                    free: d.free,
                    detail: lost,
                });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, bytes: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn scans_folder_sizes_categories_and_largest_files() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        write(&r.join("Videos").join("clip.mp4"), 5000);
        write(&r.join("Videos").join("old").join("a.mkv"), 3000);
        write(&r.join("Docs").join("cv.pdf"), 700);
        write(
            &r.join("Games").join("Cyberpunk").join("data.archive"),
            9000,
        );
        write(&r.join("note.txt"), 10);
        let ctx = ScanContext {
            game_dirs: vec![r
                .join("Games")
                .join("Cyberpunk")
                .to_string_lossy()
                .into_owned()],
            ..Default::default()
        };
        let res = scan(r, &ctx, &AtomicBool::new(false), &|_, _, _| {}).unwrap();
        assert_eq!(res.files, 5);
        assert_eq!(res.total_bytes, 17_710);
        assert_eq!(res.largest_files[0].bytes, 9000);
        let size = |name: &str| {
            res.children
                .iter()
                .find(|c| c.path.ends_with(name))
                .map(|c| c.bytes)
        };
        assert_eq!(
            size("Videos"),
            Some(8000),
            "folder size includes sub-folders"
        );
        assert_eq!(size("Games"), Some(9000));
        let cat = |c: &str| {
            res.categories
                .iter()
                .find(|x| x.category == c)
                .unwrap()
                .bytes
        };
        assert_eq!(cat("videos"), 8000);
        assert_eq!(cat("games"), 9000);
        assert_eq!(cat("documents"), 710);
        assert!(scan(
            &r.join("nope"),
            &ctx,
            &AtomicBool::new(false),
            &|_, _, _| {}
        )
        .is_err());
        let cancelled = scan(r, &ctx, &AtomicBool::new(true), &|_, _, _| {}).unwrap();
        assert!(cancelled.cancelled);
    }

    #[test]
    fn cleanup_only_inside_allowed_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let temp = tmp.path().join("Temp");
        write(&temp.join("old.tmp"), 100);
        write(&tmp.path().join("important.docx"), 100);
        let g = cleanup_candidates("temp", &temp, 0);
        assert_eq!(g.items.len(), 1);
        assert_eq!(g.bytes, 100);
        let allowed = vec![temp.clone()];
        assert!(is_cleanable(&temp.join("old.tmp"), &allowed));
        assert!(!is_cleanable(&tmp.path().join("important.docx"), &allowed));
        assert!(
            !is_cleanable(&temp.join("..").join("important.docx"), &allowed),
            "no path tricks"
        );
        let rep = cleanup(
            &[tmp
                .path()
                .join("important.docx")
                .to_string_lossy()
                .into_owned()],
            &allowed,
        );
        assert_eq!((rep.moved, rep.skipped), (0, 1));
        assert!(tmp.path().join("important.docx").exists());
    }

    #[test]
    fn alerts_for_full_and_fast_filling_drives() {
        let db = Database::open_in_memory().unwrap();
        let d = |free: u64| Drive {
            name: "C".into(),
            mount: "C:\\".into(),
            total: 500_000_000_000,
            free,
            used: 500_000_000_000 - free,
            used_pct: (500_000_000_000 - free) as f32 / 5_000_000_000.0,
            file_system: "NTFS".into(),
            kind: "ssd".into(),
            removable: false,
        };
        record_drives(&db, &[d(200_000_000_000)], "2026-12-08").unwrap();
        let a = alerts(&db, &[d(150_000_000_000)], 10, 5.0, "2026-12-09").unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, "fast_growth");
        let a = alerts(&db, &[d(5_000_000_000)], 10, 5.0, "2026-12-09").unwrap();
        assert!(a.iter().any(|x| x.kind == "low_free"));
        let drives = vec![
            d(1),
            Drive {
                mount: "D:\\".into(),
                ..d(1)
            },
        ];
        assert_eq!(
            drive_of(&drives, r"D:\SteamLibrary\x").unwrap().mount,
            "D:\\"
        );
    }

    #[test]
    fn lists_real_drives() {
        // Every system has at least the drive this test runs on.
        assert!(drives().iter().all(|d| d.used <= d.total));
    }
}
