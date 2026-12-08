//! Steam adapter – read-only detection of installed Steam games.
//!
//! Sources (all local, nothing is written):
//! * Steam install folder from the Windows registry (fallback: default folders)
//! * `steamapps/libraryfolders.vdf` for all library folders
//! * `steamapps/appmanifest_<id>.acf` for each installed game
//! * `appcache/librarycache` for cover, hero and logo images Steam already downloaded

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::vdf;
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

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SteamScan {
    pub steam_root: Option<String>,
    pub libraries: Vec<LibraryInfo>,
    pub games: Vec<SteamGame>,
    /// Manifests that could not be read (unknown format, access denied …).
    pub unreadable_manifests: usize,
    pub cancelled: bool,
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
    result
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
        (tmp, root)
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
}
