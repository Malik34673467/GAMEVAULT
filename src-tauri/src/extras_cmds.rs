//! Commands for the extras of 1.0.0: year in review, pictures to share, play times,
//! series, session summary and designs as a file.

use std::path::PathBuf;

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_opener::OpenerExt;

use gamevault_core::services::designs::{self, Design, SavedDesign};
use gamevault_core::services::library::{self, BeatTimes};
use gamevault_core::services::moments::{self, Milestone, SessionSummary};
use gamevault_core::services::saves_mods::safe_name;
use gamevault_core::services::series::{self, Series};
use gamevault_core::services::settings;
use gamevault_core::services::year::{self, YearReview};

use crate::commands::open_url;
use crate::state::{payload, ApiResult, AppState};

#[tauri::command]
pub async fn year_review(state: State<'_, AppState>, year: i64) -> ApiResult<YearReview> {
    state.with_db(move |db| year::review(db, year)).await
}

const MAX_PICTURE: usize = 25 * 1024 * 1024;

/// Where shared pictures go: `Pictures\GAMEVAULT`.
fn pictures_dir<R: Runtime>(app: &AppHandle<R>, state: &AppState) -> PathBuf {
    app.path()
        .picture_dir()
        .unwrap_or_else(|_| state.paths.data_dir.clone())
        .join("GAMEVAULT")
}

/// Saves a picture drawn in the window as PNG. Returns its path.
#[tauri::command]
pub async fn picture_save<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    name: String,
    data: String,
) -> ApiResult<String> {
    let dir = pictures_dir(&app, &state);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|e| payload("validation", Some("unsupported_image"), e.to_string()))?;
    if bytes.len() > MAX_PICTURE || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err(payload(
            "validation",
            Some("unsupported_image"),
            "not a png",
        ));
    }
    let base = safe_name(&name);
    let write = move || -> std::io::Result<String> {
        std::fs::create_dir_all(&dir)?;
        let mut path = dir.join(format!("{base}.png"));
        let mut n = 2;
        while path.exists() {
            path = dir.join(format!("{base} ({n}).png"));
            n += 1;
        }
        std::fs::write(&path, bytes)?;
        Ok(path.to_string_lossy().into_owned())
    };
    tauri::async_runtime::spawn_blocking(write)
        .await
        .map_err(|e| payload("internal", None, e.to_string()))?
        .map_err(|e| payload("io", None, e.to_string()))
}

/// Shows a picture saved by [`picture_save`] in Explorer.
#[tauri::command]
pub async fn picture_reveal<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    path: String,
) -> ApiResult<()> {
    let p = PathBuf::from(&path);
    if p.parent() != Some(pictures_dir(&app, &state).as_path()) || !p.is_file() {
        return Err(payload("file_not_found", None, "not a saved picture"));
    }
    app.opener()
        .reveal_item_in_dir(&p)
        .map_err(|e| payload("open_failed", None, e.to_string()))
}

// ----- How long a game takes --------------------------------------------------------------

#[tauri::command]
pub async fn beat_times_get(state: State<'_, AppState>, game_id: i64) -> ApiResult<BeatTimes> {
    state
        .with_db(move |db| library::beat_times(db, game_id))
        .await
}

#[tauri::command]
pub async fn beat_times_set(
    state: State<'_, AppState>,
    game_id: i64,
    times: BeatTimes,
) -> ApiResult<()> {
    state
        .with_db(move |db| library::set_beat_times(db, game_id, times))
        .await
}

/// Opens the search of howlongtobeat.com in the browser. The site offers no interface for
/// programs, so the user reads the hours there and enters them.
#[tauri::command]
pub async fn beat_times_lookup(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: i64,
) -> ApiResult<()> {
    let title = state
        .with_db(move |db| Ok(library::get_game(db, game_id)?.summary.title))
        .await?;
    open_url(
        &app,
        &format!("https://howlongtobeat.com/?q={}", url_text(&title)),
    )
}

