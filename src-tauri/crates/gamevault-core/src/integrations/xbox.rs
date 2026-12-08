//! Xbox app / Microsoft Store adapter – PC Game Pass and Store games installed
//! into `XboxGames` folders (listed in `<drive>:\.GamingRoot`). Each game has a
//! `MicrosoftGame.config`. Games are started through Windows
//! (`shell:AppsFolder\<PackageFamilyName>!<AppId>`), respecting app packaging.

use std::path::PathBuf;

use sha2::{Digest, Sha256};

use super::{clean_title, safe_id, xml_attr, xml_texts, AdapterResult, DetectStatus, DetectedGame};

const ID: &str = "xbox";

/// Folders that hold Xbox games on all drives.
pub fn gaming_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !cfg!(windows) {
        return out;
    }
    for letter in b'C'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", letter as char));
        if let Ok(bytes) = std::fs::read(drive.join(".GamingRoot")) {
            for folder in parse_gaming_root(&bytes) {
                let p = drive.join(folder.trim_start_matches('\\'));
                if p.is_dir() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        let default = drive.join("XboxGames");
        if default.is_dir() && !out.contains(&default) {
            out.push(default);
        }
    }
    out
}

pub fn detect() -> AdapterResult {
    let roots = gaming_roots();
    if roots.is_empty() {
        return AdapterResult::new(ID, DetectStatus::NotInstalled);
    }
    scan_roots(&roots)
}

/// `.GamingRoot`: "RGBX", entry count, then UTF-16 folder names.
pub fn parse_gaming_root(bytes: &[u8]) -> Vec<String> {
    if bytes.len() < 8 || &bytes[0..4] != b"RGBX" {
        return Vec::new();
    }
    let units: Vec<u16> = bytes[8..]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    units
        .split(|u| *u == 0)
        .filter(|s| !s.is_empty())
        .filter_map(|s| String::from_utf16(s).ok())
        .collect()
}

/// Publisher ID of a package family name (13 characters, Crockford base32 of SHA-256).
pub fn publisher_id(publisher: &str) -> String {
    const ALPHABET: &[u8] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let utf16: Vec<u8> = publisher
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    let hash = Sha256::digest(&utf16);
    let mut bits: u128 = 0;
    for b in &hash[..8] {
        bits = (bits << 8) | *b as u128;
    }
    bits <<= 1; // 64 bits + 1 padding bit = 65 bits = 13 × 5
    (0..13)
        .rev()
        .map(|i| ALPHABET[((bits >> (i * 5)) & 0x1f) as usize] as char)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameConfig {
    pub name: String,
    pub publisher: String,
    pub title: Option<String>,
    pub app_id: String,
    pub executable: Option<String>,
}

pub fn parse_config(xml: &str) -> Option<GameConfig> {
    let name = xml_attr(xml, "Identity", "Name")?;
    let publisher = xml_attr(xml, "Identity", "Publisher")?;
    let app_id = xml_attr(xml, "Executable", "Id").unwrap_or_else(|| "Game".into());
    let title = xml_attr(xml, "ShellVisuals", "DefaultDisplayName")
        .filter(|t| !t.starts_with("ms-resource:"))
        .or_else(|| xml_texts(xml, "DefaultDisplayName").into_iter().next())
        .and_then(|t| clean_title(&t));
    Some(GameConfig {
        name,
        publisher,
        title,
        app_id,
        executable: xml_attr(xml, "Executable", "Name"),
    })
}

pub fn scan_roots(roots: &[PathBuf]) -> AdapterResult {
    let mut games = Vec::new();
    let mut skipped = 0;
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for e in entries.flatten() {
            let content = e.path().join("Content");
            let config = content.join("MicrosoftGame.config");
            if !config.is_file() {
                continue;
            }
            let parsed = std::fs::read(&config)
                .ok()
                .map(|b| decode(&b))
                .and_then(|xml| parse_config(&xml));
            let Some(cfg) = parsed else {
                skipped += 1;
                continue;
            };
            if !safe_id(&cfg.name, &[]) || !safe_id(&cfg.app_id, &[]) {
                skipped += 1;
                continue;
            }
            let family = format!("{}_{}", cfg.name, publisher_id(&cfg.publisher));
            let folder = e.file_name().to_string_lossy().into_owned();
            games.push(DetectedGame {
                platform_id: ID.into(),
                external_id: family.clone(),
                title: cfg
                    .title
                    .or_else(|| clean_title(&folder))
                    .unwrap_or(family.clone()),
                install_dir: Some(content.to_string_lossy().into_owned()),
                executable: None,
                working_dir: None,
                launch_uri: Some(format!("shell:AppsFolder\\{family}!{}", cfg.app_id)),
                size_bytes: None,
            });
        }
    }
    AdapterResult::found(ID, games, skipped)
}

