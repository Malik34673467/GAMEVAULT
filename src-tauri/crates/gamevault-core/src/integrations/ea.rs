//! EA app adapter – EA games register in "Apps & Features" and keep their
//! content IDs in `<install>\__Installer\installerdata.xml`.
//! Games are started through the EA app.

use std::path::{Path, PathBuf};

use super::registry::{self, Hive};
use super::{clean_title, safe_id, xml_texts, AdapterResult, DetectStatus, DetectedGame, RegEntry};

const ID: &str = "ea";

fn launcher_installed() -> bool {
    registry::key(Hive::LocalMachine, r"SOFTWARE\Electronic Arts\EA Desktop").is_some()
        || registry::key(
            Hive::LocalMachine,
            r"SOFTWARE\WOW6432Node\Electronic Arts\EA Desktop",
        )
        .is_some()
        || registry::key(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\Origin").is_some()
}

pub fn detect() -> AdapterResult {
    let entries = registry::uninstall_entries();
    let result = from_uninstall(&entries);
    if result.games.is_empty() && !launcher_installed() {
        return AdapterResult::new(ID, DetectStatus::NotInstalled);
    }
    result
}

fn installer_data(dir: &Path) -> Option<PathBuf> {
    let candidates = [
        dir.join("__Installer").join("installerdata.xml"),
        dir.join("__Installer").join("InstallerData.xml"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

pub fn from_uninstall(entries: &[RegEntry]) -> AdapterResult {
    let mut games = Vec::new();
    let mut skipped = 0;
    for e in entries {
        let Some(location) = e.get("InstallLocation") else {
            continue;
        };
        let dir = PathBuf::from(location.trim_end_matches(['\\', '/']));
        let Some(xml_file) = installer_data(&dir) else {
            continue;
        };
        let Ok(xml) = std::fs::read_to_string(&xml_file) else {
            skipped += 1;
            continue;
        };
        let ids: Vec<String> = xml_texts(&xml, "contentID")
            .into_iter()
            .filter(|id| safe_id(id, &[':']))
            .take(10)
            .collect();
        let Some(first) = ids.first().cloned() else {
            skipped += 1;
            continue;
        };
        let title = e.get("DisplayName").and_then(clean_title).or_else(|| {
            xml_texts(&xml, "gameTitle")
                .first()
                .and_then(|t| clean_title(t))
        });
        let Some(title) = title else {
            skipped += 1;
            continue;
        };
        games.push(DetectedGame {
            platform_id: ID.into(),
            external_id: first,
            title,
            install_dir: Some(dir.to_string_lossy().into_owned()),
            executable: None,
            working_dir: None,
            launch_uri: Some(format!("origin2://game/launch?offerIds={}", ids.join(","))),
            size_bytes: None,
        });
    }
    AdapterResult::found(ID, games, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_content_ids_from_installer_data() {
        let tmp = tempfile::tempdir().unwrap();
        let fifa = tmp.path().join("EA FC 25");
        std::fs::create_dir_all(fifa.join("__Installer")).unwrap();
        std::fs::write(
            fifa.join("__Installer").join("installerdata.xml"),
            r#"<?xml version="1.0"?><DiPManifest><contentIDs><contentID>Origin.OFR.50.0005789</contentID><contentID>Origin.OFR.50.0005790</contentID></contentIDs><gameTitles><gameTitle locale="en_US">EA SPORTS FC™ 25</gameTitle></gameTitles></DiPManifest>"#,
        )
        .unwrap();
        let other = tmp.path().join("Some App");
        std::fs::create_dir_all(&other).unwrap();
        let broken = tmp.path().join("Broken");
        std::fs::create_dir_all(broken.join("__Installer")).unwrap();
        std::fs::write(broken.join("__Installer").join("installerdata.xml"), "<x/>").unwrap();
        let p = |x: &Path| x.to_string_lossy().into_owned();
        let entries = vec![
            RegEntry::new(
                "{GUID-1}",
                &[
                    ("DisplayName", "EA SPORTS FC™ 25"),
                    ("InstallLocation", &format!("{}\\", p(&fifa))),
                ],
            ),
            RegEntry::new(
                "Other",
                &[("DisplayName", "Some App"), ("InstallLocation", &p(&other))],
            ),
            RegEntry::new(
                "Broken",
                &[("DisplayName", "Broken"), ("InstallLocation", &p(&broken))],
            ),
            RegEntry::new("NoLoc", &[("DisplayName", "No location")]),
        ];
        let r = from_uninstall(&entries);
        assert_eq!(r.games.len(), 1);
        assert_eq!(r.skipped, 1);
        let g = &r.games[0];
        assert_eq!(g.title, "EA SPORTS FC 25");
        assert_eq!(g.external_id, "Origin.OFR.50.0005789");
        assert_eq!(
            g.launch_uri.as_deref(),
            Some("origin2://game/launch?offerIds=Origin.OFR.50.0005789,Origin.OFR.50.0005790")
        );
        crate::launchers::validate_uri(g.launch_uri.as_deref().unwrap()).unwrap();
    }
}
