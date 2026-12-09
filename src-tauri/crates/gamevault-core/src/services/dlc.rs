//! DLCs per game and Epic artwork from the Epic catalog cache.
//!
//! * Steam: the DLC list comes from `appinfo.vdf` (`listofdlc`), names from the
//!   same file, "installed" from the app manifests. Installed DLCs are owned;
//!   for the others Steam does not tell ownership without a login, so they are
//!   shown as "not installed".
//! * Epic: the catalog cache only contains the user's own items, so every DLC
//!   listed there is owned.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::CoreResult;
use crate::http::Http;
use crate::integrations::appinfo;
use crate::integrations::epic_catalog::{self, CatalogItem};
use crate::integrations::steam;
use crate::integrations::steam_web::{image_kind, WebError};
use crate::services::provider;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dlc {
    pub external_id: String,
    pub title: String,
    pub owned: Option<bool>,
    pub installed: bool,
    pub store_url: Option<String>,
}

pub fn list(db: &Database, game_id: i64) -> CoreResult<Vec<Dlc>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT external_id, title, owned, installed, store_url FROM dlcs WHERE game_id = ?1
         ORDER BY installed DESC, COALESCE(owned, 0) DESC, title COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([game_id], |r| {
        Ok(Dlc {
            external_id: r.get(0)?,
            title: r.get(1)?,
            owned: r.get::<_, Option<i64>>(2)?.map(|v| v == 1),
            installed: r.get::<_, i64>(3)? == 1,
            store_url: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn steam_games(db: &Database) -> CoreResult<Vec<(i64, String)>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT id, platform_game_id FROM games WHERE platform_id = 'steam' AND platform_game_id IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Reads DLCs of all Steam games from local Steam files. Returns the number stored.
pub fn sync_steam(db: &Database, steam_root: &Path, libraries: &[PathBuf]) -> CoreResult<usize> {
    let games = steam_games(db)?;
    if games.is_empty() {
        return Ok(0);
    }
    let info_path = steam_root.join("appcache").join("appinfo.vdf");
    let wanted: HashSet<u32> = games.iter().filter_map(|(_, a)| a.parse().ok()).collect();
    let Ok(meta) = appinfo::read(&info_path, &wanted) else {
        return Ok(0);
    };
    let dlc_ids: HashSet<u32> = meta.values().flat_map(|m| m.dlcs.iter().copied()).collect();
    let names = if dlc_ids.is_empty() {
        HashMap::new()
    } else {
        appinfo::read(&info_path, &dlc_ids).unwrap_or_default()
    };
    let installed = steam::installed_dlcs(libraries);
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let mut n = 0;
    for (game_id, app) in &games {
        let Some(m) = app.parse::<u32>().ok().and_then(|id| meta.get(&id)) else {
            continue;
        };
        let inst: HashSet<&str> = installed
            .get(app)
            .map(|v| v.iter().map(String::as_str).collect())
            .unwrap_or_default();
        for d in &m.dlcs {
            let id = d.to_string();
            // Without a name Steam does not know the DLC (removed from sale): skip.
            let Some(name) = names.get(d).map(|x| x.name.clone()) else {
                continue;
            };
            let is_inst = inst.contains(id.as_str());
            tx.execute(
                "INSERT INTO dlcs(game_id, external_id, title, owned, installed, store_url)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(game_id, external_id) DO UPDATE SET title = excluded.title,
                   owned = COALESCE(excluded.owned, dlcs.owned), installed = excluded.installed,
                   updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                params![
                    game_id,
                    id,
                    name,
                    is_inst.then_some(1),
                    is_inst as i64,
                    format!("https://store.steampowered.com/app/{id}/")
                ],
            )?;
            n += 1;
        }
    }
    tx.commit()?;
    Ok(n)
}

/// Epic games: (id, app name, title, catalog item id from the launch link).
pub type EpicGameRow = (i64, String, String, Option<String>);

pub fn epic_games(db: &Database) -> CoreResult<Vec<EpicGameRow>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.platform_game_id, g.title,
                (SELECT target FROM launch_profiles l WHERE l.game_id = g.id AND l.kind = 'uri'
                 ORDER BY l.is_default DESC, l.sort_order LIMIT 1)
         FROM games g WHERE g.platform_id = 'epic' AND g.platform_game_id IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |r| {
        let uri: Option<String> = r.get(3)?;
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            uri.as_deref().and_then(epic_catalog::catalog_id_from_uri),
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// DLCs and empty description/developer of Epic games from the catalog cache.
pub fn sync_epic(db: &Database, items: &[CatalogItem]) -> CoreResult<usize> {
    if items.is_empty() {
        return Ok(0);
    }
    let games = epic_games(db)?;
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let mut n = 0;
    for (game_id, app, title, cat) in &games {
        let Some(item) = epic_catalog::find_game(items, app, title, cat.as_deref()) else {
            continue;
        };
        tx.execute(
            "UPDATE games SET description = COALESCE(description, ?2), developer = COALESCE(developer, ?3)
             WHERE id = ?1 AND (description IS NULL OR developer IS NULL)",
            params![game_id, item.description, item.developer],
        )?;
        for d in epic_catalog::dlcs_of(items, item) {
            tx.execute(
                "INSERT INTO dlcs(game_id, external_id, title, owned, installed)
                 VALUES (?1, ?2, ?3, 1, 0)
                 ON CONFLICT(game_id, external_id) DO UPDATE SET title = excluded.title, owned = 1,
                   updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                params![game_id, d.id, d.title],
            )?;
            n += 1;
        }
    }
    tx.commit()?;
    Ok(n)
}

/// Official Epic artwork for Epic games: fills every missing kind
/// (cover, background, logo) – so the wide "profile banner" appears too.
pub fn epic_artwork(
    db: &Database,
    http: &dyn Http,
    artwork_dir: &Path,
    items: &[CatalogItem],
) -> Result<usize, WebError> {
    let db_err = |e: crate::CoreError| {
        log::warn!("epic artwork: {e}");
        WebError::Unexpected
    };
    let mut stored = 0;
    for (game_id, app, title, cat) in epic_games(db).map_err(db_err)? {
        let Some(item) = epic_catalog::find_game(items, &app, &title, cat.as_deref()) else {
            continue;
        };
        for kind in ["cover", "background", "logo"] {
            if provider::has_file(db, game_id, kind)? {
                continue;
            }
            for url in epic_catalog::image_urls(item, kind) {
                let r = http.get(&url, 16 * 1024 * 1024)?;
                if r.ok() && image_kind(&r.body).is_some() {
                    if provider::store_image(db, artwork_dir, game_id, kind, &r.body)
                        .map_err(db_err)?
                    {
                        stored += 1;
                    }
                    break;
                }
            }
        }
    }
    Ok(stored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::mock::MockHttp;
    use crate::services::library;

    #[test]
    fn epic_dlcs_metadata_and_artwork() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute(
                "INSERT INTO games(id, title, sort_title, platform_id, platform_game_id) VALUES (1, 'Hades', 'hades', 'epic', 'Min')",
                [],
            )
            .unwrap();
        let items = epic_catalog::parse_items(&epic_catalog::tests::sample());
        assert_eq!(sync_epic(&db, &items).unwrap(), 1);
        let d = list(&db, 1).unwrap();
        assert_eq!(
            (d[0].title.as_str(), d[0].owned),
            ("Hades Soundtrack", Some(true))
        );
        assert_eq!(
            library::get_game(&db, 1).unwrap().developer.as_deref(),
            Some("Supergiant")
        );

        let http = MockHttp::default();
        http.route(
            "https://cdn1.epicgames.com/",
            200,
            vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 0],
        );
        assert_eq!(epic_artwork(&db, &http, tmp.path(), &items).unwrap(), 3);
        let g = library::get_game(&db, 1).unwrap();
        assert!(g.summary.cover_path.is_some() && g.background_path.is_some());
        assert_eq!(
            epic_artwork(&db, &http, tmp.path(), &items).unwrap(),
            0,
            "nothing twice"
        );
    }

    #[test]
    fn steam_installed_dlcs_from_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(
            apps.join("appmanifest_292030.acf"),
            r#""AppState" { "appid" "292030" "InstalledDepots" { "292031" { "manifest" "1" } "355880" { "manifest" "2" "dlcappid" "355880" } } }"#,
        )
        .unwrap();
        let m = steam::installed_dlcs(&[tmp.path().to_path_buf()]);
        assert_eq!(m["292030"], vec!["355880".to_string()]);
    }
}
