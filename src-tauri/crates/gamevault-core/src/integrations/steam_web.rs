//! Optional online Steam data. Only used when the user allows online lookups.
//!
//! * Store (no key): names, descriptions, developers, genres, header images.
//! * Web API (user's own key): complete library with playtime, achievements.
//! * CDN (no key): cover, hero and logo images.
//!
//! The API key is passed in by the caller, never stored or logged here.

use serde::Serialize;
use serde_json::Value;

use super::steam::OwnedGame;
use crate::http::{Http, HttpError};

const MAX_JSON: u64 = 16 * 1024 * 1024;
pub const MAX_IMAGE: u64 = 12 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum WebError {
    #[error("network unavailable")]
    Network,
    #[error("rate limit reached")]
    RateLimited,
    #[error("API key rejected")]
    BadKey,
    #[error("profile or game details are private")]
    Private,
    #[error("unexpected response")]
    Unexpected,
}

impl WebError {
    pub fn reason(&self) -> &'static str {
        match self {
            WebError::Network => "network",
            WebError::RateLimited => "rate_limited",
            WebError::BadKey => "bad_key",
            WebError::Private => "private_profile",
            WebError::Unexpected => "unexpected_response",
        }
    }
}

impl From<HttpError> for WebError {
    fn from(_: HttpError) -> Self {
        WebError::Network
    }
}

pub(crate) fn get_json(http: &dyn Http, url: &str) -> Result<Value, WebError> {
    let resp = http.get(url, MAX_JSON)?;
    match resp.status {
        200 => serde_json::from_slice(&resp.body).map_err(|_| WebError::Unexpected),
        429 => Err(WebError::RateLimited),
        401 | 403 => Err(WebError::BadKey),
        _ => Err(WebError::Unexpected),
    }
}

fn valid_app_id(app_id: &str) -> bool {
    !app_id.is_empty() && app_id.len() <= 10 && app_id.chars().all(|c| c.is_ascii_digit())
}

fn valid_key(key: &str) -> bool {
    key.len() == 32 && key.chars().all(|c| c.is_ascii_hexdigit())
}

fn valid_steam_id(id: &str) -> bool {
    id.len() == 17 && id.chars().all(|c| c.is_ascii_digit())
}

pub fn check_key_format(key: &str) -> bool {
    valid_key(key.trim())
}

fn store_lang(lang: &str) -> &'static str {
    if lang == "de" {
        "german"
    } else {
        "english"
    }
}

// ----- Owned games ------------------------------------------------------------

/// The complete library of a Steam account (needs a key and public game details).
pub fn owned_games(http: &dyn Http, key: &str, steam_id: &str) -> Result<Vec<OwnedGame>, WebError> {
    if !valid_key(key) {
        return Err(WebError::BadKey);
    }
    if !valid_steam_id(steam_id) {
        return Err(WebError::Unexpected);
    }
    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={steam_id}&include_appinfo=1&include_played_free_games=1&skip_unvetted_apps=0&format=json"
    );
    parse_owned(&get_json(http, &url)?)
}

/// Owned games plus the App IDs that have Steam stats/achievements
/// (`has_community_visible_stats`).
pub fn owned_games_with_stats(
    http: &dyn Http,
    key: &str,
    steam_id: &str,
) -> Result<(Vec<OwnedGame>, std::collections::HashSet<String>), WebError> {
    if !valid_key(key) {
        return Err(WebError::BadKey);
    }
    if !valid_steam_id(steam_id) {
        return Err(WebError::Unexpected);
    }
    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={steam_id}&include_appinfo=1&include_played_free_games=1&skip_unvetted_apps=0&format=json"
    );
    let v = get_json(http, &url)?;
    Ok((parse_owned(&v)?, parse_stats_ids(&v)))
}

