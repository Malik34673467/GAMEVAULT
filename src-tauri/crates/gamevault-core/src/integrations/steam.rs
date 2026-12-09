//! Steam adapter – read-only detection of installed Steam games.
//!
//! Sources (all local, nothing is written):
//! * Steam install folder from the Windows registry (fallback: default folders)
//! * `steamapps/libraryfolders.vdf` for all library folders
//! * `steamapps/appmanifest_<id>.acf` for each installed game
//! * `appcache/librarycache` for cover, hero and logo images Steam already downloaded
//! * `config/loginusers.vdf` + `userdata/<id>/config/localconfig.vdf` for the
//!   Steam user, games played on this PC and their playtime
//! * `appcache/appinfo.vdf` for names of games that are not installed

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::{appinfo, vdf};
use crate::paths;

/// Steam tools and runtimes that are not games.
const NON_GAME_APP_IDS: &[&str] = &[
    "228980",  // Steamworks Common Redistributables
    "1070560", // Steam Linux Runtime
    "1391110", // Steam Linux Runtime – Soldier
    "1628350", // Steam Linux Runtime – Sniper
    "1493710", // Proton Experimental
    "2180100", // Proton Hotfix
    "1826330", // Proton EasyAntiCheat Runtime
    "1161040", // Proton BattlEye Runtime
    "250820",  // SteamVR
    "431960",  // Wallpaper Engine (application)
];

const NON_GAME_NAME_PARTS: &[&str] = &[
    "redistributable",
    "steam linux runtime",
    "proton ",
    "steamworks",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryInfo {
    pub path: String,
    pub accessible: bool,
    pub game_count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SteamGame {
    pub app_id: String,
    pub name: String,
    pub install_dir: String,
    pub size_bytes: Option<i64>,
    pub library: String,
}

/// A game the Steam account owns or played – installed or not.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OwnedGame {
    pub app_id: String,
    pub name: String,
    /// Total playtime Steam reports, in minutes.
    pub playtime_minutes: Option<i64>,
    /// Unix seconds.
    pub last_played: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SteamUser {
    pub steam_id64: String,
    pub account_id: u32,
    pub persona_name: String,
    pub most_recent: bool,
}

/// Where the list of owned games came from.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum OwnedSource {
    /// No Steam user found – only installed games are known.
    #[default]
    None,
    /// Local files: installed games + games played on this PC.
    Local,
    /// Steam Web API: the complete library.
    WebApi,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SteamScan {
    pub steam_root: Option<String>,
    pub libraries: Vec<LibraryInfo>,
    pub games: Vec<SteamGame>,
    /// Manifests that could not be read (unknown format, access denied …).
    pub unreadable_manifests: usize,
    pub cancelled: bool,
    pub user: Option<SteamUser>,
    /// Owned/played games incl. installed ones (with playtime where known).
    pub owned: Vec<OwnedGame>,
    pub owned_source: OwnedSource,
    /// Set when `appinfo.vdf` had a format GAMEVAULT does not know.
    pub appinfo_unsupported: bool,
}

const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// Steam accounts that signed in on this PC (`config/loginusers.vdf`).
pub fn read_users(steam_root: &Path) -> Vec<SteamUser> {
    let file = steam_root.join("config").join("loginusers.vdf");
    let Some(doc) = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| vdf::parse(&t))
    else {
        return Vec::new();
    };
    let Some(users) = doc.get("users") else {
        return Vec::new();
    };
    let mut out: Vec<SteamUser> = users
        .entries()
        .iter()
        .filter_map(|(id, v)| {
            let id64: u64 = id.parse().ok()?;
            let account = id64.checked_sub(STEAM_ID64_BASE)?;
            Some(SteamUser {
                steam_id64: id.clone(),
                account_id: u32::try_from(account).ok()?,
                persona_name: v
                    .str("PersonaName")
                    .or_else(|| v.str("AccountName"))
                    .unwrap_or("")
                    .to_string(),
                most_recent: v.str("MostRecent") == Some("1"),
            })
        })
        .collect();
    out.sort_by_key(|u| !u.most_recent);
    out
}

/// The account GAMEVAULT uses: the one chosen by the user, else the most recent one.
pub fn pick_user(users: &[SteamUser], preferred: Option<&str>) -> Option<SteamUser> {
    if let Some(p) = preferred.map(str::trim).filter(|p| !p.is_empty()) {
        if let Some(u) = users.iter().find(|u| u.steam_id64 == p) {
            return Some(u.clone());
        }
    }
    users
        .iter()
        .find(|u| u.most_recent)
        .or_else(|| users.first())
        .cloned()
}

/// A game entry from `localconfig.vdf`.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalApp {
    pub app_id: String,
    pub playtime_minutes: Option<i64>,
    pub last_played: Option<i64>,
}

