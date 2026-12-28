//! Minecraft: finds launchers/clients, their profiles (instances) and the mods of each profile.
//!
//! GAMEVAULT only *reads* the launchers' own files (launcher_profiles.json, instance.cfg,
//! mmc-pack.json, minecraftinstance.json, the Modrinth App database …). The only thing it
//! changes is the `mods` folder of the profile the user picked:
//! * turning a mod off renames `x.jar` → `x.jar.disabled` (the convention Prism, Modrinth
//!   and CurseForge use themselves), turning it on renames it back,
//! * adding copies a jar in (never over an existing file),
//! * removing moves the jar out to a recoverable folder.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::services::archive;
use crate::services::mod_import::{self, JarMeta};
use crate::{CoreError, CoreResult};

/// Where to look (filled in by the desktop app from the real Windows folders).
#[derive(Debug, Clone, Default)]
pub struct McEnv {
    /// %APPDATA% (Roaming)
    pub appdata: PathBuf,
    /// %LOCALAPPDATA%
    pub local_appdata: PathBuf,
    /// %USERPROFILE%
    pub home: PathBuf,
    /// Program Files, Program Files (x86), C:\XboxGames …
    pub program_dirs: Vec<PathBuf>,
    /// Folders the user added by hand (an instance folder or a launcher folder).
    pub extra_dirs: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McClient {
    /// prism, official, curseforge, modrinth, atlauncher, gdlauncher, multimc, polymc,
    /// labymod, norisk, lunar, badlion, feather, tlauncher, sklauncher, custom
    pub key: String,
    pub name: String,
    pub exe: Option<String>,
    pub data_dir: Option<String>,
    pub profiles: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McProfile {
    /// Stable id: client key + hash of the game folder.
    pub id: String,
    pub client: String,
    pub launcher: String,
    pub name: String,
    pub game_dir: String,
    /// `None`: this profile has no mods folder (e.g. a vanilla profile).
    pub mods_dir: Option<String>,
    /// Minecraft version (e.g. "1.20.1").
    pub version: Option<String>,
    /// Fabric, Forge, NeoForge, Quilt or None (vanilla / unknown).
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub last_played: Option<String>,
    pub mods: usize,
    pub mods_enabled: usize,
    /// Can GAMEVAULT start exactly this profile (not just the launcher)?
    pub launch_direct: bool,
    /// Can GAMEVAULT at least start the launcher?
    pub launchable: bool,
    /// Other profiles that use the same mods folder (changes affect them too).
    pub shared_with: Vec<String>,
    /// Section inside the launcher (e.g. NoRisk: "SERVER", "MODPACKS"), if it has one.
    pub group: Option<String>,
    /// Mods the launcher itself manages (NoRisk) – shown, but switched in the launcher.
    pub managed_mods: usize,
    /// The launcher opens with exactly this profile chosen (official launcher) –
    /// only "Play" is left to click.
    pub preselect: bool,
    /// Where the launcher keeps its profile list and the key of this profile.
    #[serde(skip)]
    pub preselect_key: Option<(PathBuf, String)>,
    /// Arguments that start exactly this profile with the client's exe.
    #[serde(skip)]
    pub launch_args: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McOverview {
    pub clients: Vec<McClient>,
    pub profiles: Vec<McProfile>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McMod {
    /// File name as it is now (with `.disabled` when off).
    pub file: String,
    pub enabled: bool,
    pub size_bytes: u64,
    pub meta: Option<JarMeta>,
    /// wrong_loader · duplicate
    pub issues: Vec<String>,
    /// Managed by the launcher (NoRisk): read-only in GAMEVAULT.
    #[serde(default)]
    pub managed: bool,
}

// ----- helpers --------------------------------------------------------------------------

fn read_json(p: &Path) -> Option<Value> {
    let b = fs::read(p).ok()?;
    let t = String::from_utf8_lossy(&b);
    serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
}

/// `key=value` files (instance.cfg).
fn read_ini(p: &Path) -> HashMap<String, String> {
    fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

fn profile_id(client: &str, game_dir: &Path) -> String {
    let mut h = Sha256::new();
    h.update(game_dir.to_string_lossy().to_lowercase().as_bytes());
    let hex: String = h
        .finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{client}:{hex}")
}

fn ms_to_iso(ms: i64) -> Option<String> {
    (ms > 0).then(|| crate::services::media::unix_to_iso(ms / 1000))
}

/// Loader and Minecraft version from a launcher version id
/// ("fabric-loader-0.15.11-1.20.1", "1.20.1-forge-47.2.0", "neoforge-21.0.167", "1.20.1").
pub fn parse_version_id(id: &str) -> (Option<String>, Option<String>, Option<String>) {
    let l = id.to_lowercase();
    if let Some(rest) = l.strip_prefix("fabric-loader-") {
        let (lv, mc) = rest.rsplit_once('-').unwrap_or((rest, ""));
        return (
            Some("Fabric".into()),
            Some(lv.into()),
            (!mc.is_empty()).then(|| mc.to_string()),
        );
    }
    if let Some(rest) = l.strip_prefix("quilt-loader-") {
        let (lv, mc) = rest.rsplit_once('-').unwrap_or((rest, ""));
        return (
            Some("Quilt".into()),
            Some(lv.into()),
            (!mc.is_empty()).then(|| mc.to_string()),
        );
    }
    if let Some(rest) = l.strip_prefix("neoforge-") {
        // NeoForge 20.4.x → Minecraft 1.20.4, 21.1.x → 1.21.1
        let mut p = rest.split('.');
        let mc = match (p.next(), p.next()) {
            (Some(a), Some("0")) => Some(format!("1.{a}")),
            (Some(a), Some(b)) => Some(format!("1.{a}.{b}")),
            _ => None,
        };
        return (Some("NeoForge".into()), Some(rest.into()), mc);
    }
    if let Some((mc, lv)) = l.split_once("-forge-") {
        return (Some("Forge".into()), Some(lv.into()), Some(mc.into()));
    }
    if let Some((mc, lv)) = l.split_once("-forge") {
        return (
            Some("Forge".into()),
            Some(lv.trim_start_matches('-').into()),
            Some(mc.into()),
        );
    }
    if l.starts_with("latest-") {
        return (None, None, None);
    }
    let looks_like_version = l
        .chars()
        .next()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false);
    (None, None, looks_like_version.then(|| id.to_string()))
}

fn mods_dir_of(game_dir: &Path) -> Option<PathBuf> {
    let m = game_dir.join("mods");
    m.is_dir().then_some(m)
}

fn count_mods(mods: Option<&Path>) -> (usize, usize) {
    let Some(m) = mods else { return (0, 0) };
    let mut total = 0;
    let mut on = 0;
    for e in fs::read_dir(m).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if n.ends_with(".jar") {
            total += 1;
            on += 1;
        } else if n.ends_with(".jar.disabled") {
            total += 1;
        }
    }
    (total, on)
}

struct Draft {
    client: &'static str,
    launcher: String,
    name: String,
    game_dir: PathBuf,
    version: Option<String>,
    loader: Option<String>,
    loader_version: Option<String>,
    last_played: Option<String>,
    /// Arguments for starting exactly this profile with the client's exe.
    launch_args: Option<Vec<String>>,
    /// `None`: `<game dir>/mods`. `Some(None)`: no mods folder. `Some(Some(d))`: this folder.
    mods_dir: Option<Option<PathBuf>>,
    group: Option<String>,
    managed_mods: usize,
    preselect_key: Option<(PathBuf, String)>,
}

fn draft(client: &'static str, launcher: &str, name: String, game_dir: PathBuf) -> Draft {
    Draft {
        client,
        launcher: launcher.into(),
        name,
        game_dir,
        version: None,
        loader: None,
        loader_version: None,
        last_played: None,
        launch_args: None,
        mods_dir: None,
        group: None,
        managed_mods: 0,
        preselect_key: None,
    }
}

// ----- launchers -------------------------------------------------------------------------

/// Official launcher (also the Microsoft Store version).
fn official(dot_minecraft: &Path, out: &mut Vec<Draft>) {
    let Some(v) = read_json(&dot_minecraft.join("launcher_profiles.json")) else {
        return;
    };
    let Some(profiles) = v.get("profiles").and_then(Value::as_object) else {
        return;
    };
    for (key, p) in profiles {
        let kind = s(p, "type").unwrap_or_default();
        let version_id = s(p, "lastVersionId").unwrap_or_default();
        let name = s(p, "name")
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| match kind.as_str() {
                "latest-release" => "Neueste Version".into(),
                "latest-snapshot" => "Neuester Snapshot".into(),
                _ => key.clone(),
            });
        let game_dir = s(p, "gameDir")
            .map(PathBuf::from)
            .unwrap_or_else(|| dot_minecraft.to_path_buf());
        let mut d = draft("official", "Minecraft Launcher", name, game_dir);
        let (loader, lv, mc) = parse_version_id(&version_id);
        // The version json knows the real base version (inheritsFrom).
        let vj = read_json(
            &dot_minecraft
                .join("versions")
                .join(&version_id)
                .join(format!("{version_id}.json")),
        );
        d.version = vj
            .as_ref()
            .and_then(|j| s(j, "inheritsFrom"))
            .or(mc)
            .or_else(|| (kind == "latest-release").then(|| "neueste".to_string()));
        d.loader = loader;
        d.loader_version = lv;
        d.last_played = s(p, "lastUsed").filter(|x| !x.starts_with("1970"));
        d.preselect_key = Some((dot_minecraft.join("launcher_profiles.json"), key.clone()));
        out.push(d);
    }
}

/// Prism Launcher, PolyMC and MultiMC (same instance format).
fn mmc_like(root: &Path, client: &'static str, launcher: &str, out: &mut Vec<Draft>) {
    let cfg = read_ini(&root.join(match client {
        "prism" => "prismlauncher.cfg",
        "polymc" => "polymc.cfg",
        _ => "multimc.cfg",
    }));
    let inst_root = cfg
        .get("InstanceDir")
        .map(|d| {
            let p = PathBuf::from(d);
            if p.is_absolute() {
                p
            } else {
                root.join(p)
            }
        })
        .unwrap_or_else(|| root.join("instances"));
    for e in fs::read_dir(&inst_root).into_iter().flatten().flatten() {
        let dir = e.path();
        let icfg = dir.join("instance.cfg");
        if !icfg.is_file() {
            continue;
        }
        let ini = read_ini(&icfg);
        let folder = e.file_name().to_string_lossy().into_owned();
        let game_dir = [".minecraft", "minecraft"]
            .iter()
            .map(|n| dir.join(n))
            .find(|p| p.is_dir())
            .unwrap_or_else(|| dir.join(".minecraft"));
        let mut d = draft(
            client,
            launcher,
            ini.get("name").cloned().unwrap_or_else(|| folder.clone()),
            game_dir,
        );
        if let Some(pack) = read_json(&dir.join("mmc-pack.json")) {
            for c in pack
                .get("components")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let uid = s(c, "uid").unwrap_or_default();
                let ver = s(c, "version");
                match uid.as_str() {
                    "net.minecraft" => d.version = ver,
                    "net.fabricmc.fabric-loader" => {
                        (d.loader, d.loader_version) = (Some("Fabric".into()), ver)
                    }
                    "org.quiltmc.quilt-loader" => {
                        (d.loader, d.loader_version) = (Some("Quilt".into()), ver)
                    }
                    "net.minecraftforge" => {
                        (d.loader, d.loader_version) = (Some("Forge".into()), ver)
                    }
                    "net.neoforged" => {
                        (d.loader, d.loader_version) = (Some("NeoForge".into()), ver)
                    }
                    _ => {}
                }
            }
        }
        d.last_played = ini
            .get("lastLaunchTime")
            .and_then(|t| t.parse::<i64>().ok())
            .and_then(ms_to_iso);
        d.launch_args = Some(match client {
            "multimc" => vec!["-l".into(), folder],
            _ => vec!["--launch".into(), folder],
        });
        out.push(d);
    }
}

fn curseforge(root: &Path, out: &mut Vec<Draft>) {
    for e in fs::read_dir(root.join("Instances"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let dir = e.path();
        let Some(v) = read_json(&dir.join("minecraftinstance.json")) else {
            continue;
        };
        let mut d = draft(
            "curseforge",
            "CurseForge",
            s(&v, "name").unwrap_or_else(|| e.file_name().to_string_lossy().into()),
            dir.clone(),
        );
        d.version = s(&v, "gameVersion");
        if let Some(l) = v.get("baseModLoader").and_then(|b| s(b, "name")) {
            let (loader, lv, mc) = parse_version_id(&l);
            let (loader, lv) = match loader {
                Some(x) => (Some(x), lv),
                None => {
                    // "forge-47.2.0" / "fabric-0.15.11" / "neoforge-21.0.1"
                    let (name, ver) = l.split_once('-').unwrap_or((&l, ""));
                    let n = match name.to_lowercase().as_str() {
                        "forge" => "Forge",
                        "fabric" => "Fabric",
                        "neoforge" => "NeoForge",
                        "quilt" => "Quilt",
                        _ => "",
                    };
                    (
                        (!n.is_empty()).then(|| n.to_string()),
                        (!ver.is_empty()).then(|| ver.to_string()),
                    )
                }
            };
            d.loader = loader;
            d.loader_version = lv;
            if d.version.is_none() {
                d.version = mc;
            }
        }
        d.last_played = s(&v, "lastPlayed").filter(|x| !x.starts_with("0001"));
        out.push(d);
    }
}

/// name, game version, loader, loader version, last played
type ModrinthRow = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
);

/// Modrinth App: profiles in `profiles/`, details in its SQLite database (opened read-only).
fn modrinth(root: &Path, out: &mut Vec<Draft>) {
    let profiles = root.join("profiles");
    if !profiles.is_dir() {
        return;
    }
    // path (lower case) -> (instance id, details)
    let mut details: HashMap<String, (Option<String>, ModrinthRow)> = HashMap::new();
    let db = root.join("app.db");
    if db.is_file() {
        if let Ok(conn) = rusqlite::Connection::open_with_flags(
            &db,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) {
            // App 0.16+ (mid 2026): `instances` with their own id + the active content set.
            let new = conn.prepare(
                "SELECT i.id, i.path, i.name, c.game_version, c.loader, c.loader_version, i.last_played \
                 FROM instances i LEFT JOIN instance_content_sets c ON c.id = i.applied_content_set_id",
            );
            if let Ok(mut st) = new {
                let rows = st.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(1)?,
                        (
                            r.get::<_, String>(0).ok(),
                            (r.get(2).ok(), r.get(3).ok(), r.get(4).ok(), r.get(5).ok(), r.get(6).ok()),
                        ),
                    ))
                });
                if let Ok(rows) = rows {
                    for (path, info) in rows.flatten() {
                        details.insert(path.to_lowercase(), info);
                    }
                }
            } else if let Ok(mut st) = conn.prepare(
                "SELECT path, name, game_version, mod_loader, mod_loader_version, last_played FROM profiles",
            ) {
                // Older versions: the folder name is the id.
                let rows = st.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        (r.get(1).ok(), r.get(2).ok(), r.get(3).ok(), r.get(4).ok(), r.get(5).ok()),
                    ))
                });
                if let Ok(rows) = rows {
                    for (path, info) in rows.flatten() {
                        details.insert(path.to_lowercase(), (None, info));
                    }
                }
            }
        }
    }
    for e in fs::read_dir(&profiles).into_iter().flatten().flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let folder = e.file_name().to_string_lossy().into_owned();
        let mut d = draft("modrinth", "Modrinth App", folder.clone(), e.path());
        // Older versions kept a profile.json per profile.
        if let Some(v) = read_json(&e.path().join("profile.json")) {
            if let Some(meta) = v.get("metadata") {
                d.name = s(meta, "name").unwrap_or(folder.clone());
                d.version = s(meta, "game_version");
                d.loader = s(meta, "loader").map(|l| capital_loader(&l));
            }
        }
        let found = details.get(&folder.to_lowercase());
        // Modrinth App 0.15+: `modrinth://launch/instance/<id>` starts exactly this instance
        // (the same link its own desktop shortcuts use).
        let id = found
            .and_then(|(id, _)| id.clone())
            .unwrap_or_else(|| folder.clone());
        d.launch_args = Some(vec![format!(
            "modrinth://launch/instance/{}",
            url_segment(&id)
        )]);
        if let Some((_, (name, gv, loader, lv, last))) = found {
            if let Some(n) = name {
                d.name = n.clone();
            }
            d.version = gv.clone().or(d.version);
            d.loader = loader
                .as_deref()
                .map(capital_loader)
                .filter(|l| l != "Vanilla")
                .or(d.loader);
            d.loader_version = lv.clone();
            d.last_played = last.and_then(|t| {
                (t > 0).then(|| {
                    crate::services::media::unix_to_iso(if t > 10_000_000_000 {
                        t / 1000
                    } else {
                        t
                    })
                })
            });
        }
        out.push(d);
    }
}

