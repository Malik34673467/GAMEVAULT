//! SettingsService: validated key/value settings stored as JSON.
//!
//! Only known keys are accepted, and each value is validated before it is
//! written. `get_all` merges stored values over the defaults.

use serde_json::{json, Map, Value};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};

pub const PAGES: &[&str] = &[
    "home",
    "library",
    "statistics",
    "achievements",
    "gallery",
    "mods",
    "minecraft",
    "hardware",
    "storage",
    "guardian",
    "automation",
    "downloads",
    "remote",
    "mirror",
    "backups",
    "settings",
    "game",
];

/// Cards on the Hardware page the user can show or hide.
pub const HW_WIDGETS: &[&str] = &["cpu", "gpu", "ram", "temps", "cores", "fps", "system"];

pub const HOME_WIDGETS: &[&str] = &[
    "featured",
    "overview",
    "continue",
    "roblox",
    "recentlyAdded",
    "favorites",
    "activity",
    "weekStats",
];

/// `Ctrl+Shift+G` style: modifiers joined with `+`, one key at the end.
fn is_shortcut(s: &str) -> bool {
    let parts: Vec<&str> = s.split('+').collect();
    if parts.len() < 2 {
        return false;
    }
    let (key, mods) = parts.split_last().expect("len >= 2");
    let mods_ok = mods
        .iter()
        .all(|m| matches!(*m, "Ctrl" | "Alt" | "Shift" | "Super"));
    let key_ok = (key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()))
        || (key.starts_with('F')
            && key[1..]
                .parse::<u8>()
                .map(|n| (1..=12).contains(&n))
                .unwrap_or(false));
    mods_ok && key_ok && mods.iter().any(|m| *m != "Shift")
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn string_list(v: &Value, max_items: usize, max_len: usize) -> bool {
    v.as_array()
        .map(|a| {
            a.len() <= max_items
                && a.iter().all(|e| {
                    e.as_str()
                        .map(|s| !s.trim().is_empty() && s.len() <= max_len)
                        .unwrap_or(false)
                })
        })
        .unwrap_or(false)
}

/// Colours the user may set themselves (Settings → Appearance → Colours).
pub const UI_COLOR_KEYS: &[&str] = &[
    "bg", "bg2", "sidebar", "card", "elevated", "fg", "fg2", "muted", "line", "accent2", "success",
    "warning", "danger", "info",
];

/// Fonts for the whole app (all shipped with GAMEVAULT, "system" uses the Windows font).
pub const UI_FONTS: &[&str] = &[
    "inter", "system", "rounded", "grotesk", "gaming", "scifi", "mono", "serif",
];

/// Colours of the vault logo (window, taskbar, tray, desktop shortcut).
pub const APP_ICONS: &[&str] = &[
    "violet", "blue", "cyan", "green", "gold", "orange", "red", "pink", "dark", "light",
];

/// Seasonal looks. `auto` picks by date.
pub const SEASONS: &[&str] = &["auto", "off", "winter", "newyear", "halloween"];

/// Places that can show an own picture.
pub const UI_IMAGE_SLOTS: &[&str] = &["sidebar", "topbar", "home", "dialogs"];

/// "08:30" as minutes since midnight.
pub fn clock(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let digits = |x: &str| x.len() == 2 && x.bytes().all(|b| b.is_ascii_digit());
    let ok = digits(h) && digits(m);
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (ok && h < 24 && m < 60).then_some(h * 60 + m)
}

/// Is `now` between `from` and `to`? The span may go over midnight; the same time twice means
/// the whole day.
pub fn in_span(from: u32, to: u32, now: u32) -> bool {
    if from == to {
        true
    } else if from < to {
        (from..to).contains(&now)
    } else {
        now >= from || now < to
    }
}

fn int_in(v: &Value, min: i64, max: i64) -> bool {
    v.as_i64()
        .map(|n| (min..=max).contains(&n))
        .unwrap_or(false)
}

fn one_of(v: &Value, allowed: &[&str]) -> bool {
    v.as_str().map(|s| allowed.contains(&s)).unwrap_or(false)
}

