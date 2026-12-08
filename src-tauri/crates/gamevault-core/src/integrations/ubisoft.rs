//! Ubisoft Connect adapter – installed games from
//! `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>`, names from
//! "Apps & Features". Games are started through Ubisoft Connect.

use std::path::Path;

use super::registry::{self, Hive};
use super::{clean_title, AdapterResult, DetectStatus, DetectedGame, RegEntry};

const ID: &str = "ubisoft";

pub fn detect() -> AdapterResult {
    let installs = registry::subkeys(
        Hive::LocalMachine,
        r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
    )
    .or_else(|| registry::subkeys(Hive::LocalMachine, r"SOFTWARE\Ubisoft\Launcher\Installs"));
    match installs {
        Some(i) => from_registry(&i, &registry::uninstall_entries()),
        None => AdapterResult::new(ID, DetectStatus::NotInstalled),
    }
}

pub fn from_registry(installs: &[RegEntry], uninstall: &[RegEntry]) -> AdapterResult {
    let mut games = Vec::new();
    let mut skipped = 0;
    for e in installs {
        let id = e.key.trim();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            skipped += 1;
            continue;
        }
        let Some(dir) = e.get("InstallDir") else {
            skipped += 1;
            continue;
        };
        let dir = dir.replace('/', "\\");
        let dir = dir.trim_end_matches('\\').to_string();
        let fs_dir = if cfg!(windows) {
            dir.clone()
        } else {
            dir.replace('\\', "/")
        };
        if !Path::new(&fs_dir).is_dir() {
            continue;
        }
        let from_uninstall = uninstall
            .iter()
            .find(|u| u.key.eq_ignore_ascii_case(&format!("Uplay Install {id}")))
            .and_then(|u| u.get("DisplayName"))
            .and_then(clean_title);
        let from_folder = Path::new(&fs_dir)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .and_then(|n| clean_title(&n));
        let Some(title) = from_uninstall.or(from_folder) else {
            skipped += 1;
            continue;
        };
        games.push(DetectedGame {
            platform_id: ID.into(),
            external_id: id.to_string(),
            title,
            install_dir: Some(fs_dir),
            executable: None,
            working_dir: None,
            launch_uri: Some(format!("uplay://launch/{id}/0")),
            size_bytes: None,
        });
    }
    AdapterResult::found(ID, games, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_installs_with_names_from_apps_and_features() {
        let tmp = tempfile::tempdir().unwrap();
        let ac = tmp.path().join("Assassin's Creed Valhalla");
        let fc = tmp.path().join("Far Cry 6");
        std::fs::create_dir_all(&ac).unwrap();
        std::fs::create_dir_all(&fc).unwrap();
        let with_slash = |p: &Path| format!("{}/", p.to_string_lossy());
        let installs = vec![
            RegEntry::new("13504", &[("InstallDir", &with_slash(&ac))]),
            RegEntry::new("5266", &[("InstallDir", &with_slash(&fc))]),
            RegEntry::new("999", &[("InstallDir", "/not/here/")]),
            RegEntry::new("abc", &[("InstallDir", "/x")]),
        ];
        let uninstall = vec![RegEntry::new(
            "Uplay Install 13504",
            &[("DisplayName", "Assassin's Creed® Valhalla")],
        )];
        let r = from_registry(&installs, &uninstall);
        assert_eq!(r.skipped, 1);
        let titles: Vec<_> = r.games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, vec!["Assassin's Creed Valhalla", "Far Cry 6"]);
        assert_eq!(
            r.games[0].launch_uri.as_deref(),
            Some("uplay://launch/13504/0")
        );
        crate::launchers::validate_uri("uplay://launch/13504/0").unwrap();
    }
}
