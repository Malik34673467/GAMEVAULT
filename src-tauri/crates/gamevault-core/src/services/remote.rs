//! GAMEVAULT REMOTE – data side: paired phones, their rights, pairing codes and
//! the programs a phone may start.
//!
//! Security model:
//! * Pairing needs a one-time code from the QR (valid 2 minutes, a few attempts)
//!   AND a click on "allow" on the PC.
//! * A paired phone gets a random 256-bit secret; only its SHA-256 is stored here.
//! * New phones may only look ("view"); everything else is switched on per device.
//! * The phone can start only programs from a list that is kept on the PC.

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

/// Rights a phone can have.
pub const PERMISSIONS: &[&str] = &[
    "view",
    "launch",
    // Close running games (graceful first, forced only on request).
    "close",
    "downloads",
    "power",
    "clipboard",
    "mirror",
    // Send files to the PC and read the shared folder.
    "files",
    // Change a few selected GAMEVAULT settings and run modules (backups, Guardian, rules).
    "settings",
    // Watch the PC screen on the phone.
    "screen",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub model: Option<String>,
    pub permissions: Vec<String>,
    pub created_at: String,
    pub last_seen: Option<String>,
    pub last_ip: Option<String>,
    pub settings: DeviceSettings,
    pub info: DeviceInfo,
    /// Unix seconds: until then the phone has guest rights, afterwards it may only look.
    pub guest_until: Option<i64>,
}

/// What the user set for this phone on the PC.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceSettings {
    /// Send PC notifications to this phone.
    pub notify: bool,
    /// Allow sound when this phone shares its screen.
    pub audio: bool,
    /// Highest picture size (short side, e.g. 720) for screen sharing; 0 = any.
    pub max_height: u32,
    /// Highest frame rate for screen sharing; 0 = any.
    pub max_fps: u32,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            notify: true,
            audio: true,
            max_height: 0,
            max_fps: 0,
        }
    }
}

impl DeviceSettings {
    pub fn validate(&self) -> CoreResult<()> {
        if ![0, 480, 720, 1080].contains(&self.max_height)
            || ![0, 30, 60, 90, 120].contains(&self.max_fps)
        {
            return Err(CoreError::validation("settings", "invalid"));
        }
        Ok(())
    }
}

/// What the phone reports about itself (shown on the PC).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceInfo {
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    pub android: Option<String>,
    pub app: Option<String>,
    /// The phone's owner lets the PC show the newest photos (None = older app).
    pub photos: Option<bool>,
    pub updated_at: Option<String>,
}

impl Device {
    pub fn can(&self, p: &str) -> bool {
        self.permissions.iter().any(|x| x == p)
    }
}

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("system random generator");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn clean_name(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn parse_perms(json: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(json)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| PERMISSIONS.contains(&p.as_str()))
        .collect()
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Device> {
    let perms: String = r.get(3)?;
    let settings: String = r.get(7)?;
    let info: String = r.get(8)?;
    Ok(Device {
        id: r.get(0)?,
        name: r.get(1)?,
        model: r.get(2)?,
        permissions: parse_perms(&perms),
        created_at: r.get(4)?,
        last_seen: r.get(5)?,
        last_ip: r.get(6)?,
        settings: serde_json::from_str(&settings).unwrap_or_default(),
        info: serde_json::from_str(&info).unwrap_or_default(),
        guest_until: r.get(9)?,
    })
}

const COLS: &str =
    "id, name, model, permissions, created_at, last_seen, last_ip, settings, info, guest_until";

pub fn devices(db: &Database) -> CoreResult<Vec<Device>> {
    let conn = db.conn()?;
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM remote_devices ORDER BY created_at"
    ))?;
    let rows = st.query_map([], row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn device(db: &Database, id: &str) -> CoreResult<Device> {
    db.conn()?
        .query_row(
            &format!("SELECT {COLS} FROM remote_devices WHERE id = ?1"),
            [id],
            row,
        )
        .optional()?
        .ok_or_else(|| CoreError::validation("device", "unknown"))
}

/// Stores a newly paired phone. Returns (device id, secret token for the phone).
pub fn add_device(db: &Database, name: &str, model: Option<&str>) -> CoreResult<(String, String)> {
    let name = clean_name(name, 60);
    let name = if name.is_empty() {
        "Android".to_string()
    } else {
        name
    };
    let id = random_hex(8);
    let token = random_hex(32);
    let conn = db.conn()?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM remote_devices", [], |r| r.get(0))?;
    if count >= 20 {
        return Err(CoreError::validation("device", "too_many"));
    }
    conn.execute(
        "INSERT INTO remote_devices(id, name, model, token_hash) VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            name,
            model.map(|m| clean_name(m, 60)),
            hash_token(&token)
        ],
    )?;
    Ok((id, token))
}

