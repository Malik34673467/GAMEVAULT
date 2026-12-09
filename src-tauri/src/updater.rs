//! Auto-updater (GitHub Releases). Checks are explicit and visible to the user:
//! only the version file of the GAMEVAULT release page is requested – no library data
//! is ever sent. Updates are verified with GAMEVAULT's public signing key before install.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_updater::UpdaterExt;

use crate::state::{payload, ApiResult, AppState};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub configured: bool,
    pub current_version: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

/// The updater is ready once a signing key and a real release address are set.
fn is_configured<R: Runtime>(app: &AppHandle<R>) -> bool {
    let cfg = app.config();
    let Some(updater) = cfg.plugins.0.get("updater") else {
        return false;
    };
    let pubkey_ok = updater
        .get("pubkey")
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let endpoints_ok = updater
        .get("endpoints")
        .and_then(|v| v.as_array())
        .map(|a| {
            !a.is_empty()
                && a.iter()
                    .all(|e| e.as_str().map(|s| !s.contains("OWNER")).unwrap_or(false))
        })
        .unwrap_or(false);
    pubkey_ok && endpoints_ok
}

#[tauri::command]
pub async fn update_status<R: Runtime>(app: AppHandle<R>) -> ApiResult<UpdateStatus> {
    Ok(UpdateStatus {
        configured: is_configured(&app),
        current_version: app.package_info().version.to_string(),
    })
}

#[tauri::command]
pub async fn update_check<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> ApiResult<Option<UpdateInfo>> {
    if !is_configured(&app) {
        return Err(payload(
            "update",
            Some("not_configured"),
            "updater has no pubkey/endpoint",
        ));
    }
    let updater = app
        .updater()
        .map_err(|e| payload("update", Some("check_failed"), e.to_string()))?;
    let found = updater.check().await.map_err(|e| {
        log::warn!("update check failed: {e}");
        payload("update", Some("check_failed"), e.to_string())
    })?;
    let info = found.as_ref().map(|u| UpdateInfo {
        current_version: u.current_version.clone(),
        version: u.version.clone(),
        notes: u.body.clone(),
        date: u.date.map(|d| d.to_string()),
    });
    if let Some(i) = &info {
        log::info!("update available: {} -> {}", i.current_version, i.version);
    }
    *state
        .pending_update
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = found;
    Ok(info)
}

/// Downloads, verifies and installs the pending update, then restarts GAMEVAULT.
/// Progress is sent as `gv://update-progress` events.
#[tauri::command]
pub async fn update_install<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> ApiResult<()> {
    let update = state
        .pending_update
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take()
        .ok_or_else(|| payload("update", Some("no_update"), "no pending update"))?;
    install(&app, update).await
}

async fn install<R: Runtime>(
    app: &AppHandle<R>,
    update: tauri_plugin_updater::Update,
) -> ApiResult<()> {
    let emitter = app.clone();
    let mut downloaded: u64 = 0;
    let _ = app.emit("gv://update-installing", &update.version);
    // Close play sessions cleanly first: on Windows the installer ends this process.
    crate::background::stop_tracking_for(&app.state::<AppState>());
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = emitter.emit("gv://update-progress", Progress { downloaded, total });
            },
            || log::info!("update downloaded, installing"),
        )
        .await
        .map_err(|e| {
            log::error!("update install failed: {e}");
            payload("update", Some("install_failed"), e.to_string())
        })?;
    app.restart();
}

/// Regular check while GAMEVAULT runs (also in the tray). Tells the window,
/// shows a Windows notification when the window is hidden, and installs right
/// away if the user chose automatic updates and no game is running.
pub async fn background_check(app: AppHandle, just_started: bool) {
    if !is_configured(&app) {
        return;
    }
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => {
            log::warn!("updater unavailable: {e}");
            return;
        }
    };
    let found = match updater.check().await {
        Ok(Some(u)) => u,
        Ok(None) => return,
        Err(e) => {
            log::info!("background update check failed: {e}");
            return;
        }
    };
    let info = UpdateInfo {
        current_version: found.current_version.clone(),
        version: found.version.clone(),
        notes: found.body.clone(),
        date: found.date.map(|d| d.to_string()),
    };
    log::info!(
        "update available: {} -> {}",
        info.current_version,
        info.version
    );
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let m = crate::background::settings_map(&db);
    let auto = crate::background::flag(&m, "autoInstallUpdates");
    let playing = !state
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .is_empty();
    let hidden = crate::shell::window_hidden(&app);
    if auto && !playing && (just_started || hidden) {
        log::info!("installing update {} automatically", info.version);
        if let Err(e) = install(&app, found).await {
            let _ = app.emit("gv://update-failed", e);
        }
        return;
    }
    *state
        .pending_update
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = Some(found);
    let _ = app.emit("gv://update-available", &info);
    if hidden {
        let de = crate::background::language(&m) == "de";
        let (title, body) = if de {
            (
                format!("GAMEVAULT {} ist da", info.version),
                "Öffne GAMEVAULT, um das Update zu installieren.".to_string(),
            )
        } else {
            (
                format!("GAMEVAULT {} is available", info.version),
                "Open GAMEVAULT to install the update.".to_string(),
            )
        };
        crate::shell::notify(&app, "notifyUpdates", &title, &body);
    }
}
