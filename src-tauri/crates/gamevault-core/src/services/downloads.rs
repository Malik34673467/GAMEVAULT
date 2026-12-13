//! GAMEVAULT download manager: a queue of HTTP(S) downloads that can be paused,
//! resumed (also after a restart, via `Range` requests) and cancelled.
//!
//! Data arrives in `<name>.gvpart` next to the target and is renamed only when it
//! is complete, so a half-finished file never looks finished. Downloaded files are
//! never opened or run by GAMEVAULT.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: i64,
    pub url: String,
    pub file_name: String,
    pub target_dir: String,
    pub status: String,
    pub total_bytes: Option<i64>,
    pub done_bytes: i64,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}

impl Download {
    pub fn path(&self) -> PathBuf {
        Path::new(&self.target_dir).join(&self.file_name)
    }
    pub fn part_path(&self) -> PathBuf {
        Path::new(&self.target_dir).join(format!("{}.gvpart", self.file_name))
    }
}

pub const PART_EXT: &str = "gvpart";

// ----- Names & URLs -------------------------------------------------------------------

/// Only plain http(s) links without spaces or control characters.
pub fn validate_url(url: &str) -> CoreResult<String> {
    let u = url.trim();
    let lower = u.to_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(|| CoreError::validation("url", "http_only"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty()
        || u.len() > 2000
        || u.chars().any(|c| c.is_whitespace() || c.is_control())
        || host.contains('@')
    {
        return Err(CoreError::validation("url", "invalid"));
    }
    Ok(u.to_string())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A file name that is valid on Windows (no reserved names or characters).
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut n = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if n.chars().count() > 150 {
        let ext = Path::new(&n)
            .extension()
            .map(|e| e.to_string_lossy().to_string());
        let stem: String = n.chars().take(140).collect();
        n = match ext {
            Some(e) if e.len() <= 8 => format!("{stem}.{e}"),
            _ => stem,
        };
    }
    let stem = n.split('.').next().unwrap_or("").to_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "LPT1", "LPT2", "LPT3",
    ];
    if n.is_empty() || n.starts_with('.') || RESERVED.contains(&stem.as_str()) {
        n = format!("download_{n}");
    }
    if n.to_lowercase().ends_with(&format!(".{PART_EXT}")) {
        n.push_str(".file");
    }
    n
}

pub fn file_name_from_url(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let after_host = path.splitn(4, '/').nth(3).unwrap_or("");
    let last = after_host.rsplit('/').find(|s| !s.is_empty()).unwrap_or("");
    let name = sanitize_file_name(&percent_decode(last));
    if last.is_empty() {
        "download".into()
    } else {
        name
    }
}

/// `filename*=UTF-8''…` or `filename="…"` from a Content-Disposition header.
pub fn content_disposition_name(header: &str) -> Option<String> {
    let parts: Vec<&str> = header.split(';').map(str::trim).collect();
    let pick = |key: &str| {
        parts.iter().find_map(|p| {
            p.strip_prefix(key)
                .map(|v| v.trim().trim_matches('"').to_string())
        })
    };
    let raw = pick("filename*=")
        .map(|v| percent_decode(v.splitn(3, '\'').nth(2).unwrap_or(&v)))
        .or_else(|| pick("filename="))?;
    let name = Path::new(&raw.replace('\\', "/"))
        .file_name()?
        .to_string_lossy()
        .to_string();
    (!name.is_empty()).then(|| sanitize_file_name(&name))
}

/// `name.zip` → `name (1).zip` while a file or a running download already uses the name.
pub fn unique_name(dir: &Path, name: &str, taken: &[String]) -> String {
    let used = |n: &str| {
        dir.join(n).exists()
            || dir.join(format!("{n}.{PART_EXT}")).exists()
            || taken.iter().any(|t| t.eq_ignore_ascii_case(n))
    };
    if !used(name) {
        return name.to_string();
    }
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (1..1000)
        .map(|i| format!("{stem} ({i}){ext}"))
        .find(|n| !used(n))
        .unwrap_or_else(|| format!("{stem}-{}{ext}", std::process::id()))
}

// ----- Database -----------------------------------------------------------------------

const COLS: &str = "id, url, file_name, target_dir, status, total_bytes, done_bytes, error, created_at, updated_at, finished_at";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Download> {
    Ok(Download {
        id: r.get(0)?,
        url: r.get(1)?,
        file_name: r.get(2)?,
        target_dir: r.get(3)?,
        status: r.get(4)?,
        total_bytes: r.get(5)?,
        done_bytes: r.get(6)?,
        error: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        finished_at: r.get(10)?,
    })
}

pub fn list(db: &Database) -> CoreResult<Vec<Download>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM downloads ORDER BY
           CASE status WHEN 'downloading' THEN 0 WHEN 'queued' THEN 1 WHEN 'paused' THEN 2 ELSE 3 END,
           CASE WHEN status IN ('done', 'failed', 'cancelled') THEN updated_at END DESC, id"
    ))?;
    let rows = st.query_map([], row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(db: &Database, id: i64) -> CoreResult<Download> {
    db.conn()?
        .query_row(
            &format!("SELECT {COLS} FROM downloads WHERE id = ?1"),
            [id],
            row,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("download", id))
}

/// Adds a download to the queue. `target_dir` must be an absolute folder (created if missing).
pub fn add(db: &Database, url: &str, target_dir: &Path, name: Option<&str>) -> CoreResult<i64> {
    let url = validate_url(url)?;
    if !target_dir.is_absolute() {
        return Err(CoreError::validation("target_dir", "invalid"));
    }
    fs::create_dir_all(target_dir)
        .map_err(|_| CoreError::validation("target_dir", "not_writable"))?;
    let name = name
        .map(sanitize_file_name)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| file_name_from_url(&url));
    let conn = db.conn()?;
    let active: i64 = conn.query_row(
        "SELECT COUNT(*) FROM downloads WHERE status IN ('queued', 'downloading', 'paused')",
        [],
        |r| r.get(0),
    )?;
    if active >= 200 {
        return Err(CoreError::validation("downloads", "too_many"));
    }
    let taken = active_names(&conn, target_dir)?;
    let name = unique_name(target_dir, &name, &taken);
    conn.execute(
        "INSERT INTO downloads(url, file_name, target_dir) VALUES (?1, ?2, ?3)",
        params![url, name, target_dir.to_string_lossy()],
    )?;
    Ok(conn.last_insert_rowid())
}

