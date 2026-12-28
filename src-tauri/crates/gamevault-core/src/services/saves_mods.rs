//! Phase 7: save-game backups and mod folders per game.
//!
//! * Save folders are zipped into `Documents\GAMEVAULT\Spielstände\<game>\`, so the
//!   copies survive an uninstall of GAMEVAULT or of the game. A restore first
//!   saves the current state ("pre-restore") and never deletes files.
//! * Mods are the files/folders inside a mod folder the user chose. Turning a mod
//!   off moves it into the subfolder `.gamevault-disabled` – nothing is deleted.
//!   "Remove" moves it to `Documents\GAMEVAULT\Entfernte Mods`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::integrations::steam_web::normalize_title;
use crate::services::media::unix_to_iso;

pub const DISABLED_DIR: &str = ".gamevault-disabled";
const MANIFEST: &str = "gamevault-save.json";
/// Upper limit for one save backup (protects against a wrongly chosen folder).
const MAX_SAVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderKind {
    Saves,
    Mods,
}

impl FolderKind {
    fn as_str(self) -> &'static str {
        match self {
            FolderKind::Saves => "saves",
            FolderKind::Mods => "mods",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameFolder {
    pub id: i64,
    pub game_id: i64,
    pub kind: FolderKind,
    pub path: String,
    pub exists: bool,
    /// Only names matching this list count as mods (`*.asi;dinput8.dll`), e.g. in a game's main folder.
    pub pattern: Option<String>,
    /// What was detected there (e.g. "Script Hook V / ASI").
    pub label: Option<String>,
}

/// Case-insensitive match against a `;`-separated list with `*` wildcards.
pub fn matches_pattern(pattern: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    pattern
        .split(';')
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .any(|p| glob(&p, &name))
}

fn glob(p: &str, s: &str) -> bool {
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == s;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !s.starts_with(first) || !s.ends_with(last) || s.len() < first.len() + last.len() {
        return false;
    }
    let mut rest = &s[first.len()..s.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

fn valid_pattern(p: &str) -> bool {
    !p.trim().is_empty()
        // Folders with many single mod files have a long name list.
        && p.len() <= 60_000
        && !p.contains(['/', '\\', ':', '"', '<', '>', '|', '?'])
        && p.split(';')
            .all(|x| x.trim() != "*" && !x.trim().is_empty())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameWithFolders {
    pub game_id: i64,
    pub title: String,
    pub saves: usize,
    pub mods: usize,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn stamp(unix: i64) -> String {
    let iso = unix_to_iso(unix);
    format!(
        "{}{}{}-{}{}{}",
        &iso[0..4],
        &iso[5..7],
        &iso[8..10],
        &iso[11..13],
        &iso[14..16],
        &iso[17..19]
    )
}

/// File-system friendly name: letters, digits, spaces, `-` and `_`.
pub fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let joined = words.join(" ");
    let short: String = joined.chars().take(60).collect();
    if short.is_empty() {
        "Spiel".into()
    } else {
        short
    }
}

fn game_title(db: &Database, game_id: i64) -> CoreResult<String> {
    db.conn()?
        .query_row("SELECT title FROM games WHERE id = ?1", [game_id], |r| {
            r.get(0)
        })
        .map_err(|_| CoreError::not_found("game", game_id))
}

// ----- Folders --------------------------------------------------------------------

pub fn folders(db: &Database, game_id: i64, kind: FolderKind) -> CoreResult<Vec<GameFolder>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, game_id, path, pattern, label FROM game_folders WHERE game_id = ?1 AND kind = ?2 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![game_id, kind.as_str()], |r| {
        let path: String = r.get(2)?;
        Ok(GameFolder {
            id: r.get(0)?,
            game_id: r.get(1)?,
            kind,
            exists: Path::new(&path).is_dir(),
            path,
            pattern: r.get(3)?,
            label: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Rejects drive roots and system folders – a save or mod folder must be specific.
fn check_folder(path: &str) -> CoreResult<PathBuf> {
    let p = PathBuf::from(path.trim());
    if !p.is_absolute() || !p.is_dir() {
        return Err(CoreError::validation("path", "folder_missing"));
    }
    let depth = p
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count();
    let lower = p.to_string_lossy().to_lowercase();
    let system = [
        "\\windows",
        "\\program files",
        "\\programdata\\microsoft",
        "/usr",
        "/etc",
        "/bin",
    ]
    .iter()
    .any(|s| lower.contains(s) && depth <= 2);
    if depth < 1 || system {
        return Err(CoreError::validation("path", "folder_too_broad"));
    }
    Ok(p)
}

pub fn add_folder(
    db: &Database,
    game_id: i64,
    kind: FolderKind,
    path: &str,
    pattern: Option<&str>,
    label: Option<&str>,
) -> CoreResult<GameFolder> {
    game_title(db, game_id)?;
    let p = check_folder(path)?;
    if let Some(pat) = pattern {
        if !valid_pattern(pat) {
            return Err(CoreError::validation("pattern", "invalid"));
        }
    }
    let label = label.map(|l| l.chars().take(80).collect::<String>());
    let text = p.to_string_lossy().into_owned();
    let conn = db.conn()?;
    conn.execute(
        "INSERT INTO game_folders(game_id, kind, path, pattern, label) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(game_id, kind, path) DO UPDATE SET pattern = excluded.pattern,
           label = COALESCE(excluded.label, label)",
        params![game_id, kind.as_str(), text, pattern, label],
    )?;
    let id: i64 = conn.query_row(
        "SELECT id FROM game_folders WHERE game_id = ?1 AND kind = ?2 AND path = ?3",
        params![game_id, kind.as_str(), text],
        |r| r.get(0),
    )?;
    if kind == FolderKind::Mods {
        conn.execute(
            "DELETE FROM mod_folder_ignored WHERE game_id = ?1 AND path = ?2",
            params![game_id, text.to_lowercase()],
        )?;
    }
    Ok(GameFolder {
        id,
        game_id,
        kind,
        path: text,
        exists: true,
        pattern: pattern.map(str::to_string),
        label,
    })
}

/// Takes a folder off the list (nothing on disk changes). A mod folder is remembered, so
/// the automatic search does not bring it back.
pub fn remove_folder(db: &Database, id: i64) -> CoreResult<()> {
    let conn = db.conn()?;
    let (game_id, kind, path): (i64, String, String) = conn
        .query_row(
            "SELECT game_id, kind, path FROM game_folders WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| CoreError::not_found("folder", id))?;
    conn.execute("DELETE FROM game_folders WHERE id = ?1", [id])?;
    if kind == FolderKind::Mods.as_str() {
        conn.execute(
            "INSERT OR IGNORE INTO mod_folder_ignored(game_id, path) VALUES (?1, ?2)",
            params![game_id, path.to_lowercase()],
        )?;
    }
    Ok(())
}

/// Games that have save or mod folders (for the overview pages).
pub fn games_with_folders(db: &Database) -> CoreResult<Vec<GameWithFolders>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title,
           SUM(f.kind = 'saves'), SUM(f.kind = 'mods')
         FROM game_folders f JOIN games g ON g.id = f.game_id
         GROUP BY g.id ORDER BY g.sort_title",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(GameWithFolders {
            game_id: r.get(0)?,
            title: r.get(1)?,
            saves: r.get::<_, i64>(2)? as usize,
            mods: r.get::<_, i64>(3)? as usize,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Likely save folders for a game: known save locations whose folder name
/// matches the title, plus Steam Cloud folders for Steam games.
pub fn suggest_save_folders(
    roots: &[PathBuf],
    title: &str,
    steam_userdata: &[PathBuf],
) -> Vec<String> {
    let wanted = normalize_title(title);
    if wanted.len() < 3 {
        return Vec::new();
    }
    let compact = |s: &str| normalize_title(s).replace(' ', "");
    let wanted_c = wanted.replace(' ', "");
    let matches = |name: &str| {
        let c = compact(name);
        c.len() >= 3
            && (c == wanted_c
                || (c.len() >= 5 && wanted_c.starts_with(&c))
                || wanted_c.len() >= 5 && c.starts_with(&wanted_c))
    };
    let mut out: Vec<String> = Vec::new();
    let mut push = |p: PathBuf| {
        let s = p.to_string_lossy().into_owned();
        if !out.contains(&s) {
            out.push(s);
        }
    };
    for root in roots {
        let Ok(rd) = fs::read_dir(root) else { continue };
        for e in rd.flatten().filter(|e| e.path().is_dir()) {
            let name = e.file_name().to_string_lossy().into_owned();
            if matches(&name) {
                push(e.path());
                continue;
            }
            // One level deeper: publisher folders like "Rockstar Games\GTA V".
            if let Ok(inner) = fs::read_dir(e.path()) {
                for i in inner.flatten().filter(|i| i.path().is_dir()) {
                    if matches(&i.file_name().to_string_lossy()) {
                        push(i.path());
                    }
                }
            }
        }
    }
    for d in steam_userdata.iter().filter(|d| d.is_dir()) {
        push(d.clone());
    }
    out.truncate(8);
    out
}

// ----- Save backups ------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveManifest {
    pub game_id: i64,
    pub title: String,
    pub created_at: String,
    pub kind: String,
    /// Source folders; files are stored as `f<index>/<relative path>`.
    pub folders: Vec<String>,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackup {
    pub file_name: String,
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
    pub kind: String,
    pub files: usize,
}

pub fn game_backup_dir(root: &Path, game_id: i64, title: &str) -> PathBuf {
    root.join(format!("{} ({game_id})", safe_name(title)))
}

fn walk(
    dir: &Path,
    base: &Path,
    out: &mut Vec<(PathBuf, String)>,
    depth: u32,
) -> std::io::Result<()> {
    if depth > 24 {
        return Ok(());
    }
    for e in fs::read_dir(dir)? {
        let e = e?;
        let ft = e.file_type()?;
        let p = e.path();
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk(&p, base, out, depth + 1)?;
        } else if ft.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                let rel = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((p.clone(), rel));
            }
        }
    }
    Ok(())
}

/// Zips all save folders of a game. `kind`: `manual`, `auto` or `pre-restore`.
pub fn create_save_backup(
    db: &Database,
    root: &Path,
    game_id: i64,
    kind: &str,
) -> CoreResult<SaveBackup> {
    let title = game_title(db, game_id)?;
    let dirs: Vec<GameFolder> = folders(db, game_id, FolderKind::Saves)?
        .into_iter()
        .filter(|f| f.exists)
        .collect();
    if dirs.is_empty() {
        return Err(CoreError::validation("folders", "no_save_folders"));
    }
    let mut files = Vec::new();
    for (i, d) in dirs.iter().enumerate() {
        let mut list = Vec::new();
        walk(Path::new(&d.path), Path::new(&d.path), &mut list, 0)?;
        files.extend(list.into_iter().map(|(p, rel)| (p, format!("f{i}/{rel}"))));
    }
    let total: u64 = files
        .iter()
        .filter_map(|(p, _)| fs::metadata(p).ok().map(|m| m.len()))
        .sum();
    if total > MAX_SAVE_BYTES {
        return Err(CoreError::validation("folders", "saves_too_large"));
    }
    let dir = game_backup_dir(root, game_id, &title);
    fs::create_dir_all(&dir)?;
    let now = now_unix();
    let mut name = format!("{}-{kind}.zip", stamp(now));
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{}-{kind}-{n}.zip", stamp(now));
        n += 1;
    }
    let target = dir.join(&name);
    let tmp = target.with_extension("part");
    {
        let mut zip = zip::ZipWriter::new(File::create(&tmp)?);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(total > u32::MAX as u64);
        let manifest = SaveManifest {
            game_id,
            title: title.clone(),
            created_at: unix_to_iso(now),
            kind: kind.to_string(),
            folders: dirs.iter().map(|d| d.path.clone()).collect(),
            files: files.len(),
            bytes: total,
        };
        zip.start_file(MANIFEST, opts).map_err(zip_err)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifest).unwrap_or_default())?;
        let mut buf = Vec::new();
        for (path, rel) in &files {
            buf.clear();
            // Games may hold a save file open; skip it instead of failing everything.
            match File::open(path).and_then(|mut f| f.read_to_end(&mut buf)) {
                Ok(_) => {
                    zip.start_file(rel.as_str(), opts).map_err(zip_err)?;
                    zip.write_all(&buf)?;
                }
                Err(e) => log::warn!("save file skipped ({e})"),
            }
        }
        zip.finish().map_err(zip_err)?;
    }
    fs::rename(&tmp, &target)?;
    let size = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
    Ok(SaveBackup {
        file_name: name,
        path: target.to_string_lossy().into_owned(),
        size_bytes: size,
        created_at: unix_to_iso(now),
        kind: kind.to_string(),
        files: files.len(),
    })
}

fn zip_err(e: zip::result::ZipError) -> CoreError {
    CoreError::Io(std::io::Error::other(e.to_string()))
}

fn read_manifest(path: &Path) -> Option<SaveManifest> {
    let mut zip = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    let mut f = zip.by_name(MANIFEST).ok()?;
    let mut s = String::new();
    f.by_ref()
        .take(crate::services::archive::MAX_META_BYTES)
        .read_to_string(&mut s)
        .ok()?;
    serde_json::from_str(&s).ok()
}

pub fn list_save_backups(db: &Database, root: &Path, game_id: i64) -> CoreResult<Vec<SaveBackup>> {
    let title = game_title(db, game_id)?;
    let dir = game_backup_dir(root, game_id, &title);
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(&dir) else {
        return Ok(out);
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x != "zip").unwrap_or(true) {
            continue;
        }
        let Some(m) = read_manifest(&p) else { continue };
        out.push(SaveBackup {
            file_name: e.file_name().to_string_lossy().into_owned(),
            path: p.to_string_lossy().into_owned(),
            size_bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
            created_at: m.created_at,
            kind: m.kind,
            files: m.files,
        });
    }
    out.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then(b.file_name.cmp(&a.file_name))
    });
    Ok(out)
}

