//! Platform adapters. Each adapter is read-only, declares what it supports and
//! reports clearly when a launcher is missing or its files changed format.

pub mod appinfo;
pub mod battlenet;
pub mod ea;
pub mod epic;
pub mod epic_catalog;
pub mod gog;
pub mod minecraft;
pub mod registry;
pub mod roblox;
pub mod steam;
pub mod steam_web;
pub mod ubisoft;
pub mod vdf;
pub mod xbox;

use std::collections::HashMap;

use serde::Serialize;

/// What a platform adapter can do – the UI never offers unsupported features.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub detection: bool,
    pub install_info: bool,
    pub launching: bool,
    pub metadata: bool,
    pub artwork: bool,
    pub achievements: bool,
    pub external_playtime: bool,
    /// Can list games that are owned but not installed.
    pub owned_games: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdapterInfo {
    pub platform_id: &'static str,
    pub available: bool,
    pub capabilities: Capabilities,
}

const fn caps(launching: bool, size: bool) -> Capabilities {
    Capabilities {
        detection: true,
        install_info: size,
        launching,
        metadata: false,
        artwork: false,
        achievements: false,
        external_playtime: false,
        owned_games: false,
    }
}

/// Platforms GAMEVAULT can scan, in display order.
pub const SCANNABLE: &[&str] = &[
    "steam",
    "epic",
    "ubisoft",
    "ea",
    "gog",
    "xbox",
    "battlenet",
    "roblox",
];

pub fn adapters() -> Vec<AdapterInfo> {
    let mut out = vec![AdapterInfo {
        platform_id: "steam",
        available: true,
        capabilities: Capabilities {
            detection: true,
            install_info: true,
            launching: true,
            metadata: true,
            artwork: true,
            achievements: true,
            external_playtime: true,
            owned_games: true,
        },
    }];
    for (id, size) in [
        ("epic", true),
        ("ubisoft", false),
        ("ea", false),
        ("gog", false),
        ("xbox", false),
        ("battlenet", false),
        ("roblox", false),
    ] {
        out.push(AdapterInfo {
            platform_id: id,
            available: true,
            capabilities: caps(true, size),
        });
    }
    out
}

/// An installed game found by a (non-Steam) adapter.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedGame {
    pub platform_id: String,
    /// Stable ID on the platform (Epic AppName, GOG game ID, Ubisoft ID …).
    pub external_id: String,
    pub title: String,
    pub install_dir: Option<String>,
    /// Set for platforms whose games are started directly (GOG).
    pub executable: Option<String>,
    pub working_dir: Option<String>,
    /// Launcher link used to start the game.
    pub launch_uri: Option<String>,
    pub size_bytes: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DetectStatus {
    /// Launcher data was read (may contain 0 games).
    Found,
    /// The launcher does not seem to be installed.
    NotInstalled,
    /// Launcher files exist but have a format GAMEVAULT does not understand.
    Unsupported,
    /// Reading failed (e.g. access denied).
    Error,
    /// Turned off by the user.
    Disabled,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdapterResult {
    pub platform_id: String,
    pub status: DetectStatus,
    pub games: Vec<DetectedGame>,
    /// Entries that could not be read (unknown format …).
    pub skipped: usize,
}

impl AdapterResult {
    pub fn new(platform_id: &str, status: DetectStatus) -> Self {
        Self {
            platform_id: platform_id.to_string(),
            status,
            games: Vec::new(),
            skipped: 0,
        }
    }

    pub fn found(platform_id: &str, mut games: Vec<DetectedGame>, skipped: usize) -> Self {
        games.sort_by_key(|g| g.title.to_lowercase());
        games.dedup_by(|a, b| a.external_id == b.external_id);
        Self {
            platform_id: platform_id.to_string(),
            status: DetectStatus::Found,
            games,
            skipped,
        }
    }
}

/// Runs the adapter of a platform on this PC.
/// Launchers and tools that register like games but are none.
pub fn is_launcher(title: &str) -> bool {
    let t = crate::integrations::steam_web::normalize_title(title);
    [
        "battle net",
        "blizzard battle net",
        "ea app",
        "origin",
        "ubisoft connect",
        "uplay",
        "epic games launcher",
        "gog galaxy",
        "steamworks common redistributables",
    ]
    .contains(&t.as_str())
}

pub fn detect(platform_id: &str) -> AdapterResult {
    let mut r = detect_raw(platform_id);
    r.games.retain(|g| !is_launcher(&g.title));
    r
}

fn detect_raw(platform_id: &str) -> AdapterResult {
    match platform_id {
        "epic" => epic::detect(),
        "ubisoft" => ubisoft::detect(),
        "ea" => ea::detect(),
        "gog" => gog::detect(),
        "xbox" => xbox::detect(),
        "battlenet" => battlenet::detect(),
        "roblox" => roblox::detect(),
        other => AdapterResult::new(other, DetectStatus::NotInstalled),
    }
}

/// A registry key with its values (read on Windows, built by hand in tests).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegEntry {
    /// Name of the key itself (last path segment).
    pub key: String,
    values: HashMap<String, String>,
}