fn active_names(conn: &rusqlite::Connection, dir: &Path) -> CoreResult<Vec<String>> {
    let mut st = conn.prepare(
        "SELECT file_name FROM downloads WHERE target_dir = ?1 AND status IN ('queued', 'downloading', 'paused')",
    )?;
    let rows = st.query_map([dir.to_string_lossy()], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn set_status(db: &Database, id: i64, status: &str, error: Option<&str>) -> CoreResult<()> {
    let finished = matches!(status, "done" | "failed" | "cancelled");
    db.conn()?.execute(
        "UPDATE downloads SET status = ?2, error = ?3, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
           finished_at = CASE WHEN ?4 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE NULL END
         WHERE id = ?1",
        params![id, status, error, finished],
    )?;
    Ok(())
}

fn set_progress(db: &Database, id: i64, done: u64, total: Option<u64>) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE downloads SET done_bytes = ?2, total_bytes = COALESCE(?3, total_bytes),
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![id, done as i64, total.map(|t| t as i64)],
    )?;
    Ok(())
}

/// Puts a paused/failed download back into the queue.
pub fn resume(db: &Database, id: i64) -> CoreResult<()> {
    let d = get(db, id)?;
    if !matches!(d.status.as_str(), "paused" | "failed") {
        return Err(CoreError::validation("download", "not_resumable"));
    }
    set_status(db, id, "queued", None)
}

