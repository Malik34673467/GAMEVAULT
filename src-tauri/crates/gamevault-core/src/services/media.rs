//! MediaService: screenshots and videos in the gallery.
//!
//! GAMEVAULT only keeps references: originals are never moved, renamed or
//! deleted. Scans only look at folders the user configured (plus Steam's own
//! screenshot folders) – never the whole computer.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Deserializer, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::paths;

pub const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];
pub const VIDEO_EXT: &[&str] = &["mp4", "webm", "mov", "mkv"];
const MAX_FILES_PER_SCAN: usize = 50_000;
const MAX_DESCRIPTION: usize = 2000;
const MAX_TAGS: usize = 20;
const THUMB_SIZE: u32 = 480;
const MAX_THUMB_SOURCE: u64 = 80 * 1024 * 1024;

fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

pub fn kind_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    if IMAGE_EXT.contains(&ext.as_str()) {
        Some("image")
    } else if VIDEO_EXT.contains(&ext.as_str()) {
        Some("video")
    } else {
        None
    }
}

/// Unix seconds → `YYYY-MM-DDTHH:MM:SS.000Z`.
pub fn unix_to_iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

fn modified_iso(meta: &std::fs::Metadata) -> String {
    let secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    unix_to_iso(secs)
}

/// Letters and digits only, lower case – for matching file/folder names to titles.
fn simplify(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A folder to scan. `game_id` fixes the game (e.g. a Steam screenshot folder).
#[derive(Debug, Clone)]
pub struct ScanSource {
    pub dir: PathBuf,
    pub game_id: Option<i64>,
    pub max_depth: u32,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub missing: usize,
    pub unreadable_dirs: Vec<String>,
}

struct Titles(Vec<(String, i64)>);

impl Titles {
    fn load(conn: &Connection) -> CoreResult<Self> {
        let mut stmt = conn.prepare("SELECT id, title FROM games")?;
        let mut v: Vec<(String, i64)> = stmt
            .query_map([], |r| Ok((simplify(&r.get::<_, String>(1)?), r.get(0)?)))?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|(t, _)| t.chars().count() >= 3)
            .collect();
        // Longest title first: "Hades II" wins over "Hades".
        v.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
        Ok(Self(v))
    }

    /// Game whose title the file name or one of its parent folders starts with.
    fn guess(&self, file: &Path, root: &Path) -> Option<i64> {
        let mut names = vec![file.file_stem()?.to_string_lossy().into_owned()];
        let mut dir = file.parent();
        while let Some(d) = dir {
            if d == root || !d.starts_with(root) {
                break;
            }
            if let Some(n) = d.file_name() {
                names.push(n.to_string_lossy().into_owned());
            }
            dir = d.parent();
        }
        names.iter().find_map(|n| {
            let s = simplify(n);
            self.0
                .iter()
                .find(|(t, _)| s.starts_with(t.as_str()))
                .map(|(_, id)| *id)
        })
    }
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)?.flatten() {
        if out.len() >= MAX_FILES_PER_SCAN {
            return Ok(());
        }
        let path = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            // Steam keeps small copies in "thumbnails"; skip hidden folders too.
            if depth > 0 && name != "thumbnails" && !name.starts_with('.') {
                let _ = walk(&path, depth - 1, out);
            }
        } else if ft.is_file() && kind_of(&path).is_some() {
            out.push(path);
        }
    }
    Ok(())
}