/// Config files are UTF-8 or UTF-16 (with BOM).
fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)).into_owned()
}

pub fn is_store_uri(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("shell:AppsFolder\\") else {
        return false;
    };
    let Some((family, app)) = rest.split_once('!') else {
        return false;
    };
    safe_id(family, &[]) && safe_id(app, &[]) && family.contains('_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publisher_hash_matches_windows() {
        assert_eq!(
            publisher_id(
                "CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US"
            ),
            "8wekyb3d8bbwe"
        );
    }

    #[test]
    fn reads_gaming_root_file() {
        let mut bytes = b"RGBX".to_vec();
        bytes.extend(1u32.to_le_bytes());
        for u in "\\XboxGames".encode_utf16() {
            bytes.extend(u.to_le_bytes());
        }
        bytes.extend([0, 0]);
        assert_eq!(parse_gaming_root(&bytes), vec!["\\XboxGames"]);
        assert!(parse_gaming_root(b"nope").is_empty());
    }

    #[test]
    fn scans_game_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("XboxGames");
        let fh5 = root.join("Forza Horizon 5").join("Content");
        std::fs::create_dir_all(&fh5).unwrap();
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Game configVersion="1">
  <Identity Name="Microsoft.624F8B84B80" Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US" Version="3.0.0.0"/>
  <ExecutableList><Executable Name="ForzaHorizon5.exe" Id="Game" TargetDeviceFamily="PC"/></ExecutableList>
  <ShellVisuals DefaultDisplayName="Forza Horizon 5" PublisherDisplayName="Xbox Game Studios"/>
</Game>"#;
        // UTF-16 with BOM, as many games ship it
        let mut utf16 = vec![0xFF, 0xFE];
        for u in xml.encode_utf16() {
            utf16.extend(u.to_le_bytes());
        }
        std::fs::write(fh5.join("MicrosoftGame.config"), utf16).unwrap();
        let res = root.join("Resource Name").join("Content");
        std::fs::create_dir_all(&res).unwrap();
        std::fs::write(
            res.join("MicrosoftGame.config"),
            r#"<Game><Identity Name="Pub.Game" Publisher="CN=Pub"/><ShellVisuals DefaultDisplayName="ms-resource:Title"/></Game>"#,
        )
        .unwrap();
        let bad = root.join("Bad").join("Content");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("MicrosoftGame.config"), "<Game/>").unwrap();

        let r = scan_roots(&[root]);
        assert_eq!(r.skipped, 1);
        assert_eq!(r.games.len(), 2);
        let fh = r
            .games
            .iter()
            .find(|g| g.title == "Forza Horizon 5")
            .unwrap();
        assert_eq!(fh.external_id, "Microsoft.624F8B84B80_8wekyb3d8bbwe");
        assert_eq!(
            fh.launch_uri.as_deref(),
            Some("shell:AppsFolder\\Microsoft.624F8B84B80_8wekyb3d8bbwe!Game")
        );
        assert!(
            r.games.iter().any(|g| g.title == "Resource Name"),
            "folder name as fallback title"
        );
        for g in &r.games {
            crate::launchers::validate_uri(g.launch_uri.as_deref().unwrap()).unwrap();
        }
        assert!(!is_store_uri("shell:AppsFolder\\x!y&calc"));
    }
}
