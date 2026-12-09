//! Launcher links (URI schemes) and lightweight Steam detection.
//!
//! Only documented launcher schemes are accepted – never arbitrary commands.
//! Steam detection is read-only: it reads the `appmanifest_*.acf` files next
//! to the game folder to find the App ID that belongs to an executable.

use std::path::{Component, Path};

use crate::error::{CoreError, CoreResult};

/// Documented launcher URI schemes GAMEVAULT may open.
const ALLOWED_SCHEMES: &[&str] = &[
    "steam://",
    "com.epicgames.launcher://",
    "uplay://",
    "origin://",
    "origin2://",
    "link2ea://",
    "goggalaxy://",
    "battlenet://",
    "roblox://",
];

const MAX_URI: usize = 300;

/// Validates a launcher link and returns it trimmed.
pub fn validate_uri(uri: &str) -> CoreResult<String> {
    let u = uri.trim();
    if u.is_empty() {
        return Err(CoreError::validation("launchUri", "empty"));
    }
    if u.len() > MAX_URI {
        return Err(CoreError::validation("launchUri", "too_long"));
    }
    // Microsoft Store / Xbox games: strictly `shell:AppsFolder\<family>!<app>`.
    if crate::integrations::xbox::is_store_uri(u) {
        return Ok(u.to_string());
    }
    let lower = u.to_ascii_lowercase();
    if !ALLOWED_SCHEMES.iter().any(|s| lower.starts_with(s)) {
        return Err(CoreError::validation("launchUri", "unsupported_uri"));
    }
    // No whitespace, quotes or control characters: the link is passed as one argument.
    if u.chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\'' || c == '`')
    {
        return Err(CoreError::validation("launchUri", "unsupported_uri"));
    }
    Ok(u.to_string())
}

/// Steam game found for an executable.
#[derive(Debug, Clone, PartialEq)]
pub struct SteamApp {
    pub app_id: String,
    pub name: Option<String>,
}

impl SteamApp {
    pub fn launch_uri(&self) -> String {
        format!("steam://rungameid/{}", self.app_id)
    }
}

/// Reads a `"key"   "value"` pair from a Valve KeyValues (ACF) text.
fn acf_value(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key.to_ascii_lowercase());
    for line in text.lines() {
        let line = line.trim();
        if !line.to_ascii_lowercase().starts_with(&needle) {
            continue;
        }
        let rest = line[needle.len()..].trim();
        if let Some(stripped) = rest.strip_prefix('"') {
            if let Some(end) = stripped.find('"') {
                return Some(stripped[..end].to_string());
            }
        }
    }
    None
}

/// If `exe` lies in `<library>/steamapps/common/<installdir>/…`, find the
/// matching `appmanifest_<id>.acf` and return the Steam App ID.
pub fn find_steam_app(exe: &Path) -> Option<SteamApp> {
    let comps: Vec<String> = exe
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    // Locate ".../steamapps/common/<installdir>"
    let idx = comps.windows(2).position(|w| {
        w[0].eq_ignore_ascii_case("steamapps") && w[1].eq_ignore_ascii_case("common")
    })?;
    let install_dir = comps.get(idx + 2)?;

    // Rebuild the path up to "steamapps" from the original path (keeps the drive prefix).
    let mut steamapps = exe.to_path_buf();
    loop {
        let name = steamapps.file_name()?.to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case("steamapps") {
            break;
        }
        if !steamapps.pop() {
            return None;
        }
    }

    let entries = std::fs::read_dir(&steamapps).ok()?;
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !(file_name.starts_with("appmanifest_") && file_name.ends_with(".acf")) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let matches = acf_value(&text, "installdir")
            .map(|d| d.eq_ignore_ascii_case(install_dir))
            .unwrap_or(false);
        if matches {
            let app_id = acf_value(&text, "appid")?;
            if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            return Some(SteamApp {
                app_id,
                name: acf_value(&text, "name"),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_documented_launcher_links() {
        assert_eq!(
            validate_uri(" steam://rungameid/359550 ").unwrap(),
            "steam://rungameid/359550"
        );
        assert!(
            validate_uri("com.epicgames.launcher://apps/Fortnite?action=launch&silent=true")
                .is_ok()
        );
        assert!(validate_uri("uplay://launch/635/0").is_ok());
        for bad in [
            "",
            "https://example.com",
            "file:///C:/x.exe",
            "cmd://x",
            "steam://run x",
            "steam://\"&calc",
        ] {
            assert!(validate_uri(bad).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn finds_steam_app_id_from_manifest() {
        let lib = tempfile::tempdir().unwrap();
        let steamapps = lib.path().join("steamapps");
        let game = steamapps
            .join("common")
            .join("Tom Clancy's Rainbow Six Siege");
        std::fs::create_dir_all(&game).unwrap();
        let exe = game.join("RainbowSix.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(
            steamapps.join("appmanifest_359550.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"359550\"\n\t\"name\"\t\t\"Tom Clancy's Rainbow Six Siege\"\n\t\"installdir\"\t\t\"Tom Clancy's Rainbow Six Siege\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            steamapps.join("appmanifest_1.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"1\"\n\t\"installdir\"\t\t\"Other\"\n}\n",
        )
        .unwrap();

        let app = find_steam_app(&exe).unwrap();
        assert_eq!(app.app_id, "359550");
        assert_eq!(app.name.as_deref(), Some("Tom Clancy's Rainbow Six Siege"));
        assert_eq!(app.launch_uri(), "steam://rungameid/359550");

        // Nested executables (e.g. bin\win64\game.exe) work too.
        let nested = game.join("bin").join("win64");
        std::fs::create_dir_all(&nested).unwrap();
        assert_eq!(
            find_steam_app(&nested.join("x.exe")).unwrap().app_id,
            "359550"
        );

        // Outside a Steam library -> nothing.
        assert!(find_steam_app(&lib.path().join("Games").join("x.exe")).is_none());
    }
}
