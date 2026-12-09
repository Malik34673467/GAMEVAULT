//! Steam import: turns a read-only Steam scan into library records.
//!
//! * New games are only created for App IDs the user selected.
//! * Rescans update install path, size and installed state of existing Steam
//!   games but never touch titles, personal data or sessions.
//! * Games that disappeared from Steam are marked "not installed", never deleted.
//! * A manual entry that looks like the same game is only linked when the user says so.
//! * Games the account owns but has not installed can be imported as "not installed";
//!   starting them opens Steam's install dialog.
//! * Steam's own playtime is stored separately (`external_playtime`) and never
//!   mixed into GAMEVAULT's sessions.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::integrations::steam::{self, OwnedGame, SteamGame, SteamScan};
use crate::paths;
use crate::services::notifications;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameRef {
    pub game_id: i64,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredGame {
    #[serde(flatten)]
    pub game: SteamGame,
    /// Already imported from Steam.
    pub existing: Option<GameRef>,
    /// A manually added game that is probably the same (never merged automatically).
    pub possible_match: Option<GameRef>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub steam_root: Option<String>,
    pub libraries: Vec<steam::LibraryInfo>,
    pub games: Vec<DiscoveredGame>,
    pub unreadable_manifests: usize,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportItem {
    pub app_id: String,
    /// Link to this existing manual game instead of creating a new one.
    #[serde(default)]
    pub link_to_game_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub imported: usize,
    pub linked: usize,
    pub updated: usize,
    pub marked_uninstalled: usize,
}

fn uri_for(app_id: &str) -> String {
    format!("steam://rungameid/{app_id}")
}

fn existing_steam_game(conn: &Connection, app_id: &str) -> CoreResult<Option<GameRef>> {
    Ok(conn
        .query_row(
            "SELECT id, title FROM games WHERE platform_id = 'steam' AND platform_game_id = ?1",
            [app_id],
            |r| {
                Ok(GameRef {
                    game_id: r.get(0)?,
                    title: r.get(1)?,
                })
            },
        )
        .optional()?)
}

/// Manual game that is probably the same: same Steam link, an executable inside
/// the install folder, or the same title.
pub(crate) fn possible_match_for(
    conn: &Connection,
    app_id: &str,
    name: &str,
    install_dir: Option<&str>,
) -> CoreResult<Option<GameRef>> {
    let g = SteamGame {
        app_id: app_id.to_string(),
        name: name.to_string(),
        install_dir: install_dir.unwrap_or("").to_string(),
        size_bytes: None,
        library: String::new(),
    };
    possible_match(conn, &g)
}

fn possible_match(conn: &Connection, g: &SteamGame) -> CoreResult<Option<GameRef>> {
    let by_uri = conn
        .query_row(
            "SELECT g.id, g.title FROM launch_profiles lp JOIN games g ON g.id = lp.game_id
             WHERE g.platform_game_id IS NULL AND lp.kind = 'uri' AND lower(lp.target) = lower(?1) LIMIT 1",
            [uri_for(&g.app_id)],
            |r| Ok(GameRef { game_id: r.get(0)?, title: r.get(1)? }),
        )
        .optional()?;
    if by_uri.is_some() {
        return Ok(by_uri);
    }
    if !g.install_dir.trim().is_empty() {
        let dir = format!("{}\\", paths::normalize(&g.install_dir));
        let mut stmt = conn.prepare(
            "SELECT g.id, g.title, i.executable_path_norm FROM installations i JOIN games g ON g.id = i.game_id
             WHERE g.platform_game_id IS NULL AND i.executable_path_norm IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (id, title, exe) = row?;
            if exe.starts_with(&dir) {
                return Ok(Some(GameRef { game_id: id, title }));
            }
        }
    }
    Ok(conn
        .query_row(
            "SELECT id, title FROM games WHERE platform_game_id IS NULL AND sort_title = ?1 LIMIT 1",
            [g.name.trim().to_lowercase()],
            |r| {
                Ok(GameRef {
                    game_id: r.get(0)?,
                    title: r.get(1)?,
                })
            },
        )
        .optional()?)
}

/// Annotates a scan with what is already in the library.
pub fn discover(db: &Database, scan: SteamScan) -> CoreResult<ScanReport> {
    let conn = db.conn()?;
    let mut games = Vec::with_capacity(scan.games.len());
    for g in scan.games {
        let existing = existing_steam_game(&conn, &g.app_id)?;
        let possible = if existing.is_none() {
            possible_match(&conn, &g)?
        } else {
            None
        };
        games.push(DiscoveredGame {
            game: g,
            existing,
            possible_match: possible,
        });
    }
    Ok(ScanReport {
        steam_root: scan.steam_root,
        libraries: scan.libraries,
        games,
        unreadable_manifests: scan.unreadable_manifests,
        cancelled: scan.cancelled,
    })
}

fn sniff_ext(path: &Path) -> Option<&'static str> {
    use std::io::Read;
    let mut buf = [0u8; 12];
    let n = std::fs::File::open(path).ok()?.read(&mut buf).ok()?;
    let h = &buf[..n];
    if h.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if h.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if h.len() >= 12 && &h[0..4] == b"RIFF" && &h[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Copies Steam's cached images into GAMEVAULT's artwork folder (source = provider).
/// Custom artwork chosen by the user always wins over these.
fn copy_steam_artwork(
    conn: &Connection,
    artwork_dir: &Path,
    steam_root: &Path,
    game_id: i64,
    app_id: &str,
) {
    let art = steam::cached_artwork(steam_root, app_id);
    for (kind, src) in [
        ("cover", art.cover),
        ("background", art.hero),
        ("logo", art.logo),
    ] {
        let Some(src) = src else { continue };
        let Some(ext) = sniff_ext(&src) else { continue };
        let dir = artwork_dir.join(game_id.to_string());
        if std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let target = dir.join(format!("steam-{kind}.{ext}"));
        let tmp = target.with_extension("part");
        if std::fs::copy(&src, &tmp)
            .and_then(|_| std::fs::rename(&tmp, &target))
            .is_err()
        {
            let _ = std::fs::remove_file(&tmp);
            log::warn!("could not copy Steam artwork for app {app_id}");
            continue;
        }
        let res = conn.execute(
            "INSERT INTO artwork(game_id, kind, source, file_path) VALUES (?1, ?2, 'provider', ?3)
             ON CONFLICT(game_id, kind, source) DO UPDATE SET file_path = excluded.file_path",
            params![game_id, kind, target.to_string_lossy()],
        );
        if let Err(e) = res {
            log::warn!("could not store artwork record: {e}");
        }
    }
}

fn write_install(conn: &Connection, game_id: i64, g: &SteamGame) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO installations(game_id, install_path, executable_path, executable_path_norm, size_bytes, is_installed)
         VALUES (?1, ?2, NULL, NULL, ?3, 1)
         ON CONFLICT(game_id) DO UPDATE SET install_path = excluded.install_path,
           size_bytes = excluded.size_bytes, is_installed = 1,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![game_id, g.install_dir, g.size_bytes],
    )?;
    Ok(())
}

/// Records a game that the account owns but has not installed (keeps a known path).
fn write_not_installed(conn: &Connection, game_id: i64) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO installations(game_id, is_installed) VALUES (?1, 0)
         ON CONFLICT(game_id) DO UPDATE SET is_installed = 0,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        [game_id],
    )?;
    Ok(())
}

