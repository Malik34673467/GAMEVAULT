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
use crate::integrations::steam_web::{self, image_kind, WebError};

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

fn store_image(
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

/// Downloads missing cover, background and logo. Falls back to the wide store
/// image ("banner") when a game has no portrait cover.
pub fn fetch_artwork(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
    p: &Pending,
    header_url: Option<&str>,
) -> Result<usize, WebError> {
    let mut stored = 0;
    let db_err = |e: crate::CoreError| {
        log::warn!("artwork: {e}");
        WebError::Unexpected
    };
    for kind in ["cover", "background", "logo"] {
        let has = existing_file(&*db.conn().map_err(db_err)?, p.game_id, kind).map_err(db_err)?;
        if has {
            continue;
        }
        if let Some(bytes) =
            steam_web::download_image(http, &steam_web::artwork_urls(&p.app_id, kind))?
        {
            if store_image(db, artwork_dir, p.game_id, kind, &bytes).map_err(db_err)? {
                stored += 1;
            }
        }
    }
    let has_cover =
        existing_file(&*db.conn().map_err(db_err)?, p.game_id, "cover").map_err(db_err)?;
    let has_banner =
        existing_file(&*db.conn().map_err(db_err)?, p.game_id, "banner").map_err(db_err)?;
    if !has_cover && !has_banner {
        let mut urls: Vec<String> = header_url.map(|u| vec![u.to_string()]).unwrap_or_default();
        urls.extend(steam_web::artwork_urls(&p.app_id, "banner"));
        if let Some(bytes) = steam_web::download_image(http, &urls)? {
            if store_image(db, artwork_dir, p.game_id, "banner", &bytes).map_err(db_err)? {
                stored += 1;
            }
        }
    }
    let ok = existing_file(&*db.conn().map_err(db_err)?, p.game_id, "cover").map_err(db_err)?
        || existing_file(&*db.conn().map_err(db_err)?, p.game_id, "banner").map_err(db_err)?;
    record(&*db.conn().map_err(db_err)?, p.game_id, "artwork", ok).map_err(db_err)?;
    Ok(stored)
}

/// Fills empty metadata fields from the Steam store. Returns the header image URL.
pub fn fetch_metadata(
    db: &Database,
    http: &dyn Http,
    p: &Pending,
    lang: &str,
) -> Result<Option<String>, WebError> {
    let details = steam_web::app_details(http, &p.app_id, lang)?;
    let mut conn = db.conn().map_err(|_| WebError::Unexpected)?;
    let res: CoreResult<Option<String>> = (|| {
        let tx = conn.transaction()?;
        let Some(d) = details else {
            record(&tx, p.game_id, "metadata", false)?;
            tx.commit()?;
            return Ok(None);
        };
        tx.execute(
            "UPDATE games SET
               description = COALESCE(description, ?2),
               developer = COALESCE(developer, ?3),
               publisher = COALESCE(publisher, ?4),
               release_date = COALESCE(release_date, ?5),
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
            params![
                p.game_id,
                d.description,
                d.developer,
                d.publisher,
                d.release_date
            ],
        )?;
        let has_genres: i64 = tx.query_row(
            "SELECT COUNT(*) FROM game_genres WHERE game_id = ?1",
            [p.game_id],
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
                        params![p.game_id, gid],
                    )?;
                }
            }
        }
        record(&tx, p.game_id, "metadata", true)?;
        tx.commit()?;
        Ok(d.header_image)
    })();
    res.map_err(|e| {
        log::warn!("metadata: {e}");
        WebError::Unexpected
    })
}

pub struct EnrichOptions<'a> {
    pub artwork: bool,
    pub metadata: bool,
    pub lang: &'a str,
    /// Pause between store requests (the store allows about 200 per 5 minutes).
    pub store_delay: Duration,
    pub max_games: usize,
}

/// Runs artwork and metadata lookups for pending Steam games.
pub fn run(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
    opts: &EnrichOptions<'_>,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(usize, usize),
) -> CoreResult<EnrichReport> {
    let mut report = EnrichReport::default();
    let meta = if opts.metadata {
        pending(db, "metadata", artwork_dir)?
    } else {
        Vec::new()
    };
    let art = if opts.artwork {
        pending(db, "artwork", artwork_dir)?
    } else {
        Vec::new()
    };
    let mut ids: Vec<i64> = meta.iter().chain(art.iter()).map(|p| p.game_id).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.truncate(opts.max_games);
    let total = ids.len();
    for (i, game_id) in ids.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        on_progress(i, total);
        let p = meta
            .iter()
            .chain(art.iter())
            .find(|p| p.game_id == game_id)
            .cloned()
            .expect("id comes from the lists");
        let mut header = None;
        if meta.iter().any(|m| m.game_id == game_id) {
            match fetch_metadata(db, http, &p, opts.lang) {
                Ok(h) => {
                    report.metadata += 1;
                    header = h;
                }
                Err(WebError::RateLimited) => {
                    report.rate_limited = true;
                    break;
                }
                Err(WebError::Network) => {
                    report.offline = true;
                    break;
                }
                Err(_) => report.failed += 1,
            }
            std::thread::sleep(opts.store_delay);
        }
        if art.iter().any(|a| a.game_id == game_id) {
            match fetch_artwork(db, http, artwork_dir, &p, header.as_deref()) {
                Ok(n) => report.artwork += n,
                Err(WebError::RateLimited) => {
                    report.rate_limited = true;
                    break;
                }
                Err(WebError::Network) => {
                    report.offline = true;
                    break;
                }
                Err(_) => report.failed += 1,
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
}
