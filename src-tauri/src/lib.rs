// Command errors carry a full, structured payload for the UI; boxing them adds nothing here.
#![allow(clippy::result_large_err)]

//! GAMEVAULT desktop shell (Tauri 2).

mod background;
mod commands;
mod state;
mod updater;

#[cfg(test)]
mod ipc_tests;

use std::sync::Arc;

use gamevault_core::{Database, ErrorPayload};
use tauri::Manager;

use state::{AppPaths, AppState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(5 * 1024 * 1024)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let log_dir = app.path().app_log_dir()?;
            let paths = AppPaths {
                db_file: data_dir.join("gamevault.db"),
                artwork_dir: data_dir.join("artwork"),
                log_dir,
                data_dir,
            };
            log::info!("GAMEVAULT {} starting", app.package_info().version);

            let (db, startup_error) = match Database::open(&paths.db_file) {
                Ok(db) => (Some(Arc::new(db)), None),
                Err(e) => {
                    log::error!("database could not be opened: {e}");
                    (None, Some(ErrorPayload::from(&e)))
                }
            };
            app.manage(AppState {
                db,
                startup_error,
                paths,
                launch_guard: Arc::default(),
                tracker: Arc::default(),
                scan_cancel: Arc::default(),
                last_scan: Arc::default(),
                pending_update: Default::default(),
            });
            background::start_tracking(app.handle());
            background::refresh_steam(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::app_open_folder,
            commands::settings_get_all,
            commands::settings_set,
            commands::settings_reset,
            commands::library_platforms,
            commands::library_query,
            commands::library_overview,
            commands::library_genres,
            commands::library_tags,
            commands::game_get,
            commands::game_check_executable,
            commands::game_add_manual,
            commands::game_update,
            commands::game_update_personal,
            commands::game_set_favorite,
            commands::game_remove,
            commands::game_launch,
            commands::game_open_folder,
            commands::artwork_set_custom,
            commands::artwork_reset,
            commands::collections_list,
            commands::collection_create,
            commands::collection_rename,
            commands::collection_delete,
            commands::collections_reorder,
            commands::collection_add_games,
            commands::collection_remove_game,
            commands::collection_set_cover,
            commands::notifications_list,
            commands::notifications_mark_read,
            commands::notifications_clear,
            commands::integrations_info,
            commands::steam_scan,
            commands::steam_scan_cancel,
            commands::steam_import,
            commands::tracking_running,
            commands::sessions_list,
            commands::session_delete,
            commands::session_correct,
            updater::update_status,
            updater::update_check,
            updater::update_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while building GAMEVAULT")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                background::stop_tracking(app);
            }
        });
}
