//! File transfers between the PC and a paired phone.
//!
//! * **Phone → PC** ("up"): the phone announces name, size and SHA-256, then sends
//!   chunks at the offset the PC expects. Data goes into a `.part` file in the inbox
//!   folder; only when the size and the SHA-256 match is it renamed to its final name
//!   (never over an existing file). After a break the phone asks for the offset and
//!   continues – also after a restart of the PC (state lives in the database).
//! * **PC → phone** ("down"): either a file the user sends from the PC ("offer") or a
//!   file the phone picks from the shared folder. The phone reads chunks by offset and
//!   checks the SHA-256 at the end.
//!
//! Transfers belong to one device; another device can never read or write them.
//! Phone-chosen paths only ever resolve inside the shared folder (no `..`, no drive
//! letters, no links). Nothing received is ever executed.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::services::archive::safe_rel;
use crate::{CoreError, CoreResult};

/// Largest single file the phone may send (also protects the disk).
pub const MAX_UPLOAD: u64 = 32 * 1024 * 1024 * 1024;
/// Largest chunk in one request.
pub const MAX_CHUNK: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: String,
    pub device_id: String,
    /// up (phone → PC) · down (PC → phone)
    pub direction: String,
    pub name: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub done: u64,
    /// running · complete · failed · cancelled
    pub state: String,
    pub path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn new_id() -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).unwrap_or_default();
    b.iter().map(|x| format!("{x:02x}")).collect()
}

const COLS: &str =
    "id, device_id, direction, name, size, sha256, done, state, path, created_at, updated_at";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Transfer> {
    Ok(Transfer {
        id: r.get(0)?,
        device_id: r.get(1)?,
        direction: r.get(2)?,
        name: r.get(3)?,
        size: r.get::<_, i64>(4)?.max(0) as u64,
        sha256: r.get(5)?,
        done: r.get::<_, i64>(6)?.max(0) as u64,
        state: r.get(7)?,
        path: r.get(8)?,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
    })
}

pub fn get(db: &Database, id: &str) -> CoreResult<Transfer> {
    db.conn()?
        .query_row(
            &format!("SELECT {COLS} FROM remote_transfers WHERE id = ?1"),
            [id],
            row,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("transfer", id))
}

/// A transfer of this device (others are "not found" – no hint that it exists).
pub fn owned(db: &Database, id: &str, device: &str) -> CoreResult<Transfer> {
    let t = get(db, id)?;
    if t.device_id != device {
        return Err(CoreError::not_found("transfer", id));
    }
    Ok(t)
}

pub fn list(db: &Database, device: Option<&str>) -> CoreResult<Vec<Transfer>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM remote_transfers WHERE (?1 IS NULL OR device_id = ?1) ORDER BY updated_at DESC LIMIT 200"
    ))?;
    let rows = st.query_map(params![device], row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn set_progress(
    db: &Database,
    id: &str,
    done: u64,
    state: &str,
    path: Option<&str>,
) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE remote_transfers SET done = ?2, state = ?3, path = COALESCE(?4, path),
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![id, done as i64, state, path],
    )?;
    Ok(())
}

/// A safe file name from the phone: no folders, no reserved names, not empty, ≤ 180 chars.
pub fn clean_name(name: &str) -> CoreResult<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let rel = safe_rel(&cleaned).ok_or_else(|| CoreError::validation("name", "invalid"))?;
    let s = rel.to_string_lossy().into_owned();
    if s.contains(['/', '\\']) || s.is_empty() {
        return Err(CoreError::validation("name", "invalid"));
    }
    Ok(s.chars().take(180).collect())
}

/// `name`, or `name (2).ext`, … – the first that does not exist in `dir`.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..10_000)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{stem} ({}){ext}", new_id())))
}