pub fn parse_stats_ids(v: &Value) -> std::collections::HashSet<String> {
    v.pointer("/response/games")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|g| {
                    g.get("has_community_visible_stats")
                        .and_then(Value::as_bool)
                        == Some(true)
                })
                .filter_map(|g| {
                    g.get("appid")
                        .and_then(Value::as_u64)
                        .map(|x| x.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_owned(v: &Value) -> Result<Vec<OwnedGame>, WebError> {
    let resp = v.get("response").ok_or(WebError::Unexpected)?;
    // A private profile answers with an empty object.
    let Some(games) = resp.get("games").and_then(Value::as_array) else {
        return Err(WebError::Private);
    };
    Ok(games
        .iter()
        .filter_map(|g| {
            let app_id = g.get("appid")?.as_u64()?.to_string();
            let name = clean_text(g.get("name")?.as_str()?, 200)?;
            Some(OwnedGame {
                app_id,
                name,
                playtime_minutes: g.get("playtime_forever").and_then(Value::as_i64),
                last_played: g
                    .get("rtime_last_played")
                    .and_then(Value::as_i64)
                    .filter(|t| *t > 0),
            })
        })
        .collect())
}

// ----- Store metadata ----------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StoreDetails {
    pub kind: String,
    pub name: String,
    pub description: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    /// `YYYY-MM-DD` or `YYYY` when it could be read.
    pub release_date: Option<String>,
    pub genres: Vec<String>,
    pub header_image: Option<String>,
    /// Wide store background (`background_raw`), used when there is no library hero.
    pub background_image: Option<String>,
}

/// Store page data. `Ok(None)` if the store has no page for the app.
pub fn app_details(
    http: &dyn Http,
    app_id: &str,
    lang: &str,
) -> Result<Option<StoreDetails>, WebError> {
    if !valid_app_id(app_id) {
        return Ok(None);
    }
    let url = format!(
        "https://store.steampowered.com/api/appdetails?appids={app_id}&l={}",
        store_lang(lang)
    );
    let v = get_json(http, &url)?;
    Ok(parse_details(&v, app_id))
}

/// Strips HTML/control characters and limits length.
pub fn clean_text(s: &str, max: usize) -> Option<String> {
    let mut out = String::with_capacity(s.len().min(max));
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            c if c.is_control() && c != '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    let decoded = out
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ");
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(max).collect())
}

fn parse_release_date(s: &str) -> Option<String> {
    // Store dates look like "26 Oct, 2018", "Oct 26, 2018", "26. Okt. 2018" or "Q4 2025".
    let year = s
        .split(|c: char| !c.is_ascii_digit())
        .find(|p| p.len() == 4)
        .and_then(|y| y.parse::<u32>().ok())
        .filter(|y| (1970..=2100).contains(y))?;
    Some(year.to_string())
}

pub fn parse_details(v: &Value, app_id: &str) -> Option<StoreDetails> {
    let entry = v.get(app_id)?;
    if entry.get("success").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let d = entry.get("data")?;
    let list = |key: &str| -> Option<String> {
        let names: Vec<String> = d
            .get(key)?
            .as_array()?
            .iter()
            .filter_map(|x| x.as_str().and_then(|s| clean_text(s, 100)))
            .take(3)
            .collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    let header_image = d
        .get("header_image")
        .and_then(Value::as_str)
        .filter(|u| is_steam_image_url(u))
        .map(str::to_string);
    Some(StoreDetails {
        kind: d
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase(),
        name: d
            .get("name")
            .and_then(Value::as_str)
            .and_then(|s| clean_text(s, 200))?,
        description: d
            .get("short_description")
            .and_then(Value::as_str)
            .and_then(|s| clean_text(s, 2000)),
        developer: list("developers"),
        publisher: list("publishers"),
        release_date: d
            .get("release_date")
            .and_then(|r| r.get("date"))
            .and_then(Value::as_str)
            .and_then(parse_release_date),
        genres: d
            .get("genres")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|g| {
                        g.get("description")?
                            .as_str()
                            .and_then(|s| clean_text(s, 40))
                    })
                    .take(5)
                    .collect()
            })
            .unwrap_or_default(),
        header_image,
        background_image: ["background_raw", "background"]
            .iter()
            .filter_map(|k| d.get(*k).and_then(Value::as_str))
            .find(|u| is_steam_image_url(u))
            .map(str::to_string),
    })
}