/// The backup must be a file of this game's backup folder.
fn resolve_backup(
    db: &Database,
    root: &Path,
    game_id: i64,
    file_name: &str,
) -> CoreResult<PathBuf> {
    if file_name.contains(['/', '\\']) || file_name.contains("..") || !file_name.ends_with(".zip") {
        return Err(CoreError::validation("fileName", "invalid"));
    }
    let title = game_title(db, game_id)?;
    let p = game_backup_dir(root, game_id, &title).join(file_name);
    if !p.is_file() {
        return Err(CoreError::not_found("save_backup", file_name));
    }
    Ok(p)
}

pub fn delete_save_backup(
    db: &Database,
    root: &Path,
    game_id: i64,
    file_name: &str,
) -> CoreResult<()> {
    fs::remove_file(resolve_backup(db, root, game_id, file_name)?)?;
    Ok(())
}

/// Keeps the newest `keep` automatic backups; manual ones are never pruned.
pub fn prune_auto(db: &Database, root: &Path, game_id: i64, keep: usize) -> CoreResult<usize> {
    let autos: Vec<SaveBackup> = list_save_backups(db, root, game_id)?
        .into_iter()
        .filter(|b| b.kind == "auto")
        .collect();
    let mut removed = 0;
    for b in autos.iter().skip(keep) {
        if fs::remove_file(&b.path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Safe join of an archive path below `base` (no absolute paths, no `..`).
fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':']) {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

/// Restores a save backup. The current saves are backed up first ("pre-restore").
/// Files from the backup overwrite current ones; other files are left alone.
pub fn restore_save_backup(
    db: &Database,
    root: &Path,
    game_id: i64,
    file_name: &str,
) -> CoreResult<usize> {
    let path = resolve_backup(db, root, game_id, file_name)?;
    let manifest =
        read_manifest(&path).ok_or_else(|| CoreError::validation("fileName", "invalid_backup"))?;
    if manifest.game_id != game_id {
        return Err(CoreError::validation("fileName", "other_game"));
    }
    // Saves of the current state – unless there is nothing to save yet.
    match create_save_backup(db, root, game_id, "pre-restore") {
        Ok(_) => {}
        Err(CoreError::Validation { .. }) => {}
        Err(e) => return Err(e),
    }
    let mut zip = zip::ZipArchive::new(File::open(&path)?).map_err(zip_err)?;
    let mut restored = 0;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(zip_err)?;
        let Ok(name) = entry.name().map(|n| n.into_owned()) else {
            continue;
        };
        if name == MANIFEST || entry.is_dir() {
            continue;
        }
        let Some((idx, rel)) = name.split_once('/') else {
            continue;
        };
        let Some(folder) = idx
            .strip_prefix('f')
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| manifest.folders.get(n))
        else {
            continue;
        };
        let Some(target) = safe_join(Path::new(folder), rel) else {
            log::warn!("unsafe path in save backup skipped");
            continue;
        };
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        // Never trust the size in the header: stop at the limit.
        let left = MAX_SAVE_BYTES.saturating_sub(total);
        let mut out = File::create(&target)?;
        let copied = std::io::copy(&mut (&mut entry).take(left + 1), &mut out)?;
        if copied > left {
            return Err(CoreError::validation("fileName", "saves_too_large"));
        }
        total += copied;
        restored += 1;
    }
    Ok(restored)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveGameOverview {
    pub game_id: i64,
    pub title: String,
    pub cover_path: Option<String>,
    pub folders: usize,
    pub missing_folders: usize,
    pub backups: usize,
    pub last_backup_at: Option<String>,
    pub total_bytes: u64,
}

/// Every game with save folders and the state of its backups (for the Backups page).
pub fn save_overview(db: &Database, root: &Path) -> CoreResult<Vec<SaveGameOverview>> {
    let games: Vec<(i64, String, Option<String>)> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT DISTINCT g.id, g.title,
               (SELECT a.file_path FROM artwork a WHERE a.game_id = g.id AND a.kind IN ('cover', 'banner')
                ORDER BY a.kind = 'cover' DESC, a.source = 'custom' DESC LIMIT 1)
             FROM game_folders f JOIN games g ON g.id = f.game_id
             WHERE f.kind = 'saves' ORDER BY g.sort_title",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut out = Vec::new();
    for (game_id, title, cover_path) in games {
        let f = folders(db, game_id, FolderKind::Saves)?;
        let backups = list_save_backups(db, root, game_id)?;
        out.push(SaveGameOverview {
            game_id,
            title,
            cover_path,
            folders: f.len(),
            missing_folders: f.iter().filter(|x| !x.exists).count(),
            backups: backups.len(),
            last_backup_at: backups.first().map(|b| b.created_at.clone()),
            total_bytes: backups.iter().map(|b| b.size_bytes).sum(),
        });
    }
    Ok(out)
}

// ----- Mods -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModEntry {
    pub folder_id: i64,
    pub folder: String,
    pub name: String,
    pub enabled: bool,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_at: Option<String>,
    pub notes: Option<String>,
    /// Read from the mod's own files (manifest, jar metadata) or its name.
    pub version: Option<String>,
    pub loader: Option<String>,
    pub mod_id: Option<String>,
    pub dependencies: Vec<String>,
    /// Dependencies that are not installed (only where the ids can be compared).
    pub missing_dependencies: Vec<String>,
    /// First seen in the last days.
    pub is_new: bool,
    /// Overwrote a file of the game – taking it away would leave a gap.
    pub replaces_original: bool,
}