/// Checks a phone's secret. Returns the device on success.
pub fn authenticate(db: &Database, device_id: &str, token: &str) -> CoreResult<Option<Device>> {
    if token.len() != 64 || device_id.len() > 32 {
        return Ok(None);
    }
    let d = db
        .conn()?
        .query_row(
            &format!("SELECT {COLS} FROM remote_devices WHERE id = ?1 AND token_hash = ?2"),
            params![device_id, hash_token(token)],
            row,
        )
        .optional()?;
    // A guest whose time is over gets in with the base right only.
    match d {
        Some(d) if guest_over(&d, unix_now()) => {
            set_permissions(db, &d.id, &[])?;
            Ok(Some(device(db, &d.id)?))
        }
        d => Ok(d),
    }
}

// ----- Rights with one click ----------------------------------------------------------

pub const GUEST_SECS: i64 = 3600;

/// Rights of a preset: `view` (only look), `guest` (look and start games), `all`.
pub fn preset(name: &str) -> CoreResult<Vec<String>> {
    let v: &[&str] = match name {
        "view" => &["view"],
        "guest" => &["view", "launch"],
        "all" => PERMISSIONS,
        _ => return Err(CoreError::validation("preset", "unknown")),
    };
    Ok(v.iter().map(|s| s.to_string()).collect())
}

/// Applies a preset. A guest's rights end after an hour. Returns the rights.
pub fn apply_preset(
    db: &Database,
    device_id: &str,
    name: &str,
    now: i64,
) -> CoreResult<Vec<String>> {
    let perms = preset(name)?;
    set_permissions(db, device_id, &perms)?;
    if name == "guest" {
        db.conn()?.execute(
            "UPDATE remote_devices SET guest_until = ?2 WHERE id = ?1",
            params![device_id, now + GUEST_SECS],
        )?;
    }
    Ok(perms)
}

fn guest_over(d: &Device, now: i64) -> bool {
    d.guest_until.map(|t| t <= now).unwrap_or(false)
}

/// Takes the rights of guests whose time is over. Returns those phones.
pub fn expire_guests(db: &Database, now: i64) -> CoreResult<Vec<Device>> {
    let over: Vec<Device> = devices(db)?
        .into_iter()
        .filter(|d| guest_over(d, now))
        .collect();
    for d in &over {
        set_permissions(db, &d.id, &[])?;
    }
    Ok(over)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Is Remote paused by the schedule right now? Then: when it starts again ("08:00").
pub fn paused_until(
    settings: &serde_json::Map<String, serde_json::Value>,
    now: u32,
) -> Option<String> {
    use super::settings::{clock, in_span};
    if !settings
        .get("remoteScheduleOn")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return None;
    }
    let from = settings.get("remoteFrom")?.as_str()?;
    let to = settings.get("remoteTo")?.as_str()?;
    (!in_span(clock(from)?, clock(to)?, now)).then(|| from.to_string())
}

pub fn touch(db: &Database, device_id: &str, ip: &str) -> CoreResult<()> {
    db.conn()?.execute(
        "UPDATE remote_devices SET last_seen = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), last_ip = ?2 WHERE id = ?1",
        params![device_id, ip],
    )?;
    Ok(())
}