/// Percent-encodes one URL path segment (everything except letters, digits and `-._~`).
fn url_segment(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn capital_loader(l: &str) -> String {
    match l.to_lowercase().as_str() {
        "fabric" => "Fabric",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "quilt" => "Quilt",
        "vanilla" => "Vanilla",
        _ => l,
    }
    .to_string()
}

fn atlauncher(root: &Path, out: &mut Vec<Draft>) {
    for e in fs::read_dir(root.join("instances"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let dir = e.path();
        let Some(v) = read_json(&dir.join("instance.json")) else {
            continue;
        };
        let l = v.get("launcher").cloned().unwrap_or(Value::Null);
        let name = s(&l, "name").unwrap_or_else(|| e.file_name().to_string_lossy().into());
        let mut d = draft("atlauncher", "ATLauncher", name.clone(), dir.clone());
        d.version = s(&v, "id");
        if let Some(lv) = l.get("loaderVersion") {
            d.loader = s(lv, "type").map(|t| capital_loader(&t));
            d.loader_version = s(lv, "version");
        }
        d.launch_args = Some(vec!["--launch".into(), name]);
        out.push(d);
    }
}

fn gdlauncher(root: &Path, out: &mut Vec<Draft>) {
    for inst in [root.join("instances"), root.join("data").join("instances")] {
        for e in fs::read_dir(&inst).into_iter().flatten().flatten() {
            let dir = e.path();
            let v = read_json(&dir.join("instance.json"))
                .or_else(|| read_json(&dir.join("config.json")));
            let Some(v) = v else { continue };
            let name = s(&v, "name").unwrap_or_else(|| e.file_name().to_string_lossy().into());
            let game_dir = if dir.join("instance").is_dir() {
                dir.join("instance")
            } else {
                dir.clone()
            };
            let mut d = draft("gdlauncher", "GDLauncher", name, game_dir);
            let loader = v
                .get("loader")
                .or_else(|| v.get("game_configuration").and_then(|g| g.get("version")));
            if let Some(l) = loader {
                d.version = s(l, "mcVersion").or_else(|| s(l, "release"));
                d.loader = s(l, "loaderType").map(|t| capital_loader(&t));
            }
            out.push(d);
        }
    }
}

/// Temporary folder that is removed again when dropped.
struct TmpDir(PathBuf);

impl TmpDir {
    fn new() -> Option<Self> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("gamevault-mc-{}-{n}", std::process::id()));
        fs::create_dir_all(&p).ok()?;
        Some(TmpDir(p))
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Opens another program's SQLite database without touching it: the file (and its
/// write-ahead log) is copied to a temporary folder first.
/// A copied database; the connection closes before the folder is removed.
struct DbCopy {
    conn: rusqlite::Connection,
    _dir: TmpDir,
}

fn open_copy(db: &Path) -> Option<DbCopy> {
    let tmp = TmpDir::new()?;
    let name = db.file_name()?.to_string_lossy().into_owned();
    fs::copy(db, tmp.path().join(&name)).ok()?;
    for ext in ["-wal", "-shm"] {
        let side = db.with_file_name(format!("{name}{ext}"));
        if side.is_file() {
            let _ = fs::copy(&side, tmp.path().join(format!("{name}{ext}")));
        }
    }
    let conn = rusqlite::Connection::open(tmp.path().join(&name)).ok()?;
    Some(DbCopy { conn, _dir: tmp })
}

/// NoRisk Client launcher (V3): profiles and their mods live in `meta/app.db`, game
/// folders in `data/profiles/<path>`. Own jars go to `custom_mods`.
fn norisk(root: &Path, out: &mut Vec<Draft>) {
    let db = root.join("meta").join("app.db");
    let Some(copy) = open_copy(&db) else {
        return;
    };
    let conn = &copy.conn;
    let managed: HashMap<String, usize> = conn
        .prepare("SELECT profile_id, COUNT(*) FROM profile_mods GROUP BY profile_id")
        .and_then(|mut st| {
            st.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
            })
            .map(|rows| rows.flatten().collect())
        })
        .unwrap_or_default();
    let Ok(mut st) = conn.prepare(
        "SELECT id, name, path, game_version, loader, loader_version, last_played, group_name, is_standard_version FROM profiles",
    ) else {
        return;
    };
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<i64>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<i64>>(8)?,
        ))
    });
    let Ok(rows) = rows else { return };
    for (id, name, path, gv, loader, lv, last, group, standard) in rows.flatten() {
        let game_dir = root
            .join("data")
            .join("profiles")
            .join(path.replace('\\', "/"));
        let mut d = draft("norisk", "NoRisk Client", name, game_dir.clone());
        d.version = gv;
        d.loader = loader
            .as_deref()
            .map(capital_loader)
            .filter(|l| l != "Vanilla");
        d.loader_version = lv.map(|v| v.split(' ').next().unwrap_or(&v).to_string());
        // Nanoseconds since 1970.
        d.last_played = last.filter(|t| *t > 0).map(|t| {
            let secs = if t > 10_000_000_000_000 {
                t / 1_000_000_000
            } else if t > 10_000_000_000 {
                t / 1000
            } else {
                t
            };
            crate::services::media::unix_to_iso(secs)
        });
        d.group = match (standard.unwrap_or(0) != 0, group) {
            (_, Some(g)) if !g.is_empty() => Some(g),
            (true, _) => Some("NORISK CLIENT".into()),
            _ => None,
        };
        d.mods_dir = Some(Some(game_dir.join("custom_mods")));
        d.managed_mods = managed.get(&id).copied().unwrap_or(0);
        // NoRisk launcher 0.6.22+: `launch --profile <id>` starts exactly this profile
        // (also when the launcher is already open). Older versions just open.
        d.launch_args = Some(vec!["launch".into(), "--profile".into(), id.clone()]);
        out.push(d);
    }
}