/// Returns `Ok(())` if `value` is valid for `key`.
fn validate(key: &str, value: &Value) -> CoreResult<()> {
    let ok = match key {
        "language" => one_of(value, &["de", "en"]),
        "theme" => one_of(value, &["dark", "light", "system", "amoled"]),
        "uiCorners" => one_of(value, &["sharp", "round", "pill"]),
        "uiBackground" => value.is_null() || value.as_str().is_some_and(|s| s.len() < 1024),
        "uiBackgroundDim" | "uiImageDim" => int_in(value, 0, 90),
        "uiColors" => value.as_object().is_some_and(|m| {
            m.len() <= UI_COLOR_KEYS.len()
                && m.iter().all(|(k, v)| {
                    UI_COLOR_KEYS.contains(&k.as_str())
                        && v.as_str().map(is_hex_color).unwrap_or(false)
                })
        }),
        "uiImages" => value.as_object().is_some_and(|m| {
            m.iter().all(|(k, v)| {
                UI_IMAGE_SLOTS.contains(&k.as_str()) && v.as_str().is_some_and(|s| s.len() < 1024)
            })
        }),
        "accentColor" => value.as_str().map(is_hex_color).unwrap_or(false),
        "uiFont" => one_of(value, UI_FONTS),
        "appIcon" => one_of(value, APP_ICONS),
        "season" => one_of(value, SEASONS),
        "ownTips" => string_list(value, 50, 200),
        "secretsFound" => string_list(value, 40, 40),
        "tourState" => one_of(value, &["none", "pending", "done"]),
        "lastVersion" => value.is_null() || value.as_str().is_some_and(|s| s.len() <= 20),
        "discordAppId" => {
            value.is_null()
                || value.as_str().is_some_and(|s| {
                    (17..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit())
                })
        }
        "unpackSeen" => value.is_null() || int_in(value, 0, i64::MAX),
        "remoteFrom" | "remoteTo" => value.as_str().is_some_and(|s| clock(s).is_some()),
        "introAnimation"
        | "daySky"
        | "dustyCovers"
        | "unpackGames"
        | "vaultRoom"
        | "remoteClipSync"
        | "remoteScheduleOn"
        | "launchAnimation"
        | "sessionCredits"
        | "milestones"
        | "loadingTips"
        | "shelfEnabled"
        | "notifyMods"
        | "discordEnabled"
        | "reducedMotion"
        | "sidebarCollapsed"
        | "demoMode"
        | "showPlaytimeOnCards"
        | "showStatusOnCards"
        | "showPlatformOnCards"
        | "setupCompleted"
        | "trackingEnabled"
        | "steamEnabled"
        | "autoUpdateCheck"
        | "onlineMetadata"
        | "achievementsAutoSync"
        | "mediaAutoScan"
        | "mediaSteamScreenshots"
        | "backupAuto"
        | "closeToTray"
        | "trayHintShown"
        | "startWithWindows"
        | "startMinimized"
        | "autoInstallUpdates"
        | "notifyAchievements"
        | "notifySessionEnd"
        | "notifyUpdates"
        | "notifyBackups"
        | "saveBackupAuto"
        | "hwHistory"
        | "storageAlerts"
        | "notifyGuardian"
        | "automationEnabled"
        | "minimizeOnLaunch"
        | "quietWhileGaming"
        | "notifyDownloads"
        | "remoteEnabled"
        | "remoteUsb"
        | "uiTint"
        | "uiGlass"
        | "uiBackgroundBlur"
        | "tempAlert"
        | "notifyCrash"
        | "mirrorAutoOpen" => value.is_boolean(),
        "downloadDir" => {
            value.is_null()
                || value
                    .as_str()
                    .map(|s| !s.trim().is_empty() && s.len() < 1000)
                    .unwrap_or(false)
        }
        "downloadParallel" => int_in(value, 1, 5),
        "downloadLimitKbps" => int_in(value, 0, 1_000_000),
        "remotePort" => int_in(value, 1024, 65534),
        "tempLimitC" => int_in(value, 60, 105),
        "guardianAutoScan" => one_of(value, &["off", "daily", "weekly"]),
        "startPage" => one_of(value, &["home", "last", "library"]),
        "playReminderMinutes" => value
            .as_i64()
            .map(|n| n == 0 || (30..=600).contains(&n))
            .unwrap_or(false),
        "uiScale" => int_in(value, 80, 150),
        "hwWidgets" => value
            .as_array()
            .map(|a| {
                a.len() <= HW_WIDGETS.len()
                    && a.iter().all(|e| one_of(e, HW_WIDGETS))
                    && a.iter().collect::<std::collections::HashSet<_>>().len() == a.len()
            })
            .unwrap_or(false),
        "hwIntervalSec" => int_in(value, 1, 10),
        "hwHistoryIntervalSec" => int_in(value, 5, 300),
        "hwRetentionDays" => int_in(value, 1, 90),
        "storageMinFreeGb" => int_in(value, 1, 2000),
        "storageMinFreePct" => int_in(value, 1, 50),
        "globalShortcut" => {
            value.is_null()
                || value
                    .as_str()
                    .map(|s| s.len() <= 40 && is_shortcut(s))
                    .unwrap_or(false)
        }
        "homeWidgets" => value
            .as_array()
            .map(|a| {
                a.len() <= HOME_WIDGETS.len()
                    && a.iter().all(|e| one_of(e, HOME_WIDGETS))
                    && a.iter().collect::<std::collections::HashSet<_>>().len() == a.len()
            })
            .unwrap_or(false),
        "uiDensity" => one_of(value, &["comfortable", "compact"]),
        "saveBackupKeep" => value
            .as_i64()
            .map(|n| (1..=50).contains(&n))
            .unwrap_or(false),
        "disabledPlatforms" => {
            string_list(value, 10, 20)
                && value
                    .as_array()
                    .map(|a| {
                        a.iter().all(|e| {
                            crate::integrations::SCANNABLE.contains(&e.as_str().unwrap_or(""))
                        })
                    })
                    .unwrap_or(false)
        }
        "mediaDirs" => string_list(value, 20, 500),
        "steamUserId" => {
            value.is_null()
                || value
                    .as_str()
                    .map(|s| s.len() == 17 && s.chars().all(|c| c.is_ascii_digit()))
                    .unwrap_or(false)
        }
        "backupKeep" => value
            .as_i64()
            .map(|n| (3..=60).contains(&n))
            .unwrap_or(false),
        "backupDir" => {
            value.is_null()
                || value
                    .as_str()
                    .map(|s| !s.trim().is_empty() && s.len() <= 500)
                    .unwrap_or(false)
        }
        "statsRange" => one_of(value, &["today", "7d", "30d", "90d", "12m", "all"]),
        "galleryView" => one_of(value, &["grid", "list"]),
        "processExclusions" => string_list(value, 50, 100),
        "steamExtraLibraries" => string_list(value, 20, 500),
        "libraryView" => one_of(value, &["grid", "list", "shelf", "room"]),
        "cardSize" => one_of(value, &["small", "medium", "large"]),
        "librarySort" => {
            one_of(
                &value["field"],
                &[
                    "title",
                    "lastPlayed",
                    "playtime",
                    "added",
                    "platform",
                    "installed",
                ],
            ) && one_of(&value["dir"], &["asc", "desc"])
        }
        "lastPage" => {
            one_of(&value["page"], PAGES)
                && (value
                    .get("gameId")
                    .map(|g| g.is_null() || g.is_i64())
                    .unwrap_or(true))
        }
        "profileName" => value
            .as_str()
            .map(|s| !s.trim().is_empty() && s.chars().count() <= 32)
            .unwrap_or(false),
        "searchHistory" => value
            .as_array()
            .map(|a| {
                a.len() <= 10
                    && a.iter()
                        .all(|e| e.as_str().map(|s| s.len() <= 100).unwrap_or(false))
            })
            .unwrap_or(false),
        "featuredGameId" => value.is_null() || value.is_i64(),
        _ => return Err(CoreError::validation("key", "unknown_setting")),
    };
    if ok {
        Ok(())
    } else {
        Err(CoreError::validation("value", "invalid_setting_value"))
    }
}