impl RegEntry {
    pub fn new(key: &str, values: &[(&str, &str)]) -> Self {
        Self {
            key: key.to_string(),
            values: values
                .iter()
                .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
                .collect(),
        }
    }

    pub fn insert(&mut self, name: &str, value: String) {
        self.values.insert(name.to_ascii_lowercase(), value);
    }

    /// Case-insensitive, trimmed, non-empty value.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values
            .get(&name.to_ascii_lowercase())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
    }
}

/// Cleans a title from launcher data: no control characters, trademark signs or excess spaces.
pub fn clean_title(s: &str) -> Option<String> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '™' | '®' | '©'))
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = collapsed.chars().take(200).collect();
    (!t.is_empty()).then_some(t)
}

/// Only letters, digits and a few separators – used for IDs placed into launcher links.
pub fn safe_id(s: &str, extra: &[char]) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || extra.contains(&c)
        })
}

/// Value of `attr` on the first `<tag …>` element (tiny XML helper for launcher files).
pub fn xml_attr(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag}"))?;
    let rest = &xml[start..];
    let end = rest.find('>')?;
    let element = &rest[..end];
    let needle = format!("{attr}=\"");
    let pos = element
        .match_indices(&needle)
        .find(|(i, _)| {
            element[..*i]
                .chars()
                .last()
                .map(char::is_whitespace)
                .unwrap_or(false)
        })?
        .0;
    let value_start = pos + needle.len();
    let value_end = element[value_start..].find('"')? + value_start;
    Some(xml_unescape(&element[value_start..value_end]))
}

/// Text of every `<tag>…</tag>` element.
pub fn xml_texts(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        // `<tag>` or `<tag attr="…">`, not `<tagOther>`
        if !after.starts_with('>') && !after.starts_with(' ') {
            rest = after;
            continue;
        }
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let Some(end) = body.find(&close) else { break };
        let text = xml_unescape(body[..end].trim());
        if !text.is_empty() {
            out.push(text);
        }
        rest = &body[end + close.len()..];
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_helpers() {
        let xml = r#"<Game><Identity Name="A.B" Publisher="CN=X &amp; Y" PublisherName="no"/><contentIDs><contentID>OFB-1</contentID><contentID>OFB-2</contentID></contentIDs><contentIDsX>z</contentIDsX></Game>"#;
        assert_eq!(xml_attr(xml, "Identity", "Name").as_deref(), Some("A.B"));
        assert_eq!(
            xml_attr(xml, "Identity", "Publisher").as_deref(),
            Some("CN=X & Y")
        );
        assert_eq!(xml_attr(xml, "Identity", "Missing"), None);
        assert_eq!(xml_texts(xml, "contentID"), vec!["OFB-1", "OFB-2"]);
        assert!(xml_texts(xml, "nothing").is_empty());
    }

    #[test]
    fn titles_and_ids() {
        assert_eq!(
            clean_title("  Assassin's Creed®  Valhalla™ ").as_deref(),
            Some("Assassin's Creed Valhalla")
        );
        assert_eq!(clean_title(" \u{7} "), None);
        assert!(safe_id("Fortnite", &[]));
        assert!(!safe_id("a b", &[]));
        assert!(!safe_id("x\"y", &[]));
    }

    #[test]
    fn registry_entries_are_case_insensitive() {
        let e = RegEntry::new("1", &[("InstallDir", " C:/Games/X/ "), ("Empty", " ")]);
        assert_eq!(e.get("installdir"), Some("C:/Games/X/"));
        assert_eq!(e.get("empty"), None);
    }
}
