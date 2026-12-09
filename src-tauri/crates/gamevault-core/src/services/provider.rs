//! Online enrichment for Steam games: artwork from Valve's CDN and store
//! metadata. Only runs when the user allows online lookups.
//!
//! * Results are cached locally; successful lookups are never repeated,
//!   failed ones only after a few days.
//! * Imported metadata only fills empty fields – user edits are never overwritten.
//! * A rate limit stops the run immediately.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::db::Database;
use crate::error::CoreResult;
use crate::http::Http;
use std::collections::{HashMap, HashSet};

use crate::integrations::appinfo::{self, AppAssets, AppMeta};
use crate::integrations::steam;
use crate::integrations::steam_web::{self, image_kind, StoreDetails, WebError};

const RETRY_FAILED_DAYS: i64 = 3;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnrichReport {
    pub artwork: usize,
    pub metadata: usize,
    pub failed: usize,
    pub rate_limited: bool,
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub game_id: i64,
    pub app_id: String,
}

/// Steam games whose artwork or metadata still needs a lookup.
pub fn pending(db: &Database, what: &str, artwork_dir: &Path) -> CoreResult<Vec<Pending>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.platform_game_id, f.ok, f.attempted_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?2)
         FROM games g LEFT JOIN provider_fetches f ON f.game_id = g.id AND f.what = ?1
         WHERE g.platform_id = 'steam' AND g.platform_game_id IS NOT NULL
         ORDER BY g.id",
    )?;
    let retry = format!("-{RETRY_FAILED_DAYS} days");
    let rows = stmt.query_map(params![what, retry], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, Option<bool>>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (game_id, app_id, ok, old) = row?;
        let due = match (ok, old) {
            (None, _) => true,
            (Some(0), Some(true)) => true,
            // Artwork that was found once is fetched again if its file vanished.
            (Some(1), _) if what == "artwork" => missing_artwork(&conn, game_id, artwork_dir)?,
            _ => false,
        };
        if due {
            out.push(Pending { game_id, app_id });
        }
    }
    Ok(out)
}

fn missing_artwork(conn: &Connection, game_id: i64, artwork_dir: &Path) -> CoreResult<bool> {
    let mut stmt = conn.prepare("SELECT kind, file_path FROM artwork WHERE game_id = ?1")?;
    let rows: Vec<(String, String)> = stmt
        .query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let has = |k: &str| {
        rows.iter()
            .any(|(kind, p)| kind == k && Path::new(p).is_file())
    };
    let _ = artwork_dir;
    Ok(!(has("cover") || has("banner")) || !has("background"))
}

fn record(conn: &Connection, game_id: i64, what: &str, ok: bool) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO provider_fetches(game_id, what, ok) VALUES (?1, ?2, ?3)
         ON CONFLICT(game_id, what) DO UPDATE SET ok = excluded.ok,
           attempted_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![game_id, what, ok as i64],
    )?;
    Ok(())
}

fn existing_file(conn: &Connection, game_id: i64, kind: &str) -> CoreResult<bool> {
    let paths: Vec<String> = {
        let mut stmt =
            conn.prepare("SELECT file_path FROM artwork WHERE game_id = ?1 AND kind = ?2")?;
        let rows = stmt.query_map(params![game_id, kind], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    Ok(paths.iter().any(|p| Path::new(p).is_file()))
}

pub(crate) fn store_image(
    db: &Database,
    artwork_dir: &Path,
    game_id: i64,
    kind: &str,
    bytes: &[u8],
) -> CoreResult<bool> {
    let Some(ext) = image_kind(bytes) else {
        return Ok(false);
    };
    let dir = artwork_dir.join(game_id.to_string());
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(format!("steam-{kind}.{ext}"));
    let tmp = target.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &target)?;
    db.conn()?.execute(
        "INSERT INTO artwork(game_id, kind, source, file_path) VALUES (?1, ?2, 'provider', ?3)
         ON CONFLICT(game_id, kind, source) DO UPDATE SET file_path = excluded.file_path",
        params![game_id, kind, target.to_string_lossy()],
    )?;
    Ok(true)
}

/// Where artwork may come from, best first.
#[derive(Default)]
pub struct ArtSources<'a> {
    /// Steam install folder: images the Steam client already downloaded.
    pub steam_root: Option<&'a Path>,
    /// Asset paths from `appinfo.vdf` (needed for newer games).
    pub assets: Option<&'a AppAssets>,
    pub header_url: Option<&'a str>,
    pub background_url: Option<&'a str>,
    /// `false` = only local files are used (offline).
    pub network: bool,
}

