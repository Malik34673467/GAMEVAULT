// Command errors carry a full, structured payload for the UI; boxing them adds nothing here.
#![allow(clippy::result_large_err)]

//! GAMEVAULT desktop shell (Tauri 2).

mod app_icon;
mod automation_engine;
mod background;
mod backup_cmds;
mod commands;
mod discord;
mod downloads_cmds;
mod extras_cmds;
mod guardian_cmds;
mod insight_cmds;
mod media_cmds;
mod minecraft_cmds;
mod mods_background;
mod pc_cmds;
mod platform_cmds;
pub mod remote;
mod saves_cmds;
mod secrets;
mod shell;
mod state;
mod updater;

#[cfg(test)]
mod ipc_tests;

use std::sync::Arc;

use gamevault_core::http::NetHttp;
use gamevault_core::services::backup;
use gamevault_core::{Database, ErrorPayload};
use tauri::Manager;

use state::{AppPaths, AppState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // A second start (e.g. desktop icon while GAMEVAULT sits in the tray)
        // only brings the running window to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            shell::show_main(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(5 * 1024 * 1024)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // Required for `app.updater()` – without it the update check cannot run.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![shell::MINIMIZED_ARG]),
        ))
        .plugin(shell::shortcut_plugin())
        .on_window_event(shell::on_window_event)
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let log_dir = app.path().app_log_dir()?;
            let documents = app
                .path()
                .document_dir()
                .or_else(|_| app.path().home_dir())
                .unwrap_or_else(|_| data_dir.clone());
            let paths = AppPaths {
                db_file: data_dir.join("gamevault.db"),
                artwork_dir: data_dir.join("artwork"),
                thumbs_dir: data_dir.join("thumbs"),
                default_backup_dir: backup::default_dir(&documents),
                log_dir,
                data_dir,
            };
            let version = app.package_info().version.to_string();
            log::info!("GAMEVAULT {version} starting");

            // A restore chosen by the user runs before the database is opened.
            let restored =
                backup::apply_pending_restore(&paths.data_dir, &paths.db_file, &paths.artwork_dir);

            let (db, startup_error) = match Database::open(&paths.db_file) {
                Ok(db) => (Some(Arc::new(db)), None),
                Err(e) => {
                    log::error!("database could not be opened: {e}");
                    (None, Some(ErrorPayload::from(&e)))
                }
            };
            if let (Some(db), Some(r)) = (&db, &restored) {
                if r.ok {
                    match backup::repair_artwork_paths(db, &paths.artwork_dir) {
                        Ok(n) if n > 0 => log::info!("artwork paths repaired after restore: {n}"),
                        Err(e) => log::warn!("artwork repair failed: {e}"),
                        _ => {}
                    }
                }
            }
            app.manage(AppState {
                db,
                startup_error,
                paths,
                launch_guard: Arc::default(),
                tracker: Arc::default(),
                scan_cancel: Arc::default(),
                last_scan: Arc::default(),
                pending_update: Default::default(),
                http: Arc::new(NetHttp::new(&version)),
                jobs: Default::default(),
                restore_outcome: std::sync::Mutex::new(restored),
            });
            // The window starts hidden (see tauri.conf.json) and is shown here,
            // unless Windows started GAMEVAULT with "start minimized".
            if !shell::start_hidden(app.handle()) {
                shell::show_main(app.handle());
            }
            if let Err(e) = shell::setup_tray(app.handle()) {
                log::error!("tray icon could not be created: {e}");
                // Without a tray icon the window must never disappear.
                shell::show_main(app.handle());
            }
            app_icon::apply(app.handle());
            shell::sync_autostart(app.handle());
            if let Err(reason) = shell::apply_shortcut(app.handle()) {
                log::warn!("global shortcut not active: {reason}");
            }
            background::start_tracking(app.handle());
            background::start_background(app.handle());
            pc_cmds::start_pc_monitor(app.handle());
            automation_engine::start(app.handle());
            downloads_cmds::start(app.handle());
            remote::start_if_enabled(app.handle());
            shell::start_periodic(app.handle());
            mods_background::start(app.handle());
            discord::start(app.handle());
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
            platform_cmds::integrations_info,
            platform_cmds::steam_set_api_key,
            platform_cmds::library_scan,
            platform_cmds::library_scan_cancel,
            platform_cmds::library_import,
            platform_cmds::enrich_start,
            platform_cmds::jobs_state,
            insight_cmds::stats_dashboard,
            insight_cmds::stats_calendar,
            insight_cmds::stats_sessions,
            insight_cmds::achievements_overview,
            insight_cmds::achievements_for_game,
            insight_cmds::steam_profile,
            insight_cmds::game_badges,
            insight_cmds::dlcs_for_game,
            insight_cmds::dlc_open_store,
            insight_cmds::achievements_sync,
            insight_cmds::achievements_sync_cancel,
            insight_cmds::challenges_list,
            insight_cmds::challenge_create,
            insight_cmds::challenge_update,
            insight_cmds::challenge_set_done,
            insight_cmds::challenge_delete,
            media_cmds::media_query,
            media_cmds::media_games,
            media_cmds::media_update,
            media_cmds::media_remove,
            media_cmds::media_import,
            media_cmds::media_scan,
            media_cmds::media_thumbnail,
            media_cmds::media_open,
            media_cmds::media_reveal,
            media_cmds::media_suggested_dirs,
            backup_cmds::backups_overview,
            backup_cmds::backup_create,
            backup_cmds::backup_delete,
            backup_cmds::backup_restore,
            backup_cmds::backup_open_folder,
            commands::tracking_running,
            commands::sessions_list,
            commands::session_delete,
            commands::session_correct,
            updater::update_status,
            updater::update_check,
            updater::update_install,
            shell::shell_apply,
            shell::shell_test_notification,
            shell::app_quit,
            platform_cmds::roblox_add,
            platform_cmds::epic_catalog_status,
            insight_cmds::achievements_coverage,
            insight_cmds::achievements_import_missing,
            downloads_cmds::downloads_list,
            downloads_cmds::downloads_add,
            downloads_cmds::downloads_pause,
            downloads_cmds::downloads_resume,
            downloads_cmds::downloads_cancel,
            downloads_cmds::downloads_pause_all,
            downloads_cmds::downloads_resume_all,
            downloads_cmds::downloads_remove,
            downloads_cmds::downloads_clear,
            downloads_cmds::downloads_reveal,
            downloads_cmds::downloads_folder,
            remote::remote_status,
            remote::remote_refresh,
            remote::remote_links,
            remote::remote_log_list,
            remote::remote_log_clear,
            remote::remote_device_preset,
            remote::remote_photos,
            remote::remote_photo_get,
            remote::remote_transfers,
            remote::remote_control,
            remote::remote_screen_status,
            remote::remote_usb_status,
            remote::remote_tailscale,
            commands::appearance_set_background,
            commands::appearance_set_image,
            remote::remote_screen_stop,
            remote::remote_control_input,
            remote::remote_transfer_cancel,
            remote::remote_send_files,
            remote::remote_open_folder,
            remote::remote_set_enabled,
            remote::remote_pairing_start,
            remote::remote_pairing_cancel,
            remote::remote_pair_answer,
            remote::remote_devices,
            remote::remote_device_permissions,
            remote::remote_device_rename,
            remote::remote_device_remove,
            remote::remote_device_settings,
            remote::remote_device_ring,
            remote::remote_device_disconnect,
            remote::remote_device_send_text,
            remote::remote_programs,
            remote::remote_program_add,
            remote::remote_program_remove,
            remote::remote_power_cancel,
            remote::remote_send_test,
            remote::mirror::mirror_attach,
            remote::mirror::mirror_detach,
            remote::mirror::mirror_status,
            remote::mirror::mirror_keyframe,
            remote::mirror::mirror_stop,
            remote::mini::mirror_mini,
            remote::mini::mirror_mini_open,
            remote::capture::mirror_shot,
            remote::capture::mirror_record_start,
            remote::capture::mirror_record_chunk,
            remote::capture::mirror_record_stop,
            guardian_cmds::guardian_list,
            guardian_cmds::guardian_suggestions,
            guardian_cmds::guardian_register,
            guardian_cmds::guardian_unregister,
            guardian_cmds::guardian_scan,
            guardian_cmds::guardian_rebuild,
            guardian_cmds::guardian_cancel,
            guardian_cmds::guardian_running,
            guardian_cmds::guardian_pending,
            guardian_cmds::guardian_accept,
            guardian_cmds::guardian_events,
            guardian_cmds::guardian_snapshots,
            guardian_cmds::guardian_snapshot_create,
            guardian_cmds::guardian_snapshot_delete,
            guardian_cmds::guardian_compare,
            guardian_cmds::guardian_backed_up,
            guardian_cmds::guardian_restore,
            guardian_cmds::guardian_repair,
            automation_engine::automation_list,
            automation_engine::automation_create,
            automation_engine::automation_update,
            automation_engine::automation_set_enabled,
            automation_engine::automation_delete,
            automation_engine::automation_duplicate,
            automation_engine::automation_runs,
            automation_engine::automation_test,
            automation_engine::automation_power_plans,
            automation_engine::automation_processes,
            pc_cmds::hw_info,
            pc_cmds::hw_sample,
            pc_cmds::hw_history,
            pc_cmds::hw_sessions,
            pc_cmds::hw_history_clear,
            pc_cmds::storage_drives,
            pc_cmds::storage_scan_start,
            pc_cmds::storage_scan_cancel,
            pc_cmds::storage_scan_running,
            pc_cmds::storage_games,
            pc_cmds::storage_measure_games,
            pc_cmds::storage_measure_cancel,
            pc_cmds::storage_cleanup_preview,
            pc_cmds::storage_cleanup,
            pc_cmds::storage_alerts,
            pc_cmds::open_in_explorer,
            saves_cmds::folders_overview,
            saves_cmds::folders_list,
            saves_cmds::folder_add,
            saves_cmds::folder_remove,
            saves_cmds::folder_open,
            saves_cmds::save_suggestions,
            saves_cmds::save_backups_list,
            saves_cmds::saves_overview,
            saves_cmds::save_backup_create,
            saves_cmds::save_backup_restore,
            saves_cmds::save_backup_delete,
            saves_cmds::save_backups_open,
            saves_cmds::mods_list,
            saves_cmds::mods_detect,
            saves_cmds::mods_view,
            saves_cmds::mods_signature,
            saves_cmds::mods_answer,
            saves_cmds::mod_set_enabled,
            saves_cmds::mods_install,
            saves_cmds::mods_analyze,
            saves_cmds::mods_import,
            saves_cmds::mods_inbox_add,
            saves_cmds::mods_inbox_list,
            saves_cmds::mods_inbox_assign,
            saves_cmds::mods_inbox_remove,
            saves_cmds::mods_conflicts,
            minecraft_cmds::minecraft_overview,
            minecraft_cmds::minecraft_mods,
            minecraft_cmds::minecraft_set_mods_enabled,
            minecraft_cmds::minecraft_install_mods,
            minecraft_cmds::minecraft_remove_mod,
            minecraft_cmds::minecraft_launch,
            minecraft_cmds::minecraft_open_folder,
            minecraft_cmds::minecraft_dirs,
            minecraft_cmds::minecraft_dir_add,
            minecraft_cmds::minecraft_dir_remove,
            saves_cmds::mod_remove,
            saves_cmds::mod_notes,
            extras_cmds::year_review,
            extras_cmds::picture_save,
            extras_cmds::picture_reveal,
            extras_cmds::beat_times_get,
            extras_cmds::beat_times_set,
            extras_cmds::beat_times_lookup,
            extras_cmds::series_list,
            extras_cmds::series_set,
            extras_cmds::series_reset,
            extras_cmds::series_rename,
            extras_cmds::session_summary,
            extras_cmds::milestones_pending,
            extras_cmds::milestone_seen,
            discord::discord_status,
            discord::discord_test,
            discord::discord_portal,
            extras_cmds::designs_list,
            extras_cmds::design_save,
            extras_cmds::design_read,
            extras_cmds::design_import,
            extras_cmds::design_apply,
            extras_cmds::design_undo,
            extras_cmds::design_remove,
            extras_cmds::design_reveal,
        ])
        .build(tauri::generate_context!())
        .expect("error while building GAMEVAULT")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                background::stop_tracking(app);
            }
        });
}