/// LabyMod 4: own mod packs (`modpacks/modpacks.json`) and the plain LabyMod
/// versions (`fabric/<version>`), all started from the LabyMod launcher.
fn labymod(laby: &Path, dot_minecraft: &Path, out: &mut Vec<Draft>) {
    if let Some(v) = read_json(&laby.join("modpacks").join("modpacks.json")) {
        for (key, p) in v
            .get("packs")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let loader = s(p, "modLoader").unwrap_or_else(|| "fabric".into());
            let version = s(p, "version");
            let name = s(p, "name")
                .map(|n| n.trim_start_matches('.').to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| key.clone());
            let pack = laby.join("modpacks").join(key);
            let mut d = draft("labymod", "LabyMod", name, dot_minecraft.to_path_buf());
            d.mods_dir = Some(Some(match &version {
                Some(ver) => pack.join(&loader).join(ver).join("mods"),
                None => pack.join("mods"),
            }));
            d.version = version;
            d.loader = Some(capital_loader(&loader)).filter(|l| l != "Vanilla");
            d.group = Some("MODPACKS".into());
            out.push(d);
        }
    }
    for loader in ["fabric", "forge", "neoforge", "quilt"] {
        for e in fs::read_dir(laby.join(loader))
            .into_iter()
            .flatten()
            .flatten()
        {
            let ver = e.file_name().to_string_lossy().into_owned();
            if !e.path().is_dir() || !ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                continue;
            }
            let mut d = draft(
                "labymod",
                "LabyMod",
                format!("LabyMod 4 · {ver}"),
                dot_minecraft.to_path_buf(),
            );
            d.mods_dir = Some(Some(e.path().join("mods")));
            d.version = Some(ver);
            d.loader = Some(capital_loader(loader));
            out.push(d);
        }
    }
}