/// Games this account played on this PC, with playtime (`userdata/<id>/config/localconfig.vdf`).
pub fn read_local_apps(steam_root: &Path, account_id: u32) -> Vec<LocalApp> {
    let file = steam_root
        .join("userdata")
        .join(account_id.to_string())
        .join("config")
        .join("localconfig.vdf");
    let Some(doc) = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| vdf::parse(&t))
    else {
        return Vec::new();
    };
    let apps = doc
        .get("UserLocalConfigStore")
        .and_then(|d| d.get("Software"))
        .and_then(|d| d.get("Valve"))
        .and_then(|d| d.get("Steam"))
        .and_then(|d| d.get("apps"));
    let Some(apps) = apps else { return Vec::new() };
    apps.entries()
        .iter()
        .filter(|(id, _)| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        .map(|(id, v)| LocalApp {
            app_id: id.clone(),
            playtime_minutes: v.str("Playtime").and_then(|s| s.parse().ok()),
            last_played: v
                .str("LastPlayed")
                .and_then(|s| s.parse().ok())
                .filter(|t: &i64| *t > 0),
        })
        .collect()
}

/// Steam screenshot folders of an account: `(app_id, folder)`.
pub fn screenshot_dirs(steam_root: &Path, account_id: u32) -> Vec<(String, PathBuf)> {
    let base = steam_root
        .join("userdata")
        .join(account_id.to_string())
        .join("760")
        .join("remote");
    let Ok(entries) = std::fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut out: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let dir = e.path().join("screenshots");
            (id.chars().all(|c| c.is_ascii_digit()) && dir.is_dir()).then_some((id, dir))
        })
        .collect();
    out.sort();
    out
}

/// Builds the owned list from local files: installed games plus played games
/// whose name and type are known from `appinfo.vdf`.
fn local_owned(root: &Path, user: &SteamUser, installed: &[SteamGame]) -> (Vec<OwnedGame>, bool) {
    let local = read_local_apps(root, user.account_id);
    let wanted: HashSet<u32> = local.iter().filter_map(|a| a.app_id.parse().ok()).collect();
    let (meta, unsupported) =
        match appinfo::read(&root.join("appcache").join("appinfo.vdf"), &wanted) {
            Ok(m) => (m, false),
            Err(appinfo::AppInfoError::UnsupportedVersion(v)) => {
                log::warn!(
                "appinfo.vdf format {v:#x} is not supported – names of uninstalled games unknown"
            );
                (Default::default(), true)
            }
            Err(e) => {
                log::warn!("{e}");
                (Default::default(), false)
            }
        };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for app in &local {
        let installed_game = installed.iter().find(|g| g.app_id == app.app_id);
        let name = match (
            installed_game,
            app.app_id.parse::<u32>().ok().and_then(|id| meta.get(&id)),
        ) {
            (Some(g), _) => g.name.clone(),
            (None, Some(m)) if m.kind == "game" && is_game(&app.app_id, &m.name) => m.name.clone(),
            _ => continue,
        };
        seen.insert(app.app_id.clone());
        out.push(OwnedGame {
            app_id: app.app_id.clone(),
            name,
            playtime_minutes: app.playtime_minutes,
            last_played: app.last_played,
        });
    }
    for g in installed {
        if seen.insert(g.app_id.clone()) {
            out.push(OwnedGame {
                app_id: g.app_id.clone(),
                name: g.name.clone(),
                playtime_minutes: None,
                last_played: None,
            });
        }
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    (out, unsupported)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub library: String,
    pub library_index: usize,
    pub library_count: usize,
    pub found: usize,
}

/// Candidate Steam install folders, most reliable first.
pub fn steam_root_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
            if let Ok(p) = key.get_value::<String, _>("SteamPath") {
                out.push(PathBuf::from(p.replace('/', "\\")));
            }
        }
        for sub in [
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            "SOFTWARE\\Valve\\Steam",
        ] {
            if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(sub) {
                if let Ok(p) = key.get_value::<String, _>("InstallPath") {
                    out.push(PathBuf::from(p));
                }
            }
        }
        out.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        out.push(PathBuf::from(r"C:\Program Files\Steam"));
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            out.push(home.join(".steam").join("steam"));
            out.push(home.join(".local").join("share").join("Steam"));
        }
    }
    out
}