/// Pauses a queued download (a running one is paused by its worker).
pub fn pause_queued(db: &Database, id: i64) -> CoreResult<bool> {
    let n = db.conn()?.execute(
        "UPDATE downloads SET status = 'paused', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND status = 'queued'",
        [id],
    )?;
    Ok(n > 0)
}

/// Cancels a download that is not running and removes its partial data.
pub fn cancel_idle(db: &Database, id: i64) -> CoreResult<()> {
    let d = get(db, id)?;
    if matches!(d.status.as_str(), "queued" | "paused" | "failed") {
        let _ = fs::remove_file(d.part_path());
        set_status(db, id, "cancelled", None)?;
    }
    Ok(())
}

/// Removes finished/failed/cancelled entries from the list (files stay on disk).
pub fn clear_finished(db: &Database) -> CoreResult<usize> {
    Ok(db.conn()?.execute(
        "DELETE FROM downloads WHERE status IN ('done', 'cancelled', 'failed')",
        [],
    )?)
}

pub fn remove(db: &Database, id: i64) -> CoreResult<()> {
    let d = get(db, id)?;
    if d.status == "downloading" {
        return Err(CoreError::validation("download", "running"));
    }
    let _ = fs::remove_file(d.part_path());
    db.conn()?
        .execute("DELETE FROM downloads WHERE id = ?1", [id])?;
    Ok(())
}

/// After a restart nothing is running: interrupted downloads go back to the queue.
pub fn recover(db: &Database) -> CoreResult<usize> {
    Ok(db.conn()?.execute(
        "UPDATE downloads SET status = 'queued' WHERE status = 'downloading'",
        [],
    )?)
}

/// The next queued downloads (oldest first).
pub fn next_queued(db: &Database, limit: usize) -> CoreResult<Vec<i64>> {
    let conn = db.conn()?;
    let mut st =
        conn.prepare("SELECT id FROM downloads WHERE status = 'queued' ORDER BY id LIMIT ?1")?;
    let rows = st.query_map([limit as i64], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// ----- Transfer -----------------------------------------------------------------------

pub struct Opened {
    pub status: u16,
    /// Size of the whole file, if the server says.
    pub total: Option<u64>,
    /// The server continues at the requested offset (206).
    pub resumed: bool,
    pub file_name: Option<String>,
    pub reader: Box<dyn Read + Send>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FetchError {
    Network(String),
    Http(u16),
}

pub trait Source: Send + Sync {
    fn open(&self, url: &str, offset: u64) -> Result<Opened, FetchError>;
}

/// Real HTTP source (follows redirects, no total timeout so big files work).
pub struct HttpSource {
    agent: ureq::Agent,
}

impl HttpSource {
    pub fn new(version: &str) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .user_agent(format!("GAMEVAULT/{version} (download manager)"))
            .build()
            .into();
        Self { agent }
    }
}

/// `bytes 100-199/1000` → 1000
pub fn content_range_total(h: &str) -> Option<u64> {
    h.rsplit('/').next()?.trim().parse().ok()
}

impl Source for HttpSource {
    fn open(&self, url: &str, offset: u64) -> Result<Opened, FetchError> {
        let mut req = self.agent.get(url);
        if offset > 0 {
            req = req.header("Range", &format!("bytes={offset}-"));
        }
        let resp = req
            .call()
            .map_err(|e| FetchError::Network(short_error(&e)))?;
        let status = resp.status().as_u16();
        let header = |n: &str| {
            resp.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        let file_name = header("content-disposition").and_then(|h| content_disposition_name(&h));
        let (total, resumed) = match status {
            206 => (
                header("content-range").and_then(|h| content_range_total(&h)),
                true,
            ),
            200..=299 => (header("content-length").and_then(|v| v.parse().ok()), false),
            416 => (
                header("content-range").and_then(|h| content_range_total(&h)),
                true,
            ),
            _ => return Err(FetchError::Http(status)),
        };
        let reader = resp.into_body().into_with_config().limit(u64::MAX).reader();
        Ok(Opened {
            status,
            total,
            resumed,
            file_name,
            reader: Box::new(reader),
        })
    }
}

fn short_error(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "timeout".into(),
        ureq::Error::HostNotFound => "host_not_found".into(),
        ureq::Error::ConnectionFailed => "connection_failed".into(),
        ureq::Error::Tls(_) => "tls".into(),
        ureq::Error::TooManyRedirects => "redirects".into(),
        _ => "network".into(),
    }
}

/// Shared speed limit for all running downloads (0 = unlimited), in bytes per second.
pub struct Limiter {
    pub bytes_per_sec: AtomicU64,
    window: Mutex<(Instant, u64)>,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            bytes_per_sec: AtomicU64::new(0),
            window: Mutex::new((Instant::now(), 0)),
        }
    }
}