/// Badlion Client: one entry per installed Minecraft version (game folder: .minecraft).
fn badlion(root: &Path, dot_minecraft: &Path, out: &mut Vec<Draft>) {
    for e in fs::read_dir(root.join("Data"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let n = e.file_name().to_string_lossy().into_owned();
        let Some(ver) = n.strip_suffix(".jar") else {
            continue;
        };
        if !ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        let mut d = draft(
            "badlion",
            "Badlion Client",
            format!("Badlion {ver}"),
            dot_minecraft.to_path_buf(),
        );
        d.version = Some(ver.to_string());
        d.mods_dir = Some(None);
        out.push(d);
    }
}

/// Lunar Client: its profile folders (each a game folder of its own).
fn lunar(root: &Path, out: &mut Vec<Draft>) {
    for e in fs::read_dir(root.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if !e.path().is_dir() {
            continue;
        }
        let n = e.file_name().to_string_lossy().into_owned();
        let mut d = draft("lunar", "Lunar Client", format!("Lunar · {n}"), e.path());
        let (_, _, mc) = parse_version_id(n.rsplit('-').next().unwrap_or(&n));
        d.version = mc.or_else(|| {
            n.rsplit('-')
                .next()
                .filter(|v| v.starts_with("1."))
                .map(str::to_string)
        });
        if !e.path().join("mods").is_dir() {
            d.mods_dir = Some(None);
        }
        out.push(d);
    }
}

/// Clients without a documented profile format: every folder below `root` (up to
/// depth 4) that holds a `mods` folder with jars becomes a profile.
fn generic(root: &Path, client: &'static str, launcher: &str, out: &mut Vec<Draft>) {
    fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
        if depth > 4 || found.len() > 50 {
            return;
        }
        let mods = dir.join("mods");
        if mods.is_dir()
            && fs::read_dir(&mods)
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    n.ends_with(".jar") || n.ends_with(".jar.disabled")
                })
        {
            found.push(dir.to_path_buf());
        }
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let n = e.file_name().to_string_lossy().to_lowercase();
            if ft.is_dir()
                && !ft.is_symlink()
                && !matches!(
                    n.as_str(),
                    "mods"
                        | "assets"
                        | "libraries"
                        | "versions"
                        | "saves"
                        | "logs"
                        | "cache"
                        | "jre"
                        | "runtime"
                        | "natives"
                        | "resourcepacks"
                        | "shaderpacks"
                        | "screenshots"
                )
            {
                walk(&e.path(), depth + 1, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, 0, &mut found);
    for dir in found {
        let rel = dir
            .strip_prefix(root)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', " / "))
            .filter(|r| !r.is_empty());
        let name = rel.unwrap_or_else(|| {
            root.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        let mut d = draft(client, launcher, name, dir.clone());
        // Version folders like "1.20.1" or "fabric-1.21" in the path.
        for c in dir.components().rev() {
            let n = c.as_os_str().to_string_lossy();
            let (l, _, mc) = parse_version_id(&n);
            if d.version.is_none() && (mc.is_some() || n.starts_with("1.")) {
                d.version = mc.or_else(|| Some(n.to_string()));
            }
            if d.loader.is_none() && l.is_some() {
                d.loader = l;
            }
            if d.loader.is_none() {
                let ln = n.to_lowercase();
                d.loader = if ln.contains("neoforge") {
                    Some("NeoForge".into())
                } else if ln.contains("fabric") {
                    Some("Fabric".into())
                } else if ln.contains("forge") {
                    Some("Forge".into())
                } else {
                    None
                };
            }
        }
        out.push(d);
    }
}

// ----- client programs -------------------------------------------------------------------

/// (key, display name, words in the program folder / registry name)
const CLIENTS: &[(&str, &str, &[&str])] = &[
    ("official", "Minecraft Launcher", &["minecraft launcher"]),
    (
        "prism",
        "Prism Launcher",
        &["prismlauncher", "prism launcher"],
    ),
    ("polymc", "PolyMC", &["polymc"]),
    ("multimc", "MultiMC", &["multimc"]),
    ("curseforge", "CurseForge", &["curseforge"]),
    ("modrinth", "Modrinth App", &["modrinth"]),
    ("atlauncher", "ATLauncher", &["atlauncher"]),
    ("gdlauncher", "GDLauncher", &["gdlauncher"]),
    ("labymod", "LabyMod", &["labymod"]),
    ("norisk", "NoRisk Client", &["norisk"]),
    ("lunar", "Lunar Client", &["lunar client", "lunarclient"]),
    ("badlion", "Badlion Client", &["badlion"]),
    ("feather", "Feather Client", &["feather"]),
    ("tlauncher", "TLauncher", &["tlauncher"]),
    ("sklauncher", "SKlauncher", &["sklauncher"]),
];

fn client_name(key: &str) -> &'static str {
    CLIENTS
        .iter()
        .find(|c| c.0 == key)
        .map(|c| c.1)
        .unwrap_or("Minecraft")
}

fn first_exe(dir: &Path, prefer: &[&str]) -> Option<PathBuf> {
    let mut exes: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
        })
        .filter(|p| {
            let n = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            !n.contains("uninst")
                && !n.contains("update")
                && !n.contains("crash")
                && !n.contains("helper")
        })
        .collect();
    exes.sort_by_key(|p| {
        let n = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        (
            !prefer
                .iter()
                .any(|w| n.replace([' ', '-', '_'], "").contains(&w.replace(' ', ""))),
            n,
        )
    });
    exes.into_iter().next()
}

/// Finds the program of each client: well-known places, program folders, uninstall entries.
fn client_exes(env: &McEnv) -> HashMap<&'static str, PathBuf> {
    let mut out: HashMap<&'static str, PathBuf> = HashMap::new();
    let known: Vec<(&str, PathBuf)> = vec![
        (
            "official",
            PathBuf::from(r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe"),
        ),
        (
            "prism",
            env.local_appdata
                .join(r"Programs\PrismLauncher\prismlauncher.exe"),
        ),
        (
            "polymc",
            env.local_appdata.join(r"Programs\PolyMC\polymc.exe"),
        ),
        ("atlauncher", env.appdata.join(r"ATLauncher\ATLauncher.exe")),
        (
            "modrinth",
            env.local_appdata.join(r"Modrinth App\Modrinth App.exe"),
        ),
        (
            "curseforge",
            env.local_appdata
                .join(r"Programs\CurseForge Windows\CurseForge.exe"),
        ),
        (
            "lunar",
            env.local_appdata
                .join(r"Programs\Lunar Client\Lunar Client.exe"),
        ),
        (
            "badlion",
            env.local_appdata
                .join(r"Programs\Badlion Client\Badlion Client.exe"),
        ),
    ];
    for (k, p) in known {
        let key = CLIENTS.iter().find(|c| c.0 == k).map(|c| c.0).unwrap();
        if p.is_file() {
            out.entry(key).or_insert(p);
        }
    }
    for pd in &env.program_dirs {
        let candidates = [pd.join("Minecraft Launcher").join("MinecraftLauncher.exe")];
        for c in candidates {
            if c.is_file() {
                out.entry("official").or_insert(c);
            }
        }
    }
    // Program folders whose name matches a client.
    let mut roots: Vec<PathBuf> = env.program_dirs.clone();
    roots.push(env.local_appdata.join("Programs"));
    roots.push(env.local_appdata.clone());
    for r in roots {
        for e in fs::read_dir(&r).into_iter().flatten().flatten() {
            if !e.path().is_dir() {
                continue;
            }
            let n = e.file_name().to_string_lossy().to_lowercase();
            for (key, _, words) in CLIENTS {
                if out.contains_key(key) || !words.iter().any(|w| n.contains(w)) {
                    continue;
                }
                if let Some(exe) = first_exe(&e.path(), words) {
                    out.insert(*key, exe);
                }
            }
        }
    }
    // Uninstall entries (Windows).
    for hive in [
        crate::integrations::registry::Hive::CurrentUser,
        crate::integrations::registry::Hive::LocalMachine,
    ] {
        for path in [
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            for e in crate::integrations::registry::subkeys(hive, path).unwrap_or_default() {
                let name = e.get("DisplayName").unwrap_or_default().to_lowercase();
                for (key, _, words) in CLIENTS {
                    if out.contains_key(key) || !words.iter().any(|w| name.contains(w)) {
                        continue;
                    }
                    let icon = e.get("DisplayIcon").map(|i| {
                        i.split(',')
                            .next()
                            .unwrap_or(i)
                            .trim_matches('"')
                            .to_string()
                    });
                    let exe = icon
                        .map(PathBuf::from)
                        .filter(|p| {
                            p.is_file()
                                && p.extension()
                                    .map(|x| x.eq_ignore_ascii_case("exe"))
                                    .unwrap_or(false)
                        })
                        .or_else(|| {
                            e.get("InstallLocation")
                                .and_then(|l| first_exe(Path::new(l.trim_matches('"')), words))
                        });
                    if let Some(exe) = exe {
                        out.insert(*key, exe);
                    }
                }
            }
        }
    }
    out
}

// ----- scan ------------------------------------------------------------------------------