fn valid_sha(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// ----- Phone → PC -------------------------------------------------------------------------

/// Starts (or, with the same name/size/hash from the same device, resumes) an upload.
pub fn up_begin(
    db: &Database,
    inbox: &Path,
    device: &str,
    name: &str,
    size: u64,
    sha256: &str,
) -> CoreResult<Transfer> {
    let name = clean_name(name)?;
    if size > MAX_UPLOAD {
        return Err(CoreError::validation("size", "too_large"));
    }
    let sha = sha256.to_lowercase();
    if !valid_sha(&sha) {
        return Err(CoreError::validation("sha256", "invalid"));
    }
    // Resume an unfinished upload of the same file.
    let existing: Option<String> = db
        .conn()?
        .query_row(
            "SELECT id FROM remote_transfers WHERE device_id = ?1 AND direction = 'up' AND name = ?2
               AND size = ?3 AND sha256 = ?4 AND state = 'running' ORDER BY updated_at DESC LIMIT 1",
            params![device, name, size as i64, sha],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        let t = get(db, &id)?;
        let part = PathBuf::from(t.path.clone().unwrap_or_default());
        let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if part.as_os_str().is_empty() || have > size {
            let _ = fs::remove_file(&part);
            set_progress(db, &id, 0, "running", None)?;
        } else if have != t.done {
            set_progress(db, &id, have, "running", None)?;
        }
        return get(db, &id);
    }
    fs::create_dir_all(inbox)?;
    let id = new_id();
    let part = inbox.join(format!(".{id}.part"));
    File::create(&part)?;
    db.conn()?.execute(
        "INSERT INTO remote_transfers(id, device_id, direction, name, size, sha256, done, state, path)
         VALUES (?1, ?2, 'up', ?3, ?4, ?5, 0, 'running', ?6)",
        params![id, device, name, size as i64, sha, part.to_string_lossy()],
    )?;
    log::info!("transfer {id}: receiving {name} ({size} bytes) from {device}");
    get(db, &id)
}

/// Writes one chunk. It must start exactly where the PC is; otherwise nothing is written
/// and the expected offset comes back as error-free `done` (the phone continues from there).
pub fn up_chunk(
    db: &Database,
    device: &str,
    id: &str,
    offset: u64,
    data: &[u8],
) -> CoreResult<u64> {
    let t = owned(db, id, device)?;
    if t.direction != "up" || t.state != "running" {
        return Err(CoreError::validation("transfer", "not_running"));
    }
    if data.len() > MAX_CHUNK {
        return Err(CoreError::validation("chunk", "too_large"));
    }
    let part = PathBuf::from(t.path.clone().unwrap_or_default());
    let have = fs::metadata(&part)
        .map(|m| m.len())
        .map_err(|_| CoreError::validation("transfer", "part_missing"))?;
    if offset != have {
        return Ok(have);
    }
    if have + data.len() as u64 > t.size {
        return Err(CoreError::validation("chunk", "beyond_size"));
    }
    let mut f = OpenOptions::new().append(true).open(&part)?;
    f.write_all(data)?;
    let done = have + data.len() as u64;
    set_progress(db, id, done, "running", None)?;
    Ok(done)
}

/// Checks size and SHA-256 and gives the file its final name. Returns the final path.
pub fn up_finish(db: &Database, device: &str, id: &str, inbox: &Path) -> CoreResult<Transfer> {
    let t = owned(db, id, device)?;
    if t.direction != "up" {
        return Err(CoreError::validation("transfer", "not_running"));
    }
    if t.state == "complete" {
        return Ok(t);
    }
    let part = PathBuf::from(t.path.clone().unwrap_or_default());
    let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have != t.size {
        return Err(CoreError::validation("transfer", "incomplete"));
    }
    let sha = sha256_file(&part)?;
    if Some(sha) != t.sha256 {
        // Corrupt: start over instead of keeping a broken file.
        File::create(&part)?;
        set_progress(db, id, 0, "running", None)?;
        log::warn!("transfer {id}: checksum mismatch, restarting");
        return Err(CoreError::validation("transfer", "checksum"));
    }
    let target = unique_path(inbox, &t.name);
    fs::rename(&part, &target)?;
    set_progress(db, id, t.size, "complete", Some(&target.to_string_lossy()))?;
    log::info!("transfer {id}: saved as {}", target.display());
    get(db, id)
}

pub fn cancel(db: &Database, device: Option<&str>, id: &str) -> CoreResult<()> {
    let t = match device {
        Some(d) => owned(db, id, d)?,
        None => get(db, id)?,
    };
    if t.state == "running" {
        if t.direction == "up" {
            if let Some(p) = &t.path {
                let _ = fs::remove_file(p);
            }
        }
        set_progress(db, id, t.done, "cancelled", None)?;
    }
    Ok(())
}

// ----- PC → phone -------------------------------------------------------------------------

/// Registers a PC file for one device. `sha256` is filled in later by [`hash`].
pub fn down_begin(db: &Database, device: &str, path: &Path) -> CoreResult<Transfer> {
    let meta =
        fs::metadata(path).map_err(|_| CoreError::not_found("file", path.to_string_lossy()))?;
    if !meta.is_file() {
        return Err(CoreError::validation("path", "not_a_file"));
    }
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    // Same file asked for again → same transfer (resume on the phone).
    let existing: Option<String> = db
        .conn()?
        .query_row(
            "SELECT id FROM remote_transfers WHERE device_id = ?1 AND direction = 'down' AND path = ?2
               AND size = ?3 AND state <> 'cancelled' LIMIT 1",
            params![device, path.to_string_lossy(), meta.len() as i64],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        return get(db, &id);
    }
    let id = new_id();
    db.conn()?.execute(
        "INSERT INTO remote_transfers(id, device_id, direction, name, size, done, state, path)
         VALUES (?1, ?2, 'down', ?3, ?4, 0, 'running', ?5)",
        params![id, device, name, meta.len() as i64, path.to_string_lossy()],
    )?;
    get(db, &id)
}

/// Reads a chunk of a PC → phone transfer.
pub fn down_read(
    db: &Database,
    device: &str,
    id: &str,
    offset: u64,
    len: usize,
) -> CoreResult<Vec<u8>> {
    let t = owned(db, id, device)?;
    if t.direction != "down" || t.state == "cancelled" {
        return Err(CoreError::validation("transfer", "not_running"));
    }
    let path = PathBuf::from(t.path.unwrap_or_default());
    let mut f =
        File::open(&path).map_err(|_| CoreError::not_found("file", path.to_string_lossy()))?;
    let size = f.metadata()?.len();
    if size != t.size {
        return Err(CoreError::validation("transfer", "file_changed"));
    }
    if offset > size {
        return Err(CoreError::validation("chunk", "beyond_size"));
    }
    f.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; len.min(MAX_CHUNK).min((size - offset) as usize)];
    f.read_exact(&mut buf)?;
    let done = offset + buf.len() as u64;
    let state = if done >= size { "complete" } else { "running" };
    // Progress for the PC's view; "complete" only means everything was read once.
    if done > t.done || state == "complete" {
        set_progress(db, id, done.max(t.done), state, None)?;
    }
    Ok(buf)
}

