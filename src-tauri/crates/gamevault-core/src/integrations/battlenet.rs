//! Battle.net adapter – Blizzard games register in "Apps & Features" with an
//! uninstaller that names their product (`--uid=…`). Games are started through
//! Battle.net with the product code.

use super::registry;
use super::{clean_title, AdapterResult, DetectStatus, DetectedGame, RegEntry};

const ID: &str = "battlenet";

/// Battle.net product UID → launch code.
const PRODUCTS: &[(&str, &str)] = &[
    ("wow", "WoW"),
    ("wow_classic", "WoWC"),
    ("wow_classic_era", "WoWC"),
    ("diablo3", "D3"),
    ("osi", "OSI"),
    ("fenris", "Fen"),
    ("anbs", "ANBS"),
    ("hs_beta", "WTCG"),
    ("heroes", "Hero"),
    ("prometheus", "Pro"),
    ("s2", "S2"),
    ("s1", "S1"),
    ("w3", "W3"),
    ("viper", "VIPR"),
    ("odin", "ODIN"),
    ("lazarus", "LAZR"),
    ("zeus", "ZEUS"),
    ("fore", "FORE"),
    ("auks", "AUKS"),
    ("wlby", "WLBY"),
    ("rtro", "RTRO"),
    ("gryphon", "GRY"),
];

pub fn detect() -> AdapterResult {
    let entries = registry::uninstall_entries();
    let client = entries.iter().any(|e| {
        e.get("DisplayName")
            .map(|n| n.eq_ignore_ascii_case("Battle.net"))
            .unwrap_or(false)
    });
    let r = from_uninstall(&entries);
    if r.games.is_empty() && !client {
        return AdapterResult::new(ID, DetectStatus::NotInstalled);
    }
    r
}

fn uid_of(uninstall: &str) -> Option<String> {
    let i = uninstall.find("--uid=")?;
    let rest = &uninstall[i + 6..];
    let uid: String = rest
        .trim_start_matches('"')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    (!uid.is_empty()).then(|| uid.to_ascii_lowercase())
}

pub fn from_uninstall(entries: &[RegEntry]) -> AdapterResult {
    let mut games = Vec::new();
    for e in entries {
        let Some(uninstall) = e.get("UninstallString") else {
            continue;
        };
        if !uninstall.to_ascii_lowercase().contains("battle.net") {
            continue;
        }
        let Some(uid) = uid_of(uninstall) else {
            continue;
        };
        let Some(title) = e.get("DisplayName").and_then(clean_title) else {
            continue;
        };
        // The Battle.net app registers itself the same way – it is not a game.
        if super::is_launcher(&title) || uid.contains("battle.net") || uid == "bna" {
            continue;
        }
        let code = PRODUCTS.iter().find(|(u, _)| *u == uid).map(|(_, c)| *c);
        games.push(DetectedGame {
            platform_id: ID.into(),
            external_id: uid.clone(),
            title,
            install_dir: e.get("InstallLocation").map(str::to_string),
            executable: None,
            working_dir: None,
            // Unknown products open Battle.net itself.
            launch_uri: Some(match code {
                Some(c) => format!("battlenet://{c}"),
                None => "battlenet://".to_string(),
            }),
            size_bytes: None,
        });
    }
    AdapterResult::found(ID, games, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_products_to_launch_codes() {
        let entries = vec![
            RegEntry::new(
                "Overwatch",
                &[
                    ("DisplayName", "Overwatch"),
                    ("InstallLocation", r"C:\Program Files (x86)\Overwatch"),
                    (
                        "UninstallString",
                        r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=deDE --uid=prometheus --displayname="Overwatch""#,
                    ),
                ],
            ),
            RegEntry::new(
                "New Game",
                &[
                    ("DisplayName", "Brand New Game"),
                    (
                        "UninstallString",
                        r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --uid=newthing"#,
                    ),
                ],
            ),
            RegEntry::new(
                "Steam",
                &[
                    ("DisplayName", "Steam"),
                    ("UninstallString", r"C:\Steam\uninstall.exe"),
                ],
            ),
        ];
        let r = from_uninstall(&entries);
        assert_eq!(r.games.len(), 2);
        let ow = r
            .games
            .iter()
            .find(|g| g.external_id == "prometheus")
            .unwrap();
        assert_eq!(ow.launch_uri.as_deref(), Some("battlenet://Pro"));
        let new = r
            .games
            .iter()
            .find(|g| g.external_id == "newthing")
            .unwrap();
        assert_eq!(new.launch_uri.as_deref(), Some("battlenet://"));
        for g in &r.games {
            crate::launchers::validate_uri(g.launch_uri.as_deref().unwrap()).unwrap();
        }
    }
}