/// The first candidate that really is a Steam folder.
pub fn find_steam_root(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|p| p.join("steamapps").is_dir())
        .cloned()
}

/// Library folders listed in `libraryfolders.vdf` (both the current and the old format).
pub fn read_library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let file = steam_root.join("steamapps").join("libraryfolders.vdf");
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Vec::new();
    };
    let Some(doc) = vdf::parse(&text) else {
        log::warn!("libraryfolders.vdf has an unsupported format");
        return Vec::new();
    };
    let Some(root) = doc.get("libraryfolders") else {
        return Vec::new();
    };
    root.entries()
        .iter()
        .filter(|(k, _)| k.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|(_, v)| match v {
            vdf::Vdf::Str(p) => Some(PathBuf::from(p)), // old format: "1" "D:\\SteamLibrary"
            map => map.str("path").map(PathBuf::from),  // new format: "1" { "path" "…" }
        })
        .collect()
}

/// Accepts a library folder or a `steamapps` folder and returns the library folder.
fn library_root(p: &Path) -> PathBuf {
    if p.file_name()
        .map(|n| n.eq_ignore_ascii_case("steamapps"))
        .unwrap_or(false)
    {
        p.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| p.to_path_buf())
    } else {
        p.to_path_buf()
    }
}

/// All library folders: Steam root, folders from `libraryfolders.vdf`, and extra folders set by the user.
pub fn collect_libraries(steam_root: Option<&Path>, extra: &[String]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut push = |p: PathBuf| {
        let key = paths::normalize(&p.to_string_lossy());
        if seen.insert(key) {
            out.push(p);
        }
    };
    if let Some(root) = steam_root {
        push(root.to_path_buf());
        for lib in read_library_folders(root) {
            push(lib);
        }
    }
    for e in extra {
        push(library_root(Path::new(e.trim())));
    }
    out
}

pub fn is_game(app_id: &str, name: &str) -> bool {
    if NON_GAME_APP_IDS.contains(&app_id) {
        return false;
    }
    let lower = name.to_lowercase();
    !NON_GAME_NAME_PARTS.iter().any(|p| lower.contains(p))
}

/// A manifest that could not be read (missing fields, unknown format, access denied).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnreadableManifest;

/// Reads one `appmanifest_*.acf`. `None` if it is not a fully installed game.
pub fn read_manifest(file: &Path, library: &Path) -> Result<Option<SteamGame>, UnreadableManifest> {
    let text = std::fs::read_to_string(file).map_err(|_| UnreadableManifest)?;
    let doc = vdf::parse(&text).ok_or(UnreadableManifest)?;
    let app = doc.get("AppState").ok_or(UnreadableManifest)?;
    let app_id = app.str("appid").ok_or(UnreadableManifest)?.to_string();
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(UnreadableManifest);
    }
    let name = app.str("name").unwrap_or("").trim().to_string();
    let install_dir = app.str("installdir").ok_or(UnreadableManifest)?;
    // StateFlags bit 4 = fully installed.
    let flags: u64 = app
        .str("StateFlags")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if flags & 4 == 0 || !is_game(&app_id, &name) {
        return Ok(None);
    }
    let dir = library.join("steamapps").join("common").join(install_dir);
    if !dir.is_dir() {
        return Ok(None);
    }
    Ok(Some(SteamGame {
        name: if name.is_empty() {
            install_dir.to_string()
        } else {
            name
        },
        app_id,
        install_dir: dir.to_string_lossy().into_owned(),
        size_bytes: app
            .str("SizeOnDisk")
            .and_then(|s| s.parse().ok())
            .filter(|s: &i64| *s > 0),
        library: library.to_string_lossy().into_owned(),
    }))
}