fn dir_size(p: &Path) -> u64 {
    let mut list = Vec::new();
    if walk(p, p, &mut list, 0).is_err() {
        return 0;
    }
    list.iter()
        .filter_map(|(f, _)| fs::metadata(f).ok().map(|m| m.len()))
        .sum()
}

fn entries(dir: &Path) -> Vec<fs::DirEntry> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n != DISABLED_DIR && !n.starts_with('.')
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn list_mods(db: &Database, game_id: i64) -> CoreResult<Vec<ModEntry>> {
    let notes: std::collections::HashMap<String, String> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT name, notes FROM mod_notes WHERE game_id = ?1 AND notes IS NOT NULL",
        )?;
        let rows = stmt.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let fresh = crate::services::mod_watch::fresh(db, game_id)?;
    let replaced = crate::services::mod_watch::replaced(db, game_id)?;
    let mut out = Vec::new();
    for f in folders(db, game_id, FolderKind::Mods)?
        .into_iter()
        .filter(|f| f.exists)
    {
        let base = PathBuf::from(&f.path);
        for (dir, enabled) in [(base.clone(), true), (base.join(DISABLED_DIR), false)] {
            for e in entries(&dir) {
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(p) = &f.pattern {
                    if !matches_pattern(p, &name) {
                        continue;
                    }
                }
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let info = crate::services::mod_import::inspect_installed(&e.path());
                let key = (f.path.to_lowercase(), name.to_lowercase());
                out.push(ModEntry {
                    is_new: fresh.contains(&key),
                    replaces_original: replaced.contains(&key),
                    version: info.version,
                    loader: info.loader,
                    mod_id: info.mod_id,
                    dependencies: info.dependencies,
                    missing_dependencies: Vec::new(),
                    folder_id: f.id,
                    folder: f.path.clone(),
                    notes: notes.get(&name).cloned(),
                    name,
                    enabled,
                    is_dir,
                    size_bytes: if is_dir {
                        dir_size(&e.path())
                    } else {
                        meta.as_ref().map(|m| m.len()).unwrap_or(0)
                    },
                    modified_at: meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| unix_to_iso(d.as_secs() as i64)),
                });
            }
        }
    }
    // Missing dependencies – only for loaders whose dependency ids are mod ids.
    let ids: std::collections::HashSet<String> = out
        .iter()
        .filter_map(|m| m.mod_id.as_ref().map(|i| i.to_lowercase()))
        .collect();
    for m in &mut out {
        if matches!(m.loader.as_deref(), Some("SMAPI" | "Fabric" | "Quilt")) {
            m.missing_dependencies = m
                .dependencies
                .iter()
                .filter(|d| !ids.contains(&d.to_lowercase()))
                .cloned()
                .collect();
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

fn mod_folder(db: &Database, game_id: i64, folder_id: i64) -> CoreResult<PathBuf> {
    Ok(PathBuf::from(
        mod_folder_entry(db, game_id, folder_id)?.path,
    ))
}

fn mod_folder_entry(db: &Database, game_id: i64, folder_id: i64) -> CoreResult<GameFolder> {
    folders(db, game_id, FolderKind::Mods)?
        .into_iter()
        .find(|f| f.id == folder_id && f.exists)
        .ok_or_else(|| CoreError::not_found("folder", folder_id))
}

/// In a folder with a name list, only listed names may be moved (never game files).
fn check_allowed(db: &Database, game_id: i64, folder_id: i64, name: &str) -> CoreResult<PathBuf> {
    let f = mod_folder_entry(db, game_id, folder_id)?;
    if let Some(p) = &f.pattern {
        if !matches_pattern(p, name) {
            return Err(CoreError::validation("name", "not_a_mod"));
        }
        // The mod took the place of a game file: without it the game would miss that file.
        if crate::services::mod_watch::replaced(db, game_id)?
            .contains(&(f.path.to_lowercase(), name.to_lowercase()))
        {
            return Err(CoreError::validation("name", "replaces_original"));
        }
    }
    Ok(PathBuf::from(f.path))
}

fn check_mod_name(name: &str) -> CoreResult<()> {
    if name.is_empty()
        || name.contains(['/', '\\', ':'])
        || name == "."
        || name == ".."
        || name == DISABLED_DIR
    {
        return Err(CoreError::validation("name", "invalid"));
    }
    Ok(())
}

/// Turns a mod on or off by moving it in or out of `.gamevault-disabled`.
pub fn set_mod_enabled(
    db: &Database,
    game_id: i64,
    folder_id: i64,
    name: &str,
    enabled: bool,
) -> CoreResult<()> {
    check_mod_name(name)?;
    let base = check_allowed(db, game_id, folder_id, name)?;
    let off = base.join(DISABLED_DIR);
    let (from, to) = if enabled {
        (off.join(name), base.join(name))
    } else {
        (base.join(name), off.join(name))
    };
    if !from.exists() {
        return Err(CoreError::not_found("mod", name));
    }
    if to.exists() {
        return Err(CoreError::validation("name", "mod_conflict"));
    }
    fs::create_dir_all(to.parent().unwrap_or(&base))?;
    fs::rename(&from, &to)?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let ft = e.file_type()?;
        if ft.is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()))?;
        } else if ft.is_file() {
            fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// Adds mods from files or folders. A `.zip` is unpacked into its own folder.
pub fn install_mods(
    db: &Database,
    game_id: i64,
    folder_id: i64,
    sources: &[String],
) -> CoreResult<usize> {
    let base = mod_folder(db, game_id, folder_id)?;
    let mut added = 0;
    for s in sources {
        let src = PathBuf::from(s);
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let is_zip = src
            .extension()
            .map(|x| x.eq_ignore_ascii_case("zip"))
            .unwrap_or(false);
        if is_zip && src.is_file() {
            let stem = src
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or(name.clone());
            let target = base.join(&stem);
            if target.exists() {
                return Err(CoreError::validation("name", "mod_conflict"));
            }
            // The careful unpacker: safe names only, limits against archive bombs.
            if let Err(e) =
                crate::services::archive::extract(&src, &target, &|rel| Some(PathBuf::from(rel)))
            {
                let _ = fs::remove_dir_all(&target);
                return Err(e);
            }
        } else {
            let target = base.join(&name);
            if target.exists() {
                return Err(CoreError::validation("name", "mod_conflict"));
            }
            if src.is_dir() {
                copy_dir(&src, &target)?;
            } else if src.is_file() {
                fs::copy(&src, &target)?;
            } else {
                continue;
            }
        }
        added += 1;
    }
    Ok(added)
}

/// Moves a mod out of the game into `removed_root` (recoverable).
pub fn remove_mod(
    db: &Database,
    game_id: i64,
    folder_id: i64,
    name: &str,
    removed_root: &Path,
) -> CoreResult<String> {
    check_mod_name(name)?;
    let base = check_allowed(db, game_id, folder_id, name)?;
    let from = [base.join(name), base.join(DISABLED_DIR).join(name)]
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| CoreError::not_found("mod", name))?;
    let title = game_title(db, game_id)?;
    let dir = removed_root.join(safe_name(&title));
    fs::create_dir_all(&dir)?;
    let target = dir.join(format!("{}-{}", stamp(now_unix()), name));
    if fs::rename(&from, &target).is_err() {
        // Other drive: copy, then delete.
        if from.is_dir() {
            copy_dir(&from, &target)?;
            fs::remove_dir_all(&from)?;
        } else {
            fs::copy(&from, &target)?;
            fs::remove_file(&from)?;
        }
    }
    Ok(target.to_string_lossy().into_owned())
}

