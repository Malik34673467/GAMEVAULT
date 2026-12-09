//! Commands for statistics, achievements and personal challenges.

use tauri::{AppHandle, Manager, State};

use gamevault_core::services::achievements::{self, Achievement, Overview, SyncReport};
use gamevault_core::services::challenges::{self, Challenge, ChallengeInput};
use gamevault_core::services::stats::{self, Bucket, Dashboard, SessionPage, StatsRange};
use gamevault_core::ErrorPayload;

use crate::background;
use crate::secrets;
use crate::state::{payload, ApiResult, AppState};

#[tauri::command]
pub async fn stats_dashboard(
    state: State<'_, AppState>,
    range: StatsRange,
) -> ApiResult<Dashboard> {
    state.with_db(move |db| stats::dashboard(db, &range)).await
}

#[tauri::command]
pub async fn stats_calendar(
    state: State<'_, AppState>,
    range: StatsRange,
) -> ApiResult<Vec<Bucket>> {
    state.with_db(move |db| stats::calendar(db, &range)).await
}

#[tauri::command]
pub async fn stats_sessions(
    state: State<'_, AppState>,
    range: StatsRange,
    game_id: Option<i64>,
    limit: i64,
    offset: i64,
) -> ApiResult<SessionPage> {
    state
        .with_db(move |db| stats::sessions(db, &range, game_id, limit, offset))
        .await
}

#[tauri::command]
pub async fn achievements_overview(state: State<'_, AppState>) -> ApiResult<Overview> {
    state.with_db(achievements::overview).await
}

#[tauri::command]
pub async fn dlcs_for_game(
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<Vec<gamevault_core::services::dlc::Dlc>> {
    state
        .with_db(move |db| gamevault_core::services::dlc::list(db, game_id))
        .await
}

/// Opens a Steam DLC's store page in the Steam client.
#[tauri::command]
pub async fn dlc_open_store(external_id: String) -> ApiResult<()> {
    if external_id.is_empty()
        || external_id.len() > 12
        || !external_id.chars().all(|c| c.is_ascii_digit())
    {
        return Err(payload("validation", Some("invalid"), "invalid app id"));
    }
    gamevault_core::services::launch::system_open_uri(&format!("steam://store/{external_id}"))
        .map_err(|e| payload("internal", Some("open_failed"), e.to_string()))
}

#[tauri::command]
pub async fn steam_profile(
    state: State<'_, AppState>,
) -> ApiResult<Option<achievements::SteamProfile>> {
    state.with_db(achievements::steam_profile).await
}

#[tauri::command]
pub async fn achievements_for_game(
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<Vec<Achievement>> {
    state
        .with_db(move |db| achievements::for_game(db, game_id))
        .await
}

/// Synchronizes Steam achievements now. Needs the user's Steam Web API key.
#[tauri::command]
pub async fn achievements_sync(
    app: AppHandle,
    game_id: Option<i64>,
    force: Option<bool>,
) -> ApiResult<SyncReport> {
    if secrets::steam_key().is_none() {
        return Err(payload(
            "validation",
            Some("api_key_missing"),
            "no steam web api key",
        ));
    }
    if force.unwrap_or(false) {
        if let Some(db) = app.state::<AppState>().db.clone() {
            achievements::reset_sync(&db, game_id).map_err(|e| ErrorPayload::from(&e))?;
        }
    }
    tauri::async_runtime::spawn_blocking(move || background::sync_achievements(&app, game_id, 5000))
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .ok_or_else(|| {
            payload(
                "busy",
                Some("sync_unavailable"),
                "achievement sync not possible right now",
            )
        })
}

#[tauri::command]
pub async fn achievements_sync_cancel(state: State<'_, AppState>) -> ApiResult<()> {
    state
        .jobs
        .achievements
        .cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub async fn challenges_list(
    state: State<'_, AppState>,
    game_id: Option<i64>,
) -> ApiResult<Vec<Challenge>> {
    state.with_db(move |db| challenges::list(db, game_id)).await
}

#[tauri::command]
pub async fn challenge_create(
    state: State<'_, AppState>,
    input: ChallengeInput,
) -> ApiResult<Challenge> {
    state.with_db(move |db| challenges::create(db, input)).await
}

#[tauri::command]
pub async fn challenge_update(
    state: State<'_, AppState>,
    id: i64,
    input: ChallengeInput,
) -> ApiResult<Challenge> {
    state
        .with_db(move |db| challenges::update(db, id, input))
        .await
}

#[tauri::command]
pub async fn challenge_set_done(
    state: State<'_, AppState>,
    id: i64,
    done: bool,
) -> ApiResult<Challenge> {
    state
        .with_db(move |db| challenges::set_done(db, id, done))
        .await
}

#[tauri::command]
pub async fn challenge_delete(state: State<'_, AppState>, id: i64) -> ApiResult<()> {
    state.with_db(move |db| challenges::delete(db, id)).await
}