/// Scans all libraries. Reports progress per library; stops when `cancel` is set.
pub fn scan(
    candidates: &[PathBuf],
    extra_libraries: &[String],
    cancel: &AtomicBool,
    progress: &dyn Fn(ScanProgress),
) -> SteamScan {
    scan_for_user(candidates, extra_libraries, None, cancel, progress)
}

/// Like [`scan`], but uses the given SteamID64 when several accounts exist.
pub fn scan_for_user(
    candidates: &[PathBuf],
    extra_libraries: &[String],
    preferred_user: Option<&str>,
    cancel: &AtomicBool,
    progress: &dyn Fn(ScanProgress),
) -> SteamScan {
    let root = find_steam_root(candidates);
    let libraries = collect_libraries(root.as_deref(), extra_libraries);
    let mut result = SteamScan {
        steam_root: root.map(|r| r.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let mut seen_ids = HashSet::new();

    for (i, lib) in libraries.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            result.cancelled = true;
            break;
        }
        progress(ScanProgress {
            library: lib.to_string_lossy().into_owned(),
            library_index: i,
            library_count: libraries.len(),
            found: result.games.len(),
        });
        let steamapps = lib.join("steamapps");
        let entries = match std::fs::read_dir(&steamapps) {
            Ok(e) => e,
            Err(e) => {
                log::warn!(
                    "steam library not accessible: {} ({e})",
                    steamapps.display()
                );
                result.libraries.push(LibraryInfo {
                    path: lib.to_string_lossy().into_owned(),
                    accessible: false,
                    game_count: 0,
                });
                continue;
            }
        };
        let before = result.games.len();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            match read_manifest(&entry.path(), lib) {
                Ok(Some(game)) => {
                    if seen_ids.insert(game.app_id.clone()) {
                        result.games.push(game);
                    }
                }
                Ok(None) => {}
                Err(UnreadableManifest) => result.unreadable_manifests += 1,
            }
        }
        result.libraries.push(LibraryInfo {
            path: lib.to_string_lossy().into_owned(),
            accessible: true,
            game_count: result.games.len() - before,
        });
    }
    result.games.sort_by_key(|g| g.name.to_lowercase());
    if !result.cancelled {
        if let Some(root) = result.steam_root.clone().map(PathBuf::from) {
            result.user = pick_user(&read_users(&root), preferred_user);
            if let Some(user) = result.user.clone() {
                let (owned, unsupported) = local_owned(&root, &user, &result.games);
                result.owned = owned;
                result.appinfo_unsupported = unsupported;
                result.owned_source = OwnedSource::Local;
            }
        }
    }
    result
}

/// Merges the complete library from the Steam Web API into a local scan.
pub fn merge_web_owned(scan: &mut SteamScan, web: Vec<OwnedGame>) {
    let mut by_id: std::collections::HashMap<String, OwnedGame> = scan
        .owned
        .drain(..)
        .map(|g| (g.app_id.clone(), g))
        .collect();
    for g in web {
        if !is_game(&g.app_id, &g.name) {
            continue;
        }
        match by_id.get_mut(&g.app_id) {
            Some(existing) => {
                // The Web API is authoritative for playtime across all PCs.
                if g.playtime_minutes.is_some() {
                    existing.playtime_minutes = g.playtime_minutes;
                }
                existing.last_played = g.last_played.or(existing.last_played);
            }
            None => {
                by_id.insert(g.app_id.clone(), g);
            }
        }
    }
    scan.owned = by_id.into_values().collect();
    scan.owned.sort_by_key(|g| g.name.to_lowercase());
    scan.owned_source = OwnedSource::WebApi;
}

/// Images Steam already cached locally for an app.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CachedArtwork {
    pub cover: Option<PathBuf>,
    pub hero: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