/// Finds all clients and profiles. Reads only, changes nothing.
pub fn scan(env: &McEnv) -> McOverview {
    let mut drafts: Vec<Draft> = Vec::new();
    let mut data_dirs: BTreeMap<&'static str, PathBuf> = BTreeMap::new();
    let a = &env.appdata;
    let mut store_mc = None;
    for e in fs::read_dir(env.local_appdata.join("Packages"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if e.file_name()
            .to_string_lossy()
            .starts_with("Microsoft.4297127D64EC6_")
        {
            store_mc = Some(e.path().join(r"LocalCache\Roaming\.minecraft"));
        }
    }
    for dot in [Some(a.join(".minecraft")), store_mc].into_iter().flatten() {
        if dot.is_dir() {
            data_dirs.entry("official").or_insert(dot.clone());
            official(&dot, &mut drafts);
            // LabyMod 4 keeps its addons below .minecraft.
            let laby = dot.join("labymod-neo");
            if laby.is_dir() {
                data_dirs.insert("labymod", laby.clone());
                labymod(&laby, &dot, &mut drafts);
            }
        }
    }
    for (dir, client, name) in [
        (a.join("PrismLauncher"), "prism", "Prism Launcher"),
        (a.join("PolyMC"), "polymc", "PolyMC"),
    ] {
        if dir.is_dir() {
            data_dirs.insert(client, dir.clone());
            mmc_like(&dir, client, name, &mut drafts);
        }
    }
    let cf = env.home.join("curseforge").join("minecraft");
    if cf.is_dir() {
        data_dirs.insert("curseforge", cf.clone());
        curseforge(&cf, &mut drafts);
    }
    for dir in [a.join("ModrinthApp"), a.join("com.modrinth.theseus")] {
        if dir.is_dir() {
            data_dirs.entry("modrinth").or_insert(dir.clone());
            modrinth(&dir, &mut drafts);
        }
    }
    if a.join("ATLauncher").is_dir() {
        data_dirs.insert("atlauncher", a.join("ATLauncher"));
        atlauncher(&a.join("ATLauncher"), &mut drafts);
    }
    for dir in [a.join("gdlauncher_carbon"), a.join("gdlauncher_next")] {
        if dir.is_dir() {
            data_dirs.entry("gdlauncher").or_insert(dir.clone());
            gdlauncher(&dir, &mut drafts);
        }
    }
    let v3 = a.join("norisk").join("NoRiskClientV3");
    if v3.join("meta").join("app.db").is_file() {
        data_dirs.insert("norisk", v3.clone());
        norisk(&v3, &mut drafts);
    }
    let dot = a.join(".minecraft");
    if a.join("Badlion Client").is_dir() {
        data_dirs.insert("badlion", a.join("Badlion Client"));
        badlion(&a.join("Badlion Client"), &dot, &mut drafts);
    }
    if env.home.join(".lunarclient").is_dir() {
        data_dirs.insert("lunar", env.home.join(".lunarclient"));
        lunar(&env.home.join(".lunarclient"), &mut drafts);
    }
    let generic_roots: Vec<(PathBuf, &'static str, &str)> = vec![
        (a.join(".norisk"), "norisk", "NoRisk Client"),
        (a.join("NoRiskClient"), "norisk", "NoRisk Client"),
        (env.home.join(".norisk"), "norisk", "NoRisk Client"),
        (a.join("LabyMod"), "labymod", "LabyMod"),
        (a.join(".feather"), "feather", "Feather Client"),
        (a.join(".tlauncher"), "tlauncher", "TLauncher"),
    ];
    for (dir, client, name) in generic_roots {
        if dir.is_dir() {
            data_dirs.entry(client).or_insert(dir.clone());
            generic(&dir, client, name, &mut drafts);
        }
    }
    // Folders added by hand: Prism-style instance roots, single instances or anything with mods.
    for dir in &env.extra_dirs {
        if !dir.is_dir() {
            continue;
        }
        if dir.join("instance.cfg").is_file() || dir.join("instances").is_dir() {
            let root = if dir.join("instance.cfg").is_file() {
                dir.parent().map(Path::to_path_buf).unwrap_or(dir.clone())
            } else {
                dir.clone()
            };
            let before = drafts.len();
            mmc_like(
                &root,
                "multimc",
                "MultiMC / Prism (eigener Ordner)",
                &mut drafts,
            );
            if drafts.len() > before {
                continue;
            }
        }
        generic(dir, "custom", "Eigener Ordner", &mut drafts);
    }

    let exes = client_exes(env);

    // Drop duplicates: the same game folder found twice keeps its most specific entry.
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut unique: Vec<Draft> = Vec::new();
    for d in drafts {
        let key = d.game_dir.to_string_lossy().to_lowercase() + "|" + &d.name.to_lowercase();
        if seen.contains_key(&key) {
            continue;
        }
        seen.insert(key, unique.len());
        unique.push(d);
    }

    let mods_of = |d: &Draft| -> Option<PathBuf> {
        match &d.mods_dir {
            None => mods_dir_of(&d.game_dir),
            Some(None) => None,
            Some(Some(m)) => Some(m.clone()),
        }
    };
    // Which profiles share a mods folder?
    let mut by_mods: HashMap<String, Vec<String>> = HashMap::new();
    for d in &unique {
        if let Some(m) = mods_of(d) {
            by_mods
                .entry(m.to_string_lossy().to_lowercase())
                .or_default()
                .push(d.name.clone());
        }
    }

    let profiles: Vec<McProfile> = unique
        .into_iter()
        .map(|d| {
            let mods = mods_of(&d);
            let (total, on) = count_mods(mods.as_deref());
            let shared_with = mods
                .as_ref()
                .and_then(|m| by_mods.get(&m.to_string_lossy().to_lowercase()))
                .map(|names| names.iter().filter(|n| **n != d.name).cloned().collect())
                .unwrap_or_default();
            let has_exe = exes.contains_key(d.client)
                || (d.client == "official" && d.game_dir.to_string_lossy().contains("Packages"));
            McProfile {
                id: profile_id(d.client, &d.game_dir)
                    + "-"
                    + &profile_id("n", Path::new(&d.name))[2..10],
                client: d.client.into(),
                launcher: d.launcher,
                name: d.name,
                game_dir: d.game_dir.to_string_lossy().into_owned(),
                mods_dir: mods.map(|m| m.to_string_lossy().into_owned()),
                version: d.version,
                loader: d.loader,
                loader_version: d.loader_version,
                last_played: d.last_played,
                mods: total,
                mods_enabled: on,
                launch_direct: has_exe && d.launch_args.is_some(),
                launchable: has_exe || (d.client == "official" && store_installed(env)),
                shared_with,
                group: d.group,
                managed_mods: d.managed_mods,
                preselect: d.preselect_key.is_some() && launchable_for(d.client, has_exe, env),
                preselect_key: d.preselect_key,
                launch_args: d.launch_args,
            }
        })
        .collect();

    let mut clients: Vec<McClient> = Vec::new();
    for (key, name, _) in CLIENTS {
        let exe = exes.get(key);
        let dir = data_dirs.get(key);
        if exe.is_none() && dir.is_none() {
            continue;
        }
        clients.push(McClient {
            key: key.to_string(),
            name: name.to_string(),
            exe: exe.map(|p| p.to_string_lossy().into_owned()),
            data_dir: dir.map(|p| p.to_string_lossy().into_owned()),
            profiles: profiles.iter().filter(|p| p.client == *key).count(),
        });
    }
    if profiles.iter().any(|p| p.client == "custom") {
        clients.push(McClient {
            key: "custom".into(),
            name: "Eigene Ordner".into(),
            exe: None,
            data_dir: None,
            profiles: profiles.iter().filter(|p| p.client == "custom").count(),
        });
    }
    let mut profiles = profiles;
    profiles.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    McOverview { clients, profiles }
}

fn store_installed(env: &McEnv) -> bool {
    fs::read_dir(env.local_appdata.join("Packages"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("Microsoft.4297127D64EC6_")
        })
}

pub fn find_profile(env: &McEnv, id: &str) -> CoreResult<McProfile> {
    scan(env)
        .profiles
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| CoreError::not_found("minecraft_profile", id))
}

