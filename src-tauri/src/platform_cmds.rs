//! Commands for platform integrations: scan, import, Steam account and key.

use std::sync::atomic::Ordering;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, State};

use gamevault_core::integrations::{self, steam, steam_web, AdapterInfo};
use gamevault_core::services::import::{self, ImportItem, LibraryScanReport};
use gamevault_core::services::steam::{self as steam_import, ImportReport, IntegrationState};

use crate::background::{self, settings_map, text};
use crate::commands::validation;
use crate::secrets;
use crate::state::{payload, ApiResult, AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationsInfo {
    adapters: Vec<AdapterInfo>,
    states: Vec<IntegrationState>,
    steam_root: Option<String>,
    steam_users: Vec<steam::SteamUser>,
    steam_user: Option<steam::SteamUser>,
    steam_api_key_set: bool,
}

#[tauri::command]
pub async fn integrations_info(state: State<'_, AppState>) -> ApiResult<IntegrationsInfo> {
    let states = state
        .with_db(|db| {
            integrations::SCANNABLE
                .iter()
                .map(|id| steam_import::integration_state(db, id))
                .collect()
        })
        .await?;
    let preferred = state
        .with_db(|db| Ok(text(&settings_map(db), "steamUserId")))
        .await?;
    let (steam_root, users) = tauri::async_runtime::spawn_blocking(|| {
        let root = steam::find_steam_root(&steam::steam_root_candidates());
        let users = root.as_deref().map(steam::read_users).unwrap_or_default();
        (root.map(|p| p.to_string_lossy().into_owned()), users)
    })
    .await
    .unwrap_or((None, Vec::new()));
    Ok(IntegrationsInfo {
        adapters: integrations::adapters(),
        states,
        steam_root,
        steam_user: steam::pick_user(&users, preferred.as_deref()),
        steam_users: users,
        steam_api_key_set: secrets::steam_key().is_some(),
    })
}

/// Stores (or removes) the Steam Web API key after checking it once.
#[tauri::command]
pub async fn steam_set_api_key(state: State<'_, AppState>, key: Option<String>) -> ApiResult<()> {
    let Some(key) = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) else {
        secrets::set_steam_key(None).map_err(|e| payload("io", Some("credential_store"), e))?;
        return Ok(());
    };
    if !steam_web::check_key_format(&key) {
        return Err(validation("key", "invalid_api_key"));
    }
    let preferred = state
        .with_db(|db| Ok(text(&settings_map(db), "steamUserId")))
        .await?;
    let http = state.http.clone();
    let check = key.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let root = steam::find_steam_root(&steam::steam_root_candidates());
        let user = root
            .as_deref()
            .and_then(|r| steam::pick_user(&steam::read_users(r), preferred.as_deref()));
        match user {
            // Verify with the real account; a private profile still means the key works.
            Some(u) => match steam_web::owned_games(&*http, &check, &u.steam_id64) {
                Ok(_) | Err(steam_web::WebError::Private) => Ok(()),
                Err(e) => Err(e),
            },
            None => Ok(()),
        }
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?;
    if let Err(e) = result {
        return Err(payload(
            "validation",
            Some(e.reason()),
            "steam api key check failed",
        ));
    }
    secrets::set_steam_key(Some(&key)).map_err(|e| payload("io", Some("credential_store"), e))?;
    log::info!("steam web api key stored");
    Ok(())
}