pub fn set_mod_notes(
    db: &Database,
    game_id: i64,
    name: &str,
    notes: Option<&str>,
) -> CoreResult<()> {
    check_mod_name(name)?;
    let notes = notes
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| n.chars().take(1000).collect::<String>());
    db.conn()?.execute(
        "INSERT INTO mod_notes(game_id, name, notes) VALUES (?1, ?2, ?3)
         ON CONFLICT(game_id, name) DO UPDATE SET notes = excluded.notes",
        params![game_id, name, notes],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(db: &Database) -> i64 {
        db.conn()
            .unwrap()
            .execute("INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'Red Dead Redemption 2', 'rdr2', 'manual')", [])
            .unwrap();
        1
    }

    #[test]
    fn save_backup_restore_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let id = game(&db);
        let saves = tmp
            .path()
            .join("Rockstar Games")
            .join("Red Dead Redemption 2")
            .join("Profiles");
        fs::create_dir_all(saves.join("A1")).unwrap();
        fs::write(saves.join("A1").join("SRDR30000"), b"chapter 2").unwrap();
        let root = tmp.path().join("Backups");
        assert!(
            create_save_backup(&db, &root, id, "manual").is_err(),
            "no folder yet"
        );
        add_folder(
            &db,
            id,
            FolderKind::Saves,
            saves.to_str().unwrap(),
            None,
            None,
        )
        .unwrap();
        let b = create_save_backup(&db, &root, id, "manual").unwrap();
        assert_eq!(b.files, 1);

        fs::write(saves.join("A1").join("SRDR30000"), b"chapter 6").unwrap();
        fs::write(saves.join("A1").join("new"), b"x").unwrap();
        let n = restore_save_backup(&db, &root, id, &b.file_name).unwrap();
        assert_eq!(n, 1);
        assert_eq!(
            fs::read(saves.join("A1").join("SRDR30000")).unwrap(),
            b"chapter 2"
        );
        assert!(
            saves.join("A1").join("new").exists(),
            "other files are not deleted"
        );
        let list = list_save_backups(&db, &root, id).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|b| b.kind == "pre-restore"));
        assert!(delete_save_backup(&db, &root, id, "../x.zip").is_err());

        for _ in 0..3 {
            create_save_backup(&db, &root, id, "auto").unwrap();
        }
        assert_eq!(prune_auto(&db, &root, id, 1).unwrap(), 2);
    }

    #[test]
    fn suggests_folders_by_title() {
        let tmp = tempfile::tempdir().unwrap();
        let docs = tmp.path().join("Documents");
        fs::create_dir_all(docs.join("Rockstar Games").join("Red Dead Redemption 2")).unwrap();
        fs::create_dir_all(docs.join("Unrelated")).unwrap();
        let s = suggest_save_folders(&[docs], "Red Dead Redemption® 2", &[]);
        assert_eq!(s.len(), 1);
        assert!(s[0].ends_with("Red Dead Redemption 2"));
    }

    #[test]
    fn mods_on_off_install_and_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let id = game(&db);
        let mods = tmp.path().join("game").join("lml");
        fs::create_dir_all(mods.join("Better Horses")).unwrap();
        fs::write(mods.join("Better Horses").join("install.xml"), b"<x/>").unwrap();
        let f = add_folder(
            &db,
            id,
            FolderKind::Mods,
            mods.to_str().unwrap(),
            None,
            None,
        )
        .unwrap();
        assert_eq!(list_mods(&db, id).unwrap().len(), 1);

        set_mod_enabled(&db, id, f.id, "Better Horses", false).unwrap();
        let l = list_mods(&db, id).unwrap();
        assert!(!l[0].enabled);
        assert!(mods.join(DISABLED_DIR).join("Better Horses").is_dir());
        set_mod_enabled(&db, id, f.id, "Better Horses", true).unwrap();
        assert!(set_mod_enabled(&db, id, f.id, "../evil", true).is_err());

        let src = tmp.path().join("Trainer.asi");
        fs::write(&src, b"asi").unwrap();
        assert_eq!(
            install_mods(&db, id, f.id, &[src.to_string_lossy().into_owned()]).unwrap(),
            1
        );
        set_mod_notes(&db, id, "Trainer.asi", Some("F4 öffnet das Menü")).unwrap();
        let l = list_mods(&db, id).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(
            l.iter()
                .find(|m| m.name == "Trainer.asi")
                .unwrap()
                .notes
                .as_deref(),
            Some("F4 öffnet das Menü")
        );

        let moved = remove_mod(&db, id, f.id, "Trainer.asi", &tmp.path().join("removed")).unwrap();
        assert!(Path::new(&moved).is_file());
        assert_eq!(list_mods(&db, id).unwrap().len(), 1);
        assert!(add_folder(&db, id, FolderKind::Mods, "/", None, None).is_err());
    }
}
