//! One import flow for all platforms: scan → review → import selected games.
//! Imports only ever use games the last scan really found – never paths sent by the UI.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::integrations::steam::{LibraryInfo, OwnedSource, SteamScan, SteamUser};
use crate::integrations::{AdapterResult, DetectStatus};
use crate::services::steam::{self as steam_import, GameRef, ImportReport};
use crate::services::{notifications, platforms};

/// Everything one scan found. Kept by the desktop layer until the next scan.
#[derive(Debug, Clone, Default)]
pub struct FullScan {
    pub steam: Option<SteamScan>,
    pub steam_status: Option<DetectStatus>,
    pub others: Vec<AdapterResult>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub platform_id: String,
    pub external_id: String,
    pub title: String,
    pub install_dir: Option<String>,
    pub size_bytes: Option<i64>,
    pub installed: bool,
    /// Launcher playtime in minutes, where known.
    pub playtime_minutes: Option<i64>,
    pub existing: Option<GameRef>,
    pub possible_match: Option<GameRef>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformState {
    pub platform_id: String,
    pub status: DetectStatus,
    pub found: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SteamInfo {
    pub steam_root: Option<String>,
    pub libraries: Vec<LibraryInfo>,
    pub user: Option<SteamUser>,
    pub owned_source: OwnedSource,
    pub unreadable_manifests: usize,
    pub appinfo_unsupported: bool,
    /// Set when the complete library could not be read online (reason key).
    pub web_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryScanReport {
    pub platforms: Vec<PlatformState>,
    pub games: Vec<Candidate>,
    pub steam: Option<SteamInfo>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportItem {
    pub platform_id: String,
    pub external_id: String,
    #[serde(default)]
    pub link_to_game_id: Option<i64>,
}

/// Annotates a scan with what is already in the library.
pub fn discover(
    db: &Database,
    scan: &FullScan,
    steam_web_error: Option<String>,
) -> CoreResult<LibraryScanReport> {
    let mut platforms_out = Vec::new();
    let mut games = Vec::new();
    let mut steam_info = None;

    if let Some(status) = scan.steam_status {
        let mut found = 0;
        if let Some(s) = &scan.steam {
            let report = steam_import::discover(db, s.clone())?;
            let conn = db.conn()?;
            for d in &report.games {
                let playtime = s
                    .owned
                    .iter()
                    .find(|o| o.app_id == d.game.app_id)
                    .and_then(|o| o.playtime_minutes);
                games.push(Candidate {
                    platform_id: "steam".into(),
                    external_id: d.game.app_id.clone(),
                    title: d.game.name.clone(),
                    install_dir: Some(d.game.install_dir.clone()),
                    size_bytes: d.game.size_bytes,
                    installed: true,
                    playtime_minutes: playtime,
                    existing: d.existing.clone(),
                    possible_match: d.possible_match.clone(),
                });
            }
            for o in s
                .owned
                .iter()
                .filter(|o| !s.games.iter().any(|g| g.app_id == o.app_id))
            {
                let existing = platforms::existing_game(&conn, "steam", &o.app_id)?;
                let possible = if existing.is_none() {
                    steam_import::possible_match_for(&conn, &o.app_id, &o.name, None)?
                } else {
                    None
                };
                games.push(Candidate {
                    platform_id: "steam".into(),
                    external_id: o.app_id.clone(),
                    title: o.name.clone(),
                    install_dir: None,
                    size_bytes: None,
                    installed: false,
                    playtime_minutes: o.playtime_minutes,
                    existing,
                    possible_match: possible,
                });
            }
            found = report.games.len()
                + games
                    .iter()
                    .filter(|g| g.platform_id == "steam" && !g.installed)
                    .count();
            steam_info = Some(SteamInfo {
                steam_root: s.steam_root.clone(),
                libraries: s.libraries.clone(),
                user: s.user.clone(),
                owned_source: s.owned_source,
                unreadable_manifests: s.unreadable_manifests,
                appinfo_unsupported: s.appinfo_unsupported,
                web_error: steam_web_error,
            });
        }
        platforms_out.push(PlatformState {
            platform_id: "steam".into(),
            status,
            found,
            skipped: scan
                .steam
                .as_ref()
                .map(|s| s.unreadable_manifests)
                .unwrap_or(0),
        });
    }

    let conn = db.conn()?;
    for r in &scan.others {
        platforms_out.push(PlatformState {
            platform_id: r.platform_id.clone(),
            status: r.status,
            found: r.games.len(),
            skipped: r.skipped,
        });
        for g in &r.games {
            let existing = platforms::existing_game(&conn, &g.platform_id, &g.external_id)?;
            let possible = if existing.is_none() {
                platforms::possible_match(&conn, g)?
            } else {
                None
            };
            games.push(Candidate {
                platform_id: g.platform_id.clone(),
                external_id: g.external_id.clone(),
                title: g.title.clone(),
                install_dir: g.install_dir.clone(),
                size_bytes: g.size_bytes,
                installed: true,
                playtime_minutes: None,
                existing,
                possible_match: possible,
            });
        }
    }
    games.sort_by_key(|a| a.title.to_lowercase());
    Ok(LibraryScanReport {
        platforms: platforms_out,
        games,
        steam: steam_info,
        cancelled: scan.cancelled,
    })
}

/// Remembers what each launcher reported (shown in the settings).
pub fn record_states(db: &Database, scan: &FullScan) -> CoreResult<()> {
    if scan.cancelled {
        return Ok(());
    }
    let conn = db.conn()?;
    if let Some(s) = &scan.steam {
        steam_import::record_scan(&conn, s)?;
    }
    for r in &scan.others {
        platforms::record_scan(&conn, r)?;
    }
    Ok(())
}

/// Imports the selected games of the last scan.
pub fn import(
    db: &Database,
    artwork_dir: &Path,
    scan: &FullScan,
    items: &[ImportItem],
) -> CoreResult<ImportReport> {
    let mut total = ImportReport::default();

    let steam_items: Vec<steam_import::ImportItem> = items
        .iter()
        .filter(|i| i.platform_id == "steam")
        .map(|i| steam_import::ImportItem {
            app_id: i.external_id.clone(),
            link_to_game_id: i.link_to_game_id,
        })
        .collect();
    if !steam_items.is_empty() {
        let s = scan
            .steam
            .as_ref()
            .ok_or(CoreError::validation("platformId", "scan_required"))?;
        add(
            &mut total,
            steam_import::import(db, artwork_dir, s, &steam_items)?,
        );
    }

    let others: Vec<&ImportItem> = items.iter().filter(|i| i.platform_id != "steam").collect();
    if !others.is_empty() {
        let mut report = ImportReport::default();
        let mut conn = db.conn()?;
        let tx = conn.transaction()?;
        for item in others {
            let g = scan
                .others
                .iter()
                .filter(|r| r.platform_id == item.platform_id)
                .flat_map(|r| r.games.iter())
                .find(|g| g.external_id == item.external_id)
                .ok_or(CoreError::validation("externalId", "not_found"))?;
            platforms::import_one(&tx, g, item.link_to_game_id, &mut report)?;
        }
        for r in &scan.others {
            platforms::record_scan(&tx, r)?;
        }
        if report.imported + report.linked > 0 {
            notifications::push(
                &tx,
                "platform_import",
                serde_json::json!({ "count": report.imported + report.linked }),
            )?;
        }
        tx.commit()?;
        add(&mut total, report);
    }
    // Keep install states of everything else up to date.
    add(&mut total, refresh(db, artwork_dir, scan)?);
    Ok(total)
}

/// Updates games already in the library from a scan. Creates nothing.
pub fn refresh(db: &Database, artwork_dir: &Path, scan: &FullScan) -> CoreResult<ImportReport> {
    let mut total = ImportReport::default();
    if scan.cancelled {
        return Ok(total);
    }
    if let Some(s) = &scan.steam {
        let r = steam_import::refresh_installed(db, artwork_dir, s)?;
        total.marked_uninstalled += r.marked_uninstalled;
    }
    let r = platforms::refresh(db, &scan.others)?;
    total.marked_uninstalled += r.marked_uninstalled;
    Ok(total)
}

fn add(total: &mut ImportReport, r: ImportReport) {
    total.imported += r.imported;
    total.linked += r.linked;
    total.updated += r.updated;
    total.marked_uninstalled += r.marked_uninstalled;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::steam::{self, tests::fake_steam};
    use crate::integrations::DetectedGame;
    use crate::services::library;
    use std::sync::atomic::AtomicBool;

    fn full_scan(root: &Path) -> FullScan {
        let epic = AdapterResult::found(
            "epic",
            vec![DetectedGame {
                platform_id: "epic".into(),
                external_id: "Fortnite".into(),
                title: "Fortnite".into(),
                install_dir: Some("C:\\Epic\\Fortnite".into()),
                executable: None,
                working_dir: None,
                launch_uri: Some(
                    "com.epicgames.launcher://apps/Fortnite?action=launch&silent=true".into(),
                ),
                size_bytes: Some(10),
            }],
            0,
        );
        FullScan {
            steam: Some(steam::scan(
                &[root.to_path_buf()],
                &[],
                &AtomicBool::new(false),
                &|_| {},
            )),
            steam_status: Some(DetectStatus::Found),
            others: vec![epic, AdapterResult::new("gog", DetectStatus::NotInstalled)],
            cancelled: false,
        }
    }

    #[test]
    fn one_review_list_for_all_platforms() {
        let (tmp, root) = fake_steam();
        let db = Database::open_in_memory().unwrap();
        let scan = full_scan(&root);
        let report = discover(&db, &scan, None).unwrap();
        record_states(&db, &scan).unwrap();
        assert_eq!(
            crate::services::steam::integration_state(&db, "gog")
                .unwrap()
                .status
                .as_deref(),
            Some("not_found")
        );
        assert_eq!(report.platforms.len(), 3);
        assert_eq!(
            report.platforms[0].found, 5,
            "3 installed + 2 owned Steam games"
        );
        assert_eq!(report.platforms[2].status, DetectStatus::NotInstalled);
        assert_eq!(report.games.len(), 6);
        assert_eq!(report.games.iter().filter(|g| !g.installed).count(), 2);
        assert_eq!(
            report.steam.as_ref().unwrap().owned_source,
            OwnedSource::Local
        );

        let items: Vec<ImportItem> = report
            .games
            .iter()
            .map(|g| ImportItem {
                platform_id: g.platform_id.clone(),
                external_id: g.external_id.clone(),
                link_to_game_id: None,
            })
            .collect();
        let r = import(&db, &tmp.path().join("art"), &scan, &items).unwrap();
        assert_eq!(r.imported, 6);
        assert_eq!(library::overview(&db).unwrap().total_games, 6);

        let again = discover(&db, &scan, None).unwrap();
        assert!(again.games.iter().all(|g| g.existing.is_some()));
        // importing again duplicates nothing
        import(&db, &tmp.path().join("art"), &scan, &items).unwrap();
        assert_eq!(library::overview(&db).unwrap().total_games, 6);

        let bad = [ImportItem {
            platform_id: "epic".into(),
            external_id: "Nope".into(),
            link_to_game_id: None,
        }];
        assert!(import(&db, &tmp.path().join("art"), &scan, &bad).is_err());
    }
}