pub fn set_permissions(db: &Database, device_id: &str, perms: &[String]) -> CoreResult<()> {
    if perms.iter().any(|p| !PERMISSIONS.contains(&p.as_str())) {
        return Err(CoreError::validation("permissions", "unknown"));
    }
    // "view" is the base right every paired device keeps.
    let view = "view".to_string();
    let mut v: Vec<&String> = perms.iter().collect();
    v.push(&view);
    v.sort();
    v.dedup();
    let n = db.conn()?.execute(
        "UPDATE remote_devices SET permissions = ?2, guest_until = NULL WHERE id = ?1",
        params![device_id, serde_json::to_string(&v)?],
    )?;
    if n == 0 {
        return Err(CoreError::validation("device", "unknown"));
    }
    Ok(())
}

pub fn rename_device(db: &Database, device_id: &str, name: &str) -> CoreResult<()> {
    let name = clean_name(name, 60);
    if name.is_empty() {
        return Err(CoreError::validation("name", "invalid"));
    }
    let n = db.conn()?.execute(
        "UPDATE remote_devices SET name = ?2 WHERE id = ?1",
        params![device_id, name],
    )?;
    if n == 0 {
        return Err(CoreError::validation("device", "unknown"));
    }
    Ok(())
}

/// A phone's fixed identity: 64 lowercase hex characters (SHA-256 made on the phone).
pub fn valid_hw_id(hw: &str) -> bool {
    hw.len() == 64
        && hw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The paired device with this phone identity, if any.
pub fn device_by_hw(db: &Database, hw: &str) -> CoreResult<Option<Device>> {
    if !valid_hw_id(hw) {
        return Ok(None);
    }
    let conn = db.conn()?;
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM remote_devices WHERE hw_id = ?1 ORDER BY created_at DESC LIMIT 1",
            [hw],
            |r| r.get(0),
        )
        .optional()?;
    drop(conn);
    match id {
        Some(id) => Ok(Some(device(db, &id)?)),
        None => Ok(None),
    }
}

/// Pairs a phone. A phone that was paired before (same identity) keeps its entry –
/// name, rights and settings – and only gets a new secret. Returns (id, token, reused).
pub fn pair_device(
    db: &Database,
    name: &str,
    model: Option<&str>,
    hw: Option<&str>,
) -> CoreResult<(String, String, bool)> {
    let hw = hw.filter(|h| valid_hw_id(h));
    if let Some(h) = hw {
        if let Some(old) = device_by_hw(db, h)? {
            let token = random_hex(32);
            let model = model.map(|m| clean_name(m, 60));
            let conn = db.conn()?;
            conn.execute(
                "UPDATE remote_devices SET token_hash = ?2, model = COALESCE(?3, model) WHERE id = ?1",
                params![old.id, hash_token(&token), model],
            )?;
            // Older duplicates of the same phone are no longer needed.
            conn.execute(
                "DELETE FROM remote_devices WHERE hw_id = ?1 AND id <> ?2",
                params![h, old.id],
            )?;
            return Ok((old.id, token, true));
        }
    }
    let (id, token) = add_device(db, name, model)?;
    if let Some(h) = hw {
        db.conn()?.execute(
            "UPDATE remote_devices SET hw_id = ?2 WHERE id = ?1",
            params![id, h],
        )?;
    }
    Ok((id, token, false))
}

pub fn set_settings(db: &Database, device_id: &str, settings: &DeviceSettings) -> CoreResult<()> {
    settings.validate()?;
    let n = db.conn()?.execute(
        "UPDATE remote_devices SET settings = ?2 WHERE id = ?1",
        params![device_id, serde_json::to_string(settings)?],
    )?;
    if n == 0 {
        return Err(CoreError::validation("device", "unknown"));
    }
    Ok(())
}