// ----- Store search (for games from other launchers) ------------------------------

/// Lower-case words without symbols: "The Witcher® 3: Wild Hunt" → "the witcher 3 wild hunt".
pub fn normalize_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            space = false;
        } else if matches!(c, '™' | '®' | '©') {
            continue;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim_end().to_string()
}

/// Percent-encoding for query values.
pub fn encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Finds the Steam App ID of a game by its exact (normalized) title.
/// Only an exact match is accepted, so a wrong picture is never chosen.
pub fn store_search(http: &dyn Http, title: &str) -> Result<Option<String>, WebError> {
    let wanted = normalize_title(title);
    if wanted.len() < 2 {
        return Ok(None);
    }
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        encode_query(title.trim())
    );
    let v = match get_json(http, &url) {
        Ok(v) => v,
        Err(WebError::Unexpected | WebError::BadKey) => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(parse_search(&v, &wanted))
}

pub fn parse_search(v: &Value, wanted: &str) -> Option<String> {
    v.get("items")?.as_array()?.iter().find_map(|item| {
        let name = item.get("name")?.as_str()?;
        if normalize_title(name) != wanted {
            return None;
        }
        let id = item.get("id")?;
        let id = id
            .as_u64()
            .map(|n| n.to_string())
            .or_else(|| id.as_str().map(str::to_string))?;
        valid_app_id(&id).then_some(id)
    })
}

// ----- Artwork -------------------------------------------------------------------

/// Only images from Valve's own CDN hosts are downloaded.
pub fn is_steam_image_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    host.ends_with(".steamstatic.com") || host == "steamcdn-a.akamaihd.net"
}

/// Candidate CDN URLs for an artwork kind, best first.
pub fn artwork_urls(app_id: &str, kind: &str) -> Vec<String> {
    if !valid_app_id(app_id) {
        return Vec::new();
    }
    let files: &[&str] = match kind {
        "cover" => &["library_600x900_2x.jpg", "library_600x900.jpg"],
        "background" => &["library_hero.jpg"],
        "logo" => &["logo.png"],
        "banner" => &["header.jpg"],
        _ => &[],
    };
    let hosts = [
        "https://shared.steamstatic.com/store_item_assets/steam/apps",
        "https://cdn.cloudflare.steamstatic.com/steam/apps",
    ];
    files
        .iter()
        .flat_map(|f| hosts.iter().map(move |h| format!("{h}/{app_id}/{f}")))
        .collect()
}