pub fn defaults() -> Map<String, Value> {
    let v = json!({
        "theme": "dark",
        "accentColor": "#8B6CFF",
        "reducedMotion": false,
        "sidebarCollapsed": false,
        "demoMode": false,
        "libraryView": "grid",
        "cardSize": "medium",
        "librarySort": { "field": "title", "dir": "asc" },
        "showPlaytimeOnCards": true,
        "showStatusOnCards": true,
        "showPlatformOnCards": true,
        "lastPage": { "page": "home" },
        "profileName": "Player",
        "searchHistory": [],
        "featuredGameId": null,
        "setupCompleted": false,
        "trackingEnabled": true,
        "processExclusions": [],
        "steamEnabled": true,
        "steamExtraLibraries": [],
        "autoUpdateCheck": true,
        "onlineMetadata": true,
        "disabledPlatforms": [],
        "steamUserId": null,
        "achievementsAutoSync": true,
        "mediaDirs": [],
        "mediaAutoScan": true,
        "mediaSteamScreenshots": true,
        "backupAuto": true,
        "backupKeep": 10,
        "backupDir": null,
        "statsRange": "30d",
        "galleryView": "grid"
        // "language" intentionally has no default: the UI detects the
        // Windows language on first start and stores it.
    });
    let more = json!({
        "closeToTray": true,
        "trayHintShown": false,
        "startWithWindows": false,
        "startMinimized": true,
        "autoInstallUpdates": false,
        "notifyAchievements": true,
        "notifySessionEnd": false,
        "notifyUpdates": true,
        "notifyBackups": true,
        "globalShortcut": "Ctrl+Shift+G",
        "homeWidgets": ["featured", "overview", "continue", "roblox", "recentlyAdded", "favorites", "activity"],
        "uiDensity": "comfortable",
        "saveBackupAuto": true,
        "saveBackupKeep": 10,
        "hwWidgets": ["cpu", "gpu", "ram", "temps", "cores", "fps", "system"],
        "hwIntervalSec": 1,
        "hwHistory": false,
        "hwHistoryIntervalSec": 30,
        "hwRetentionDays": 14,
        "storageAlerts": true,
        "storageMinFreeGb": 20,
        "storageMinFreePct": 10,
        "notifyGuardian": true,
        "automationEnabled": true,
        "guardianAutoScan": "weekly",
        "minimizeOnLaunch": false,
        "quietWhileGaming": false,
        "playReminderMinutes": 0,
        "uiScale": 100,
        "startPage": "last",
        "downloadDir": null,
        "downloadParallel": 2,
        "downloadLimitKbps": 0,
        "notifyDownloads": true,
        "remoteEnabled": false,
        "remoteUsb": true,
        "remotePort": 47820,
        "tempAlert": true,
        "tempLimitC": 85,
        "notifyCrash": true,
        "mirrorAutoOpen": true
    });
    // Look of the app (Settings → Appearance).
    let look = json!({
        "uiCorners": "round",
        "uiTint": false,
        "uiGlass": false,
        "uiBackground": null,
        "uiBackgroundDim": 60,
        "uiBackgroundBlur": true,
        "uiColors": {},
        "uiImages": {},
        "uiImageDim": 55,
        "uiFont": "inter",
        "appIcon": "violet",
        "season": "auto",
        "daySky": true,
        "dustyCovers": true,
        "unpackGames": true,
        "unpackSeen": null,
        "vaultRoom": true,
        "remoteClipSync": false,
        "remoteScheduleOn": false,
        "remoteFrom": "08:00",
        "remoteTo": "23:00",
        "introAnimation": true,
        "launchAnimation": true,
        "sessionCredits": true,
        "milestones": true,
        "loadingTips": true,
        "ownTips": [],
        "shelfEnabled": true,
        "secretsFound": [],
        "tourState": "none",
        "lastVersion": null,
        "notifyMods": true,
        "discordEnabled": false,
        "discordAppId": null
    });
    match (v, more, look) {
        (Value::Object(mut m), Value::Object(extra), Value::Object(look)) => {
            m.extend(extra);
            m.extend(look);
            m
        }
        _ => unreachable!(),
    }
}