/// Scans the given folders and keeps the gallery in sync with them.
pub fn scan(db: &Database, sources: &[ScanSource]) -> CoreResult<ScanReport> {
    let mut report = ScanReport::default();
    let mut conn = db.conn()?;
    let titles = Titles::load(&conn)?;
    let tx = conn.transaction()?;
    let mut seen: HashSet<String> = HashSet::new();
    let mut scanned_roots = Vec::new();
    for src in sources {
        let mut files = Vec::new();
        if let Err(e) = walk(&src.dir, src.max_depth, &mut files) {
            log::warn!("media folder not readable: {} ({e})", src.dir.display());
            report
                .unreadable_dirs
                .push(src.dir.to_string_lossy().into_owned());
            continue;
        }
        scanned_roots.push(paths::normalize(&src.dir.to_string_lossy()));
        for file in files {
            let path = file.to_string_lossy().into_owned();
            let norm = paths::normalize(&path);
            if !seen.insert(norm.clone()) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&file) else {
                continue;
            };
            let kind = kind_of(&file).unwrap_or("image");
            let game = src.game_id.or_else(|| titles.guess(&file, &src.dir));
            let existing: Option<i64> = tx
                .query_row("SELECT id FROM media WHERE path_norm = ?1", [&norm], |r| {
                    r.get(0)
                })
                .optional()?;
            match existing {
                Some(id) => {
                    tx.execute(
                        "UPDATE media SET path = ?2, size_bytes = ?3, missing = 0,
                           game_id = CASE WHEN game_set_by_user = 1 THEN game_id ELSE COALESCE(?4, game_id) END
                         WHERE id = ?1",
                        params![id, path, meta.len() as i64, game],
                    )?;
                    report.updated += 1;
                }
                None => {
                    tx.execute(
                        "INSERT INTO media(path, path_norm, kind, game_id, source, size_bytes, taken_at)
                         VALUES (?1, ?2, ?3, ?4, 'scan', ?5, ?6)",
                        params![path, norm, kind, game, meta.len() as i64, modified_iso(&meta)],
                    )?;
                    report.added += 1;
                }
            }
        }
    }
    // Files that vanished from scanned folders: forget plain entries, keep
    // entries with the user's own data but mark them missing.
    let rows: Vec<(i64, String, bool)> = {
        let mut stmt = tx.prepare(
            "SELECT id, path_norm, (description IS NOT NULL OR is_favorite = 1 OR game_set_by_user = 1
                                     OR EXISTS (SELECT 1 FROM media_tags t WHERE t.media_id = media.id))
             FROM media WHERE source = 'scan'",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (id, norm, has_user_data) in rows {
        if seen.contains(&norm) {
            continue;
        }
        let in_scanned = scanned_roots
            .iter()
            .any(|r| norm.starts_with(&format!("{r}\\")) || norm.starts_with(&format!("{r}/")));
        if !in_scanned {
            continue;
        }
        if has_user_data {
            report.missing += tx.execute(
                "UPDATE media SET missing = 1 WHERE id = ?1 AND missing = 0",
                [id],
            )?;
        } else {
            report.removed += tx.execute("DELETE FROM media WHERE id = ?1", [id])?;
        }
    }
    tx.commit()?;
    Ok(report)
}