/// CDN URLs built from the asset paths Steam lists in `appinfo.vdf`
/// (these include the hash folder newer games need), then the classic names.
pub fn asset_urls(
    app_id: &str,
    assets: &crate::integrations::appinfo::AppAssets,
    kind: &str,
) -> Vec<String> {
    if !valid_app_id(app_id) {
        return Vec::new();
    }
    let mut out: Vec<String> = assets
        .for_kind(kind)
        .iter()
        .filter(|p| crate::integrations::appinfo::is_safe_asset_path(p))
        .map(|p| {
            format!("https://shared.steamstatic.com/store_item_assets/steam/apps/{app_id}/{p}")
        })
        .collect();
    for u in artwork_urls(app_id, kind) {
        if !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

/// Downloads the first candidate that exists. `Ok(None)` if none exists.
pub fn download_image(http: &dyn Http, urls: &[String]) -> Result<Option<Vec<u8>>, WebError> {
    let mut network_failed = false;
    for url in urls {
        if !is_steam_image_url(url) {
            continue;
        }
        match http.get(url, MAX_IMAGE) {
            Ok(r) if r.ok() && image_kind(&r.body).is_some() => return Ok(Some(r.body)),
            Ok(r) if r.status == 429 => return Err(WebError::RateLimited),
            Ok(_) => {}
            Err(_) => network_failed = true,
        }
    }
    if network_failed {
        Err(WebError::Network)
    } else {
        Ok(None)
    }
}

/// File extension for supported image bytes.
pub fn image_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

// ----- Achievements -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct WebAchievement {
    pub api_name: String,
    pub title: String,
    pub description: Option<String>,
    pub icon_url: Option<String>,
    pub icon_locked_url: Option<String>,
    pub hidden: bool,
    pub unlocked: bool,
    /// Unix seconds.
    pub unlocked_at: Option<i64>,
    pub rarity_percent: Option<f64>,
}

/// Achievements of one game for one player. `Ok(None)` = the game has none.
pub fn achievements(
    http: &dyn Http,
    key: &str,
    steam_id: &str,
    app_id: &str,
    lang: &str,
) -> Result<Option<Vec<WebAchievement>>, WebError> {
    if !valid_key(key) {
        return Err(WebError::BadKey);
    }
    if !valid_app_id(app_id) || !valid_steam_id(steam_id) {
        return Ok(None);
    }
    let l = if lang == "de" { "german" } else { "english" };
    let schema = get_json(
        http,
        &format!("https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={key}&appid={app_id}&l={l}"),
    );
    let schema = match schema {
        Ok(v) => v,
        // Games without stats (or removed apps) answer 400/403/500 here. The key
        // itself was checked when it was saved, so this only skips this game.
        Err(WebError::Unexpected | WebError::BadKey) => return Ok(None),
        Err(e) => return Err(e),
    };
    if schema
        .pointer("/game/availableGameStats/achievements")
        .and_then(Value::as_array)
        .map(|a| a.is_empty())
        .unwrap_or(true)
    {
        return Ok(None);
    }
    let player = match http.get(
        &format!("https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?key={key}&steamid={steam_id}&appid={app_id}"),
        MAX_JSON,
    )? {
        r if r.status == 200 => serde_json::from_slice(&r.body).map_err(|_| WebError::Unexpected)?,
        r if r.status == 429 => return Err(WebError::RateLimited),
        r if r.status == 401 => return Err(WebError::BadKey),
        // 403 = private game details; 400 = never started / no stats for this player.
        r if r.status == 403 => return Err(WebError::Private),
        r if r.status == 400 => Value::Null,
        // Server hiccup: keep what is stored instead of showing everything as locked.
        _ => return Err(WebError::Unexpected),
    };
    let global = get_json(
        http,
        &format!("https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={app_id}"),
    )
    .unwrap_or(Value::Null);
    Ok(merge_achievements(&schema, &player, &global))
}

pub fn merge_achievements(
    schema: &Value,
    player: &Value,
    global: &Value,
) -> Option<Vec<WebAchievement>> {
    let defs = schema
        .get("game")?
        .get("availableGameStats")?
        .get("achievements")?
        .as_array()?;
    if defs.is_empty() {
        return None;
    }
    let unlocked: std::collections::HashMap<&str, (bool, Option<i64>)> = player
        .get("playerstats")
        .and_then(|p| p.get("achievements"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let name = x.get("apiname")?.as_str()?;
                    let done = x.get("achieved").and_then(Value::as_i64) == Some(1);
                    let at = x
                        .get("unlocktime")
                        .and_then(Value::as_i64)
                        .filter(|t| *t > 0);
                    Some((name, (done, at)))
                })
                .collect()
        })
        .unwrap_or_default();
    let rarity: std::collections::HashMap<&str, f64> = global
        .get("achievementpercentages")
        .and_then(|p| p.get("achievements"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let p = x.get("percent")?;
                    let pct = p.as_f64().or_else(|| p.as_str()?.parse().ok())?;
                    Some((x.get("name")?.as_str()?, pct))
                })
                .collect()
        })
        .unwrap_or_default();
    let image = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .filter(|u| is_steam_image_url(u))
            .map(str::to_string)
    };
    Some(
        defs.iter()
            .filter_map(|d| {
                let api_name = d
                    .get("name")?
                    .as_str()?
                    .chars()
                    .take(200)
                    .collect::<String>();
                let (done, at) = unlocked
                    .get(api_name.as_str())
                    .copied()
                    .unwrap_or((false, None));
                Some(WebAchievement {
                    title: d
                        .get("displayName")
                        .and_then(Value::as_str)
                        .and_then(|s| clean_text(s, 200))
                        .unwrap_or_else(|| api_name.clone()),
                    description: d
                        .get("description")
                        .and_then(Value::as_str)
                        .and_then(|s| clean_text(s, 500)),
                    icon_url: image(d.get("icon")),
                    icon_locked_url: image(d.get("icongray")),
                    hidden: d.get("hidden").and_then(Value::as_i64) == Some(1),
                    unlocked: done,
                    unlocked_at: if done { at } else { None },
                    rarity_percent: rarity.get(api_name.as_str()).copied(),
                    api_name,
                })
            })
            .collect(),
    )
}