/// Stores Steam's own playtime for a game (separate from GAMEVAULT sessions).
/// Unknown values never overwrite known ones.
pub(crate) fn write_playtime(conn: &Connection, game_id: i64, g: &OwnedGame) -> CoreResult<()> {
    if g.playtime_minutes.is_none() && g.last_played.is_none() {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO external_playtime(game_id, source, minutes, last_played_at)
         VALUES (?1, 'steam', COALESCE(?2, 0), CASE WHEN ?3 IS NULL THEN NULL
                 ELSE strftime('%Y-%m-%dT%H:%M:%fZ', ?3, 'unixepoch') END)
         ON CONFLICT(game_id, source) DO UPDATE SET
           minutes = COALESCE(?2, minutes),
           last_played_at = COALESCE(excluded.last_played_at, last_played_at),
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![game_id, g.playtime_minutes.map(|m| m.max(0)), g.last_played],
    )?;
    Ok(())
}

fn ensure_steam_uri(conn: &Connection, game_id: i64, app_id: &str) -> CoreResult<()> {
    conn.execute(
        "DELETE FROM launch_profiles WHERE game_id = ?1 AND kind = 'uri'",
        [game_id],
    )?;
    conn.execute(
        "UPDATE launch_profiles SET is_default = 0 WHERE game_id = ?1 AND kind = 'executable'",
        [game_id],
    )?;
    conn.execute(
        "INSERT INTO launch_profiles(game_id, name, kind, target, is_default, sort_order)
         VALUES (?1, 'Steam', 'uri', ?2, 1, 0)",
        params![game_id, uri_for(app_id)],
    )?;
    Ok(())
}

