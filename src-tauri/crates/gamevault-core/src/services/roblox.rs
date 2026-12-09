//! Roblox: names and pictures of played experiences (public Roblox web APIs,
//! no account needed) and play time from the player's logs.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::http::Http;
use crate::integrations::roblox::{self, Visit};
use crate::integrations::steam_web::{self, get_json, image_kind, WebError};
use crate::integrations::{AdapterResult, DetectStatus, DetectedGame};
use crate::services::platforms;
use crate::services::provider;
use crate::services::steam::ImportReport;

const MAX_IMAGE: u64 = 12 * 1024 * 1024;
/// Names are refreshed after this many days (experiences get renamed).
const NAME_DAYS: i64 = 14;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceInfo {
    pub place_id: String,
    pub universe_id: String,
    pub root_place_id: String,
    pub name: String,
    pub description: Option<String>,
    pub creator: Option<String>,
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.chars().all(|c| c.is_ascii_digit())
}

fn cached(db: &Database, place: &str) -> CoreResult<Option<PlaceInfo>> {
    let conn = db.conn()?;
    Ok(conn
        .query_row(
            "SELECT place_id, universe_id, root_place_id, name, description, creator FROM roblox_places
             WHERE place_id = ?1 AND name IS NOT NULL AND universe_id IS NOT NULL
               AND fetched_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?2)",
            params![place, format!("-{NAME_DAYS} days")],
            |r| {
                Ok(PlaceInfo {
                    place_id: r.get(0)?,
                    universe_id: r.get(1)?,
                    root_place_id: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    name: r.get(3)?,
                    description: r.get(4)?,
                    creator: r.get(5)?,
                })
            },
        )
        .optional()?)
}