// ----- Steam level & badges ("Abzeichen") ---------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebBadge {
    pub badge_id: i64,
    /// Set for game badges (trading cards); `None` for Steam event/community badges.
    pub app_id: Option<String>,
    pub level: i64,
    pub xp: i64,
    pub completed_at: Option<i64>,
    pub foil: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WebBadges {
    pub level: i64,
    pub xp: i64,
    pub xp_to_next: i64,
    pub xp_current_level: i64,
    pub badges: Vec<WebBadge>,
}

pub fn badges(http: &dyn Http, key: &str, steam_id: &str) -> Result<WebBadges, WebError> {
    if !valid_key(key) {
        return Err(WebError::BadKey);
    }
    if !valid_steam_id(steam_id) {
        return Err(WebError::Unexpected);
    }
    let v = get_json(
        http,
        &format!("https://api.steampowered.com/IPlayerService/GetBadges/v1/?key={key}&steamid={steam_id}"),
    )?;
    parse_badges(&v).ok_or(WebError::Private)
}

pub fn parse_badges(v: &Value) -> Option<WebBadges> {
    let r = v.get("response")?;
    let num = |k: &str| r.get(k).and_then(Value::as_i64);
    // A private profile answers with an empty response object.
    let level = num("player_level")?;
    let badges = r
        .get("badges")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|b| {
                    Some(WebBadge {
                        badge_id: b.get("badgeid")?.as_i64()?,
                        app_id: b
                            .get("appid")
                            .and_then(Value::as_u64)
                            .map(|n| n.to_string()),
                        level: b.get("level").and_then(Value::as_i64).unwrap_or(0),
                        xp: b.get("xp").and_then(Value::as_i64).unwrap_or(0),
                        completed_at: b.get("completion_time").and_then(Value::as_i64),
                        foil: b.get("border_color").and_then(Value::as_i64).unwrap_or(0) == 1,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(WebBadges {
        level,
        xp: num("player_xp").unwrap_or(0),
        xp_to_next: num("player_xp_needed_to_level_up").unwrap_or(0),
        xp_current_level: num("player_xp_needed_current_level").unwrap_or(0),
        badges,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::MockHttp;
    use serde_json::json;

    const KEY: &str = "0123456789ABCDEF0123456789ABCDEF";
    const SID: &str = "76561198000000001";

    #[test]
    fn owned_games_and_private_profiles() {
        let http = MockHttp::default();
        http.route(
            "https://api.steampowered.com/IPlayerService/GetOwnedGames",
            200,
            json!({"response": {"game_count": 2, "games": [
                {"appid": 620, "name": "Portal 2", "playtime_forever": 300, "rtime_last_played": 1700000000},
                {"appid": 70, "name": "Half-<b>Life</b>", "playtime_forever": 0, "rtime_last_played": 0}
            ]}})
            .to_string(),
        );
        let games = owned_games(&http, KEY, SID).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].playtime_minutes, Some(300));
        assert_eq!(games[1].name, "Half-Life");
        assert_eq!(games[1].last_played, None);

        assert_eq!(
            parse_owned(&json!({"response": {}})),
            Err(WebError::Private)
        );
        assert_eq!(owned_games(&http, "short", SID), Err(WebError::BadKey));

        let denied = MockHttp::default();
        denied.route("https://api.steampowered.com/", 403, "");
        assert_eq!(owned_games(&denied, KEY, SID), Err(WebError::BadKey));
        let offline = MockHttp {
            offline: true,
            ..Default::default()
        };
        assert_eq!(owned_games(&offline, KEY, SID), Err(WebError::Network));
    }

    #[test]
    fn store_details_are_sanitized() {
        let v = json!({"292030": {"success": true, "data": {
            "type": "game", "name": "The Witcher® 3: Wild Hunt",
            "short_description": "<p>Du bist <b>Geralt</b> &amp; Hexer.</p>",
            "developers": ["CD PROJEKT RED"], "publishers": ["CD PROJEKT RED", "X", "Y", "Z"],
            "release_date": {"date": "18. Mai 2015"},
            "genres": [{"description": "Rollenspiel"}, {"description": "Abenteuer"}],
            "header_image": "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/292030/header.jpg?t=1"
        }}});
        let d = parse_details(&v, "292030").unwrap();
        assert_eq!(d.description.as_deref(), Some("Du bist Geralt & Hexer."));
        assert_eq!(d.publisher.as_deref(), Some("CD PROJEKT RED, X, Y"));
        assert_eq!(d.release_date.as_deref(), Some("2015"));
        assert_eq!(d.genres, vec!["Rollenspiel", "Abenteuer"]);
        assert!(d.header_image.is_some());
        assert_eq!(parse_details(&json!({"1": {"success": false}}), "1"), None);

        let evil = json!({"1": {"success": true, "data": {"name": "X", "header_image": "https://evil.example/x.jpg"}}});
        assert_eq!(parse_details(&evil, "1").unwrap().header_image, None);
    }

    #[test]
    fn rate_limits_are_reported() {
        let http = MockHttp::default();
        http.route("https://store.steampowered.com/api/appdetails", 429, "");
        assert_eq!(app_details(&http, "620", "de"), Err(WebError::RateLimited));
        assert_eq!(app_details(&http, "../x", "de"), Ok(None));
    }

    #[test]
    fn artwork_only_from_valve_hosts() {
        let urls = artwork_urls("620", "cover");
        assert_eq!(urls.len(), 4);
        assert!(urls.iter().all(|u| is_steam_image_url(u)));
        assert!(artwork_urls("abc", "cover").is_empty());
        assert!(!is_steam_image_url(
            "http://cdn.cloudflare.steamstatic.com/x.jpg"
        ));
        assert!(!is_steam_image_url(
            "https://steamstatic.com.evil.net/x.jpg"
        ));

        let http = MockHttp::default();
        http.route(&urls[0], 404, "");
        http.route(&urls[1], 200, vec![0xFF, 0xD8, 0xFF, 0xE0]);
        assert_eq!(download_image(&http, &urls).unwrap().unwrap().len(), 4);
        let html = MockHttp::default();
        html.route("https://", 200, "<html>");
        assert_eq!(
            download_image(&html, &urls),
            Ok(None),
            "non-images are rejected"
        );
    }

    #[test]
    fn achievements_merge_schema_player_and_rarity() {
        let schema = json!({"game": {"availableGameStats": {"achievements": [
            {"name": "ACH_A", "displayName": "Erster Schritt", "description": "Spiel starten", "hidden": 0,
             "icon": "https://steamcdn-a.akamaihd.net/a.jpg", "icongray": "https://steamcdn-a.akamaihd.net/a_g.jpg"},
            {"name": "ACH_B", "displayName": "Geheim", "hidden": 1, "icon": "https://evil.example/b.jpg"}
        ]}}});
        let player = json!({"playerstats": {"achievements": [
            {"apiname": "ACH_A", "achieved": 1, "unlocktime": 1700000000},
            {"apiname": "ACH_B", "achieved": 0, "unlocktime": 0}
        ]}});
        let global = json!({"achievementpercentages": {"achievements": [
            {"name": "ACH_A", "percent": 81.5}, {"name": "ACH_B", "percent": "2.3"}
        ]}});
        let list = merge_achievements(&schema, &player, &global).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].unlocked && list[0].unlocked_at == Some(1_700_000_000));
        assert_eq!(list[1].rarity_percent, Some(2.3));
        assert!(list[1].hidden && !list[1].unlocked);
        assert_eq!(list[1].icon_url, None, "foreign hosts are dropped");
        assert_eq!(
            merge_achievements(&json!({"game": {}}), &player, &global),
            None
        );

        let http = MockHttp::default();
        http.route(
            "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame",
            200,
            schema.to_string(),
        );
        http.route(
            "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements",
            403,
            "",
        );
        assert_eq!(
            achievements(&http, KEY, SID, "620", "de"),
            Err(WebError::Private)
        );
        http.route(
            "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements",
            200,
            player.to_string(),
        );
        let got = achievements(&http, KEY, SID, "620", "de").unwrap().unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0].rarity_percent, None,
            "global percentages are optional"
        );
    }

    #[test]
    fn store_search_accepts_only_exact_titles() {
        assert_eq!(
            normalize_title("The Witcher® 3: Wild Hunt"),
            "the witcher 3 wild hunt"
        );
        let v = json!({"items": [
            {"type": "app", "name": "The Witcher 3: Wild Hunt - Hearts of Stone", "id": 378648},
            {"type": "app", "name": "The Witcher® 3: Wild Hunt", "id": 292030}
        ]});
        assert_eq!(
            parse_search(&v, "the witcher 3 wild hunt").as_deref(),
            Some("292030")
        );
        assert_eq!(parse_search(&v, "witcher"), None);
        assert_eq!(encode_query("A&B ü"), "A%26B%20%C3%BC");
    }

    #[test]
    fn asset_urls_prefer_appinfo_paths() {
        let a = crate::integrations::appinfo::AppAssets {
            capsule: vec!["abc/library_capsule_2x.jpg".into(), "../evil.jpg".into()],
            ..Default::default()
        };
        let urls = asset_urls("1174180", &a, "cover");
        assert_eq!(
            urls[0],
            "https://shared.steamstatic.com/store_item_assets/steam/apps/1174180/abc/library_capsule_2x.jpg"
        );
        assert!(urls.iter().all(|u| !u.contains("..")));
        assert!(urls.len() > 1, "classic names follow as fallback");
    }

    #[test]
    fn parses_badges_and_private_profiles() {
        let v = json!({"response": {"player_xp": 1234, "player_level": 12,
            "player_xp_needed_to_level_up": 66, "player_xp_needed_current_level": 1200,
            "badges": [{"badgeid": 1, "level": 5, "completion_time": 1700000000, "xp": 500, "scarcity": 1},
                       {"badgeid": 1, "appid": 1174180, "level": 1, "xp": 100, "border_color": 1}]}});
        let b = parse_badges(&v).unwrap();
        assert_eq!((b.level, b.xp, b.badges.len()), (12, 1234, 2));
        assert_eq!(b.badges[1].app_id.as_deref(), Some("1174180"));
        assert!(b.badges[1].foil);
        assert_eq!(parse_badges(&json!({"response": {}})), None);
    }
}