/// Adds owned Steam games (from the Web API list) that are not in the library yet,
/// as not installed. Only App IDs from `owned` are accepted.
pub fn import_owned(db: &Database, owned: &[OwnedGame], app_ids: &[String]) -> CoreResult<usize> {
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let mut n = 0;
    for id in app_ids {
        let Some(o) = owned.iter().find(|g| &g.app_id == id) else {
            continue;
        };
        if existing_steam_game(&tx, id)?.is_some() {
            continue;
        }
        tx.execute(
            "INSERT INTO games(title, sort_title, platform_id, platform_game_id) VALUES (?1, ?2, 'steam', ?3)",
            params![o.name, o.name.trim().to_lowercase(), id],
        )?;
        let gid = tx.last_insert_rowid();
        tx.execute("INSERT INTO game_personal(game_id) VALUES (?1)", [gid])?;
        write_not_installed(&tx, gid)?;
        ensure_steam_uri(&tx, gid, id)?;
        write_playtime(&tx, gid, o)?;
        n += 1;
    }
    if n > 0 {
        notifications::push(&tx, "steam_import", serde_json::json!({ "count": n }))?;
    }
    tx.commit()?;
    Ok(n)
}

/// Imports the selected games of a scan.
pub fn import(
    db: &Database,
    artwork_dir: &Path,
    scan: &SteamScan,
    items: &[ImportItem],
) -> CoreResult<ImportReport> {
    let mut report = ImportReport::default();
    let steam_root = scan.steam_root.as_deref().map(Path::new);
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    for item in items {
        // Only App IDs that the scan really found – never trust paths from the UI.
        let installed = scan.games.iter().find(|g| g.app_id == item.app_id);
        let owned = scan.owned.iter().find(|g| g.app_id == item.app_id);
        let name = match (installed, owned) {
            (Some(g), _) => g.name.clone(),
            (None, Some(o)) => o.name.clone(),
            (None, None) => return Err(CoreError::validation("appId", "not_found")),
        };
        let game_id = if let Some(existing) = existing_steam_game(&tx, &item.app_id)? {
            report.updated += 1;
            existing.game_id
        } else if let Some(link) = item.link_to_game_id {
            let n = tx.execute(
                "UPDATE games SET platform_id = 'steam', platform_game_id = ?2,
                   updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?1 AND platform_game_id IS NULL",
                params![link, item.app_id],
            )?;
            if n == 0 {
                return Err(CoreError::not_found("game", link));
            }
            report.linked += 1;
            link
        } else {
            tx.execute(
                "INSERT INTO games(title, sort_title, platform_id, platform_game_id) VALUES (?1, ?2, 'steam', ?3)",
                params![name, name.trim().to_lowercase(), item.app_id],
            )?;
            let id = tx.last_insert_rowid();
            tx.execute("INSERT INTO game_personal(game_id) VALUES (?1)", [id])?;
            report.imported += 1;
            id
        };
        match installed {
            Some(g) => write_install(&tx, game_id, g)?,
            None => {
                let has_install: bool = tx
                    .query_row(
                        "SELECT is_installed FROM installations WHERE game_id = ?1",
                        [game_id],
                        |r| r.get::<_, i64>(0),
                    )
                    .optional()?
                    .map(|v| v == 1)
                    .unwrap_or(false);
                // A linked manual game that is still installed keeps its state.
                if !has_install {
                    write_not_installed(&tx, game_id)?;
                }
            }
        }
        ensure_steam_uri(&tx, game_id, &item.app_id)?;
        if let Some(o) = owned {
            write_playtime(&tx, game_id, o)?;
        }
        if let Some(root) = steam_root {
            copy_steam_artwork(&tx, artwork_dir, root, game_id, &item.app_id);
        }
    }
    if report.imported + report.linked > 0 {
        notifications::push(
            &tx,
            "steam_import",
            serde_json::json!({ "count": report.imported + report.linked }),
        )?;
    }
    record_scan(&tx, scan)?;
    tx.commit()?;
    log::info!("steam import: {report:?}");
    Ok(report)
}