/// Looks in `appcache/librarycache` (old flat layout and the newer per-app folders).
pub fn cached_artwork(steam_root: &Path, app_id: &str) -> CachedArtwork {
    let cache = steam_root.join("appcache").join("librarycache");
    let mut art = CachedArtwork::default();
    let pick = |names: &[String]| names.iter().map(|n| cache.join(n)).find(|p| p.is_file());
    art.cover = pick(&[
        format!("{app_id}_library_600x900_2x.jpg"),
        format!("{app_id}_library_600x900.jpg"),
    ]);
    art.hero = pick(&[
        format!("{app_id}_library_hero_2x.jpg"),
        format!("{app_id}_library_hero.jpg"),
    ]);
    art.logo = pick(&[
        format!("{app_id}_logo_2x.png"),
        format!("{app_id}_logo.png"),
    ]);

    // Newer clients: librarycache/<appid>/[<hash>/]library_600x900.jpg
    let app_dir = cache.join(app_id);
    if app_dir.is_dir() {
        let mut files = Vec::new();
        collect_files(&app_dir, 2, &mut files);
        let find = |prefix: &str| {
            files
                .iter()
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_ascii_lowercase().starts_with(prefix))
                        .unwrap_or(false)
                })
                // Prefer the high-resolution variant.
                .max_by_key(|p| p.to_string_lossy().contains("_2x"))
                .cloned()
        };
        art.cover = art.cover.or_else(|| find("library_600x900"));
        art.hero = art.hero.or_else(|| find("library_hero"));
        art.logo = art.logo.or_else(|| find("logo"));
    }
    art
}

fn collect_files(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                collect_files(&p, depth - 1, out);
            }
        } else {
            out.push(p);
        }
    }
}

// ----- Installed DLCs ------------------------------------------------------------

/// DLC app IDs that are installed, per game (`InstalledDepots > … > dlcappid`
/// in the app manifests of all libraries).
pub fn installed_dlcs(libraries: &[PathBuf]) -> std::collections::HashMap<String, Vec<String>> {
    let mut out: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    for lib in libraries {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            let Some(doc) = vdf::parse(&text) else {
                continue;
            };
            let Some(state) = doc.get("AppState") else {
                continue;
            };
            let Some(app) = state.str("appid") else {
                continue;
            };
            let Some(depots) = state.get("InstalledDepots") else {
                continue;
            };
            for (_, d) in depots.entries() {
                if let Some(dlc) = d
                    .str("dlcappid")
                    .filter(|x| x.chars().all(|c| c.is_ascii_digit()))
                {
                    let list = out.entry(app.to_string()).or_default();
                    if !list.iter().any(|x| x == dlc) {
                        list.push(dlc.to_string());
                    }
                }
            }
        }
    }
    out
}

// ----- Local library images ------------------------------------------------------

/// File name prefixes Steam uses in `appcache/librarycache` per artwork kind.
fn cache_names(kind: &str) -> &'static [&'static str] {
    match kind {
        "cover" => &[
            "library_600x900_2x",
            "library_capsule_2x",
            "library_600x900",
            "library_capsule",
        ],
        "background" => &["library_hero_2x", "library_hero"],
        "logo" => &["logo_2x", "logo", "library_logo"],
        "banner" => &["header_2x", "header", "library_header"],
        _ => &[],
    }
}

fn is_image_name(name: &str, stem: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["jpg", "jpeg", "png", "webp"]
        .iter()
        .any(|ext| lower == format!("{stem}.{ext}"))
}