fn db_err(e: crate::CoreError) -> WebError {
    log::warn!("artwork: {e}");
    WebError::Unexpected
}

pub(crate) fn has_file(db: &Database, game_id: i64, kind: &str) -> Result<bool, WebError> {
    existing_file(&*db.conn().map_err(db_err)?, game_id, kind).map_err(db_err)
}

fn try_kind(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
    game_id: i64,
    app_id: &str,
    kind: &str,
    src: &ArtSources<'_>,
) -> Result<bool, WebError> {
    if let Some(root) = src.steam_root {
        if let Some(path) = steam::local_artwork(root, app_id, kind) {
            if let Ok(bytes) = std::fs::read(&path) {
                if store_image(db, artwork_dir, game_id, kind, &bytes).map_err(db_err)? {
                    return Ok(true);
                }
            }
        }
    }
    if !src.network {
        return Ok(false);
    }
    let empty = AppAssets::default();
    let mut urls = steam_web::asset_urls(app_id, src.assets.unwrap_or(&empty), kind);
    match kind {
        "banner" => {
            if let Some(h) = src.header_url {
                urls.insert(0, h.to_string());
            }
        }
        "background" => {
            if let Some(b) = src.background_url {
                urls.push(b.to_string());
            }
        }
        _ => {}
    }
    match steam_web::download_image(http, &urls)? {
        Some(bytes) => store_image(db, artwork_dir, game_id, kind, &bytes).map_err(db_err),
        None => Ok(false),
    }
}

/// Fills missing cover, background and logo. Falls back to the wide store
/// image ("banner") when a game has no portrait cover.
pub fn fetch_artwork(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
    game_id: i64,
    app_id: &str,
    src: &ArtSources<'_>,
) -> Result<usize, WebError> {
    let mut stored = 0;
    for kind in ["cover", "background", "logo"] {
        if !has_file(db, game_id, kind)?
            && try_kind(db, http, artwork_dir, game_id, app_id, kind, src)?
        {
            stored += 1;
        }
    }
    if !has_file(db, game_id, "cover")?
        && !has_file(db, game_id, "banner")?
        && try_kind(db, http, artwork_dir, game_id, app_id, "banner", src)?
    {
        stored += 1;
    }
    let ok = has_file(db, game_id, "cover")? || has_file(db, game_id, "banner")?;
    // Without network a miss is not final – try again next time.
    if ok || src.network {
        record(&*db.conn().map_err(db_err)?, game_id, "artwork", ok).map_err(db_err)?;
    }
    Ok(stored)
}

/// Writes store data into empty fields only (user edits are kept).
fn fill_metadata(db: &Database, game_id: i64, d: &StoreDetails) -> CoreResult<()> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE games SET
           description = COALESCE(description, ?2),
           developer = COALESCE(developer, ?3),
           publisher = COALESCE(publisher, ?4),
           release_date = COALESCE(release_date, ?5),
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1",
        params![
            game_id,
            d.description,
            d.developer,
            d.publisher,
            d.release_date
        ],
    )?;
    let has_genres: i64 = tx.query_row(
        "SELECT COUNT(*) FROM game_genres WHERE game_id = ?1",
        [game_id],
        |r| r.get(0),
    )?;
    if has_genres == 0 {
        for g in &d.genres {
            tx.execute("INSERT OR IGNORE INTO genres(name) VALUES (?1)", [g])?;
            let gid: Option<i64> = tx
                .query_row("SELECT id FROM genres WHERE name = ?1", [g], |r| r.get(0))
                .optional()?;
            if let Some(gid) = gid {
                tx.execute(
                    "INSERT OR IGNORE INTO game_genres(game_id, genre_id) VALUES (?1, ?2)",
                    params![game_id, gid],
                )?;
            }
        }
    }
    record(&tx, game_id, "metadata", true)?;
    tx.commit()?;
    Ok(())
}

/// Fills empty metadata fields from the Steam store. Returns the store details.
pub fn fetch_metadata(
    db: &Database,
    http: &dyn Http,
    p: &Pending,
    lang: &str,
) -> Result<Option<StoreDetails>, WebError> {
    let details = steam_web::app_details(http, &p.app_id, lang)?;
    let res = match &details {
        Some(d) => fill_metadata(db, p.game_id, d),
        None => db
            .conn()
            .and_then(|c| record(&c, p.game_id, "metadata", false)),
    };
    res.map_err(|e| {
        log::warn!("metadata: {e}");
        WebError::Unexpected
    })?;
    Ok(details)
}