/// SHA-256 of a PC → phone file (computed once, then stored).
pub fn hash(db: &Database, device: &str, id: &str) -> CoreResult<String> {
    let t = owned(db, id, device)?;
    if let Some(h) = t.sha256 {
        return Ok(h);
    }
    let h = sha256_file(Path::new(&t.path.unwrap_or_default()))?;
    db.conn()?.execute(
        "UPDATE remote_transfers SET sha256 = ?2 WHERE id = ?1",
        params![id, h],
    )?;
    Ok(h)
}

// ----- Shared folder ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SharedEntry {
    pub name: String,
    /// Path relative to the shared folder (`/` separated).
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<String>,
}

/// Resolves a phone-given relative path inside the shared folder (or refuses).
pub fn shared_path(root: &Path, rel: &str) -> CoreResult<PathBuf> {
    if rel.trim().is_empty() || rel == "/" {
        return Ok(root.to_path_buf());
    }
    let r = safe_rel(rel).ok_or_else(|| CoreError::validation("path", "invalid"))?;
    let p = root.join(r);
    // Links could point outside – refuse them on every level.
    let mut cur = root.to_path_buf();
    for c in p
        .strip_prefix(root)
        .map_err(|_| CoreError::validation("path", "invalid"))?
        .components()
    {
        cur.push(c);
        if fs::symlink_metadata(&cur)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            return Err(CoreError::validation("path", "invalid"));
        }
    }
    Ok(p)
}