/// How to start a profile: (program, arguments). Only detected programs are used.
/// `launcher_only`: just open the launcher, without choosing a profile.
pub fn launch_command(
    env: &McEnv,
    p: &McProfile,
    launcher_only: bool,
) -> CoreResult<(PathBuf, Vec<String>)> {
    let exes = client_exes(env);
    if let Some(exe) = exes.get(p.client.as_str()) {
        if p.launch_direct && !launcher_only {
            if let Some(args) = &p.launch_args {
                return Ok((exe.clone(), args.clone()));
            }
            // Same arguments the scan prepared (instance folder or name).
            let folder = Path::new(&p.game_dir)
                .parent()
                .and_then(|d| d.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let args = match p.client.as_str() {
                "multimc" => vec!["-l".to_string(), folder],
                "atlauncher" => vec!["--launch".to_string(), p.name.clone()],
                _ => vec!["--launch".to_string(), folder],
            };
            return Ok((exe.clone(), args));
        }
        return Ok((exe.clone(), Vec::new()));
    }
    if p.client == "official" && store_installed(env) {
        return Ok((
            PathBuf::from("explorer.exe"),
            vec![r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft".to_string()],
        ));
    }
    Err(CoreError::validation("minecraft", "no_launcher"))
}

fn launchable_for(client: &str, has_exe: bool, env: &McEnv) -> bool {
    has_exe || (client == "official" && store_installed(env))
}

/// Official launcher: marks the profile as "last used", so the launcher opens with it
/// chosen. The profile list is backed up once and written atomically; nothing else in
/// it changes.
pub fn preselect(p: &McProfile) -> CoreResult<bool> {
    let Some((file, key)) = &p.preselect_key else {
        return Ok(false);
    };
    let raw = fs::read(file)?;
    let mut v: Value =
        serde_json::from_str(String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}'))
            .map_err(|_| CoreError::validation("minecraft", "launcher_profiles_unreadable"))?;
    let Some(entry) = v
        .get_mut("profiles")
        .and_then(|p| p.get_mut(key))
        .and_then(Value::as_object_mut)
    else {
        return Ok(false);
    };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // The launcher writes e.g. "2026-12-01T10:00:00.000Z".
    let iso = crate::services::media::unix_to_iso(secs);
    let stamp = format!(
        "{}.000Z",
        iso.trim_end_matches('Z').split('.').next().unwrap_or(&iso)
    );
    entry.insert("lastUsed".into(), Value::String(stamp));
    let backup = file.with_extension("json.gamevault-backup");
    if !backup.exists() {
        let _ = fs::write(&backup, &raw);
    }
    let tmp = file.with_extension("json.gamevault-tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&v).unwrap_or_default())?;
    fs::rename(&tmp, file)?;
    Ok(true)
}

pub fn client_display(key: &str) -> &'static str {
    client_name(key)
}

// ----- mods of a profile -----------------------------------------------------------------

fn mods_dir(p: &McProfile) -> CoreResult<PathBuf> {
    p.mods_dir
        .as_ref()
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .ok_or_else(|| CoreError::validation("minecraft", "no_mods_folder"))
}

pub fn list_mods(p: &McProfile) -> CoreResult<Vec<McMod>> {
    let dir = mods_dir(p)?;
    let mut out = Vec::new();
    for e in fs::read_dir(&dir)?.flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let l = file.to_lowercase();
        let enabled = l.ends_with(".jar");
        if !enabled && !l.ends_with(".jar.disabled") {
            continue;
        }
        let meta = mod_import::read_jar(&e.path());
        out.push(McMod {
            size_bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
            file,
            enabled,
            meta,
            issues: Vec::new(),
            managed: false,
        });
    }
    if p.client == "norisk" {
        out.extend(norisk_managed(p));
    }
    // Issues: a mod for another loader, or the same mod twice (both enabled).
    let mut ids: HashMap<String, usize> = HashMap::new();
    for m in out.iter().filter(|m| m.enabled) {
        if let Some(id) = m.meta.as_ref().and_then(|x| x.id.clone()) {
            *ids.entry(id).or_default() += 1;
        }
    }
    let loader = p.loader.clone();
    for m in &mut out {
        if let (Some(meta), Some(pl)) = (&m.meta, &loader) {
            let ml = meta.loader.as_str();
            let fits = match pl.as_str() {
                "Fabric" => ml == "Fabric",
                "Quilt" => ml == "Fabric" || ml == "Quilt",
                "Forge" => ml == "Forge" || ml == "Forge (alt)",
                "NeoForge" => ml == "NeoForge" || ml == "Forge",
                _ => true,
            };
            if !fits {
                m.issues.push("wrong_loader".into());
            }
        }
        if m.enabled {
            if let Some(id) = m.meta.as_ref().and_then(|x| x.id.as_ref()) {
                if ids.get(id).copied().unwrap_or(0) > 1 {
                    m.issues.push("duplicate".into());
                }
            }
        }
    }
    out.sort_by_key(|m| {
        m.meta
            .as_ref()
            .and_then(|x| x.name.clone())
            .unwrap_or_else(|| m.file.clone())
            .to_lowercase()
    });
    Ok(out)
}

/// Mods the NoRisk launcher manages for this profile (from its database).
fn norisk_managed(p: &McProfile) -> Vec<McMod> {
    let game = PathBuf::from(&p.game_dir);
    let Some(root) = game
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "NoRiskClientV3"))
    else {
        return Vec::new();
    };
    let Some(copy) = open_copy(&root.join("meta").join("app.db")) else {
        return Vec::new();
    };
    let conn = &copy.conn;
    let rel = game
        .strip_prefix(root.join("data").join("profiles"))
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let sql =
        "SELECT m.file_name, m.display_name, m.version, m.enabled, m.mod_loaders, m.project_id \
               FROM profile_mods m JOIN profiles p ON p.id = m.profile_id \
               WHERE replace(p.path, '\\', '/') = ?1 AND p.name = ?2";
    let Ok(mut st) = conn.prepare(sql) else {
        return Vec::new();
    };
    let rows = st.query_map(rusqlite::params![rel, p.name], |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    });
    let Ok(rows) = rows else { return Vec::new() };
    rows.flatten()
        .map(|(file, name, version, enabled, loaders, project)| {
            let size = file
                .as_ref()
                .and_then(|f| fs::metadata(root.join("meta").join("mod_cache").join(f)).ok())
                .map(|m| m.len())
                .unwrap_or(0);
            let loader = loaders
                .and_then(|l| serde_json::from_str::<Vec<String>>(&l).ok())
                .and_then(|l| l.into_iter().next())
                .map(|l| capital_loader(&l))
                .unwrap_or_default();
            McMod {
                file: file
                    .clone()
                    .unwrap_or_else(|| name.clone().unwrap_or_default()),
                enabled: enabled != 0,
                size_bytes: size,
                meta: Some(JarMeta {
                    loader,
                    id: project,
                    name: name.or(file),
                    version,
                    ..Default::default()
                }),
                issues: Vec::new(),
                managed: true,
            }
        })
        .collect()
}

fn check_file(name: &str) -> CoreResult<()> {
    let l = name.to_lowercase();
    if name.contains(['/', '\\', ':'])
        || name.starts_with('.')
        || !(l.ends_with(".jar") || l.ends_with(".jar.disabled"))
    {
        return Err(CoreError::validation("file", "invalid"));
    }
    Ok(())
}

/// Turns mods of ONE profile on or off by renaming them. Returns how many changed.
pub fn set_enabled(p: &McProfile, files: &[String], enabled: bool) -> CoreResult<usize> {
    let dir = mods_dir(p)?;
    // Check everything first.
    let mut moves = Vec::new();
    for f in files {
        check_file(f)?;
        let from = dir.join(f);
        if !from.is_file() {
            return Err(CoreError::not_found("mod", f));
        }
        let is_on = f.to_lowercase().ends_with(".jar");
        if is_on == enabled {
            continue;
        }
        let to = if enabled {
            dir.join(&f[..f.len() - ".disabled".len()])
        } else {
            dir.join(format!("{f}.disabled"))
        };
        if to.exists() {
            return Err(CoreError::validation("name", "mod_conflict"));
        }
        moves.push((from, to));
    }
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (from, to) in moves {
        if let Err(e) = fs::rename(&from, &to) {
            // Undo what was done so the profile stays consistent.
            for (a, b) in done.iter().rev() {
                let _ = fs::rename(b, a);
            }
            return Err(e.into());
        }
        done.push((from, to));
    }
    log::info!(
        "minecraft: {} mods {} in profile {}",
        done.len(),
        if enabled { "enabled" } else { "disabled" },
        p.name
    );
    Ok(done.len())
}

/// Copies mod jars (or the jars inside an archive) into the profile. Never overwrites.
pub fn install_mods(p: &McProfile, sources: &[PathBuf]) -> CoreResult<Vec<String>> {
    let dir = mods_dir(p)?;
    let mut planned: Vec<(PathBuf, Option<String>, String)> = Vec::new(); // (source, entry in archive, target name)
    for src in sources {
        if archive::is_jar(src) && src.is_file() {
            let name = src
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            planned.push((src.clone(), None, name));
        } else if archive::is_archive(src) {
            for e in archive::list(src)? {
                if !e.is_dir && e.path.to_lowercase().ends_with(".jar") {
                    let name = e.path.rsplit('/').next().unwrap_or(&e.path).to_string();
                    planned.push((src.clone(), Some(e.path), name));
                }
            }
        } else if src.is_dir() {
            for e in fs::read_dir(src)?.flatten() {
                if e.path()
                    .extension()
                    .map(|x| x.eq_ignore_ascii_case("jar"))
                    .unwrap_or(false)
                {
                    planned.push((e.path(), None, e.file_name().to_string_lossy().into_owned()));
                }
            }
        }
    }
    if planned.is_empty() {
        return Err(CoreError::validation("archive", "empty"));
    }
    for (_, _, name) in &planned {
        if dir.join(name).exists() || dir.join(format!("{name}.disabled")).exists() {
            return Err(CoreError::validation("name", "mod_conflict"));
        }
    }
    let mut written: Vec<String> = Vec::new();
    let mut fail = None;
    for (src, entry, name) in &planned {
        let res = match entry {
            None => fs::copy(src, dir.join(name))
                .map(|_| ())
                .map_err(CoreError::from),
            Some(e) => {
                let e = e.clone();
                let target = name.clone();
                archive::extract(src, &dir, &move |p| {
                    (p == e).then(|| PathBuf::from(&target))
                })
                .map(|_| ())
            }
        };
        match res {
            Ok(()) => written.push(name.clone()),
            Err(e) => {
                fail = Some(e);
                break;
            }
        }
    }
    if let Some(e) = fail {
        for n in &written {
            let _ = fs::remove_file(dir.join(n));
        }
        return Err(e);
    }
    log::info!(
        "minecraft: {} mods added to profile {}",
        written.len(),
        p.name
    );
    Ok(written)
}

