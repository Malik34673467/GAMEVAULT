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

/// Steam badges of one game (from the last Steam Web API sync).
#[tauri::command]
pub async fn game_badges(
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<achievements::GameBadges> {
    state
        .with_db(move |db| achievements::game_badges(db, game_id))
        .await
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

/// The Steam account's owned games (Web API) – needs key + Steam user.
fn steam_owned(
    app: &AppHandle,
) -> ApiResult<(
    Vec<gamevault_core::integrations::steam::OwnedGame>,
    std::collections::HashSet<String>,
)> {
    use gamevault_core::integrations::{steam, steam_web};
    let key = secrets::steam_key().ok_or_else(|| {
        payload(
            "validation",
            Some("api_key_missing"),
            "no steam web api key",
        )
    })?;
    let state = app.state::<AppState>();
    let db = state.db()?;
    let m = background::settings_map(&db);
    let root = steam::find_steam_root(&steam::steam_root_candidates())
        .ok_or_else(|| payload("validation", Some("steam_not_found"), "steam not found"))?;
    let user = steam::pick_user(
        &steam::read_users(&root),
        background::text(&m, "steamUserId").as_deref(),
    )
    .ok_or_else(|| payload("validation", Some("steam_user_missing"), "no steam user"))?;
    steam_web::owned_games_with_stats(&*state.http, &key, &user.steam_id64)
        .map_err(|e| payload("validation", Some(e.reason()), "steam owned games"))
}

/// Why GAMEVAULT's achievement numbers differ from the Steam profile.
#[tauri::command]
pub async fn achievements_coverage(app: AppHandle) -> ApiResult<achievements::Coverage> {
    tauri::async_runtime::spawn_blocking(move || {
        let (owned, stats) = steam_owned(&app)?;
        let db = app.state::<AppState>().db()?;
        achievements::coverage(&db, &owned, &stats).map_err(|e| ErrorPayload::from(&e))
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))?
}

/// Adds the given owned Steam games to the library and loads their achievements.
#[tauri::command]
pub async fn achievements_import_missing(app: AppHandle, app_ids: Vec<String>) -> ApiResult<usize> {
    if app_ids.len() > 5000 {
        return Err(payload(
            "validation",
            Some("too_many"),
            app_ids.len().to_string(),
        ));
    }
    let a = app.clone();
    let n = tauri::async_runtime::spawn_blocking(move || {
        let (owned, _) = steam_owned(&a)?;
        let db = a.state::<AppState>().db()?;
        gamevault_core::services::steam::import_owned(&db, &owned, &app_ids)
            .map_err(|e| ErrorPayload::from(&e))
    })
    .await
    .map_err(|e| payload("internal", None, e.to_string()))??;
    if n > 0 {
        background::spawn("enrich", &app, background::enrich);
        let a2 = app.clone();
        std::thread::spawn(move || {
            background::sync_achievements(&a2, None, 5000);
        });
    }
    Ok(n)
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
