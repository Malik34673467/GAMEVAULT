//! GOG adapter – installed games from the registry
//! (`HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>`). GOG games are DRM-free
//! and are started directly through their executable.

use std::path::Path;

use super::registry::{self, Hive};
use super::{clean_title, AdapterResult, DetectStatus, DetectedGame, RegEntry};

const ID: &str = "gog";

pub fn detect() -> AdapterResult {
    let entries = registry::subkeys(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\GOG.com\Games")
        .or_else(|| registry::subkeys(Hive::LocalMachine, r"SOFTWARE\GOG.com\Games"));
    match entries {
        Some(e) => from_registry(&e),
        None => AdapterResult::new(ID, DetectStatus::NotInstalled),
    }
}

pub fn from_registry(entries: &[RegEntry]) -> AdapterResult {
    let mut games = Vec::new();
    let mut skipped = 0;
    for e in entries {
        // DLCs and extras depend on a main game.
        if e.get("dependsOn").is_some() {
            continue;
        }
        let id = e.get("gameID").unwrap_or(&e.key);
        let (Some(path), Some(exe), Some(name)) = (e.get("path"), e.get("exe"), e.get("gameName"))
        else {
            skipped += 1;
            continue;
        };
        if !id.chars().all(|c| c.is_ascii_digit()) {
            skipped += 1;
            continue;
        }
        if !Path::new(path).is_dir() || !Path::new(exe).is_file() {
            continue; // uninstalled or moved
        }
        games.push(DetectedGame {
            platform_id: ID.into(),
            external_id: id.to_string(),
            title: clean_title(name).unwrap_or_else(|| id.to_string()),
            install_dir: Some(path.to_string()),
            executable: Some(exe.to_string()),
            working_dir: e
                .get("workingDir")
                .filter(|w| Path::new(w).is_dir())
                .map(str::to_string),
            launch_uri: None,
            size_bytes: None,
        });
    }
    AdapterResult::found(ID, games, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_games_and_skips_dlc_and_missing_installs() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("GOG Games").join("Witcher 3");
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let exe = dir.join("bin").join("witcher3.exe");
        std::fs::write(&exe, b"").unwrap();
        let p = |x: &Path| x.to_string_lossy().into_owned();
        let entries = vec![
            RegEntry::new(
                "1207664663",
                &[
                    ("gameID", "1207664663"),
                    ("gameName", "The Witcher 3: Wild Hunt - GOTY"),
                    ("path", &p(&dir)),
                    ("exe", &p(&exe)),
                    ("workingDir", &p(&dir.join("bin"))),
                ],
            ),
            RegEntry::new(
                "1640424747",
                &[
                    ("gameName", "Witcher 3 DLC"),
                    ("path", &p(&dir)),
                    ("exe", &p(&exe)),
                    ("dependsOn", "1207664663"),
                ],
            ),
            RegEntry::new(
                "1",
                &[
                    ("gameName", "Gone"),
                    ("path", "/nope"),
                    ("exe", "/nope/x.exe"),
                ],
            ),
            RegEntry::new("2", &[("gameName", "Broken")]),
        ];
        let r = from_registry(&entries);
        assert_eq!(r.games.len(), 1);
        assert_eq!(r.skipped, 1);
        let g = &r.games[0];
        assert_eq!(g.external_id, "1207664663");
        assert_eq!(g.executable.as_deref(), Some(p(&exe).as_str()));
        assert!(g.working_dir.is_some());
        assert_eq!(g.launch_uri, None);
    }
}