/// Games from other launchers (and manual ones) without any picture.
pub fn pending_other(db: &Database) -> CoreResult<Vec<(i64, String)>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title FROM games g
         LEFT JOIN provider_fetches f ON f.game_id = g.id AND f.what = 'artwork'
         WHERE g.platform_id NOT IN ('steam', 'roblox')
           AND NOT EXISTS (SELECT 1 FROM artwork a WHERE a.game_id = g.id AND a.kind IN ('cover', 'banner'))
           AND (f.ok IS NULL OR (f.ok = 0 AND f.attempted_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)))
         ORDER BY g.id",
    )?;
    let retry = format!("-{RETRY_FAILED_DAYS} days");
    let rows = stmt.query_map([retry], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub struct EnrichOptions<'a> {
    pub artwork: bool,
    pub metadata: bool,
    pub lang: &'a str,
    /// Pause between store requests (the store allows about 200 per 5 minutes).
    pub store_delay: Duration,
    pub max_games: usize,
    /// Steam install folder for local library images and `appinfo.vdf`.
    pub steam_root: Option<&'a Path>,
    /// Look up pictures for games of other launchers by their exact title.
    pub other_platforms: bool,
}

fn stop_reason(e: &WebError, report: &mut EnrichReport) -> bool {
    match e {
        WebError::RateLimited => {
            report.rate_limited = true;
            true
        }
        WebError::Network => {
            report.offline = true;
            true
        }
        _ => {
            report.failed += 1;
            false
        }
    }
}