/// Scans all enabled platforms (read-only). Progress: `gv://library-scan`.
#[tauri::command]
pub async fn library_scan<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> ApiResult<LibraryScanReport> {
    let db = state.db()?;
    let http = state.http.clone();
    let cancel = state.scan_cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let emitter = app.clone();
    let (scan, web_error) = tauri::async_runtime::spawn_blocking(move || {
        background::full_scan(&db, &*http, &cancel, &|p| {
            let _ = emitter.emit("gv://library-scan", p);
        })
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?;
    *state.last_scan.lock().unwrap_or_else(|p| p.into_inner()) =
        Some((scan.clone(), web_error.clone()));
    state
        .with_db(move |db| import::discover(db, &scan, web_error))
        .await
}

#[tauri::command]
pub async fn library_scan_cancel(state: State<'_, AppState>) -> ApiResult<()> {
    state.scan_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

/// Imports the selected games of the last scan, then loads artwork in the background.
#[tauri::command]
pub async fn library_import(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<ImportItem>,
) -> ApiResult<ImportReport> {
    let (scan, _) = state
        .last_scan
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .ok_or_else(|| payload("validation", Some("scan_required"), "no scan yet"))?;
    let art = state.paths.artwork_dir.clone();
    let report = state
        .with_db(move |db| import::import(db, &art, &scan, &items))
        .await?;
    let _ = app.emit("gv://library-changed", ());
    // Newly imported Roblox games get their play time from the logs right away.
    background::spawn("roblox", &app, background::sync_roblox_playtime);
    background::spawn("enrich", &app, background::enrich);
    // Steam screenshots can now be matched to the new games.
    background::spawn("media", &app, |app| {
        background::scan_media(app);
    });
    Ok(report)
}

/// Starts artwork/metadata lookups now (e.g. after turning online lookups on).
#[tauri::command]
pub async fn enrich_start(app: AppHandle) -> ApiResult<()> {
    background::spawn("enrich", &app, background::enrich);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobsState {
    enrich: bool,
    achievements: bool,
    media: bool,
    backup: bool,
}

#[tauri::command]
pub async fn jobs_state(state: State<'_, AppState>) -> ApiResult<JobsState> {
    Ok(JobsState {
        enrich: state.jobs.enrich.is_running(),
        achievements: state.jobs.achievements.is_running(),
        media: state.jobs.media.is_running(),
        backup: state.jobs.backup.is_running(),
    })
}

/// Adds a Roblox experience from a link or place ID.
#[tauri::command]
pub async fn roblox_add(
    app: AppHandle,
    state: State<'_, AppState>,
    input: String,
) -> ApiResult<i64> {
    let db = state
        .db
        .clone()
        .ok_or_else(|| payload("internal", Some("no_database"), "database unavailable"))?;
    let http = state.http.clone();
    let id = tauri::async_runtime::spawn_blocking(move || {
        gamevault_core::services::roblox::add_by_input(&db, &*http, &input)
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?
    .map_err(|e| gamevault_core::ErrorPayload::from(&e))?;
    let _ = app.emit("gv://library-changed", ());
    crate::background::spawn("roblox", &app, crate::background::sync_roblox_playtime);
    crate::background::spawn("enrich", &app, crate::background::enrich);
    Ok(id)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicCatalogStatus {
    pub caches: Vec<gamevault_core::integrations::epic_catalog::CacheReport>,
    pub epic_games: usize,
    pub matched: usize,
    /// Epic games without a catalog entry (first 20 titles).
    pub unmatched: Vec<String>,
    /// Catalog entries with a similar title (helps to see why nothing matched).
    pub similar: Vec<String>,
    pub addons: usize,
}

/// Why Epic games have no pictures: which catalog caches exist and what matched.
#[tauri::command]
pub async fn epic_catalog_status(state: State<'_, AppState>) -> ApiResult<EpicCatalogStatus> {
    use gamevault_core::integrations::epic_catalog;
    state
        .with_db(|db| {
            let (items, caches) = epic_catalog::load_with_report();
            let games = gamevault_core::services::dlc::epic_games(db)?;
            let unmatched: Vec<String> = games
                .iter()
                .filter(|(_, app, title, cat)| {
                    epic_catalog::find_game(&items, app, title, cat.as_deref()).is_none()
                })
                .map(|(_, _, t, _)| t.clone())
                .collect();
            let norm = gamevault_core::integrations::steam_web::normalize_title;
            let similar: Vec<String> = unmatched
                .iter()
                .filter_map(|u| norm(u).split_whitespace().next().map(str::to_string))
                .flat_map(|w| {
                    items
                        .iter()
                        .filter(move |i| norm(&i.title).contains(&w))
                        .map(|i| {
                            format!("{}{}", i.title, if i.is_addon { " (Add-on)" } else { "" })
                        })
                })
                .take(12)
                .collect();
            Ok(EpicCatalogStatus {
                similar,
                addons: items.iter().filter(|i| i.is_addon).count(),
                caches,
                epic_games: games.len(),
                matched: games.len() - unmatched.len(),
                unmatched: unmatched.into_iter().take(20).collect(),
            })
        })
        .await
}