fn universe_of(http: &dyn Http, place: &str) -> Result<Option<String>, WebError> {
    let v = match get_json(
        http,
        &format!("https://apis.roblox.com/universes/v1/places/{place}/universe"),
    ) {
        Ok(v) => v,
        Err(WebError::Unexpected | WebError::BadKey) => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(v.get("universeId")
        .and_then(Value::as_u64)
        .map(|n| n.to_string()))
}

/// `(universe id, root place id, name, description, creator)`
pub type GameRow = (String, String, String, Option<String>, Option<String>);

pub fn parse_games(v: &Value) -> Vec<GameRow> {
    v.get("data")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    let id = g.get("id")?.as_u64()?.to_string();
                    let root = g.get("rootPlaceId")?.as_u64()?.to_string();
                    let name = steam_web::clean_text(g.get("name")?.as_str()?, 200)?;
                    let desc = g
                        .get("description")
                        .and_then(Value::as_str)
                        .and_then(|s| steam_web::clean_text(s, 2000));
                    let creator = g
                        .pointer("/creator/name")
                        .and_then(Value::as_str)
                        .and_then(|s| steam_web::clean_text(s, 100));
                    Some((id, root, name, desc, creator))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Names for places. Uses the local cache; asks Roblox only for unknown places.
/// `hints` are universe IDs already known from the logs.
pub fn resolve(
    db: &Database,
    http: &dyn Http,
    places: &[String],
    hints: &HashMap<String, String>,
) -> Result<HashMap<String, PlaceInfo>, WebError> {
    let db_err = |e: CoreError| {
        log::warn!("roblox cache: {e}");
        WebError::Unexpected
    };
    let mut out = HashMap::new();
    let mut universe_for: HashMap<String, String> = HashMap::new();
    for p in places.iter().filter(|p| valid_id(p)) {
        if let Some(info) = cached(db, p).map_err(db_err)? {
            out.insert(p.clone(), info);
            continue;
        }
        let u = match hints.get(p) {
            Some(u) => Some(u.clone()),
            None => universe_of(http, p)?,
        };
        if let Some(u) = u.filter(|u| valid_id(u)) {
            universe_for.insert(p.clone(), u);
        }
    }
    let universes: Vec<String> = universe_for
        .values()
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut by_universe = HashMap::new();
    for chunk in universes.chunks(50) {
        let v = get_json(
            http,
            &format!(
                "https://games.roblox.com/v1/games?universeIds={}",
                chunk.join(",")
            ),
        )?;
        for (id, root, name, desc, creator) in parse_games(&v) {
            by_universe.insert(id, (root, name, desc, creator));
        }
    }
    let conn = db.conn().map_err(db_err)?;
    for (place, universe) in universe_for {
        let Some((root, name, desc, creator)) = by_universe.get(&universe) else {
            continue;
        };
        conn.execute(
            "INSERT INTO roblox_places(place_id, universe_id, root_place_id, name, description, creator)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(place_id) DO UPDATE SET universe_id = excluded.universe_id,
               root_place_id = excluded.root_place_id, name = excluded.name,
               description = excluded.description, creator = excluded.creator,
               fetched_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![place, universe, root, name, desc, creator],
        )
        .map_err(|e| db_err(e.into()))?;
        // The start place gets its own row so pictures and play time find the game.
        if *root != place && valid_id(root) {
            conn.execute(
                "INSERT INTO roblox_places(place_id, universe_id, root_place_id, name, description, creator)
                 VALUES (?1, ?2, ?1, ?3, ?4, ?5)
                 ON CONFLICT(place_id) DO UPDATE SET universe_id = excluded.universe_id,
                   root_place_id = excluded.root_place_id, name = excluded.name,
                   description = excluded.description, creator = excluded.creator,
                   fetched_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                params![root, universe, name, desc, creator],
            )
            .map_err(|e| db_err(e.into()))?;
        }
        out.insert(
            place.clone(),
            PlaceInfo {
                place_id: place,
                universe_id: universe,
                root_place_id: root.clone(),
                name: name.clone(),
                description: desc.clone(),
                creator: creator.clone(),
            },
        );
    }
    Ok(out)
}

/// Gives detected places their real names and merges sub-places (teleports)
/// into the experience's start place. Without internet the place IDs stay.
pub fn resolve_scan(
    db: &Database,
    http: &dyn Http,
    result: &mut AdapterResult,
    visits: &[(String, Visit)],
) {
    if result.status != DetectStatus::Found || result.games.is_empty() {
        return;
    }
    let hints: HashMap<String, String> = visits
        .iter()
        .filter_map(|(_, v)| Some((v.place_id.clone(), v.universe_id.clone()?)))
        .collect();
    let places: Vec<String> = result.games.iter().map(|g| g.external_id.clone()).collect();
    let infos = match resolve(db, http, &places, &hints) {
        Ok(i) => i,
        Err(e) => {
            log::info!("roblox names unavailable: {}", e.reason());
            return;
        }
    };
    let mut seen = HashSet::new();
    let mut games: Vec<DetectedGame> = Vec::new();
    for mut g in std::mem::take(&mut result.games) {
        if let Some(info) = infos.get(&g.external_id) {
            if valid_id(&info.root_place_id) {
                g.external_id = info.root_place_id.clone();
                g.launch_uri = Some(roblox::launch_uri(&info.root_place_id));
            }
            g.title = info.name.clone();
        }
        if seen.insert(g.external_id.clone()) {
            games.push(g);
        }
    }
    result.games = games;
}

/// Stores new visits and updates the Roblox play time of every Roblox game.
/// Returns how many visits or play times changed.
pub fn sync_visits(db: &Database, visits: &[(String, Visit)]) -> CoreResult<usize> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let mut added = 0;
    for (log, v) in visits {
        added += tx.execute(
            "INSERT OR IGNORE INTO roblox_visits(log_name, place_id, started_at, seconds) VALUES (?1, ?2, ?3, ?4)",
            params![log, v.place_id, v.started, v.ended - v.started],
        )?;
        if let Some(u) = &v.universe_id {
            tx.execute(
                "INSERT INTO roblox_places(place_id, universe_id) VALUES (?1, ?2)
                 ON CONFLICT(place_id) DO UPDATE SET universe_id = COALESCE(universe_id, excluded.universe_id)",
                params![v.place_id, u],
            )?;
        }
    }
    added += tx.execute(
        "INSERT INTO external_playtime(game_id, source, minutes, last_played_at)
         SELECT g.id, 'roblox', CAST(SUM(v.seconds) / 60 AS INTEGER),
                strftime('%Y-%m-%dT%H:%M:%fZ', MAX(v.started_at + v.seconds), 'unixepoch')
         FROM games g
         JOIN roblox_visits v ON v.place_id = g.platform_game_id
              OR v.place_id IN (SELECT p.place_id FROM roblox_places p WHERE p.root_place_id = g.platform_game_id)
         WHERE g.platform_id = 'roblox' AND g.platform_game_id IS NOT NULL
         GROUP BY g.id
         ON CONFLICT(game_id, source) DO UPDATE SET minutes = excluded.minutes,
           last_played_at = excluded.last_played_at,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE external_playtime.minutes <> excluded.minutes
            OR external_playtime.last_played_at IS NOT excluded.last_played_at",
        [],
    )?;
    // The Roblox app itself shows the time of all experiences together.
    added += tx.execute(
        "INSERT INTO external_playtime(game_id, source, minutes, last_played_at)
         SELECT g.id, 'roblox', (SELECT CAST(COALESCE(SUM(seconds), 0) / 60 AS INTEGER) FROM roblox_visits),
                (SELECT strftime('%Y-%m-%dT%H:%M:%fZ', MAX(started_at + seconds), 'unixepoch') FROM roblox_visits)
         FROM games g
         WHERE g.platform_id = 'roblox' AND g.platform_game_id = 'app'
           AND EXISTS (SELECT 1 FROM roblox_visits)
         ON CONFLICT(game_id, source) DO UPDATE SET minutes = excluded.minutes,
           last_played_at = excluded.last_played_at,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE external_playtime.minutes <> excluded.minutes
            OR external_playtime.last_played_at IS NOT excluded.last_played_at",
        [],
    )?;
    tx.commit()?;
    Ok(added)
}

fn is_roblox_image_url(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|r| r.split('/').next())
        .map(|h| h.ends_with(".rbxcdn.com"))
        .unwrap_or(false)
}