impl Limiter {
    pub fn take(&self, n: u64) {
        let limit = self.bytes_per_sec.load(Ordering::Relaxed);
        if limit == 0 {
            return;
        }
        let wait = {
            let mut w = self.window.lock().unwrap_or_else(|p| p.into_inner());
            if w.0.elapsed() >= Duration::from_secs(1) {
                *w = (Instant::now(), 0);
            }
            w.1 += n;
            let allowed = Duration::from_secs_f64(w.1 as f64 / limit as f64);
            allowed.saturating_sub(w.0.elapsed())
        };
        if !wait.is_zero() {
            std::thread::sleep(wait.min(Duration::from_secs(2)));
        }
    }
}

pub const RUN: u8 = 0;
pub const PAUSE: u8 = 1;
pub const CANCEL: u8 = 2;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done(PathBuf),
    Paused,
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: i64,
    pub done: u64,
    pub total: Option<u64>,
    /// bytes per second (smoothed)
    pub speed: u64,
}

/// Downloads one entry until it is complete, paused, cancelled or fails.
pub fn run(
    db: &Database,
    id: i64,
    source: &dyn Source,
    stop: &AtomicU8,
    limiter: &Limiter,
    progress: &dyn Fn(Progress),
) -> Outcome {
    match run_inner(db, id, source, stop, limiter, progress) {
        Ok(o) => o,
        Err(e) => Outcome::Failed(e),
    }
}