/// Adds single files chosen by the user.
pub fn import_files(db: &Database, files: &[String]) -> CoreResult<usize> {
    let mut conn = db.conn()?;
    let titles = Titles::load(&conn)?;
    let tx = conn.transaction()?;
    let mut added = 0;
    for f in files.iter().take(1000) {
        let p = Path::new(f.trim());
        let Some(kind) = kind_of(p) else { continue };
        let Ok(meta) = std::fs::metadata(p) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let path = p.to_string_lossy().into_owned();
        let game = titles.guess(p, p.parent().unwrap_or(p));
        added += tx.execute(
            "INSERT OR IGNORE INTO media(path, path_norm, kind, game_id, source, size_bytes, taken_at)
             VALUES (?1, ?2, ?3, ?4, 'import', ?5, ?6)",
            params![path, paths::normalize(&path), kind, game, meta.len() as i64, modified_iso(&meta)],
        )?;
    }
    tx.commit()?;
    Ok(added)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    pub id: i64,
    pub path: String,
    pub kind: String,
    pub game_id: Option<i64>,
    pub game_title: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub is_favorite: bool,
    pub size_bytes: Option<i64>,
    pub taken_at: String,
    pub missing: bool,
    pub source: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaQuery {
    #[serde(default)]
    pub search: Option<String>,
    /// `Some(0)` = media without a game.
    #[serde(default)]
    pub game_id: Option<i64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub favorites_only: bool,
    /// Local days, inclusive.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub oldest_first: bool,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaPage {
    pub items: Vec<MediaItem>,
    pub total: i64,
}

const ITEM_SQL: &str = "SELECT m.id, m.path, m.kind, m.game_id, g.title, m.description,
    (SELECT group_concat(tag, char(31)) FROM (SELECT tag FROM media_tags WHERE media_id = m.id ORDER BY tag)),
    m.is_favorite, m.size_bytes, m.taken_at, m.missing, m.source
    FROM media m LEFT JOIN games g ON g.id = m.game_id";

fn item_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<MediaItem> {
    Ok(MediaItem {
        id: r.get(0)?,
        path: r.get(1)?,
        kind: r.get(2)?,
        game_id: r.get(3)?,
        game_title: r.get(4)?,
        description: r.get(5)?,
        tags: r
            .get::<_, Option<String>>(6)?
            .map(|s| s.split('\u{1f}').map(str::to_string).collect())
            .unwrap_or_default(),
        is_favorite: r.get::<_, i64>(7)? == 1,
        size_bytes: r.get(8)?,
        taken_at: r.get(9)?,
        missing: r.get::<_, i64>(10)? == 1,
        source: r.get(11)?,
    })
}

pub fn query(db: &Database, q: &MediaQuery) -> CoreResult<MediaPage> {
    use rusqlite::types::Value as V;
    let mut wh: Vec<&str> = Vec::new();
    let mut args: Vec<V> = Vec::new();
    if let Some(s) = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        wh.push(
            "(m.path LIKE ?x ESCAPE '\\' OR m.description LIKE ?x ESCAPE '\\' OR g.title LIKE ?x ESCAPE '\\'
              OR EXISTS (SELECT 1 FROM media_tags t WHERE t.media_id = m.id AND t.tag LIKE ?x ESCAPE '\\'))",
        );
        let pat = format!(
            "%{}%",
            s.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        args.push(V::Text(pat));
    }
    match q.game_id {
        Some(0) => wh.push("m.game_id IS NULL"),
        Some(id) => {
            wh.push("m.game_id = ?x");
            args.push(V::Integer(id));
        }
        None => {}
    }
    if let Some(k) = q.kind.as_deref().filter(|k| *k == "image" || *k == "video") {
        wh.push("m.kind = ?x");
        args.push(V::Text(k.into()));
    }
    if q.favorites_only {
        wh.push("m.is_favorite = 1");
    }
    if let Some(f) = &q.from {
        wh.push("date(m.taken_at, 'localtime') >= ?x");
        args.push(V::Text(f.clone()));
    }
    if let Some(t) = &q.to {
        wh.push("date(m.taken_at, 'localtime') <= ?x");
        args.push(V::Text(t.clone()));
    }
    // Number the placeholders in order.
    let mut where_sql = String::new();
    let mut n = 0;
    for part in &wh {
        if !where_sql.is_empty() {
            where_sql.push_str(" AND ");
        }
        let mut p = part.to_string();
        let count = p.matches("?x").count();
        if count > 0 {
            n += 1;
            p = p.replace("?x", &format!("?{n}"));
        }
        where_sql.push_str(&p);
    }
    let where_clause = if where_sql.is_empty() {
        String::new()
    } else {
        format!(" WHERE {where_sql}")
    };
    let conn = db.conn()?;
    let total: i64 = conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM media m LEFT JOIN games g ON g.id = m.game_id{where_clause}"
        ),
        params_from_iter(args.iter()),
        |r| r.get(0),
    )?;
    let order = if q.oldest_first { "ASC" } else { "DESC" };
    let limit = q.limit.unwrap_or(200).clamp(1, 1000);
    let offset = q.offset.unwrap_or(0).max(0);
    let mut stmt = conn.prepare(&format!(
        "{ITEM_SQL}{where_clause} ORDER BY m.taken_at {order}, m.id {order} LIMIT {limit} OFFSET {offset}"
    ))?;
    let rows = stmt.query_map(params_from_iter(args.iter()), item_from_row)?;
    Ok(MediaPage {
        items: rows.collect::<Result<_, _>>()?,
        total,
    })
}