/// Updates install state of all Steam games already in the library. Creates nothing.
pub fn refresh_installed(
    db: &Database,
    artwork_dir: &Path,
    scan: &SteamScan,
) -> CoreResult<ImportReport> {
    let mut report = ImportReport::default();
    // Without a successful, complete scan nothing is changed.
    if scan.cancelled || (scan.steam_root.is_none() && scan.libraries.is_empty()) {
        return Ok(report);
    }
    let steam_root = scan.steam_root.as_deref().map(Path::new);
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let existing: Vec<(i64, String)> = {
        let mut stmt =
            tx.prepare("SELECT id, platform_game_id FROM games WHERE platform_id = 'steam'")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (game_id, app_id) in existing {
        if let Some(o) = scan.owned.iter().find(|g| g.app_id == app_id) {
            write_playtime(&tx, game_id, o)?;
        }
        match scan.games.iter().find(|g| g.app_id == app_id) {
            Some(g) => {
                write_install(&tx, game_id, g)?;
                let has_cover: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM artwork WHERE game_id = ?1 AND kind = 'cover'",
                    [game_id],
                    |r| r.get(0),
                )?;
                if has_cover == 0 {
                    if let Some(root) = steam_root {
                        copy_steam_artwork(&tx, artwork_dir, root, game_id, &app_id);
                    }
                }
                report.updated += 1;
            }
            None => {
                // Only mark uninstalled if its library was readable (not an unplugged drive).
                let path: Option<String> = tx
                    .query_row(
                        "SELECT install_path FROM installations WHERE game_id = ?1",
                        [game_id],
                        |r| r.get(0),
                    )
                    .optional()?
                    .flatten();
                let on_missing_drive = path
                    .map(|p| paths::normalize(&p))
                    .map(|p| {
                        scan.libraries.iter().filter(|l| !l.accessible).any(|l| {
                            p.starts_with(&format!("{}\\", paths::normalize(&l.path)))
                                || p.starts_with(&format!("{}/", paths::normalize(&l.path)))
                        })
                    })
                    .unwrap_or(false);
                if on_missing_drive {
                    continue;
                }
                let n = tx.execute(
                    "UPDATE installations SET is_installed = 0, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                     WHERE game_id = ?1 AND is_installed = 1",
                    [game_id],
                )?;
                report.marked_uninstalled += n;
            }
        }
    }
    record_scan(&tx, scan)?;
    tx.commit()?;
    Ok(report)
}