fn download(http: &dyn Http, url: &str) -> Result<Option<Vec<u8>>, WebError> {
    if !is_roblox_image_url(url) {
        return Ok(None);
    }
    let r = http.get(url, MAX_IMAGE)?;
    Ok((r.ok() && image_kind(&r.body).is_some()).then_some(r.body))
}

fn image_urls(v: &Value, list_key: Option<&str>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for item in v
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (id, entry) = match list_key {
            Some(k) => (
                item.get("universeId").and_then(Value::as_u64),
                item.get(k)
                    .and_then(Value::as_array)
                    .and_then(|a| a.first()),
            ),
            None => (item.get("targetId").and_then(Value::as_u64), Some(item)),
        };
        let (Some(id), Some(e)) = (id, entry) else {
            continue;
        };
        if e.get("state").and_then(Value::as_str) != Some("Completed") {
            continue;
        }
        if let Some(url) = e.get("imageUrl").and_then(Value::as_str) {
            out.insert(id.to_string(), url.to_string());
        }
    }
    out
}

/// Pictures for Roblox games without artwork: the wide game thumbnail
/// (banner + background) and the square icon (cover).
pub fn fetch_artwork(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
) -> Result<usize, WebError> {
    let db_err = |e: CoreError| {
        log::warn!("roblox artwork: {e}");
        WebError::Unexpected
    };
    let todo: Vec<(i64, String)> = {
        let conn = db.conn().map_err(db_err)?;
        let mut stmt = conn
            .prepare(
                "SELECT g.id, p.universe_id FROM games g
                 JOIN roblox_places p ON p.place_id = g.platform_game_id AND p.universe_id IS NOT NULL
                 WHERE g.platform_id = 'roblox'
                   AND NOT EXISTS (SELECT 1 FROM artwork a WHERE a.game_id = g.id AND a.kind IN ('banner', 'cover'))",
            )
            .map_err(|e| db_err(e.into()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| db_err(e.into()))?;
        rows.collect::<Result<_, _>>()
            .map_err(|e| db_err(e.into()))?
    };
    let mut stored = 0;
    for chunk in todo.chunks(30) {
        let ids: Vec<&str> = chunk.iter().map(|(_, u)| u.as_str()).collect();
        let joined = ids.join(",");
        let thumbs = get_json(http, &format!(
            "https://thumbnails.roblox.com/v1/games/multiget/thumbnails?universeIds={joined}&countPerUniverse=1&defaults=true&size=768x432&format=Png&isCircular=false"
        ))
        .map(|v| image_urls(&v, Some("thumbnails")))?;
        let icons = get_json(http, &format!(
            "https://thumbnails.roblox.com/v1/games/icons?universeIds={joined}&returnPolicy=PlaceHolder&size=512x512&format=Png&isCircular=false"
        ))
        .map(|v| image_urls(&v, None))?;
        for (game_id, universe) in chunk {
            if let Some(bytes) = thumbs
                .get(universe)
                .map(|u| download(http, u))
                .transpose()?
                .flatten()
            {
                for kind in ["banner", "background"] {
                    if provider::store_image(db, artwork_dir, *game_id, kind, &bytes)
                        .map_err(db_err)?
                    {
                        stored += 1;
                    }
                }
            }
            if let Some(bytes) = icons
                .get(universe)
                .map(|u| download(http, u))
                .transpose()?
                .flatten()
            {
                if provider::store_image(db, artwork_dir, *game_id, "logo", &bytes)
                    .map_err(db_err)?
                {
                    stored += 1;
                }
            }
        }
    }
    Ok(stored)
}

/// Makes sure the Roblox app itself is in the library as soon as there are
/// Roblox experiences (they are grouped under it). Returns its game ID.
pub fn ensure_app(db: &Database, exe: Option<&Path>) -> CoreResult<Option<i64>> {
    let conn = db.conn()?;
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM games WHERE platform_id = 'roblox' AND platform_game_id = 'app'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let has_experiences: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM games WHERE platform_id = 'roblox' AND COALESCE(platform_game_id, '') <> 'app')",
        [],
        |r| r.get(0),
    )?;
    drop(conn);
    if existing.is_some() || !has_experiences {
        return Ok(existing);
    }
    let Some(exe) = exe else { return Ok(None) };
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let id = platforms::import_one(
        &tx,
        &roblox::app_entry(exe),
        None,
        &mut ImportReport::default(),
    )?;
    tx.commit()?;
    Ok(Some(id))
}