/// Runs the lookups in three rounds:
/// 1. Steam artwork – local images first, then Valve's CDN (fast, no store limit).
/// 2. Steam store metadata – slowly, because the store limits requests.
/// 3. Games of other launchers – exact title match in the Steam store.
pub fn run(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
    opts: &EnrichOptions<'_>,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(usize, usize),
) -> CoreResult<EnrichReport> {
    let mut report = EnrichReport::default();
    let mut art = if opts.artwork {
        pending(db, "artwork", artwork_dir)?
    } else {
        Vec::new()
    };
    let mut meta = if opts.metadata {
        pending(db, "metadata", artwork_dir)?
    } else {
        Vec::new()
    };
    let mut others = if opts.artwork && opts.other_platforms {
        pending_other(db)?
    } else {
        Vec::new()
    };
    art.truncate(opts.max_games.max(1) * 4);
    meta.truncate(opts.max_games);
    others.truncate(opts.max_games);
    let total = art.len() + meta.len() + others.len();
    let mut done = 0;

    // Asset paths for all wanted Steam apps in one pass over appinfo.vdf.
    let appinfo: HashMap<u32, AppMeta> = match opts.steam_root {
        Some(root) if !art.is_empty() => {
            let wanted: HashSet<u32> = art.iter().filter_map(|p| p.app_id.parse().ok()).collect();
            appinfo::read(&root.join("appcache").join("appinfo.vdf"), &wanted).unwrap_or_default()
        }
        _ => HashMap::new(),
    };

    let mut network = true;
    for p in &art {
        if cancel.load(Ordering::Relaxed) {
            return Ok(report);
        }
        on_progress(done, total);
        done += 1;
        let assets = p
            .app_id
            .parse::<u32>()
            .ok()
            .and_then(|id| appinfo.get(&id))
            .map(|m| &m.assets);
        let src = ArtSources {
            steam_root: opts.steam_root,
            assets,
            network,
            ..Default::default()
        };
        match fetch_artwork(db, http, artwork_dir, p.game_id, &p.app_id, &src) {
            Ok(n) => report.artwork += n,
            // Keep going with local images only.
            Err(e) => {
                if stop_reason(&e, &mut report) {
                    network = false;
                }
            }
        }
    }

    if network {
        for p in &meta {
            if cancel.load(Ordering::Relaxed) {
                return Ok(report);
            }
            on_progress(done, total);
            done += 1;
            match fetch_metadata(db, http, p, opts.lang) {
                Ok(details) => {
                    report.metadata += 1;
                    // Games without any library image get the store header / background.
                    if let Some(d) = details.filter(|_| opts.artwork) {
                        let src = ArtSources {
                            header_url: d.header_image.as_deref(),
                            background_url: d.background_image.as_deref(),
                            network: true,
                            ..Default::default()
                        };
                        let needs = !has_file(db, p.game_id, "cover").unwrap_or(true)
                            && !has_file(db, p.game_id, "banner").unwrap_or(true)
                            || !has_file(db, p.game_id, "background").unwrap_or(true);
                        if needs {
                            if let Ok(n) =
                                fetch_artwork(db, http, artwork_dir, p.game_id, &p.app_id, &src)
                            {
                                report.artwork += n;
                            }
                        }
                    }
                }
                Err(e) => {
                    if stop_reason(&e, &mut report) {
                        network = false;
                        break;
                    }
                }
            }
            std::thread::sleep(opts.store_delay);
        }
    }

    if network {
        for (game_id, title) in &others {
            if cancel.load(Ordering::Relaxed) {
                return Ok(report);
            }
            on_progress(done, total);
            done += 1;
            let found = steam_web::store_search(http, title);
            std::thread::sleep(opts.store_delay);
            let app_id = match found {
                Ok(Some(id)) => id,
                Ok(None) => {
                    let _ = db
                        .conn()
                        .and_then(|c| record(&c, *game_id, "artwork", false));
                    continue;
                }
                Err(e) => {
                    if stop_reason(&e, &mut report) {
                        break;
                    }
                    continue;
                }
            };
            let details = match steam_web::app_details(http, &app_id, opts.lang) {
                Ok(d) => d,
                Err(e) => {
                    if stop_reason(&e, &mut report) {
                        break;
                    }
                    None
                }
            };
            std::thread::sleep(opts.store_delay);
            if let Some(d) = &details {
                if opts.metadata && fill_metadata(db, *game_id, d).is_ok() {
                    report.metadata += 1;
                }
            }
            let src = ArtSources {
                steam_root: opts.steam_root,
                header_url: details.as_ref().and_then(|d| d.header_image.as_deref()),
                background_url: details.as_ref().and_then(|d| d.background_image.as_deref()),
                network: true,
                ..Default::default()
            };
            match fetch_artwork(db, http, artwork_dir, *game_id, &app_id, &src) {
                Ok(n) => report.artwork += n,
                Err(e) => {
                    if stop_reason(&e, &mut report) {
                        break;
                    }
                }
            }
        }
    }
    on_progress(total, total);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::MockHttp;
    use crate::services::library;
    use serde_json::json;

    const JPG: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

    fn steam_game(db: &Database, app_id: &str, title: &str) -> i64 {
        let conn = db.conn().unwrap();
        conn.execute(
            "INSERT INTO games(title, sort_title, platform_id, platform_game_id) VALUES (?1, lower(?1), 'steam', ?2)",
            params![title, app_id],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        conn.execute("INSERT INTO game_personal(game_id) VALUES (?1)", [id])
            .unwrap();
        id
    }

    fn opts() -> EnrichOptions<'static> {
        EnrichOptions {
            artwork: true,
            metadata: true,
            lang: "de",
            store_delay: Duration::ZERO,
            max_games: 100,
            steam_root: None,
            other_platforms: true,
        }
    }

    #[test]
    fn fills_artwork_and_empty_metadata_once() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let id = steam_game(&db, "292030", "Witcher 3");
        db.conn()
            .unwrap()
            .execute(
                "UPDATE games SET developer = 'Mein Text' WHERE id = ?1",
                [id],
            )
            .unwrap();
        let http = MockHttp::default();
        http.route(
            "https://store.steampowered.com/api/appdetails?appids=292030",
            200,
            json!({"292030": {"success": true, "data": {
                "type": "game", "name": "The Witcher 3", "short_description": "Hexer.",
                "developers": ["CDPR"], "genres": [{"description": "Rollenspiel"}]
            }}})
            .to_string(),
        );
        http.route("https://shared.steamstatic.com/store_item_assets/steam/apps/292030/library_600x900_2x.jpg", 200, JPG.to_vec());
        http.route(
            "https://shared.steamstatic.com/store_item_assets/steam/apps/292030/library_hero.jpg",
            200,
            JPG.to_vec(),
        );

        let cancel = AtomicBool::new(false);
        let r = run(&db, &http, tmp.path(), &opts(), &cancel, &|_, _| {}).unwrap();
        assert_eq!((r.metadata, r.artwork), (1, 2));
        let d = library::get_game(&db, id).unwrap();
        assert_eq!(d.description.as_deref(), Some("Hexer."));
        assert_eq!(d.developer.as_deref(), Some("Mein Text"), "user value kept");
        assert_eq!(d.summary.genres, vec!["Rollenspiel"]);
        assert!(d.summary.cover_path.unwrap().ends_with("steam-cover.jpg"));
        assert!(d.background_path.is_some());

        // nothing is requested again
        let before = http.calls.lock().unwrap().len();
        let again = run(&db, &http, tmp.path(), &opts(), &cancel, &|_, _| {}).unwrap();
        assert_eq!(again, EnrichReport::default());
        assert_eq!(http.calls.lock().unwrap().len(), before);

        // a deleted artwork file is fetched again
        std::fs::remove_file(d.background_path.unwrap()).unwrap();
        assert_eq!(pending(&db, "artwork", tmp.path()).unwrap().len(), 1);
    }

    #[test]
    fn banner_fallback_and_rate_limit() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let a = steam_game(&db, "10", "Old Game");
        steam_game(&db, "20", "Second");
        let http = MockHttp::default();
        http.route("https://store.steampowered.com/api/appdetails?appids=10", 200,
            json!({"10": {"success": true, "data": {"name": "Old Game",
              "header_image": "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/10/header.jpg?t=1"}}}).to_string());
        http.route(
            "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/10/header.jpg",
            200,
            JPG.to_vec(),
        );
        http.route(
            "https://store.steampowered.com/api/appdetails?appids=20",
            429,
            "",
        );
        let r = run(
            &db,
            &http,
            tmp.path(),
            &opts(),
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert!(r.rate_limited);
        let g = library::get_game(&db, a).unwrap();
        assert_eq!(g.summary.cover_path, None);
        assert!(g.summary.banner_path.unwrap().ends_with("steam-banner.jpg"));
        // game 20 is still pending (not recorded as failed)
        assert_eq!(pending(&db, "metadata", tmp.path()).unwrap().len(), 1);
    }

    #[test]
    fn offline_stops_without_marking_games() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        steam_game(&db, "10", "A");
        let http = MockHttp {
            offline: true,
            ..Default::default()
        };
        let r = run(
            &db,
            &http,
            tmp.path(),
            &opts(),
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert!(r.offline);
        assert_eq!(pending(&db, "metadata", tmp.path()).unwrap().len(), 1);
    }

    #[test]
    fn local_steam_images_and_other_launchers() {
        let tmp = tempfile::tempdir().unwrap();
        let steam_root = tmp.path().join("Steam");
        let cache = steam_root
            .join("appcache")
            .join("librarycache")
            .join("1174180")
            .join("f00d");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("library_capsule.jpg"), JPG).unwrap();
        let art_dir = tmp.path().join("art");
        let db = Database::open_in_memory().unwrap();
        let rdr = steam_game(&db, "1174180", "RDR2");
        let epic = {
            let conn = db.conn().unwrap();
            conn.execute(
                "INSERT INTO games(title, sort_title, platform_id, platform_game_id) VALUES ('Hades', 'hades', 'epic', 'x')",
                [],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let http = MockHttp {
            offline: false,
            ..Default::default()
        };
        http.route(
            "https://store.steampowered.com/api/storesearch/?term=Hades",
            200,
            json!({"items": [{"name": "Hades II", "id": 1145350}, {"name": "Hades", "id": 1145360}]}).to_string(),
        );
        http.route(
            "https://shared.steamstatic.com/store_item_assets/steam/apps/1145360/library_600x900_2x.jpg",
            200,
            JPG.to_vec(),
        );
        let mut o = opts();
        o.metadata = false;
        o.steam_root = Some(&steam_root);
        let r = run(
            &db,
            &http,
            &art_dir,
            &o,
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert!(r.artwork >= 2, "{r:?}");
        let g = library::get_game(&db, rdr).unwrap();
        assert!(
            g.summary.cover_path.unwrap().ends_with("steam-cover.jpg"),
            "local Steam cache used"
        );
        let h = library::get_game(&db, epic).unwrap();
        assert!(
            h.summary.cover_path.is_some(),
            "exact title match found a cover"
        );
        assert!(pending_other(&db).unwrap().is_empty());
    }
}
