//! Epic Games adapter – reads the launcher's local install manifests
//! (`%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item`).
//! Games are started through the Epic Games Launcher.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{clean_title, safe_id, AdapterResult, DetectStatus, DetectedGame};

const ID: &str = "epic";

pub fn manifest_dir() -> Option<PathBuf> {
    let base = std::env::var_os("PROGRAMDATA")
        .map(PathBuf::from)
        .or_else(|| cfg!(windows).then(|| PathBuf::from(r"C:\ProgramData")))?;
    Some(
        base.join("Epic")
            .join("EpicGamesLauncher")
            .join("Data")
            .join("Manifests"),
    )
}

pub fn detect() -> AdapterResult {
    match manifest_dir() {
        Some(dir) if dir.is_dir() => scan_manifests(&dir),
        _ => AdapterResult::new(ID, DetectStatus::NotInstalled),
    }
}

fn launch_uri(namespace: Option<&str>, item: Option<&str>, app: &str) -> String {
    match (namespace, item) {
        (Some(ns), Some(it)) if safe_id(ns, &[]) && safe_id(it, &[]) => {
            format!("com.epicgames.launcher://apps/{ns}%3A{it}%3A{app}?action=launch&silent=true")
        }
        _ => format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"),
    }
}

/// A manifest GAMEVAULT cannot read (missing fields, unknown format).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unreadable;

/// Parses one `.item` manifest. `Err` = unreadable, `Ok(None)` = not a game / not installed.
pub fn parse_manifest(v: &Value) -> Result<Option<DetectedGame>, Unreadable> {
    let s = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let app = s("AppName").ok_or(Unreadable)?;
    let install = s("InstallLocation").ok_or(Unreadable)?;
    if !safe_id(app, &[]) {
        return Err(Unreadable);
    }
    if v.get("bIsIncompleteInstall").and_then(Value::as_bool) == Some(true) {
        return Ok(None);
    }
    // DLCs and add-ons point to their main game.
    if let Some(main) = s("MainGameAppName") {
        if !main.eq_ignore_ascii_case(app) {
            return Ok(None);
        }
    }
    if let Some(cats) = v.get("AppCategories").and_then(Value::as_array) {
        let has = |c: &str| cats.iter().any(|x| x.as_str() == Some(c));
        if !has("games") || has("plugins") || has("engines") {
            return Ok(None);
        }
    }
    if !Path::new(install).is_dir() {
        return Ok(None);
    }
    let title = s("DisplayName")
        .and_then(clean_title)
        .unwrap_or_else(|| app.to_string());
    Ok(Some(DetectedGame {
        platform_id: ID.into(),
        external_id: app.to_string(),
        title,
        install_dir: Some(install.to_string()),
        executable: None,
        working_dir: None,
        launch_uri: Some(launch_uri(s("CatalogNamespace"), s("CatalogItemId"), app)),
        size_bytes: v
            .get("InstallSize")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0),
    }))
}

pub fn scan_manifests(dir: &Path) -> AdapterResult {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return AdapterResult::new(ID, DetectStatus::Error);
    };
    let mut games = Vec::new();
    let mut skipped = 0;
    for e in entries.flatten() {
        let path = e.path();
        if !path
            .extension()
            .map(|x| x.eq_ignore_ascii_case("item"))
            .unwrap_or(false)
        {
            continue;
        }
        let parsed = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .ok_or(Unreadable)
            .and_then(|v| parse_manifest(&v));
        match parsed {
            Ok(Some(g)) => games.push(g),
            Ok(None) => {}
            Err(Unreadable) => skipped += 1,
        }
    }
    if games.is_empty() && skipped > 0 {
        log::warn!("epic: {skipped} manifests had an unknown format");
        let mut r = AdapterResult::new(ID, DetectStatus::Unsupported);
        r.skipped = skipped;
        return r;
    }
    AdapterResult::found(ID, games, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write(dir: &Path, name: &str, v: Value) {
        std::fs::write(dir.join(name), v.to_string()).unwrap();
    }

    #[test]
    fn reads_installed_games_and_skips_dlc_engines_and_broken_files() {
        let tmp = tempfile::tempdir().unwrap();
        let manifests = tmp.path().join("Manifests");
        let games = tmp.path().join("Games");
        std::fs::create_dir_all(&manifests).unwrap();
        for d in ["Fortnite", "Hades", "UE_5.3", "HadesDLC", "Half"] {
            std::fs::create_dir_all(games.join(d)).unwrap();
        }
        let loc = |d: &str| games.join(d).to_string_lossy().into_owned();
        write(
            &manifests,
            "a.item",
            json!({
                "DisplayName": "Fortnite™", "AppName": "Fortnite", "InstallLocation": loc("Fortnite"),
                "CatalogNamespace": "fn", "CatalogItemId": "4fe75bbc5a674f4f9b356b5c90567da5",
                "AppCategories": ["public", "games", "applications"], "InstallSize": 1234
            }),
        );
        write(
            &manifests,
            "b.item",
            json!({
                "DisplayName": "Hades", "AppName": "Min", "InstallLocation": loc("Hades"),
                "MainGameAppName": "Min", "AppCategories": ["games"]
            }),
        );
        write(
            &manifests,
            "c.item",
            json!({
                "DisplayName": "Unreal Engine", "AppName": "UE_5.3", "InstallLocation": loc("UE_5.3"),
                "AppCategories": ["engines"]
            }),
        );
        write(
            &manifests,
            "d.item",
            json!({
                "DisplayName": "Hades Soundtrack", "AppName": "MinDLC", "InstallLocation": loc("HadesDLC"),
                "MainGameAppName": "Min", "AppCategories": ["games"]
            }),
        );
        write(
            &manifests,
            "e.item",
            json!({
                "DisplayName": "Half installed", "AppName": "Half", "InstallLocation": loc("Half"),
                "bIsIncompleteInstall": true
            }),
        );
        write(
            &manifests,
            "f.item",
            json!({
                "DisplayName": "Uninstalled", "AppName": "Gone", "InstallLocation": loc("Gone")
            }),
        );
        std::fs::write(manifests.join("broken.item"), "{nope").unwrap();
        std::fs::write(manifests.join("readme.txt"), "x").unwrap();

        let r = scan_manifests(&manifests);
        assert_eq!(r.status, DetectStatus::Found);
        assert_eq!(r.skipped, 1);
        let titles: Vec<_> = r.games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, vec!["Fortnite", "Hades"]);
        assert_eq!(
            r.games[0].launch_uri.as_deref(),
            Some("com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true")
        );
        assert_eq!(r.games[0].size_bytes, Some(1234));
        assert_eq!(
            r.games[1].launch_uri.as_deref(),
            Some("com.epicgames.launcher://apps/Min?action=launch&silent=true")
        );
        for g in &r.games {
            crate::launchers::validate_uri(g.launch_uri.as_deref().unwrap()).unwrap();
        }
    }

    #[test]
    fn unknown_format_and_missing_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("x.item"), r#"{"Something":"else"}"#).unwrap();
        assert_eq!(scan_manifests(tmp.path()).status, DetectStatus::Unsupported);
        assert_eq!(
            scan_manifests(&tmp.path().join("missing")).status,
            DetectStatus::Error
        );
        let empty = tempfile::tempdir().unwrap();
        let r = scan_manifests(empty.path());
        assert_eq!((r.status, r.games.len()), (DetectStatus::Found, 0));
    }
}