/// Percent-encodes a text for a web address.
fn url_text(s: &str) -> String {
    s.replace(['™', '®', '©'], "")
        .trim()
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// ----- Series --------------------------------------------------------------------------------

#[tauri::command]
pub async fn series_list(state: State<'_, AppState>) -> ApiResult<Vec<Series>> {
    state.with_db(series::list).await
}

/// `name`: the series of this game (`null` = none).
#[tauri::command]
pub async fn series_set(
    state: State<'_, AppState>,
    game_id: i64,
    name: Option<String>,
) -> ApiResult<()> {
    state
        .with_db(move |db| series::set(db, game_id, name.as_deref()))
        .await
}

/// Back to what GAMEVAULT recognises by the title.
#[tauri::command]
pub async fn series_reset(state: State<'_, AppState>, game_id: i64) -> ApiResult<()> {
    state.with_db(move |db| series::reset(db, game_id)).await
}

#[tauri::command]
pub async fn series_rename(
    state: State<'_, AppState>,
    game_ids: Vec<i64>,
    name: String,
) -> ApiResult<()> {
    state
        .with_db(move |db| series::rename(db, &game_ids, &name))
        .await
}

// ----- Special moments ---------------------------------------------------------------------

#[tauri::command]
pub async fn session_summary(
    state: State<'_, AppState>,
    session_id: i64,
) -> ApiResult<SessionSummary> {
    state
        .with_db(move |db| moments::session_summary(db, session_id))
        .await
}

#[tauri::command]
pub async fn milestones_pending(state: State<'_, AppState>) -> ApiResult<Vec<Milestone>> {
    state.with_db(moments::milestones).await
}

#[tauri::command]
pub async fn milestone_seen(
    state: State<'_, AppState>,
    game_id: i64,
    kind: String,
) -> ApiResult<()> {
    state
        .with_db(move |db| moments::milestone_seen(db, game_id, &kind))
        .await
}

// ----- Designs -----------------------------------------------------------------------------

/// `Documents\GAMEVAULT\Designs`, next to the backups.
fn designs_dir(state: &AppState) -> PathBuf {
    state
        .paths
        .default_backup_dir
        .parent()
        .unwrap_or(&state.paths.data_dir)
        .join("Designs")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignOverview {
    folder: String,
    designs: Vec<Design>,
    /// There is a look to go back to.
    previous: bool,
}

#[tauri::command]
pub async fn designs_list(state: State<'_, AppState>) -> ApiResult<DesignOverview> {
    let folder = designs_dir(&state);
    let art = state.paths.artwork_dir.clone();
    state
        .with_db(move |_| {
            Ok(DesignOverview {
                designs: designs::list(&folder),
                previous: designs::has_previous(&art),
                folder: folder.to_string_lossy().into_owned(),
            })
        })
        .await
}

/// Saves the current look as a file.
#[tauri::command]
pub async fn design_save<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    name: String,
) -> ApiResult<SavedDesign> {
    let folder = designs_dir(&state);
    let version = app.package_info().version.to_string();
    state
        .with_db(move |db| {
            let all = settings::get_all(db)?;
            let author = all.get("profileName").and_then(|v| v.as_str());
            designs::save(db, &folder, &name, author.unwrap_or_default(), &version)
        })
        .await
}

/// Reads a design file the user picked, without using it yet.
#[tauri::command]
pub async fn design_read(state: State<'_, AppState>, path: String) -> ApiResult<Design> {
    state
        .with_db(move |_| designs::read(&PathBuf::from(path)))
        .await
}

/// Keeps a design file from elsewhere in the design folder and uses it.
#[tauri::command]
pub async fn design_import(state: State<'_, AppState>, path: String) -> ApiResult<Design> {
    let folder = designs_dir(&state);
    let art = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| {
            let d = designs::add(&folder, &PathBuf::from(path))?;
            designs::apply(db, &art, &designs::locate(&folder, &d.file)?)
        })
        .await
}

#[tauri::command]
pub async fn design_apply(state: State<'_, AppState>, file: String) -> ApiResult<Design> {
    let folder = designs_dir(&state);
    let art = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| designs::apply(db, &art, &designs::locate(&folder, &file)?))
        .await
}

/// Back to the look before the last design.
#[tauri::command]
pub async fn design_undo(state: State<'_, AppState>) -> ApiResult<()> {
    let art = state.paths.artwork_dir.clone();
    state.with_db(move |db| designs::undo(db, &art)).await
}

#[tauri::command]
pub async fn design_remove(state: State<'_, AppState>, file: String) -> ApiResult<()> {
    let folder = designs_dir(&state);
    state
        .with_db(move |_| designs::remove(&folder, &file))
        .await
}

/// Shows a design file in Explorer, ready to be sent.
#[tauri::command]
pub async fn design_reveal(
    app: AppHandle,
    state: State<'_, AppState>,
    file: String,
) -> ApiResult<()> {
    let path = designs::locate(&designs_dir(&state), &file).map_err(crate::state::to_payload)?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|e| payload("open_failed", None, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_become_safe_addresses() {
        assert_eq!(url_text("Baldur's Gate™ 3"), "Baldur%27s%20Gate%203");
        assert_eq!(url_text("a&b=c#d/ü"), "a%26b%3Dc%23d%2F%C3%BC");
    }
}