/// The Roblox app has no pictures of its own: it shows the ones of the
/// experience played most.
pub fn app_artwork(db: &Database, artwork_dir: &Path) -> CoreResult<usize> {
    let conn = db.conn()?;
    let app: Option<i64> = conn
        .query_row(
            "SELECT id FROM games WHERE platform_id = 'roblox' AND platform_game_id = 'app'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let Some(app) = app else { return Ok(0) };
    let mut stmt = conn.prepare(
        "SELECT a.kind, a.file_path FROM artwork a
         JOIN games g ON g.id = a.game_id
         LEFT JOIN external_playtime e ON e.game_id = g.id AND e.source = 'roblox'
         WHERE g.platform_id = 'roblox' AND COALESCE(g.platform_game_id, '') <> 'app'
           AND a.kind IN ('banner', 'background')
         ORDER BY COALESCE(e.minutes, 0) DESC, g.id",
    )?;
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    drop(stmt);
    drop(conn);
    let mut stored = 0;
    for kind in ["banner", "background"] {
        if provider::has_file(db, app, kind).unwrap_or(true) {
            continue;
        }
        if let Some((_, path)) = rows.iter().find(|(k, _)| k == kind) {
            if let Ok(bytes) = std::fs::read(path) {
                if provider::store_image(db, artwork_dir, app, kind, &bytes)? {
                    stored += 1;
                }
            }
        }
    }
    Ok(stored)
}

/// Fills an empty description/developer of Roblox games from the cached place info.
pub fn fill_metadata(db: &Database) -> CoreResult<usize> {
    let conn = db.conn()?;
    Ok(conn.execute(
        "UPDATE games SET
           description = COALESCE(description, (SELECT p.description FROM roblox_places p WHERE p.place_id = games.platform_game_id)),
           developer = COALESCE(developer, (SELECT p.creator FROM roblox_places p WHERE p.place_id = games.platform_game_id)),
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE platform_id = 'roblox' AND (description IS NULL OR developer IS NULL)
           AND EXISTS (SELECT 1 FROM roblox_places p WHERE p.place_id = games.platform_game_id AND p.name IS NOT NULL)",
        [],
    )?)
}

/// Adds an experience from a Roblox link or place ID. Returns the game ID.
pub fn add_by_input(db: &Database, http: &dyn Http, input: &str) -> CoreResult<i64> {
    let place = roblox::place_id_from_input(input)
        .ok_or_else(|| CoreError::validation("input", "invalid_roblox_link"))?;
    let infos = resolve(db, http, std::slice::from_ref(&place), &HashMap::new()).map_err(|e| {
        CoreError::validation(
            "input",
            match e {
                WebError::Network => "network",
                _ => "roblox_not_found",
            },
        )
    })?;
    let info = infos
        .get(&place)
        .ok_or_else(|| CoreError::validation("input", "roblox_not_found"))?;
    // The start place gets its own cache entry so pictures and play time find it.
    if info.root_place_id != place {
        resolve(
            db,
            http,
            std::slice::from_ref(&info.root_place_id),
            &HashMap::from([(info.root_place_id.clone(), info.universe_id.clone())]),
        )
        .map_err(|_| CoreError::validation("input", "network"))?;
    }
    let g = DetectedGame {
        platform_id: roblox::ID.into(),
        external_id: info.root_place_id.clone(),
        title: info.name.clone(),
        install_dir: None,
        executable: None,
        working_dir: None,
        launch_uri: Some(roblox::launch_uri(&info.root_place_id)),
        size_bytes: None,
    };
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let mut report = ImportReport::default();
    let id = platforms::import_one(&tx, &g, None, &mut report)?;
    tx.commit()?;
    drop(conn);
    fill_metadata(db)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::MockHttp;
    use crate::services::library;
    use serde_json::json;

    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0, 0, 0, 0];

    fn api() -> MockHttp {
        let http = MockHttp::default();
        http.route(
            "https://apis.roblox.com/universes/v1/places/111/universe",
            200,
            json!({"universeId": 5}).to_string(),
        );
        http.route(
            "https://games.roblox.com/v1/games?universeIds=5",
            200,
            json!({"data": [{"id": 5, "rootPlaceId": 100, "name": "Obby <b>Run</b>",
                              "description": "Spring!", "creator": {"name": "Lauch Studio"}}]})
            .to_string(),
        );
        http.route(
            "https://thumbnails.roblox.com/v1/games/multiget/thumbnails",
            200,
            json!({"data": [{"universeId": 5, "thumbnails": [{"state": "Completed", "imageUrl": "https://tr.rbxcdn.com/a/768/432/Image/Png"}]}]}).to_string(),
        );
        http.route(
            "https://thumbnails.roblox.com/v1/games/icons",
            200,
            json!({"data": [{"targetId": 5, "state": "Completed", "imageUrl": "https://tr.rbxcdn.com/b/512/512/Image/Png"}]}).to_string(),
        );
        http.route("https://tr.rbxcdn.com/", 200, PNG.to_vec());
        http
    }

    #[test]
    fn scan_names_merge_play_time_and_pictures() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let http = api();
        // place 111 is a sub-place of the experience that starts in place 100
        let visits = vec![
            (
                "a.log".to_string(),
                Visit {
                    place_id: "111".into(),
                    universe_id: None,
                    started: 1_700_000_000,
                    ended: 1_700_003_600,
                },
            ),
            (
                "b.log".to_string(),
                Visit {
                    place_id: "100".into(),
                    universe_id: Some("5".into()),
                    started: 1_700_010_000,
                    ended: 1_700_011_800,
                },
            ),
        ];
        let plain: Vec<Visit> = visits.iter().map(|(_, v)| v.clone()).collect();
        let mut result = AdapterResult::found("roblox", roblox::from_visits(&plain), 0);
        assert_eq!(result.games.len(), 2);
        resolve_scan(&db, &http, &mut result, &visits);
        assert_eq!(
            result.games.len(),
            1,
            "sub-place merged into the experience"
        );
        assert_eq!(result.games[0].title, "Obby Run");
        assert_eq!(result.games[0].external_id, "100");

        let mut conn = db.conn().unwrap();
        let tx = conn.transaction().unwrap();
        let id = platforms::import_one(&tx, &result.games[0], None, &mut ImportReport::default())
            .unwrap();
        tx.commit().unwrap();
        drop(conn);
        sync_visits(&db, &visits).unwrap();
        sync_visits(&db, &visits).unwrap(); // reading the same logs twice changes nothing
        fill_metadata(&db).unwrap();
        let n = fetch_artwork(&db, &http, tmp.path()).unwrap();
        assert_eq!(n, 3);
        // the Roblox app is added automatically and borrows the pictures
        let app = ensure_app(
            &db,
            Some(Path::new("C:/R/Versions/v1/RobloxPlayerBeta.exe")),
        )
        .unwrap()
        .unwrap();
        assert_eq!(app_artwork(&db, tmp.path()).unwrap(), 2);
        assert!(library::get_game(&db, app)
            .unwrap()
            .summary
            .banner_path
            .is_some());
        let g = library::get_game(&db, id).unwrap();
        assert_eq!(
            g.external_playtime_seconds,
            Some(90 * 60),
            "60 + 30 minutes"
        );
        assert_eq!(g.developer.as_deref(), Some("Lauch Studio"));
        assert!(g.summary.banner_path.is_some());
        assert_eq!(g.summary.playtime_seconds, 90 * 60);
    }

    #[test]
    fn adds_experiences_from_links() {
        let db = Database::open_in_memory().unwrap();
        let http = api();
        http.route(
            "https://apis.roblox.com/universes/v1/places/100/universe",
            200,
            json!({"universeId": 5}).to_string(),
        );
        let id = add_by_input(&db, &http, "https://www.roblox.com/games/111/obby").unwrap();
        let again = add_by_input(&db, &http, "100").unwrap();
        assert_eq!(id, again, "same experience is not added twice");
        assert!(add_by_input(&db, &http, "https://example.com/x").is_err());
        let g = library::get_game(&db, id).unwrap();
        assert_eq!(g.summary.title, "Obby Run");
    }

    #[test]
    fn experiences_are_grouped_under_the_roblox_app() {
        let db = Database::open_in_memory().unwrap();
        let http = api();
        let mut conn = db.conn().unwrap();
        let tx = conn.transaction().unwrap();
        let mut rep = ImportReport::default();
        let app = platforms::import_one(
            &tx,
            &roblox::app_entry(Path::new("C:/R/Versions/v1/RobloxPlayerBeta.exe")),
            None,
            &mut rep,
        )
        .unwrap();
        tx.commit().unwrap();
        drop(conn);
        add_by_input(&db, &http, "111").unwrap();
        sync_visits(
            &db,
            &[(
                "a.log".into(),
                Visit {
                    place_id: "100".into(),
                    universe_id: None,
                    started: 0,
                    ended: 3600,
                },
            )],
        )
        .unwrap();
        let q = |group: bool, platforms: Vec<String>| {
            library::query_games(
                &db,
                &crate::models::GameQuery {
                    group_roblox: group,
                    platforms,
                    ..Default::default()
                },
            )
            .unwrap()
            .into_iter()
            .map(|g| g.title)
            .collect::<Vec<_>>()
        };
        assert_eq!(q(true, vec![]), vec!["Roblox"]);
        assert_eq!(q(false, vec![]).len(), 2);
        assert_eq!(
            q(true, vec!["roblox".into()]).len(),
            2,
            "Roblox filter shows the experiences"
        );
        let a = library::get_game(&db, app).unwrap();
        assert_eq!(
            a.external_playtime_seconds,
            Some(3600),
            "the app shows the time of all experiences"
        );
    }
}