fn run_inner(
    db: &Database,
    id: i64,
    source: &dyn Source,
    stop: &AtomicU8,
    limiter: &Limiter,
    progress: &dyn Fn(Progress),
) -> Result<Outcome, String> {
    let mut d = get(db, id).map_err(|e| e.to_string())?;
    set_status(db, id, "downloading", None).map_err(|e| e.to_string())?;
    fs::create_dir_all(&d.target_dir).map_err(|_| "target_not_writable".to_string())?;
    let mut offset = fs::metadata(d.part_path()).map(|m| m.len()).unwrap_or(0);
    let opened = match source.open(&d.url, offset) {
        Ok(o) => o,
        Err(FetchError::Http(s)) => return Ok(Outcome::Failed(format!("http_{s}"))),
        Err(FetchError::Network(m)) => return Ok(Outcome::Failed(m)),
    };
    // 416 = we already have everything.
    let already_complete = opened.status == 416 && opened.total == Some(offset) && offset > 0;
    if !opened.resumed && offset > 0 {
        // The server cannot continue: start again from zero.
        offset = 0;
        let _ = fs::remove_file(d.part_path());
    }
    // A nicer name from the server, only for a fresh start of an automatically named download.
    if offset == 0 {
        if let Some(server_name) = &opened.file_name {
            if d.file_name == file_name_from_url(&d.url) && server_name != &d.file_name {
                let conn = db.conn().map_err(|e| e.to_string())?;
                let taken = active_names(&conn, Path::new(&d.target_dir)).unwrap_or_default();
                let n = unique_name(Path::new(&d.target_dir), server_name, &taken);
                conn.execute(
                    "UPDATE downloads SET file_name = ?2 WHERE id = ?1",
                    params![id, n],
                )
                .map_err(|e| e.to_string())?;
                d.file_name = n;
            }
        }
    }
    let total = opened.total;
    let mut done = offset;
    if !already_complete {
        // Fresh start: write + truncate. Resume: append only. (On Windows a file opened
        // for appending cannot be truncated – "Access is denied".)
        let mut opts = OpenOptions::new();
        if offset == 0 {
            opts.write(true).create(true).truncate(true);
        } else {
            opts.append(true);
        }
        let mut file = opts
            .open(d.part_path())
            .map_err(|_| "target_not_writable".to_string())?;
        let mut reader = opened.reader;
        let mut buf = vec![0u8; 64 * 1024];
        let mut last = Instant::now();
        let (mut speed_t, mut speed_bytes, mut speed) = (Instant::now(), 0u64, 0u64);
        loop {
            match stop.load(Ordering::Relaxed) {
                PAUSE => {
                    file.flush().ok();
                    let _ = set_progress(db, id, done, total);
                    return Ok(Outcome::Paused);
                }
                CANCEL => {
                    drop(file);
                    let _ = fs::remove_file(d.part_path());
                    return Ok(Outcome::Cancelled);
                }
                _ => {}
            }
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => {
                    file.flush().ok();
                    let _ = set_progress(db, id, done, total);
                    return Ok(Outcome::Failed("connection_lost".into()));
                }
            };
            file.write_all(&buf[..n])
                .map_err(|_| "disk_write_failed".to_string())?;
            done += n as u64;
            speed_bytes += n as u64;
            limiter.take(n as u64);
            if speed_t.elapsed() >= Duration::from_secs(1) {
                let now = speed_bytes as f64 / speed_t.elapsed().as_secs_f64();
                speed = if speed == 0 {
                    now as u64
                } else {
                    (speed as f64 * 0.6 + now * 0.4) as u64
                };
                speed_t = Instant::now();
                speed_bytes = 0;
            }
            if last.elapsed() >= Duration::from_millis(500) {
                last = Instant::now();
                let _ = set_progress(db, id, done, total);
                progress(Progress {
                    id,
                    done,
                    total,
                    speed,
                });
            }
        }
        file.flush().map_err(|_| "disk_write_failed".to_string())?;
        file.sync_all().ok();
    }
    if let Some(t) = total {
        if done != t {
            let _ = set_progress(db, id, done, total);
            return Ok(Outcome::Failed("incomplete".into()));
        }
    }
    // Move into place; another file may have appeared with the same name meanwhile.
    let dir = PathBuf::from(&d.target_dir);
    let mut final_name = d.file_name.clone();
    if dir.join(&final_name).exists() {
        final_name = unique_name(&dir, &final_name, &[]);
    }
    fs::rename(d.part_path(), dir.join(&final_name)).map_err(|_| "rename_failed".to_string())?;
    let conn = db.conn().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE downloads SET file_name = ?2, done_bytes = ?3, total_bytes = ?3 WHERE id = ?1",
        params![id, final_name, done as i64],
    )
    .map_err(|e| e.to_string())?;
    drop(conn);
    progress(Progress {
        id,
        done,
        total: Some(done),
        speed: 0,
    });
    Ok(Outcome::Done(dir.join(final_name)))
}

/// Writes the result of [`run`] to the database.
pub fn finish(db: &Database, id: i64, outcome: &Outcome) -> CoreResult<()> {
    match outcome {
        Outcome::Done(_) => set_status(db, id, "done", None),
        Outcome::Paused => set_status(db, id, "paused", None),
        Outcome::Cancelled => set_status(db, id, "cancelled", None),
        Outcome::Failed(e) => set_status(db, id, "failed", Some(e)),
    }
}