pub fn get(db: &Database, id: i64) -> CoreResult<MediaItem> {
    let conn = db.conn()?;
    conn.query_row(&format!("{ITEM_SQL} WHERE m.id = ?1"), [id], item_from_row)
        .optional()?
        .ok_or_else(|| CoreError::not_found("media", id))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaUpdate {
    #[serde(default, deserialize_with = "double_option")]
    pub description: Option<Option<String>>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub is_favorite: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub game_id: Option<Option<i64>>,
}

pub fn update(db: &Database, id: i64, u: MediaUpdate) -> CoreResult<MediaItem> {
    {
        let mut conn = db.conn()?;
        let tx = conn.transaction()?;
        let exists: i64 = tx.query_row("SELECT COUNT(*) FROM media WHERE id = ?1", [id], |r| {
            r.get(0)
        })?;
        if exists == 0 {
            return Err(CoreError::not_found("media", id));
        }
        if let Some(d) = u.description {
            let d = d.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            if d.as_ref()
                .map(|s| s.chars().count() > MAX_DESCRIPTION)
                .unwrap_or(false)
            {
                return Err(CoreError::validation("description", "too_long"));
            }
            tx.execute(
                "UPDATE media SET description = ?2 WHERE id = ?1",
                params![id, d],
            )?;
        }
        if let Some(f) = u.is_favorite {
            tx.execute(
                "UPDATE media SET is_favorite = ?2 WHERE id = ?1",
                params![id, f as i64],
            )?;
        }
        if let Some(g) = u.game_id {
            if let Some(gid) = g {
                crate::services::library::ensure_exists(&tx, gid)?;
            }
            tx.execute(
                "UPDATE media SET game_id = ?2, game_set_by_user = 1 WHERE id = ?1",
                params![id, g],
            )?;
        }
        if let Some(tags) = u.tags {
            let mut clean: Vec<String> = Vec::new();
            for t in tags {
                let t = t.trim().to_string();
                if t.is_empty() {
                    continue;
                }
                if t.chars().count() > 40 {
                    return Err(CoreError::validation("tags", "too_long"));
                }
                if !clean.iter().any(|c| c.eq_ignore_ascii_case(&t)) {
                    clean.push(t);
                }
            }
            if clean.len() > MAX_TAGS {
                return Err(CoreError::validation("tags", "too_many"));
            }
            tx.execute("DELETE FROM media_tags WHERE media_id = ?1", [id])?;
            for t in clean {
                tx.execute(
                    "INSERT INTO media_tags(media_id, tag) VALUES (?1, ?2)",
                    params![id, t],
                )?;
            }
        }
        tx.commit()?;
    }
    get(db, id)
}

/// Removes entries from the gallery. The files themselves stay untouched.
pub fn remove(db: &Database, ids: &[i64]) -> CoreResult<usize> {
    let conn = db.conn()?;
    let mut n = 0;
    for id in ids {
        n += conn.execute("DELETE FROM media WHERE id = ?1", [id])?;
    }
    Ok(n)
}

/// Games that have media, for the gallery filter.
pub fn games(db: &Database) -> CoreResult<Vec<crate::models::NamedItem>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, COUNT(*) FROM media m JOIN games g ON g.id = m.game_id
         GROUP BY g.id ORDER BY g.sort_title",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(crate::models::NamedItem {
            id: r.get(0)?,
            name: r.get(1)?,
            game_count: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Returns a cached thumbnail (JPEG, max 480 px) for an image; `None` for videos
/// and formats that cannot be decoded (the UI then shows the original).
pub fn thumbnail(db: &Database, thumbs_dir: &Path, id: i64) -> CoreResult<Option<String>> {
    let item = get(db, id)?;
    if item.kind != "image" {
        return Ok(None);
    }
    let src = Path::new(&item.path);
    let Ok(meta) = std::fs::metadata(src) else {
        return Ok(None);
    };
    if meta.len() > MAX_THUMB_SOURCE {
        return Ok(None);
    }
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let target = thumbs_dir.join(format!("{id}-{stamp}-{}.jpg", meta.len()));
    if target.is_file() {
        return Ok(Some(target.to_string_lossy().into_owned()));
    }
    let img = match image::ImageReader::open(src).and_then(|r| r.with_guessed_format()) {
        Ok(r) => match r.decode() {
            Ok(i) => i,
            Err(e) => {
                log::debug!("no thumbnail for media {id}: {e}");
                return Ok(None);
            }
        },
        Err(_) => return Ok(None),
    };
    std::fs::create_dir_all(thumbs_dir)?;
    // Old thumbnails of the same item are replaced.
    if let Ok(entries) = std::fs::read_dir(thumbs_dir) {
        let prefix = format!("{id}-");
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let thumb = img.thumbnail(THUMB_SIZE, THUMB_SIZE).to_rgb8();
    let tmp = target.with_extension("part");
    let file = std::fs::File::create(&tmp)?;
    let mut writer = std::io::BufWriter::new(file);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 80)
        .encode_image(&thumb)
        .map_err(|e| CoreError::Io(std::io::Error::other(e.to_string())))?;
    drop(writer);
    std::fs::rename(&tmp, &target)?;
    Ok(Some(target.to_string_lossy().into_owned()))
}

/// Deletes cached thumbnails of media that no longer exist.
pub fn prune_thumbnails(db: &Database, thumbs_dir: &Path) -> CoreResult<usize> {
    let ids: HashSet<i64> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare("SELECT id FROM media")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut removed = 0;
    if let Ok(entries) = std::fs::read_dir(thumbs_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let id: Option<i64> = name.split('-').next().and_then(|s| s.parse().ok());
            if id.map(|i| !ids.contains(&i)).unwrap_or(false)
                && std::fs::remove_file(e.path()).is_ok()
            {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(path: &Path) {
        let img = image::RgbImage::from_pixel(1200, 800, image::Rgb([120, 30, 200]));
        img.save(path).unwrap();
    }

    fn setup() -> (tempfile::TempDir, Database) {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES
                   (1, 'Hades', 'hades', 'manual'), (2, 'Hades II', 'hades ii', 'manual'),
                   (3, 'Cyberpunk 2077', 'cyberpunk 2077', 'steam');",
            )
            .unwrap();
        (tmp, db)
    }

    #[test]
    fn dates_are_formatted() {
        assert_eq!(unix_to_iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(unix_to_iso(1_764_000_000), "2025-11-24T16:00:00.000Z");
        assert_eq!(unix_to_iso(951_782_400), "2000-02-29T00:00:00.000Z");
    }

    #[test]
    fn scans_folders_matches_games_and_follows_changes() {
        let (tmp, db) = setup();
        let caps = tmp.path().join("Captures");
        std::fs::create_dir_all(caps.join("Cyberpunk 2077")).unwrap();
        std::fs::create_dir_all(caps.join("thumbnails")).unwrap();
        png(&caps.join("Hades II 2026-12-01 20-00-00.png"));
        png(&caps.join("Hades 2026-11-01.png"));
        png(&caps.join("Cyberpunk 2077").join("shot.png"));
        std::fs::write(caps.join("clip.mp4"), b"video").unwrap();
        std::fs::write(caps.join("notes.txt"), b"x").unwrap();
        std::fs::write(caps.join("thumbnails").join("t.png"), b"x").unwrap();
        let steam = tmp.path().join("steam");
        std::fs::create_dir_all(&steam).unwrap();
        png(&steam.join("20261201_1.png"));

        let sources = vec![
            ScanSource {
                dir: caps.clone(),
                game_id: None,
                max_depth: 3,
            },
            ScanSource {
                dir: steam.clone(),
                game_id: Some(3),
                max_depth: 0,
            },
            ScanSource {
                dir: tmp.path().join("missing"),
                game_id: None,
                max_depth: 1,
            },
        ];
        let r = scan(&db, &sources).unwrap();
        assert_eq!(r.added, 5);
        assert_eq!(r.unreadable_dirs.len(), 1);
        let page = query(&db, &MediaQuery::default()).unwrap();
        assert_eq!(page.total, 5);
        let by_name = |n: &str| {
            page.items
                .iter()
                .find(|i| i.path.ends_with(n))
                .unwrap()
                .clone()
        };
        assert_eq!(
            by_name("Hades II 2026-12-01 20-00-00.png").game_id,
            Some(2),
            "longest title wins"
        );
        assert_eq!(by_name("Hades 2026-11-01.png").game_id, Some(1));
        assert_eq!(by_name("shot.png").game_id, Some(3), "folder name");
        assert_eq!(
            by_name("20261201_1.png").game_id,
            Some(3),
            "fixed by source"
        );
        assert_eq!(by_name("clip.mp4").kind, "video");
        assert_eq!(by_name("clip.mp4").game_id, None);

        // user data survives, a user's game choice is never overwritten
        let shot = by_name("shot.png");
        update(
            &db,
            shot.id,
            MediaUpdate {
                game_id: Some(Some(1)),
                tags: Some(vec!["Boss".into(), "boss".into()]),
                ..Default::default()
            },
        )
        .unwrap();
        let again = scan(&db, &sources).unwrap();
        assert_eq!((again.added, again.updated), (0, 5));
        let shot = get(&db, shot.id).unwrap();
        assert_eq!(shot.game_id, Some(1));
        assert_eq!(shot.tags, vec!["Boss"]);

        // deleted files: plain entries vanish, entries with user data are marked
        std::fs::remove_file(caps.join("Cyberpunk 2077").join("shot.png")).unwrap();
        std::fs::remove_file(caps.join("clip.mp4")).unwrap();
        let r = scan(&db, &sources).unwrap();
        assert_eq!((r.removed, r.missing), (1, 1));
        assert!(get(&db, shot.id).unwrap().missing);
    }

    #[test]
    fn filters_favorites_and_thumbnails() {
        let (tmp, db) = setup();
        let a = tmp.path().join("Hades a.png");
        let b = tmp.path().join("b.webm");
        png(&a);
        std::fs::write(&b, b"x").unwrap();
        let n = import_files(
            &db,
            &[
                a.to_string_lossy().into(),
                b.to_string_lossy().into(),
                "/nope.png".into(),
            ],
        )
        .unwrap();
        assert_eq!(n, 2);
        let items = query(&db, &MediaQuery::default()).unwrap().items;
        let img = items.iter().find(|i| i.kind == "image").unwrap();
        assert_eq!(img.game_id, Some(1));
        update(
            &db,
            img.id,
            MediaUpdate {
                is_favorite: Some(true),
                description: Some(Some("Boss".into())),
                ..Default::default()
            },
        )
        .unwrap();

        let fav = query(
            &db,
            &MediaQuery {
                favorites_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(fav.total, 1);
        assert_eq!(
            query(
                &db,
                &MediaQuery {
                    search: Some("boss".into()),
                    ..Default::default()
                }
            )
            .unwrap()
            .total,
            1
        );
        assert_eq!(
            query(
                &db,
                &MediaQuery {
                    kind: Some("video".into()),
                    ..Default::default()
                }
            )
            .unwrap()
            .total,
            1
        );
        assert_eq!(
            query(
                &db,
                &MediaQuery {
                    game_id: Some(0),
                    ..Default::default()
                }
            )
            .unwrap()
            .total,
            1
        );
        assert_eq!(
            query(
                &db,
                &MediaQuery {
                    from: Some("2999-01-01".into()),
                    ..Default::default()
                }
            )
            .unwrap()
            .total,
            0
        );
        assert_eq!(games(&db).unwrap()[0].name, "Hades");

        let thumbs = tmp.path().join("thumbs");
        let t = thumbnail(&db, &thumbs, img.id).unwrap().unwrap();
        let dims = image::image_dimensions(&t).unwrap();
        assert_eq!(dims, (480, 320));
        assert_eq!(
            thumbnail(&db, &thumbs, img.id).unwrap().unwrap(),
            t,
            "cached"
        );
        let vid = items.iter().find(|i| i.kind == "video").unwrap();
        assert_eq!(thumbnail(&db, &thumbs, vid.id).unwrap(), None);

        assert_eq!(remove(&db, &[img.id]).unwrap(), 1);
        assert!(a.exists(), "the original file stays");
        assert_eq!(prune_thumbnails(&db, &thumbs).unwrap(), 1);
    }
}