pub fn shared_list(root: &Path, rel: &str) -> CoreResult<Vec<SharedEntry>> {
    fs::create_dir_all(root)?;
    let dir = shared_path(root, rel)?;
    let mut out = Vec::new();
    for e in fs::read_dir(&dir)?.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let meta = e.metadata().ok();
        let rel_path = e
            .path()
            .strip_prefix(root)
            .map(|p| {
                p.components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();
        out.push(SharedEntry {
            name,
            path: rel_path,
            is_dir: ft.is_dir(),
            size: if ft.is_dir() {
                0
            } else {
                meta.as_ref().map(|m| m.len()).unwrap_or(0)
            },
            modified: meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| crate::services::media::unix_to_iso(d.as_secs() as i64)),
        });
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect()
    }

    #[test]
    fn upload_resumes_verifies_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let inbox = tmp.path().join("in");
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let h = sha(&data);
        let t = up_begin(
            &db,
            &inbox,
            "dev1",
            "../../photo.jpg",
            data.len() as u64,
            &h,
        )
        .unwrap();
        assert_eq!(t.name, "photo.jpg");
        assert_eq!(
            up_chunk(&db, "dev1", &t.id, 0, &data[..100_000]).unwrap(),
            100_000
        );
        // Wrong offset → nothing written, the right offset comes back.
        assert_eq!(
            up_chunk(&db, "dev1", &t.id, 50, &data[..10]).unwrap(),
            100_000
        );
        // Another device cannot touch it.
        assert!(up_chunk(&db, "dev2", &t.id, 100_000, &data[100_000..]).is_err());
        // Connection lost: the phone starts again with the same file → same transfer, same offset.
        let again = up_begin(&db, &inbox, "dev1", "photo.jpg", data.len() as u64, &h).unwrap();
        assert_eq!((again.id.clone(), again.done), (t.id.clone(), 100_000));
        assert!(up_finish(&db, "dev1", &t.id, &inbox).is_err(), "incomplete");
        up_chunk(&db, "dev1", &t.id, 100_000, &data[100_000..]).unwrap();
        fs::write(inbox.join("photo.jpg"), b"older file").unwrap();
        let done = up_finish(&db, "dev1", &t.id, &inbox).unwrap();
        assert_eq!(done.state, "complete");
        assert!(done.path.as_deref().unwrap().ends_with("photo (2).jpg"));
        assert_eq!(fs::read(inbox.join("photo (2).jpg")).unwrap(), data);
        assert_eq!(fs::read(inbox.join("photo.jpg")).unwrap(), b"older file");
    }

    #[test]
    fn corrupt_upload_starts_over() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let t = up_begin(&db, tmp.path(), "d", "a.bin", 4, &sha(b"abcd")).unwrap();
        up_chunk(&db, "d", &t.id, 0, b"abXd").unwrap();
        assert!(up_finish(&db, "d", &t.id, tmp.path()).is_err());
        assert_eq!(get(&db, &t.id).unwrap().done, 0);
        assert!(up_begin(&db, tmp.path(), "d", "a.bin", 4, "nothex").is_err());
        assert!(up_begin(&db, tmp.path(), "d", "", 4, &sha(b"abcd")).is_err());
        assert!(up_begin(&db, tmp.path(), "d", "big.iso", MAX_UPLOAD + 1, &sha(b"x")).is_err());
    }

    #[test]
    fn download_and_shared_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let share = tmp.path().join("share");
        fs::create_dir_all(share.join("Sub")).unwrap();
        fs::write(share.join("Sub").join("save.zip"), b"0123456789").unwrap();
        fs::write(tmp.path().join("secret.txt"), b"no").unwrap();
        let l = shared_list(&share, "").unwrap();
        assert_eq!((l[0].name.as_str(), l[0].is_dir), ("Sub", true));
        let l = shared_list(&share, "Sub").unwrap();
        assert_eq!(l[0].path, "Sub/save.zip");
        assert!(shared_path(&share, "../secret.txt").is_err());
        assert!(shared_path(&share, "C:/Windows").is_err());
        let p = shared_path(&share, "Sub/save.zip").unwrap();
        let t = down_begin(&db, "dev1", &p).unwrap();
        assert_eq!(down_read(&db, "dev1", &t.id, 0, 4).unwrap(), b"0123");
        assert_eq!(down_read(&db, "dev1", &t.id, 4, 100).unwrap(), b"456789");
        assert!(down_read(&db, "dev2", &t.id, 0, 4).is_err());
        assert_eq!(hash(&db, "dev1", &t.id).unwrap(), sha(b"0123456789"));
        assert_eq!(get(&db, &t.id).unwrap().state, "complete");
        assert_eq!(
            down_begin(&db, "dev1", &p).unwrap().id,
            t.id.clone().to_string()
        );
        // The file changed on the PC → the phone has to start over.
        fs::write(&p, b"changed!").unwrap();
        assert!(down_read(&db, "dev1", &t.id, 0, 4).is_err());
    }
}