pub fn get_all(db: &Database) -> CoreResult<Map<String, Value>> {
    let mut out = defaults();
    let conn = db.conn()?;
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (key, raw) = row?;
        match serde_json::from_str::<Value>(&raw) {
            // Stored values that no longer validate (e.g. after an update) fall back to defaults.
            Ok(v) if validate(&key, &v).is_ok() => {
                out.insert(key, v);
            }
            _ => log::warn!("ignoring invalid stored setting '{key}'"),
        }
    }
    Ok(out)
}

/// Would this value be accepted?
pub fn is_valid(key: &str, value: &Value) -> bool {
    validate(key, value).is_ok()
}

pub fn set(db: &Database, key: &str, value: Value) -> CoreResult<()> {
    validate(key, &value)?;
    db.conn()?.execute(
        "INSERT INTO settings(key, value, updated_at) VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        (key, serde_json::to_string(&value)?),
    )?;
    Ok(())
}

pub fn reset(db: &Database, key: &str) -> CoreResult<()> {
    db.conn()?
        .execute("DELETE FROM settings WHERE key = ?1", [key])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_is_valid() {
        for (k, v) in defaults() {
            validate(&k, &v).unwrap_or_else(|e| panic!("{k}: {e}"));
        }
        assert!(validate("disabledPlatforms", &json!(["epic", "xbox"])).is_ok());
        assert!(validate("disabledPlatforms", &json!(["manual"])).is_err());
        assert!(validate("steamUserId", &json!("123")).is_err());
        assert!(validate("backupKeep", &json!(2)).is_err());
    }

    #[test]
    fn returns_defaults_when_nothing_is_stored() {
        let db = Database::open_in_memory().unwrap();
        let all = get_all(&db).unwrap();
        assert_eq!(all["theme"], "dark");
        assert_eq!(all["accentColor"], "#8B6CFF");
        assert!(all.get("language").is_none());
    }

    #[test]
    fn persists_valid_values() {
        let db = Database::open_in_memory().unwrap();
        set(&db, "language", json!("en")).unwrap();
        set(&db, "sidebarCollapsed", json!(true)).unwrap();
        set(&db, "lastPage", json!({"page": "game", "gameId": 4})).unwrap();
        set(&db, "language", json!("de")).unwrap();
        let all = get_all(&db).unwrap();
        assert_eq!(all["language"], "de");
        assert_eq!(all["sidebarCollapsed"], true);
        assert_eq!(all["lastPage"]["gameId"], 4);
    }

    #[test]
    fn rejects_unknown_keys_and_invalid_values() {
        let db = Database::open_in_memory().unwrap();
        assert!(set(&db, "hackerMode", json!(true)).is_err());
        assert!(set(&db, "language", json!("fr")).is_err());
        assert!(set(&db, "accentColor", json!("purple")).is_err());
        assert!(set(&db, "accentColor", json!("#12345G")).is_err());
        // Own colours and pictures: only known keys, only hex colours.
        set(
            &db,
            "uiColors",
            json!({ "fg": "#FFEEDD", "card": "#101010" }),
        )
        .unwrap();
        assert!(set(&db, "uiColors", json!({ "fg": "red" })).is_err());
        assert!(set(&db, "uiColors", json!({ "script": "#000000" })).is_err());
        set(
            &db,
            "uiImages",
            json!({ "sidebar": "C:\\x\\ui-sidebar-1.png" }),
        )
        .unwrap();
        assert!(set(&db, "uiImages", json!({ "everywhere": "x.png" })).is_err());
        assert!(set(&db, "theme", json!("amoled")).is_ok());
        assert!(set(&db, "discordAppId", json!("1234567890123456789")).is_ok());
        assert!(
            set(&db, "discordAppId", json!("ghp_secret")).is_err(),
            "only the public number"
        );
        assert!(set(&db, "uiFont", json!("url(evil)")).is_err());
        assert!(set(&db, "libraryView", json!("shelf")).is_ok());
        assert!(set(&db, "libraryView", json!("room")).is_ok());
        assert!(set(&db, "remoteFrom", json!("07:30")).is_ok());
        for bad in ["7:30", "24:00", "07:60", "x", "+7:30"] {
            assert!(set(&db, "remoteTo", json!(bad)).is_err(), "{bad}");
        }
        assert!(set(&db, "lastPage", json!({"page": "nowhere"})).is_err());
        assert!(set(&db, "profileName", json!("   ")).is_err());
        assert!(set(&db, "profileName", json!("x".repeat(33))).is_err());
        assert!(set(&db, "searchHistory", json!(vec!["a"; 11])).is_err());
        assert!(set(&db, "processExclusions", json!(["obs64.exe"])).is_ok());
        assert!(set(&db, "processExclusions", json!([""])).is_err());
        assert!(set(&db, "steamExtraLibraries", json!(["E:\\SteamLibrary"])).is_ok());
        assert!(set(&db, "trackingEnabled", json!("yes")).is_err());
    }

    #[test]
    fn invalid_stored_values_fall_back_to_default() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute(
                "INSERT INTO settings(key, value) VALUES ('theme', '\"neon\"')",
                [],
            )
            .unwrap();
        assert_eq!(get_all(&db).unwrap()["theme"], "dark");
    }

    #[test]
    fn reset_restores_default() {
        let db = Database::open_in_memory().unwrap();
        set(&db, "theme", json!("light")).unwrap();
        reset(&db, "theme").unwrap();
        assert_eq!(get_all(&db).unwrap()["theme"], "dark");
    }

    #[test]
    fn shortcuts_and_home_widgets_are_validated() {
        assert!(is_shortcut("Ctrl+Shift+G"));
        assert!(is_shortcut("Alt+F5"));
        assert!(!is_shortcut("Shift+G"), "needs a real modifier");
        assert!(!is_shortcut("G"));
        assert!(!is_shortcut("Ctrl+Space+X"));
        assert!(validate("homeWidgets", &json!(["overview", "featured"])).is_ok());
        assert!(validate("homeWidgets", &json!(["overview", "overview"])).is_err());
        assert!(validate("homeWidgets", &json!(["ads"])).is_err());
    }

    #[test]
    fn spans_may_cross_midnight() {
        let at = |s: &str| clock(s).unwrap();
        assert!(in_span(at("08:00"), at("23:00"), at("08:00")));
        assert!(!in_span(at("08:00"), at("23:00"), at("23:00")));
        assert!(in_span(at("22:00"), at("06:00"), at("01:15")));
        assert!(!in_span(at("22:00"), at("06:00"), at("12:00")));
        assert!(in_span(at("10:00"), at("10:00"), at("03:00")));
    }
}