pub(crate) fn record_scan(conn: &Connection, scan: &SteamScan) -> CoreResult<()> {
    let status = if scan.steam_root.is_some() {
        "ok"
    } else {
        "not_found"
    };
    let details = serde_json::json!({
        "steamRoot": scan.steam_root,
        "libraries": scan.libraries.len(),
        "games": scan.games.len(),
        "owned": scan.owned.len(),
        "ownedSource": scan.owned_source,
        "user": scan.user.as_ref().map(|u| &u.persona_name),
    });
    conn.execute(
        "INSERT INTO integration_states(platform_id, enabled, last_scan_at, status, details)
         VALUES ('steam', 1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?1, ?2)
         ON CONFLICT(platform_id) DO UPDATE SET last_scan_at = excluded.last_scan_at,
           status = excluded.status, details = excluded.details",
        params![status, details.to_string()],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationState {
    pub platform_id: String,
    pub last_scan_at: Option<String>,
    pub status: Option<String>,
    pub details: serde_json::Value,
    pub game_count: i64,
}

pub fn integration_state(db: &Database, platform_id: &str) -> CoreResult<IntegrationState> {
    let conn = db.conn()?;
    let game_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM games WHERE platform_id = ?1",
        [platform_id],
        |r| r.get(0),
    )?;
    let row: Option<(Option<String>, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT last_scan_at, status, details FROM integration_states WHERE platform_id = ?1",
            [platform_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (last_scan_at, status, details) = row.unwrap_or((None, None, None));
    Ok(IntegrationState {
        platform_id: platform_id.to_string(),
        last_scan_at,
        status,
        details: details
            .and_then(|d| serde_json::from_str(&d).ok())
            .unwrap_or(serde_json::Value::Null),
        game_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::steam::tests::fake_steam;
    use crate::models::{GameInput, LaunchSettings, PersonalUpdate};
    use crate::services::library;
    use std::sync::atomic::AtomicBool;

    fn do_scan(root: &Path) -> SteamScan {
        steam::scan(&[root.to_path_buf()], &[], &AtomicBool::new(false), &|_| {})
    }

    #[test]
    fn imports_selected_games_with_launch_link_and_artwork() {
        let (tmp, root) = fake_steam();
        let art = tmp.path().join("artwork");
        let db = Database::open_in_memory().unwrap();
        let scan = do_scan(&root);
        let report = discover(&db, scan.clone()).unwrap();
        assert_eq!(report.games.len(), 3);
        assert!(report.games.iter().all(|g| g.existing.is_none()));

        let r = import(
            &db,
            &art,
            &scan,
            &[ImportItem {
                app_id: "359550".into(),
                link_to_game_id: None,
            }],
        )
        .unwrap();
        assert_eq!(r.imported, 1);
        let g = &library::query_games(&db, &Default::default()).unwrap()[0];
        assert_eq!(g.title, "Tom Clancy's Rainbow Six Siege");
        assert_eq!(g.platform_id, "steam");
        assert!(g.is_installed);
        assert!(g
            .cover_path
            .as_deref()
            .unwrap()
            .ends_with("steam-cover.jpg"));
        let d = library::get_game(&db, g.id).unwrap();
        assert_eq!(d.launch_uri.as_deref(), Some("steam://rungameid/359550"));
        assert!(d.background_path.is_some());
        assert_eq!(d.size_bytes, Some(1_073_741_824));
        assert!(d
            .install_path
            .unwrap()
            .ends_with("Tom Clancy's Rainbow Six Siege"));

        // never trust app ids that the scan did not find
        assert!(import(
            &db,
            &art,
            &scan,
            &[ImportItem {
                app_id: "1".into(),
                link_to_game_id: None
            }]
        )
        .is_err());
        assert_eq!(
            integration_state(&db, "steam").unwrap().status.as_deref(),
            Some("ok")
        );
    }

    #[test]
    fn rescans_preserve_user_data_and_mark_missing_games() {
        let (tmp, root) = fake_steam();
        let art = tmp.path().join("artwork");
        let db = Database::open_in_memory().unwrap();
        let scan = do_scan(&root);
        let items: Vec<_> = scan
            .games
            .iter()
            .map(|g| ImportItem {
                app_id: g.app_id.clone(),
                link_to_game_id: None,
            })
            .collect();
        import(&db, &art, &scan, &items).unwrap();
        let cp = library::query_games(
            &db,
            &crate::models::GameQuery {
                search: Some("cyberpunk".into()),
                ..Default::default()
            },
        )
        .unwrap()[0]
            .clone();

        // user renames + rates
        library::update_game(
            &db,
            cp.id,
            GameInput {
                title: "CP2077 (modded)".into(),
                launch_uri: Some("steam://rungameid/1091500".into()),
                ..Default::default()
            },
        )
        .unwrap();
        library::set_favorite(&db, cp.id, true).unwrap();
        library::update_personal(
            &db,
            cp.id,
            PersonalUpdate {
                rating: Some(Some(10)),
                ..Default::default()
            },
        )
        .unwrap();

        // importing again does not duplicate and keeps everything
        let again = import(&db, &art, &scan, &items).unwrap();
        assert_eq!((again.imported, again.updated), (0, 3));
        assert_eq!(library::overview(&db).unwrap().total_games, 3);
        let after = library::get_game(&db, cp.id).unwrap();
        assert_eq!(after.summary.title, "CP2077 (modded)");
        assert!(after.summary.is_favorite);
        assert_eq!(after.rating, Some(10));

        // game uninstalled in Steam -> marked, not deleted
        std::fs::remove_dir_all(
            tmp.path()
                .join("SteamLibrary")
                .join("steamapps")
                .join("common")
                .join("Cyberpunk 2077"),
        )
        .unwrap();
        let r = refresh_installed(&db, &art, &do_scan(&root)).unwrap();
        assert_eq!(r.marked_uninstalled, 1);
        assert!(!library::get_game(&db, cp.id).unwrap().summary.is_installed);
        assert_eq!(library::overview(&db).unwrap().total_games, 3);

        // a cancelled scan changes nothing
        let mut cancelled = do_scan(&root);
        cancelled.cancelled = true;
        cancelled.games.clear();
        assert_eq!(
            refresh_installed(&db, &art, &cancelled).unwrap(),
            ImportReport::default()
        );
    }

    #[cfg(unix)]
    #[test]
    fn suggests_and_links_existing_manual_entries() {
        use std::os::unix::fs::PermissionsExt;
        let (tmp, root) = fake_steam();
        let art = tmp.path().join("artwork");
        let db = Database::open_in_memory().unwrap();
        let exe = root
            .join("steamapps")
            .join("common")
            .join("Tom Clancy's Rainbow Six Siege")
            .join("RainbowSix.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let manual = library::add_manual_game(
            &db,
            GameInput {
                title: "Siege".into(),
                launch: Some(LaunchSettings {
                    executable_path: exe.to_string_lossy().into(),
                    arguments: None,
                    working_dir: None,
                }),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        library::update_personal(
            &db,
            manual.summary.id,
            PersonalUpdate {
                notes: Some(Some("Main: Ash".into())),
                ..Default::default()
            },
        )
        .unwrap();

        let scan = do_scan(&root);
        let report = discover(&db, scan.clone()).unwrap();
        let r6 = report
            .games
            .iter()
            .find(|g| g.game.app_id == "359550")
            .unwrap();
        assert_eq!(
            r6.possible_match.as_ref().unwrap().game_id,
            manual.summary.id
        );

        let r = import(
            &db,
            &art,
            &scan,
            &[ImportItem {
                app_id: "359550".into(),
                link_to_game_id: Some(manual.summary.id),
            }],
        )
        .unwrap();
        assert_eq!(r.linked, 1);
        let linked = library::get_game(&db, manual.summary.id).unwrap();
        assert_eq!(linked.summary.platform_id, "steam");
        assert_eq!(linked.summary.title, "Siege", "user title kept");
        assert_eq!(linked.notes.as_deref(), Some("Main: Ash"));
        assert_eq!(
            linked.launch_uri.as_deref(),
            Some("steam://rungameid/359550")
        );
        assert!(
            linked.launch.is_some(),
            "executable kept for process tracking"
        );
        assert_eq!(library::overview(&db).unwrap().total_games, 1);
    }

    #[test]
    fn imports_uninstalled_games_and_steam_playtime() {
        let (tmp, root) = fake_steam();
        let art = tmp.path().join("artwork");
        let db = Database::open_in_memory().unwrap();
        let scan = do_scan(&root);
        let r = import(
            &db,
            &art,
            &scan,
            &[
                ImportItem {
                    app_id: "292030".into(),
                    link_to_game_id: None,
                },
                ImportItem {
                    app_id: "359550".into(),
                    link_to_game_id: None,
                },
            ],
        )
        .unwrap();
        assert_eq!(r.imported, 2);
        let all = library::query_games(&db, &Default::default()).unwrap();
        let witcher = all
            .iter()
            .find(|g| g.title.starts_with("The Witcher"))
            .unwrap();
        assert!(!witcher.is_installed);
        assert_eq!(
            witcher.playtime_seconds,
            6000 * 60,
            "Steam playtime counts when nothing was tracked"
        );
        let d = library::get_game(&db, witcher.id).unwrap();
        assert_eq!(d.launch_uri.as_deref(), Some("steam://rungameid/292030"));
        assert_eq!(d.external_playtime_seconds, Some(6000 * 60));

        let r6 = all.iter().find(|g| g.title.contains("Rainbow")).unwrap();
        assert!(r6.is_installed);
        assert!(r6
            .last_played_at
            .as_deref()
            .unwrap()
            .starts_with("2025-11-24"));

        // a refresh with an unknown playtime keeps the stored value
        let mut later = do_scan(&root);
        later
            .owned
            .iter_mut()
            .for_each(|o| o.playtime_minutes = None);
        refresh_installed(&db, &art, &later).unwrap();
        assert_eq!(
            library::get_game(&db, witcher.id)
                .unwrap()
                .external_playtime_seconds,
            Some(6000 * 60)
        );
        // still not installed in Steam -> stays "not installed"
        assert!(
            !library::get_game(&db, witcher.id)
                .unwrap()
                .summary
                .is_installed
        );
    }
}