/// Moves a mod out of the profile into `removed_root` (recoverable).
pub fn remove_mod(p: &McProfile, file: &str, removed_root: &Path) -> CoreResult<String> {
    check_file(file)?;
    let dir = mods_dir(p)?;
    let from = dir.join(file);
    if !from.is_file() {
        return Err(CoreError::not_found("mod", file));
    }
    let target_dir = removed_root.join(crate::services::saves_mods::safe_name(&format!(
        "{} {}",
        p.launcher, p.name
    )));
    fs::create_dir_all(&target_dir)?;
    let stamp = crate::services::media::unix_to_iso(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    )
    .replace([':', '-'], "")
    .chars()
    .take(15)
    .collect::<String>();
    let target = target_dir.join(format!("{stamp}-{file}"));
    if fs::rename(&from, &target).is_err() {
        fs::copy(&from, &target)?;
        fs::remove_file(&from)?;
    }
    Ok(target.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(path: &Path, fabric_id: &str) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        write!(z, r#"{{"id":"{fabric_id}","name":"{fabric_id}","version":"1.0","depends":{{"minecraft":"1.20.1"}}}}"#).unwrap();
        z.finish().unwrap();
    }

    fn env(root: &Path) -> McEnv {
        McEnv {
            appdata: root.join("Roaming"),
            local_appdata: root.join("Local"),
            home: root.join("home"),
            program_dirs: vec![root.join("Program Files")],
            extra_dirs: vec![],
        }
    }

    #[test]
    fn version_ids() {
        assert_eq!(
            parse_version_id("fabric-loader-0.15.11-1.20.1"),
            (
                Some("Fabric".into()),
                Some("0.15.11".into()),
                Some("1.20.1".into())
            )
        );
        assert_eq!(
            parse_version_id("1.20.1-forge-47.2.0"),
            (
                Some("Forge".into()),
                Some("47.2.0".into()),
                Some("1.20.1".into())
            )
        );
        assert_eq!(
            parse_version_id("neoforge-21.1.77").2.as_deref(),
            Some("1.21.1")
        );
        assert_eq!(
            parse_version_id("neoforge-20.4.237").2.as_deref(),
            Some("1.20.4")
        );
        assert_eq!(
            parse_version_id("1.21.4"),
            (None, None, Some("1.21.4".into()))
        );
        assert_eq!(parse_version_id("latest-release"), (None, None, None));
    }

    #[test]
    fn official_profile_is_preselected() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path());
        let dot = e.appdata.join(".minecraft");
        fs::create_dir_all(&dot).unwrap();
        fs::write(
            dot.join("launcher_profiles.json"),
            serde_json::json!({ "profiles": {
                "a": { "name": "Fabric", "type": "custom", "lastVersionId": "fabric-loader-0.15.11-1.20.1", "lastUsed": "2020-01-01T00:00:00.000Z", "icon": "Furnace" },
                "b": { "name": "Vanilla", "type": "custom", "lastVersionId": "1.21", "lastUsed": "2025-01-01T00:00:00.000Z" }
            }, "settings": { "keepLauncherOpen": true }, "version": 3 })
            .to_string(),
        )
        .unwrap();
        let o = scan(&e);
        let fabric = o.profiles.iter().find(|p| p.name == "Fabric").unwrap();
        assert!(fabric.preselect_key.is_some());
        assert!(preselect(fabric).unwrap());
        let v: Value =
            serde_json::from_slice(&fs::read(dot.join("launcher_profiles.json")).unwrap()).unwrap();
        let used = v["profiles"]["a"]["lastUsed"].as_str().unwrap();
        assert!(used > "2025" && used.ends_with(".000Z"), "{used}");
        // Everything else stays as it was.
        assert_eq!(v["profiles"]["a"]["icon"], "Furnace");
        assert_eq!(v["profiles"]["b"]["lastUsed"], "2025-01-01T00:00:00.000Z");
        assert_eq!(v["settings"]["keepLauncherOpen"], true);
        assert!(dot
            .join("launcher_profiles.json.gamevault-backup")
            .is_file());
    }

    #[test]
    fn finds_norisk_labymod_badlion_and_lunar() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path());
        // NoRisk V3: profiles in its database, game folders below data/profiles.
        let nr = e.appdata.join("norisk").join("NoRiskClientV3");
        fs::create_dir_all(nr.join("meta")).unwrap();
        fs::create_dir_all(nr.join("data/profiles/Fabric 26.3/custom_mods")).unwrap();
        jar(
            &nr.join("data/profiles/Fabric 26.3/custom_mods/own.jar"),
            "own",
        );
        {
            let c = rusqlite::Connection::open(nr.join("meta/app.db")).unwrap();
            c.execute_batch(
                "CREATE TABLE profiles (id TEXT, name TEXT, path TEXT, game_version TEXT, loader TEXT, loader_version TEXT, last_played INTEGER, group_name TEXT, is_standard_version INTEGER);
                 CREATE TABLE profile_mods (profile_id TEXT, id TEXT, file_name TEXT, display_name TEXT, version TEXT, enabled INTEGER, mod_loaders TEXT, project_id TEXT);
                 INSERT INTO profiles VALUES ('p1', '26,3', 'Fabric 26.3', '26.3', 'fabric', '0.19.5 (stable)', 1797186636109699800, NULL, 0);
                 INSERT INTO profiles VALUES ('p2', 'Hide And Seek', 'noriskclient/hideandseek', '1.21.8', 'fabric', '0.17.2', NULL, 'SERVER', 1);
                 INSERT INTO profile_mods VALUES ('p1', 'm1', 'sodium.jar', 'Sodium', '0.9.4', 0, '[\"fabric\"]', 'AANobbMI');
                 INSERT INTO profile_mods VALUES ('p1', 'm2', 'fabric-api.jar', 'Fabric API', '0.167', 1, '[\"fabric\"]', 'P7dR8mSH');",
            )
            .unwrap();
        }
        // The NoRisk launcher itself (per-user install).
        fs::create_dir_all(e.local_appdata.join("NoRiskClient")).unwrap();
        fs::write(
            e.local_appdata
                .join("NoRiskClient/noriskclient-launcher-v3.exe"),
            b"MZ",
        )
        .unwrap();
        // LabyMod 4 with a mod pack and a plain version.
        let dot = e.appdata.join(".minecraft");
        let laby = dot.join("labymod-neo");
        fs::create_dir_all(laby.join("modpacks/shaders/fabric/1.21.8/mods")).unwrap();
        fs::create_dir_all(laby.join("fabric/1.21.4/mods")).unwrap();
        fs::write(
            laby.join("modpacks/modpacks.json"),
            r#"{"packs":{"shaders":{"name":"Shaders - Working","version":"1.21.8","modLoader":"fabric"}}}"#,
        )
        .unwrap();
        // Badlion (versions in Data) and Lunar (profile folders).
        fs::create_dir_all(e.appdata.join("Badlion Client/Data")).unwrap();
        fs::write(e.appdata.join("Badlion Client/Data/1.8.9.jar"), b"x").unwrap();
        fs::write(
            e.appdata.join("Badlion Client/Data/OptiFine_1.20.4.jar"),
            b"x",
        )
        .unwrap();
        fs::create_dir_all(e.home.join(".lunarclient/profiles/badlion-1.8")).unwrap();

        let o = scan(&e);
        let by = |n: &str| {
            o.profiles.iter().find(|p| p.name == n).unwrap_or_else(|| {
                panic!(
                    "{n} missing: {:?}",
                    o.profiles.iter().map(|p| &p.name).collect::<Vec<_>>()
                )
            })
        };
        let nr1 = by("26,3");
        assert_eq!(
            (
                nr1.client.as_str(),
                nr1.version.as_deref(),
                nr1.loader.as_deref()
            ),
            ("norisk", Some("26.3"), Some("Fabric"))
        );
        assert_eq!(nr1.loader_version.as_deref(), Some("0.19.5"));
        assert_eq!((nr1.mods, nr1.managed_mods), (1, 2));
        assert!(nr1.last_played.as_deref().unwrap().starts_with("2026-12"));
        assert_eq!(by("Hide And Seek").group.as_deref(), Some("SERVER"));
        assert!(nr1.launch_direct, "NoRisk profiles start directly");
        let (exe, args) = launch_command(&e, nr1, false).unwrap();
        assert!(
            launch_command(&e, nr1, true).unwrap().1.is_empty(),
            "only the launcher"
        );
        assert!(exe.ends_with("noriskclient-launcher-v3.exe"));
        assert_eq!(args, ["launch", "--profile", "p1"]);
        let mods = list_mods(nr1).unwrap();
        assert_eq!(mods.len(), 3);
        let sodium = mods.iter().find(|m| m.file == "sodium.jar").unwrap();
        assert!(sodium.managed && !sodium.enabled);
        assert!(mods.iter().any(|m| m.file == "own.jar" && !m.managed));

        let pack = by("Shaders - Working");
        assert_eq!(
            (
                pack.client.as_str(),
                pack.version.as_deref(),
                pack.group.as_deref()
            ),
            ("labymod", Some("1.21.8"), Some("MODPACKS"))
        );
        assert!(pack
            .mods_dir
            .as_deref()
            .unwrap()
            .replace('\\', "/")
            .ends_with("modpacks/shaders/fabric/1.21.8/mods"));
        assert_eq!(by("LabyMod 4 · 1.21.4").loader.as_deref(), Some("Fabric"));
        let bl = by("Badlion 1.8.9");
        assert_eq!(
            (bl.version.as_deref(), bl.mods_dir.as_deref()),
            (Some("1.8.9"), None)
        );
        assert!(!o.profiles.iter().any(|p| p.name.contains("OptiFine")));
        assert_eq!(by("Lunar · badlion-1.8").client, "lunar");
        for key in ["norisk", "labymod", "badlion", "lunar"] {
            assert!(
                o.clients.iter().any(|c| c.key == key),
                "{key} client listed"
            );
        }
    }

    #[test]
    fn modrinth_instances_start_directly() {
        for new_schema in [true, false] {
            let tmp = tempfile::tempdir().unwrap();
            let e = env(tmp.path());
            let root = e.appdata.join("ModrinthApp");
            fs::create_dir_all(root.join("profiles/Fabulously Optimized/mods")).unwrap();
            fs::create_dir_all(e.local_appdata.join("Modrinth App")).unwrap();
            fs::write(e.local_appdata.join("Modrinth App/Modrinth App.exe"), b"MZ").unwrap();
            let c = rusqlite::Connection::open(root.join("app.db")).unwrap();
            if new_schema {
                c.execute_batch(
                    "CREATE TABLE instances (id TEXT, path TEXT, name TEXT, applied_content_set_id TEXT, last_played INTEGER);
                     CREATE TABLE instance_content_sets (id TEXT, instance_id TEXT, game_version TEXT, loader TEXT, loader_version TEXT);
                     INSERT INTO instances VALUES ('legacy:Fabulously Optimized', 'Fabulously Optimized', 'FO 26.4', 's1', 1797186636);
                     INSERT INTO instance_content_sets VALUES ('s1', 'legacy:Fabulously Optimized', '26.4', 'fabric', '0.19.5');",
                )
                .unwrap();
            } else {
                c.execute_batch(
                    "CREATE TABLE profiles (path TEXT, name TEXT, game_version TEXT, mod_loader TEXT, mod_loader_version TEXT, last_played INTEGER);
                     INSERT INTO profiles VALUES ('Fabulously Optimized', 'FO 26.4', '26.4', 'fabric', '0.19.5', 1797186636);",
                )
                .unwrap();
            }
            drop(c);
            let o = scan(&e);
            let p = o.profiles.iter().find(|p| p.client == "modrinth").unwrap();
            assert_eq!(
                (p.name.as_str(), p.version.as_deref(), p.loader.as_deref()),
                ("FO 26.4", Some("26.4"), Some("Fabric"))
            );
            assert!(p.launch_direct);
            let (exe, args) = launch_command(&e, p, false).unwrap();
            assert!(exe.ends_with("Modrinth App.exe"));
            let want = if new_schema {
                "modrinth://launch/instance/legacy%3AFabulously%20Optimized"
            } else {
                "modrinth://launch/instance/Fabulously%20Optimized"
            };
            assert_eq!(args, [want]);
        }
    }

    #[test]
    fn finds_official_prism_curseforge_and_generic_profiles() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path());
        // Official launcher: two profiles share .minecraft, one has its own game dir.
        let dot = e.appdata.join(".minecraft");
        fs::create_dir_all(dot.join("mods")).unwrap();
        jar(&dot.join("mods").join("sodium.jar"), "sodium");
        let own = tmp.path().join("mc-own");
        fs::create_dir_all(own.join("mods")).unwrap();
        fs::write(
            dot.join("launcher_profiles.json"),
            serde_json::json!({ "profiles": {
                "a": { "name": "Fabric 1.20", "type": "custom", "lastVersionId": "fabric-loader-0.15.11-1.20.1", "lastUsed": "2026-12-01T10:00:00.000Z" },
                "b": { "name": "", "type": "latest-release", "lastVersionId": "latest-release" },
                "c": { "name": "Separate", "type": "custom", "lastVersionId": "1.21.4", "gameDir": own.to_string_lossy() }
            }})
            .to_string(),
        )
        .unwrap();
        // Prism instance with NeoForge.
        let inst = e
            .appdata
            .join("PrismLauncher")
            .join("instances")
            .join("ATM10");
        fs::create_dir_all(inst.join("minecraft").join("mods")).unwrap();
        fs::write(
            inst.join("instance.cfg"),
            "[General]\nname=All the Mods 10\nlastLaunchTime=1797000000000\n",
        )
        .unwrap();
        fs::write(inst.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.neoforged","version":"21.1.77"}]}"#).unwrap();
        let prism_exe = e.local_appdata.join(r"Programs").join("PrismLauncher");
        fs::create_dir_all(&prism_exe).unwrap();
        fs::write(prism_exe.join("prismlauncher.exe"), b"").unwrap();
        // CurseForge.
        let cf = e
            .home
            .join("curseforge")
            .join("minecraft")
            .join("Instances")
            .join("Better MC");
        fs::create_dir_all(cf.join("mods")).unwrap();
        fs::write(cf.join("minecraftinstance.json"), r#"{"name":"Better MC","gameVersion":"1.20.1","baseModLoader":{"name":"forge-47.2.0"},"lastPlayed":"2026-11-01T12:00:00Z"}"#).unwrap();
        // NoRisk-style client without a documented format.
        let nr = e.appdata.join(".norisk").join("instances").join("1.21");
        fs::create_dir_all(nr.join("mods")).unwrap();
        jar(&nr.join("mods").join("noriskclient.jar"), "nrc");

        let o = scan(&e);
        let by = |n: &str| {
            o.profiles.iter().find(|p| p.name == n).unwrap_or_else(|| {
                panic!(
                    "{n} not found in {:?}",
                    o.profiles.iter().map(|p| &p.name).collect::<Vec<_>>()
                )
            })
        };
        let fabric = by("Fabric 1.20");
        assert_eq!(
            (fabric.loader.as_deref(), fabric.version.as_deref()),
            (Some("Fabric"), Some("1.20.1"))
        );
        assert_eq!(fabric.mods, 1);
        assert_eq!(fabric.shared_with, vec!["Neueste Version".to_string()]);
        assert!(by("Separate").shared_with.is_empty());
        let atm = by("All the Mods 10");
        assert_eq!(
            (atm.loader.as_deref(), atm.version.as_deref()),
            (Some("NeoForge"), Some("1.21.1"))
        );
        assert!(atm.launch_direct);
        let bmc = by("Better MC");
        assert_eq!(
            (bmc.loader.as_deref(), bmc.loader_version.as_deref()),
            (Some("Forge"), Some("47.2.0"))
        );
        let nrc = o.profiles.iter().find(|p| p.client == "norisk").unwrap();
        assert_eq!(nrc.mods, 1);
        assert!(o
            .clients
            .iter()
            .any(|c| c.key == "prism" && c.exe.is_some()));
        assert_eq!(
            o.profiles[0].name, "All the Mods 10",
            "most recently played first"
        );

        let (exe, args) = launch_command(&e, atm, false).unwrap();
        assert!(exe.ends_with("prismlauncher.exe"));
        assert_eq!(args, vec!["--launch".to_string(), "ATM10".into()]);
    }

    #[test]
    fn mods_per_profile_only_touch_that_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path());
        let mk = |name: &str| {
            let inst = e.appdata.join("PrismLauncher").join("instances").join(name);
            fs::create_dir_all(inst.join(".minecraft").join("mods")).unwrap();
            fs::write(inst.join("instance.cfg"), format!("name={name}\n")).unwrap();
            fs::write(inst.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.15"}]}"#).unwrap();
            jar(
                &inst.join(".minecraft").join("mods").join("sodium.jar"),
                "sodium",
            );
            inst
        };
        let a = mk("A");
        let b = mk("B");
        let o = scan(&e);
        let pa = o.profiles.iter().find(|p| p.name == "A").unwrap().clone();
        assert_eq!(set_enabled(&pa, &["sodium.jar".into()], false).unwrap(), 1);
        assert!(a.join(".minecraft/mods/sodium.jar.disabled").is_file());
        assert!(
            b.join(".minecraft/mods/sodium.jar").is_file(),
            "profile B untouched"
        );
        let m = list_mods(&pa).unwrap();
        assert_eq!(
            (m[0].enabled, m[0].meta.as_ref().unwrap().id.as_deref()),
            (false, Some("sodium"))
        );
        set_enabled(&pa, &["sodium.jar.disabled".into()], true).unwrap();
        assert!(a.join(".minecraft/mods/sodium.jar").is_file());
        assert!(set_enabled(&pa, &["../../evil.jar".into()], true).is_err());

        // Install: a jar and a zip with jars; never overwrite.
        let src = tmp.path().join("lithium.jar");
        jar(&src, "lithium");
        let pack = tmp.path().join("pack.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
            z.start_file("mods/iris.jar", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"jar").unwrap();
            z.start_file("readme.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.finish().unwrap();
        }
        let names = install_mods(&pa, &[src.clone(), pack]).unwrap();
        assert_eq!(names, vec!["lithium.jar".to_string(), "iris.jar".into()]);
        assert!(install_mods(&pa, &[src]).is_err());
        // A Forge mod in a Fabric profile is flagged.
        let forge = a.join(".minecraft/mods/forgeonly.jar");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&forge).unwrap());
            z.start_file(
                "META-INF/mods.toml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            z.write_all(b"[[mods]]\nmodId=\"x\"\nversion=\"1\"\n")
                .unwrap();
            z.finish().unwrap();
        }
        let m = list_mods(&pa).unwrap();
        assert!(m
            .iter()
            .find(|x| x.file == "forgeonly.jar")
            .unwrap()
            .issues
            .contains(&"wrong_loader".to_string()));
        // Remove is recoverable.
        let moved = remove_mod(&pa, "forgeonly.jar", &tmp.path().join("removed")).unwrap();
        assert!(Path::new(&moved).is_file());
        assert!(!forge.exists());
    }
}