/// Size of the partial file of a download (for resumed progress display).
pub fn part_size(d: &Download) -> u64 {
    File::open(d.part_path())
        .and_then(|f| f.metadata())
        .map(|m| m.len())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::Arc;

    /// Serves a byte array with range support; can break off after `cut` bytes.
    struct Mem {
        data: Vec<u8>,
        cut: Mutex<Option<usize>>,
        ranges: bool,
        name: Option<String>,
    }

    struct Broken(Cursor<Vec<u8>>);
    impl Read for Broken {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.0.read(buf)?;
            if n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "cut",
                ));
            }
            Ok(n)
        }
    }

    impl Source for Mem {
        fn open(&self, _url: &str, offset: u64) -> Result<Opened, FetchError> {
            let start = if self.ranges { offset as usize } else { 0 };
            let mut slice = self.data[start..].to_vec();
            let cut = self.cut.lock().unwrap().take();
            let reader: Box<dyn Read + Send> = match cut {
                Some(c) => {
                    slice.truncate(c);
                    Box::new(Broken(Cursor::new(slice)))
                }
                None => Box::new(Cursor::new(slice)),
            };
            Ok(Opened {
                status: if self.ranges && offset > 0 { 206 } else { 200 },
                total: Some(self.data.len() as u64),
                resumed: self.ranges && offset > 0,
                file_name: self.name.clone(),
                reader,
            })
        }
    }

    fn data(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn names_urls_and_headers() {
        assert!(validate_url("ftp://x").is_err());
        assert!(validate_url("https://exa mple.com/a").is_err());
        assert!(validate_url("https://user@evil.com/").is_err());
        assert!(validate_url("https://cdn.example.com/a/b.zip?x=1").is_ok());
        assert_eq!(
            file_name_from_url("https://x.com/files/My%20Mod%20v2.zip?dl=1"),
            "My Mod v2.zip"
        );
        assert_eq!(file_name_from_url("https://x.com/"), "download");
        assert_eq!(sanitize_file_name("a<b>:c?.exe"), "a_b__c_.exe");
        assert_eq!(sanitize_file_name("CON.txt"), "download_CON.txt");
        assert_eq!(sanitize_file_name("x.gvpart"), "x.gvpart.file");
        assert_eq!(
            content_disposition_name("attachment; filename=\"Map Pack.zip\""),
            Some("Map Pack.zip".into())
        );
        assert_eq!(
            content_disposition_name("attachment; filename*=UTF-8''Gr%C3%BC%C3%9Fe.7z"),
            Some("Grüße.7z".into())
        );
        assert_eq!(
            content_disposition_name("attachment; filename=\"..\\..\\evil.exe\""),
            Some("evil.exe".into())
        );
        assert_eq!(content_range_total("bytes 100-199/1000"), Some(1000));
    }

    #[test]
    fn queue_pause_resume_and_finish() {
        let db = Database::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let src = Mem {
            data: data(300_000),
            cut: Mutex::new(Some(100_000)),
            ranges: true,
            name: None,
        };
        let id = add(&db, "https://x.com/big.bin", dir.path(), None).unwrap();
        let stop = AtomicU8::new(RUN);
        let lim = Limiter::default();
        // Connection breaks after 100 kB → failed, partial data kept.
        let o = run(&db, id, &src, &stop, &lim, &|_| {});
        assert_eq!(o, Outcome::Failed("connection_lost".into()));
        finish(&db, id, &o).unwrap();
        let d = get(&db, id).unwrap();
        assert_eq!(part_size(&d), 100_000);
        resume(&db, id).unwrap();
        // Continues at 100 kB with a Range request.
        let o = run(&db, id, &src, &stop, &lim, &|_| {});
        let Outcome::Done(path) = o.clone() else {
            panic!("{o:?}")
        };
        finish(&db, id, &o).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data(300_000));
        assert!(!d.part_path().exists());
        let d = get(&db, id).unwrap();
        assert_eq!(
            (d.status.as_str(), d.done_bytes, d.total_bytes),
            ("done", 300_000, Some(300_000))
        );
        // Same name again → "big (1).bin".
        let id2 = add(&db, "https://x.com/big.bin", dir.path(), None).unwrap();
        assert_eq!(get(&db, id2).unwrap().file_name, "big (1).bin");
    }

    #[test]
    fn server_without_ranges_starts_over_and_server_name_is_used() {
        let db = Database::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let src = Mem {
            data: data(50_000),
            cut: Mutex::new(None),
            ranges: false,
            name: Some("Real Name.zip".into()),
        };
        let id = add(&db, "https://x.com/download", dir.path(), None).unwrap();
        // Stale partial data from an earlier attempt.
        fs::write(get(&db, id).unwrap().part_path(), vec![9u8; 1000]).unwrap();
        let o = run(
            &db,
            id,
            &src,
            &AtomicU8::new(RUN),
            &Limiter::default(),
            &|_| {},
        );
        let Outcome::Done(path) = o else { panic!() };
        assert!(path.ends_with("Real Name.zip"));
        assert_eq!(fs::read(path).unwrap(), data(50_000));
    }

    #[test]
    fn pause_and_cancel_flags() {
        let db = Database::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let src = Mem {
            data: data(10_000),
            cut: Mutex::new(None),
            ranges: true,
            name: None,
        };
        let id = add(&db, "https://x.com/a.bin", dir.path(), None).unwrap();
        assert_eq!(
            run(
                &db,
                id,
                &src,
                &AtomicU8::new(PAUSE),
                &Limiter::default(),
                &|_| {}
            ),
            Outcome::Paused
        );
        assert_eq!(
            run(
                &db,
                id,
                &src,
                &AtomicU8::new(CANCEL),
                &Limiter::default(),
                &|_| {}
            ),
            Outcome::Cancelled
        );
        assert!(!get(&db, id).unwrap().part_path().exists());
        // Interrupted by a crash → back to the queue after a restart.
        assert_eq!(recover(&db).unwrap(), 1);
        assert!(pause_queued(&db, id).unwrap());
        finish(&db, id, &Outcome::Cancelled).unwrap();
        assert!(
            !pause_queued(&db, id).unwrap(),
            "finished downloads are not paused"
        );
        assert_eq!(clear_finished(&db).unwrap(), 1);
    }

    /// The real HTTP client against a tiny local server with Range support.
    #[test]
    fn http_source_resumes_with_range() {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;
        let body = Arc::new(data(20_000));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let b = body.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(2).flatten() {
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut range = 0usize;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_lowercase().strip_prefix("range: bytes=") {
                        range = v.trim().trim_end_matches('-').parse().unwrap_or(0);
                    }
                }
                let mut s = stream;
                let part = &b[range..];
                let head = if range > 0 {
                    format!("HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n", part.len(), range, b.len() - 1, b.len())
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Disposition: attachment; filename=\"served.bin\"\r\nConnection: close\r\n\r\n", part.len())
                };
                s.write_all(head.as_bytes()).unwrap();
                s.write_all(part).unwrap();
            }
        });
        let src = HttpSource::new("test");
        let url = format!("http://127.0.0.1:{port}/file");
        let mut o = src.open(&url, 0).unwrap();
        assert_eq!((o.status, o.total, o.resumed), (200, Some(20_000), false));
        assert_eq!(o.file_name.as_deref(), Some("served.bin"));
        let mut v = Vec::new();
        o.reader.read_to_end(&mut v).unwrap();
        assert_eq!(v.len(), 20_000);
        let mut o = src.open(&url, 15_000).unwrap();
        assert_eq!((o.status, o.total, o.resumed), (206, Some(20_000), true));
        let mut v = Vec::new();
        o.reader.read_to_end(&mut v).unwrap();
        assert_eq!(v, body[15_000..]);
    }
}