/// Stores what the phone reported. Returns true when something visible changed.
pub fn set_info(db: &Database, device_id: &str, info: &DeviceInfo) -> CoreResult<bool> {
    let clean = DeviceInfo {
        battery: info.battery.map(|b| b.min(100)),
        charging: info.charging,
        android: info.android.as_deref().map(|s| clean_name(s, 40)),
        app: info.app.as_deref().map(|s| clean_name(s, 20)),
        photos: info.photos,
        updated_at: Some(chrono_now()),
    };
    let conn = db.conn()?;
    let old: Option<String> = conn
        .query_row(
            "SELECT info FROM remote_devices WHERE id = ?1",
            [device_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(old) = old else {
        return Err(CoreError::validation("device", "unknown"));
    };
    let old: DeviceInfo = serde_json::from_str(&old).unwrap_or_default();
    conn.execute(
        "UPDATE remote_devices SET info = ?2 WHERE id = ?1",
        params![device_id, serde_json::to_string(&clean)?],
    )?;
    Ok(old.battery != clean.battery
        || old.charging != clean.charging
        || old.android != clean.android
        || old.app != clean.app
        || old.photos != clean.photos)
}

fn chrono_now() -> String {
    let secs = unix_now();
    // ISO-8601 in UTC without extra crates.
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 → (year, month, day) (H. Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn remove_device(db: &Database, device_id: &str) -> CoreResult<()> {
    db.conn()?
        .execute("DELETE FROM remote_devices WHERE id = ?1", [device_id])?;
    Ok(())
}

// ----- Pairing codes ------------------------------------------------------------------

/// A one-time pairing code shown in the QR.
#[derive(Debug, Clone)]
pub struct PairingCode {
    pub code: String,
    created: Instant,
    attempts: u32,
}

pub const PAIRING_VALID: Duration = Duration::from_secs(120);
const PAIRING_ATTEMPTS: u32 = 5;

impl PairingCode {
    pub fn new() -> Self {
        Self {
            code: random_hex(6),
            created: Instant::now(),
            attempts: 0,
        }
    }

    pub fn expired(&self) -> bool {
        self.created.elapsed() > PAIRING_VALID || self.attempts >= PAIRING_ATTEMPTS
    }

    pub fn remaining(&self) -> Duration {
        PAIRING_VALID.saturating_sub(self.created.elapsed())
    }

    /// Checks a code from a phone (constant time); wrong codes use up attempts.
    pub fn check(&mut self, code: &str) -> bool {
        if self.expired() {
            return false;
        }
        let a = self.code.as_bytes();
        let b = code.as_bytes();
        let same =
            a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0;
        if !same {
            self.attempts += 1;
        }
        same
    }
}

impl Default for PairingCode {
    fn default() -> Self {
        Self::new()
    }
}

/// What the QR contains (as `gamevault://pair?d=<base64url(json)>`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PairingInfo {
    pub v: u8,
    pub pc: String,
    pub hosts: Vec<String>,
    pub port: u16,
    /// SHA-256 of the PC's certificate (hex) – the phone trusts only this certificate.
    pub fp: String,
    pub code: String,
}

pub fn pairing_uri(info: &PairingInfo) -> String {
    use base64::Engine;
    let json = serde_json::to_vec(info).unwrap_or_default();
    format!(
        "gamevault://pair?d={}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json)
    )
}

// ----- Programs -----------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub args: Vec<String>,
}

pub fn programs(db: &Database) -> CoreResult<Vec<Program>> {
    let conn = db.conn()?;
    let mut st = conn
        .prepare("SELECT id, name, path, args FROM remote_programs ORDER BY name COLLATE NOCASE")?;
    let rows = st.query_map([], |r| {
        let a: String = r.get(3)?;
        Ok(Program {
            id: r.get(0)?,
            name: r.get(1)?,
            path: r.get(2)?,
            args: serde_json::from_str(&a).unwrap_or_default(),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn add_program(db: &Database, name: &str, path: &str, args: &[String]) -> CoreResult<i64> {
    let name = clean_name(name, 60);
    let p = Path::new(path);
    if name.is_empty() {
        return Err(CoreError::validation("name", "invalid"));
    }
    if !p.is_absolute() || !path.to_lowercase().ends_with(".exe") || !p.is_file() {
        return Err(CoreError::validation("path", "program_missing"));
    }
    if args.len() > 20 || args.iter().any(|a| a.len() > 500 || a.contains('\0')) {
        return Err(CoreError::validation("args", "invalid"));
    }
    let conn = db.conn()?;
    conn.execute(
        "INSERT INTO remote_programs(name, path, args) VALUES (?1, ?2, ?3)",
        params![name, path, serde_json::to_string(args)?],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn remove_program(db: &Database, id: i64) -> CoreResult<()> {
    db.conn()?
        .execute("DELETE FROM remote_programs WHERE id = ?1", [id])?;
    Ok(())
}

pub fn program(db: &Database, id: i64) -> CoreResult<Program> {
    programs(db)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| CoreError::not_found("program", id))
}

/// A small JPEG of a cover for the phone's game list (at most `max_w` pixels wide).
/// Processes that belong to a game: its exe or anything started from its install folder.
pub fn game_pids(
    db: &Database,
    game_id: i64,
    procs: &[crate::tracking::Proc],
) -> CoreResult<Vec<u32>> {
    let (install, exe): (Option<String>, Option<String>) = db
        .conn()?
        .query_row(
            "SELECT install_path, executable_path FROM installations WHERE game_id = ?1",
            [game_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None));
    let norm = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let exe = exe.filter(|e| !e.trim().is_empty()).map(|e| norm(&e));
    // A folder is only used when it is specific (not a drive root or a short path).
    let dir = install
        .filter(|d| d.trim().len() > 6)
        .map(|d| norm(&d) + "\\")
        .or_else(|| {
            exe.as_ref()
                .and_then(|e| e.rsplit_once('\\').map(|(d, _)| d.to_string() + "\\"))
                .filter(|d| d.len() > 7)
        });
    if exe.is_none() && dir.is_none() {
        return Err(CoreError::validation("game", "no_install"));
    }
    Ok(procs
        .iter()
        .filter(|p| {
            p.exe.as_deref().map(norm).is_some_and(|pe| {
                exe.as_ref() == Some(&pe)
                    || dir.as_ref().is_some_and(|d| pe.starts_with(d.as_str()))
            })
        })
        .map(|p| p.pid)
        .collect())
}

pub fn cover_thumbnail(path: &Path, max_w: u32) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?;
    let img = if img.width() > max_w {
        img.thumbnail(max_w, max_w * 3)
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    img.to_rgb8()
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .ok()?;
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_processes_of_a_game() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute_batch(
                r"INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'Cyberpunk', 'c', 'manual'), (2, 'X', 'x', 'manual');
                 INSERT INTO installations(game_id, install_path, executable_path) VALUES
                   (1, 'D:\Games\Cyberpunk 2077', 'D:\Games\Cyberpunk 2077\bin\x64\Cyberpunk2077.exe'),
                   (2, NULL, NULL);",
            )
            .unwrap();
        let p = |pid, exe: Option<&str>| crate::tracking::Proc {
            pid,
            exe: exe.map(str::to_string),
            name: String::new(),
            has_window: None,
        };
        let procs = vec![
            p(
                10,
                Some(r"D:\Games\Cyberpunk 2077\bin\x64\Cyberpunk2077.exe"),
            ),
            p(11, Some(r"d:/games/cyberpunk 2077/red4ext/helper.exe")),
            p(12, Some(r"D:\Games\Cyberpunk 2077 Mods\other.exe")),
            p(13, None),
            p(14, Some(r"C:\Windows\explorer.exe")),
        ];
        assert_eq!(game_pids(&db, 1, &procs).unwrap(), vec![10, 11]);
        assert!(game_pids(&db, 2, &procs).is_err());
    }

    #[test]
    fn guests_only_stay_for_an_hour() {
        let db = Database::open_in_memory().unwrap();
        let (id, token) = add_device(&db, "Besuch", None).unwrap();
        let now = unix_now();
        assert_eq!(
            apply_preset(&db, &id, "guest", now).unwrap(),
            vec!["view", "launch"]
        );
        assert!(expire_guests(&db, now + GUEST_SECS - 1).unwrap().is_empty());
        assert!(device(&db, &id).unwrap().can("launch"));
        assert_eq!(expire_guests(&db, now + GUEST_SECS).unwrap().len(), 1);
        let d = device(&db, &id).unwrap();
        assert_eq!((d.permissions, d.guest_until), (vec!["view".into()], None));

        // Not connected when the time ran out: the next login already has no more rights.
        apply_preset(&db, &id, "guest", now - GUEST_SECS - 5).unwrap();
        let d = authenticate(&db, &id, &token).unwrap().unwrap();
        assert_eq!(d.permissions, vec!["view"]);

        // Choosing rights by hand makes the guest a normal device.
        apply_preset(&db, &id, "guest", now).unwrap();
        set_permissions(&db, &id, &["launch".into()]).unwrap();
        assert!(expire_guests(&db, now + 9 * GUEST_SECS).unwrap().is_empty());
        assert_eq!(
            apply_preset(&db, &id, "all", now).unwrap().len(),
            PERMISSIONS.len()
        );
        assert!(apply_preset(&db, &id, "root", now).is_err());
    }

    #[test]
    fn schedule_pauses_remote() {
        let m = |on: bool, from: &str, to: &str| {
            serde_json::json!({ "remoteScheduleOn": on, "remoteFrom": from, "remoteTo": to })
                .as_object()
                .cloned()
                .unwrap()
        };
        assert_eq!(paused_until(&m(false, "08:00", "09:00"), 0), None);
        assert_eq!(paused_until(&m(true, "08:00", "23:00"), 8 * 60), None);
        assert_eq!(
            paused_until(&m(true, "08:00", "23:00"), 23 * 60).as_deref(),
            Some("08:00")
        );
        assert_eq!(paused_until(&m(true, "20:00", "02:00"), 60), None);
        // Broken values never lock the phone out.
        assert_eq!(paused_until(&m(true, "", "23:00"), 60), None);
    }

    #[test]
    fn pairing_tokens_and_rights() {
        let db = Database::open_in_memory().unwrap();
        let (id, token) = add_device(&db, "  Pixel 8\u{7}  ", Some("Google Pixel 8")).unwrap();
        assert_eq!(token.len(), 64);
        let d = authenticate(&db, &id, &token)
            .unwrap()
            .expect("valid token");
        assert_eq!(d.name, "Pixel 8");
        assert_eq!(d.permissions, vec!["view"], "new phones may only look");
        assert!(authenticate(&db, &id, &"0".repeat(64)).unwrap().is_none());
        assert!(authenticate(&db, "other", &token).unwrap().is_none());
        set_permissions(&db, &id, &["view".into(), "power".into(), "power".into()]).unwrap();
        assert!(device(&db, &id).unwrap().can("power"));
        assert!(set_permissions(&db, &id, &["root".into()]).is_err());
        rename_device(&db, &id, "Handy").unwrap();
        remove_device(&db, &id).unwrap();
        assert!(
            authenticate(&db, &id, &token).unwrap().is_none(),
            "removed phones are locked out"
        );
        // Only the hash is stored.
        let raw: i64 = db
            .conn()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM remote_devices WHERE token_hash = ?1",
                [&token],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(raw, 0);
    }

    #[test]
    fn device_settings_and_info() {
        let db = Database::open_in_memory().unwrap();
        let (id, _) = add_device(&db, "Pixel", None).unwrap();
        let d = device(&db, &id).unwrap();
        assert_eq!(d.settings, DeviceSettings::default());
        assert!(d.settings.notify && d.settings.audio);
        let s = DeviceSettings {
            notify: false,
            audio: false,
            max_height: 720,
            max_fps: 30,
        };
        set_settings(&db, &id, &s).unwrap();
        assert_eq!(device(&db, &id).unwrap().settings, s);
        assert!(set_settings(
            &db,
            &id,
            &DeviceSettings {
                max_height: 999,
                ..s.clone()
            }
        )
        .is_err());
        assert!(set_settings(&db, "nope", &s).is_err());
        // Partial JSON from an older app keeps the other defaults.
        let p: DeviceSettings = serde_json::from_str(r#"{"maxFps":60}"#).unwrap();
        assert!(p.notify && p.max_fps == 60);

        let info = DeviceInfo {
            battery: Some(140),
            charging: Some(true),
            android: Some("15".into()),
            app: Some("0.8.1".into()),
            photos: None,
            updated_at: None,
        };
        assert!(
            set_info(&db, &id, &info).unwrap(),
            "first report changes something"
        );
        assert!(
            !set_info(&db, &id, &info).unwrap(),
            "same report again: nothing new"
        );
        let d = device(&db, &id).unwrap();
        assert_eq!(d.info.battery, Some(100));
        assert!(d.info.updated_at.unwrap().ends_with('Z'));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_435), (2025, 12, 13));
    }

    #[test]
    fn same_phone_pairs_again_without_duplicates() {
        let db = Database::open_in_memory().unwrap();
        let hw = "ab".repeat(32);
        let (id, t1, reused) = pair_device(&db, "Pixel", Some("Pixel 8"), Some(&hw)).unwrap();
        assert!(!reused);
        set_permissions(&db, &id, &["view".into(), "launch".into()]).unwrap();
        rename_device(&db, &id, "Maliks Handy").unwrap();
        set_settings(
            &db,
            &id,
            &DeviceSettings {
                notify: false,
                ..Default::default()
            },
        )
        .unwrap();

        // App reinstalled: pairs again with the same identity.
        let (id2, t2, reused) = pair_device(&db, "Galaxy", Some("SM-S921B"), Some(&hw)).unwrap();
        assert!(reused);
        assert_eq!(id2, id, "same entry");
        assert_ne!(t1, t2);
        assert!(
            authenticate(&db, &id, &t1).unwrap().is_none(),
            "old secret no longer works"
        );
        let d = authenticate(&db, &id, &t2).unwrap().unwrap();
        assert_eq!(d.name, "Maliks Handy", "name kept");
        assert!(d.can("launch"), "rights kept");
        assert!(!d.settings.notify, "settings kept");
        assert_eq!(d.model.as_deref(), Some("SM-S921B"));
        assert_eq!(devices(&db).unwrap().len(), 1);

        // Without (or with a broken) identity: always a new entry, as before.
        let (id3, _, reused) = pair_device(&db, "Other", None, Some("not-a-hash")).unwrap();
        assert!(!reused && id3 != id);
        let (id4, _, reused) = pair_device(&db, "Other", None, None).unwrap();
        assert!(!reused && id4 != id3);
        assert_eq!(devices(&db).unwrap().len(), 3);
        assert!(device_by_hw(&db, "nope").unwrap().is_none());
    }

    #[test]
    fn pairing_code_rules() {
        let mut c = PairingCode::new();
        let good = c.code.clone();
        for _ in 0..4 {
            assert!(!c.check("000000000000"));
        }
        assert!(c.check(&good), "right code after a few wrong ones");
        let mut c = PairingCode::new();
        for _ in 0..5 {
            c.check("x");
        }
        assert!(c.expired(), "too many wrong codes end the pairing");
        let info = PairingInfo {
            v: 1,
            pc: "PC".into(),
            hosts: vec!["192.168.1.5".into()],
            port: 47820,
            fp: "ab".into(),
            code: "c".into(),
        };
        assert!(pairing_uri(&info).starts_with("gamevault://pair?d="));
    }

    #[test]
    fn program_list_only_takes_real_programs() {
        let db = Database::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Discord.exe");
        std::fs::write(&exe, b"x").unwrap();
        assert!(add_program(
            &db,
            "Script",
            &dir.path().join("x.bat").to_string_lossy(),
            &[]
        )
        .is_err());
        let id = add_program(&db, "Discord", &exe.to_string_lossy(), &["--start".into()]).unwrap();
        assert_eq!(program(&db, id).unwrap().args, vec!["--start"]);
        remove_program(&db, id).unwrap();
        assert!(programs(&db).unwrap().is_empty());
    }
}
