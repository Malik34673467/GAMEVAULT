//! Application state shared by all commands.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use gamevault_core::integrations::steam::SteamScan;
use gamevault_core::services::launch::LaunchGuard;
use gamevault_core::tracking::Tracker;
use gamevault_core::{CoreError, CoreResult, Database, ErrorPayload};

pub struct AppPaths {
    pub data_dir: PathBuf,
    pub db_file: PathBuf,
    pub artwork_dir: PathBuf,
    pub log_dir: PathBuf,
}

pub struct AppState {
    /// `None` if the database could not be opened – the UI then shows a
    /// recovery screen instead of crashing.
    pub db: Option<Arc<Database>>,
    pub startup_error: Option<ErrorPayload>,
    pub paths: AppPaths,
    pub launch_guard: Arc<LaunchGuard>,
    /// Playtime tracker, shared with the background monitoring thread.
    pub tracker: Arc<Mutex<Tracker>>,
    /// Set to stop a running Steam scan.
    pub scan_cancel: Arc<AtomicBool>,
    /// The last Steam scan – imports only use games from it, never paths from the UI.
    pub last_scan: Arc<Mutex<Option<SteamScan>>>,
    /// An update found by the last check, ready to install.
    pub pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
}

/// Builds an error payload for errors that originate in the desktop layer.
pub fn payload(code: &str, reason: Option<&str>, technical: impl Into<String>) -> ErrorPayload {
    ErrorPayload {
        code: code.into(),
        reason: reason.map(Into::into),
        field: None,
        existing_id: None,
        existing_title: None,
        technical: technical.into(),
    }
}

pub type ApiResult<T> = Result<T, ErrorPayload>;

pub fn to_payload(e: CoreError) -> ErrorPayload {
    match &e {
        CoreError::Validation { .. }
        | CoreError::Duplicate { .. }
        | CoreError::PossibleDuplicate { .. }
        | CoreError::Busy => log::info!("request rejected: {e}"),
        _ => log::error!("{e}"),
    }
    ErrorPayload::from(&e)
}

impl AppState {
    pub fn db(&self) -> ApiResult<Arc<Database>> {
        self.db.clone().ok_or_else(|| ErrorPayload {
            code: "database_unavailable".into(),
            reason: None,
            field: None,
            existing_id: None,
            existing_title: None,
            technical: self
                .startup_error
                .as_ref()
                .map(|e| e.technical.clone())
                .unwrap_or_else(|| "database not initialized".into()),
        })
    }

    /// Runs a database operation on a background thread so the UI never blocks.
    pub async fn with_db<T, F>(&self, f: F) -> ApiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&Database) -> CoreResult<T> + Send + 'static,
    {
        let db = self.db()?;
        tauri::async_runtime::spawn_blocking(move || f(&db))
            .await
            .map_err(|e| {
                log::error!("background task failed: {e}");
                ErrorPayload {
                    code: "internal".into(),
                    reason: None,
                    field: None,
                    existing_id: None,
                    existing_title: None,
                    technical: e.to_string(),
                }
            })?
            .map_err(to_payload)
    }
}