/// Finds an image the Steam client already downloaded for its library view.
/// Supports the old flat layout (`<appid>_library_600x900.jpg`) and the newer one
/// (`<appid>/library_600x900.jpg` or `<appid>/<hash>/library_capsule.jpg`).
pub fn local_artwork(steam_root: &Path, app_id: &str, kind: &str) -> Option<PathBuf> {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let cache = steam_root.join("appcache").join("librarycache");
    let dir = cache.join(app_id);
    let mut sub_dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    sub_dirs.sort();
    for stem in cache_names(kind) {
        for ext in ["jpg", "png", "webp"] {
            let flat = cache.join(format!("{app_id}_{stem}.{ext}"));
            if flat.is_file() {
                return Some(flat);
            }
        }
        for d in std::iter::once(&dir).chain(sub_dirs.iter()) {
            if let Ok(rd) = std::fs::read_dir(d) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if is_image_name(&name, stem) && e.path().is_file() {
                        return Some(e.path());
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn manifest(id: &str, name: &str, dir: &str, flags: u32) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{dir}\"\n\t\"SizeOnDisk\"\t\t\"1073741824\"\n}}\n"
        )
    }

    /// Builds a fake Steam setup: root library + second library + extra library.
    pub fn fake_steam() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Steam");
        let lib2 = tmp.path().join("SteamLibrary");
        for (lib, id, name, dir, flags) in [
            (
                &root,
                "359550",
                "Tom Clancy's Rainbow Six Siege",
                "Tom Clancy's Rainbow Six Siege",
                4,
            ),
            (
                &root,
                "228980",
                "Steamworks Common Redistributables",
                "Steamworks Shared",
                4,
            ),
            (&lib2, "1091500", "Cyberpunk 2077", "Cyberpunk 2077", 4),
            (
                &lib2,
                "271590",
                "Grand Theft Auto V Legacy",
                "Grand Theft Auto V",
                1030,
            ), // installed, update pending
            (
                &lib2,
                "1174180",
                "Red Dead Redemption 2",
                "Red Dead Redemption 2",
                2,
            ), // still downloading
        ] {
            let steamapps = lib.join("steamapps");
            std::fs::create_dir_all(steamapps.join("common").join(dir)).unwrap();
            std::fs::write(
                steamapps.join(format!("appmanifest_{id}.acf")),
                manifest(id, name, dir, flags),
            )
            .unwrap();
        }
        std::fs::write(
            root.join("steamapps").join("appmanifest_999.acf"),
            "garbage {",
        )
        .unwrap();
        let lib2_escaped = lib2.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(
            root.join("steamapps").join("libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{lib2_escaped}\"\n\t}}\n}}\n", root.to_string_lossy().replace('\\', "\\\\")),
        )
        .unwrap();
        // cached artwork (old + new layout)
        let cache = root.join("appcache").join("librarycache");
        std::fs::create_dir_all(cache.join("1091500").join("abc123")).unwrap();
        std::fs::write(
            cache.join("359550_library_600x900.jpg"),
            [0xFF, 0xD8, 0xFF, 0xE0],
        )
        .unwrap();
        std::fs::write(
            cache.join("359550_library_hero.jpg"),
            [0xFF, 0xD8, 0xFF, 0xE0],
        )
        .unwrap();
        std::fs::write(
            cache
                .join("1091500")
                .join("abc123")
                .join("library_600x900.jpg"),
            [0xFF, 0xD8, 0xFF, 0xE0],
        )
        .unwrap();
        std::fs::write(
            cache.join("1091500").join("logo.png"),
            [0x89, b'P', b'N', b'G'],
        )
        .unwrap();
        // Steam account, local playtime, appinfo names, screenshots
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(
            root.join("config").join("loginusers.vdf"),
            "\"users\"\n{\n\t\"76561198000000001\"\n\t{\n\t\t\"AccountName\"\t\"malik\"\n\t\t\"PersonaName\"\t\"Malik\"\n\t\t\"MostRecent\"\t\"1\"\n\t}\n\t\"76561198000000002\"\n\t{\n\t\t\"PersonaName\"\t\"Zweitkonto\"\n\t\t\"MostRecent\"\t\"0\"\n\t}\n}\n",
        )
        .unwrap();
        let user_cfg = root
            .join("userdata")
            .join(ACCOUNT_ID.to_string())
            .join("config");
        std::fs::create_dir_all(&user_cfg).unwrap();
        std::fs::write(
            user_cfg.join("localconfig.vdf"),
            "\"UserLocalConfigStore\"\n{\n\"Software\"\n{\n\"Valve\"\n{\n\"Steam\"\n{\n\"apps\"\n{\n\
             \"359550\"\n{\n\"LastPlayed\"\t\"1764000000\"\n\"Playtime\"\t\"7200\"\n}\n\
             \"1174180\"\n{\n\"LastPlayed\"\t\"1700000000\"\n\"Playtime\"\t\"3000\"\n}\n\
             \"292030\"\n{\n\"Playtime\"\t\"6000\"\n}\n\
             \"431960\"\n{\n\"Playtime\"\t\"50\"\n}\n\
             \"777\"\n{\n\"Playtime\"\t\"5\"\n}\n\
             }\n}\n}\n}\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("appcache").join("appinfo.vdf"),
            super::appinfo::tests::build(
                29,
                &[
                    (1174180, "Red Dead Redemption 2", "Game"),
                    (292030, "The Witcher 3: Wild Hunt", "Game"),
                    (431960, "Wallpaper Engine", "Application"),
                ],
            ),
        )
        .unwrap();
        let shots = root
            .join("userdata")
            .join(ACCOUNT_ID.to_string())
            .join("760")
            .join("remote")
            .join("359550")
            .join("screenshots");
        std::fs::create_dir_all(&shots).unwrap();
        std::fs::write(shots.join("20261201120000_1.jpg"), [0xFF, 0xD8, 0xFF, 0xE0]).unwrap();
        (tmp, root)
    }

    pub const ACCOUNT_ID: u32 = 39_734_273;

    #[test]
    fn reads_account_playtime_and_uninstalled_games() {
        let (_tmp, root) = fake_steam();
        let users = read_users(&root);
        assert_eq!(users.len(), 2);
        assert_eq!(users[0].account_id, ACCOUNT_ID);
        assert_eq!(users[0].persona_name, "Malik");
        assert_eq!(
            pick_user(&users, Some("76561198000000002"))
                .unwrap()
                .persona_name,
            "Zweitkonto"
        );
        assert_eq!(
            pick_user(&users, Some("nope")).unwrap().account_id,
            ACCOUNT_ID
        );

        let scan = scan(
            std::slice::from_ref(&root),
            &[],
            &AtomicBool::new(false),
            &|_| {},
        );
        assert_eq!(scan.owned_source, OwnedSource::Local);
        let names: Vec<_> = scan.owned.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Cyberpunk 2077",
                "Grand Theft Auto V Legacy",
                "Red Dead Redemption 2",
                "The Witcher 3: Wild Hunt",
                "Tom Clancy's Rainbow Six Siege"
            ],
            "applications and unknown apps are left out"
        );
        let r6 = scan.owned.iter().find(|g| g.app_id == "359550").unwrap();
        assert_eq!(
            (r6.playtime_minutes, r6.last_played),
            (Some(7200), Some(1_764_000_000))
        );
        assert_eq!(screenshot_dirs(&root, ACCOUNT_ID).len(), 1);
        assert!(!scan.appinfo_unsupported);
    }

    #[test]
    fn web_api_list_completes_the_library() {
        let (_tmp, root) = fake_steam();
        let mut scan = scan(&[root], &[], &AtomicBool::new(false), &|_| {});
        merge_web_owned(
            &mut scan,
            vec![
                OwnedGame {
                    app_id: "359550".into(),
                    name: "Tom Clancy's Rainbow Six Siege".into(),
                    playtime_minutes: Some(9000),
                    last_played: None,
                },
                OwnedGame {
                    app_id: "620".into(),
                    name: "Portal 2".into(),
                    playtime_minutes: Some(0),
                    last_played: None,
                },
                OwnedGame {
                    app_id: "228980".into(),
                    name: "Steamworks Common Redistributables".into(),
                    playtime_minutes: None,
                    last_played: None,
                },
            ],
        );
        assert_eq!(scan.owned_source, OwnedSource::WebApi);
        assert_eq!(scan.owned.len(), 6);
        let r6 = scan.owned.iter().find(|g| g.app_id == "359550").unwrap();
        assert_eq!(r6.playtime_minutes, Some(9000));
        assert_eq!(
            r6.last_played,
            Some(1_764_000_000),
            "local value kept when the API has none"
        );
    }

    #[test]
    fn scans_all_libraries_and_skips_tools_and_unfinished_installs() {
        let (_tmp, root) = fake_steam();
        let progress = std::cell::RefCell::new(Vec::new());
        let scan = scan(
            &[PathBuf::from("/nope"), root.clone()],
            &[],
            &AtomicBool::new(false),
            &|p| progress.borrow_mut().push(p),
        );
        assert_eq!(
            scan.steam_root.as_deref(),
            Some(root.to_string_lossy().as_ref())
        );
        let names: Vec<_> = scan.games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Cyberpunk 2077",
                "Grand Theft Auto V Legacy",
                "Tom Clancy's Rainbow Six Siege"
            ]
        );
        assert_eq!(scan.libraries.len(), 2);
        assert!(scan.libraries.iter().all(|l| l.accessible));
        assert_eq!(scan.unreadable_manifests, 1);
        assert_eq!(scan.games[0].size_bytes, Some(1_073_741_824));
        assert_eq!(progress.borrow().len(), 2);
        assert!(!scan.cancelled);
    }

    #[test]
    fn extra_libraries_dedupe_and_missing_folders_are_reported() {
        let (tmp, root) = fake_steam();
        let lib2 = tmp.path().join("SteamLibrary").join("steamapps");
        let missing = tmp.path().join("Gone");
        let scan = scan(
            &[root],
            &[
                lib2.to_string_lossy().into_owned(),
                missing.to_string_lossy().into_owned(),
            ],
            &AtomicBool::new(false),
            &|_| {},
        );
        assert_eq!(
            scan.libraries.len(),
            3,
            "steamapps path is mapped to its library and de-duplicated"
        );
        assert!(!scan.libraries[2].accessible);
        assert_eq!(scan.games.len(), 3);
    }

    #[test]
    fn scan_can_be_cancelled() {
        let (_tmp, root) = fake_steam();
        let cancel = AtomicBool::new(true);
        let scan = scan(&[root], &[], &cancel, &|_| {});
        assert!(scan.cancelled);
        assert!(scan.games.is_empty());
    }

    #[test]
    fn no_steam_installed() {
        let scan = scan(
            &[PathBuf::from("/definitely/not/here")],
            &[],
            &AtomicBool::new(false),
            &|_| {},
        );
        assert_eq!(scan.steam_root, None);
        assert!(scan.games.is_empty());
    }

    #[test]
    fn finds_cached_artwork_in_both_layouts() {
        let (_tmp, root) = fake_steam();
        let r6 = cached_artwork(&root, "359550");
        assert!(r6.cover.is_some() && r6.hero.is_some() && r6.logo.is_none());
        let cp = cached_artwork(&root, "1091500");
        assert!(cp.cover.unwrap().ends_with("abc123/library_600x900.jpg"));
        assert!(cp.logo.is_some());
        assert_eq!(cached_artwork(&root, "1"), CachedArtwork::default());
    }

    #[test]
    fn filters_non_games() {
        assert!(!is_game("228980", "Steamworks Common Redistributables"));
        assert!(!is_game("1", "Proton 9.0"));
        assert!(is_game("359550", "Tom Clancy's Rainbow Six Siege"));
    }

    #[test]
    fn finds_local_library_images_in_both_layouts() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("appcache").join("librarycache");
        std::fs::create_dir_all(cache.join("1174180").join("a1b2c3")).unwrap();
        std::fs::write(cache.join("292030_library_600x900.jpg"), [0xFF, 0xD8, 0xFF]).unwrap();
        std::fs::write(
            cache
                .join("1174180")
                .join("a1b2c3")
                .join("library_capsule.jpg"),
            [0xFF, 0xD8, 0xFF],
        )
        .unwrap();
        std::fs::write(
            cache.join("1174180").join("library_hero.jpg"),
            [0xFF, 0xD8, 0xFF],
        )
        .unwrap();
        let root = tmp.path();
        assert!(local_artwork(root, "292030", "cover")
            .unwrap()
            .ends_with("292030_library_600x900.jpg"));
        assert!(local_artwork(root, "1174180", "cover")
            .unwrap()
            .ends_with("library_capsule.jpg"));
        assert!(local_artwork(root, "1174180", "background").is_some());
        assert_eq!(local_artwork(root, "1174180", "logo"), None);
        assert_eq!(local_artwork(root, "../x", "cover"), None);
    }
}
