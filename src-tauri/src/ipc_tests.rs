//! Contract tests: call the real commands through Tauri's IPC layer with
//! exactly the argument names and shapes `src/lib/api.ts` sends.
//! A renamed parameter or a changed DTO field makes these tests fail.

use std::sync::Arc;

use serde_json::{json, Value};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY,
};
use tauri::webview::InvokeRequest;
use tauri::{WebviewWindow, WebviewWindowBuilder};

use gamevault_core::Database;

use crate::commands;
use crate::state::{AppPaths, AppState};

/// `library_import` without the follow-up background job (needs the real runtime).
#[tauri::command]
async fn library_import_no_events(
    state: tauri::State<'_, AppState>,
    items: Vec<gamevault_core::services::import::ImportItem>,
) -> crate::state::ApiResult<gamevault_core::services::steam::ImportReport> {
    let (scan, _) = state
        .last_scan
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| crate::state::payload("validation", Some("scan_required"), "no scan"))?;
    let art = state.paths.artwork_dir.clone();
    state
        .with_db(move |db| gamevault_core::services::import::import(db, &art, &scan, &items))
        .await
}

struct Harness {
    _dir: tempfile::TempDir,
    window: WebviewWindow<MockRuntime>,
}

fn harness() -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths {
        data_dir: dir.path().to_path_buf(),
        db_file: dir.path().join("gamevault.db"),
        artwork_dir: dir.path().join("artwork"),
        thumbs_dir: dir.path().join("thumbs"),
        log_dir: dir.path().join("logs"),
        default_backup_dir: dir
            .path()
            .join("Documents")
            .join("GAMEVAULT")
            .join("Backups"),
    };
    let db = Database::open(&paths.db_file).unwrap();
    let app = mock_builder()
        .manage(AppState {
            db: Some(Arc::new(db)),
            startup_error: None,
            paths,
            launch_guard: Arc::default(),
            tracker: Arc::default(),
            scan_cancel: Arc::default(),
            last_scan: Arc::default(),
            pending_update: Default::default(),
            http: Arc::new(gamevault_core::http::NetHttp::new("test")),
            jobs: Default::default(),
            restore_outcome: Default::default(),
        })
        // Every command that does not need the real window/opener.
        .invoke_handler(tauri::generate_handler![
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
            crate::platform_cmds::integrations_info,
            crate::platform_cmds::steam_set_api_key,
            crate::platform_cmds::library_scan,
            crate::platform_cmds::library_scan_cancel,
            crate::platform_cmds::jobs_state,
            crate::insight_cmds::stats_dashboard,
            crate::insight_cmds::stats_calendar,
            crate::insight_cmds::stats_sessions,
            crate::insight_cmds::achievements_overview,
            crate::insight_cmds::achievements_for_game,
            crate::insight_cmds::steam_profile,
            crate::insight_cmds::dlcs_for_game,
            crate::remote::remote_status,
            crate::remote::remote_transfers,
            crate::remote::remote_links,
            crate::remote::remote_log_list,
            crate::remote::remote_log_clear,
            crate::remote::remote_pairing_start,
            crate::remote::remote_pairing_cancel,
            crate::remote::remote_pair_answer,
            crate::remote::remote_devices,
            crate::remote::remote_device_permissions,
            crate::remote::remote_device_rename,
            crate::remote::remote_device_ring,
            crate::remote::remote_device_send_text,
            crate::remote::remote_programs,
            crate::remote::remote_program_add,
            crate::remote::remote_program_remove,
            crate::remote::mirror::mirror_status,
            crate::remote::mirror::mirror_detach,
            crate::remote::mirror::mirror_keyframe,
            crate::downloads_cmds::downloads_list,
            crate::saves_cmds::folders_overview,
            crate::saves_cmds::folders_list,
            crate::saves_cmds::folder_add,
            crate::saves_cmds::folder_remove,
            crate::saves_cmds::save_backups_list,
            crate::saves_cmds::saves_overview,
            crate::saves_cmds::save_backup_delete,
            crate::saves_cmds::mods_list,
            crate::saves_cmds::mods_detect,
            crate::saves_cmds::mod_set_enabled,
            crate::saves_cmds::mods_install,
            crate::saves_cmds::mod_notes,
            crate::saves_cmds::mods_analyze,
            crate::saves_cmds::mods_import,
            crate::saves_cmds::mods_conflicts,
            crate::saves_cmds::mods_view,
            crate::saves_cmds::mods_signature,
            crate::saves_cmds::mods_answer,
            crate::extras_cmds::year_review,
            crate::extras_cmds::beat_times_get,
            crate::extras_cmds::beat_times_set,
            crate::extras_cmds::series_list,
            crate::extras_cmds::series_set,
            crate::extras_cmds::series_reset,
            crate::extras_cmds::series_rename,
            crate::extras_cmds::session_summary,
            crate::extras_cmds::milestones_pending,
            crate::extras_cmds::milestone_seen,
            crate::extras_cmds::designs_list,
            crate::extras_cmds::design_save,
            crate::extras_cmds::design_read,
            crate::extras_cmds::design_import,
            crate::extras_cmds::design_apply,
            crate::extras_cmds::design_undo,
            crate::discord::discord_status,
            commands::appearance_set_background,
            commands::appearance_set_image,
            crate::insight_cmds::game_badges,
            crate::minecraft_cmds::minecraft_overview,
            crate::minecraft_cmds::minecraft_dirs,
            crate::minecraft_cmds::minecraft_dir_add,
            crate::minecraft_cmds::minecraft_dir_remove,
            crate::minecraft_cmds::minecraft_mods,
            crate::insight_cmds::challenges_list,
            crate::insight_cmds::challenge_create,
            crate::insight_cmds::challenge_update,
            crate::insight_cmds::challenge_set_done,
            crate::insight_cmds::challenge_delete,
            crate::media_cmds::media_query,
            crate::media_cmds::media_games,
            crate::media_cmds::media_update,
            crate::media_cmds::media_remove,
            crate::media_cmds::media_thumbnail,
            crate::backup_cmds::backups_overview,
            crate::backup_cmds::backup_delete,
            library_import_no_events,
            commands::tracking_running,
            commands::sessions_list,
            commands::session_delete,
            commands::session_correct,
            crate::updater::update_status,
            crate::updater::update_check,
            crate::pc_cmds::hw_info,
            crate::pc_cmds::hw_sample,
            crate::pc_cmds::hw_history,
            crate::pc_cmds::hw_sessions,
            crate::pc_cmds::hw_history_clear,
            crate::pc_cmds::storage_drives,
            crate::pc_cmds::storage_scan_running,
            crate::pc_cmds::storage_scan_cancel,
            crate::pc_cmds::storage_games,
            crate::pc_cmds::storage_cleanup_preview,
            crate::pc_cmds::storage_cleanup,
            crate::pc_cmds::storage_alerts,
            crate::guardian_cmds::guardian_list,
            crate::guardian_cmds::guardian_suggestions,
            crate::guardian_cmds::guardian_unregister,
            crate::guardian_cmds::guardian_pending,
            crate::guardian_cmds::guardian_accept,
            crate::guardian_cmds::guardian_events,
            crate::guardian_cmds::guardian_snapshots,
            crate::guardian_cmds::guardian_compare,
            crate::automation_engine::automation_list,
            crate::automation_engine::automation_create,
            crate::automation_engine::automation_update,
            crate::automation_engine::automation_set_enabled,
            crate::automation_engine::automation_delete,
            crate::automation_engine::automation_duplicate,
            crate::automation_engine::automation_runs,
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    Harness { _dir: dir, window }
}

fn call(h: &Harness, cmd: &str, args: Value) -> Result<Value, Value> {
    get_ipc_response(
        &h.window,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            // The app's own (local) origin on this platform.
            url: if cfg!(windows) {
                "http://tauri.localhost"
            } else {
                "tauri://localhost"
            }
            .parse()
            .unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|b| b.deserialize::<Value>().unwrap())
}

fn ok(h: &Harness, cmd: &str, args: Value) -> Value {
    call(h, cmd, args).unwrap_or_else(|e| panic!("{cmd} failed: {e}"))
}

#[test]
fn settings_roundtrip() {
    let h = harness();
    let all = ok(&h, "settings_get_all", json!({}));
    assert_eq!(all["theme"], "dark");
    ok(
        &h,
        "settings_set",
        json!({ "key": "language", "value": "en" }),
    );
    ok(
        &h,
        "settings_set",
        json!({ "key": "lastPage", "value": { "page": "game", "gameId": 3 } }),
    );
    ok(
        &h,
        "settings_set",
        json!({ "key": "librarySort", "value": { "field": "playtime", "dir": "desc" } }),
    );
    let all = ok(&h, "settings_get_all", json!({}));
    assert_eq!(all["language"], "en");
    assert_eq!(all["librarySort"]["field"], "playtime");
    let err = call(
        &h,
        "settings_set",
        json!({ "key": "language", "value": "xx" }),
    )
    .unwrap_err();
    assert_eq!(err["code"], "validation");
    ok(&h, "settings_reset", json!({ "key": "language" }));
    assert!(ok(&h, "settings_get_all", json!({}))
        .get("language")
        .is_none());
}

#[test]
fn full_library_flow_matches_frontend_contract() {
    let h = harness();
    assert_eq!(
        ok(&h, "library_platforms", json!({}))
            .as_array()
            .unwrap()
            .len(),
        10
    );

    // add (api.addManualGame)
    let input = json!({
        "title": "Hades", "developer": "Supergiant", "publisher": null, "releaseDate": "2020-09-17",
        "description": null, "genres": ["Roguelike", "Action"], "launch": null
    });
    let g = ok(
        &h,
        "game_add_manual",
        json!({ "input": input, "allowPossibleDuplicate": false }),
    );
    let id = g["id"].as_i64().unwrap();
    for field in [
        "title",
        "platformId",
        "isInstalled",
        "isFavorite",
        "playtimeSeconds",
        "lastPlayedAt",
        "addedAt",
        "coverPath",
        "genres",
        "completionStatus",
        "description",
        "developer",
        "publisher",
        "releaseDate",
        "installPath",
        "sizeBytes",
        "launch",
        "tags",
        "rating",
        "notes",
        "backgroundPath",
        "collectionIds",
        "sessionCount",
        "updatedAt",
    ] {
        assert!(
            g.get(field).is_some(),
            "GameDetails is missing field {field}"
        );
    }
    assert_eq!(g["completionStatus"], "none");

    // possible duplicate -> payload with existingId/existingTitle
    let err = call(
        &h,
        "game_add_manual",
        json!({ "input": { "title": "hades" }, "allowPossibleDuplicate": false }),
    )
    .unwrap_err();
    assert_eq!(err["code"], "possible_duplicate");
    assert_eq!(err["existingId"], id);
    assert_eq!(err["existingTitle"], "Hades");

    // validation payload carries field + reason
    let err = call(
        &h,
        "game_add_manual",
        json!({ "input": { "title": " " }, "allowPossibleDuplicate": true }),
    )
    .unwrap_err();
    assert_eq!(
        err,
        json!({ "code": "validation", "reason": "empty", "field": "title", "existingId": null,
        "existingTitle": null, "technical": "invalid title: empty" })
    );

    // query (api.queryGames) with every filter field the UI can send
    let q = json!({ "query": {
        "search": "hades", "installed": null, "favoritesOnly": false, "recentlyPlayed": false, "recentlyAdded": true,
        "platforms": ["manual"], "genreIds": [], "tagIds": [], "collectionId": null,
        "minPlaytimeMinutes": null, "maxPlaytimeMinutes": 0, "sort": "lastPlayed", "sortDir": "desc", "limit": 6
    }});
    let list = ok(&h, "library_query", q);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["title"], "Hades");

    // favorite / personal
    ok(
        &h,
        "game_set_favorite",
        json!({ "id": id, "favorite": true }),
    );
    let p = ok(
        &h,
        "game_update_personal",
        json!({ "id": id, "update": { "rating": 9, "completionStatus": "playing", "tags": ["Couch"] } }),
    );
    assert_eq!(p["isFavorite"], true);
    assert_eq!(p["rating"], 9);
    let p = ok(
        &h,
        "game_update_personal",
        json!({ "id": id, "update": { "rating": null } }),
    );
    assert_eq!(p["rating"], Value::Null);
    assert_eq!(p["completionStatus"], "playing");
    assert_eq!(ok(&h, "library_tags", json!({}))[0]["name"], "Couch");
    assert_eq!(
        ok(&h, "library_genres", json!({}))
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // update (api.updateGame)
    let u = ok(
        &h,
        "game_update",
        json!({ "id": id, "input": { "title": "Hades", "genres": ["Action"] } }),
    );
    assert_eq!(u["genres"], json!(["Action"]));

    // collections
    let cid = ok(&h, "collection_create", json!({ "name": "Koop" }))
        .as_i64()
        .unwrap();
    let c2 = ok(&h, "collection_create", json!({ "name": "Backlog" }))
        .as_i64()
        .unwrap();
    ok(
        &h,
        "collection_add_games",
        json!({ "id": cid, "gameIds": [id] }),
    );
    ok(
        &h,
        "collection_set_cover",
        json!({ "id": cid, "gameId": id }),
    );
    ok(
        &h,
        "collection_rename",
        json!({ "id": cid, "name": "Co-op" }),
    );
    ok(&h, "collections_reorder", json!({ "ids": [c2, cid] }));
    let cols = ok(&h, "collections_list", json!({}));
    assert_eq!(cols[0]["name"], "Backlog");
    assert_eq!(cols[1]["gameCount"], 1);
    assert_eq!(cols[1]["coverGameId"], id);
    let in_col = ok(
        &h,
        "library_query",
        json!({ "query": { "collectionId": cid } }),
    );
    assert_eq!(in_col.as_array().unwrap().len(), 1);
    ok(
        &h,
        "collection_remove_game",
        json!({ "id": cid, "gameId": id }),
    );
    ok(
        &h,
        "collection_set_cover",
        json!({ "id": cid, "gameId": null }),
    );
    ok(&h, "collection_delete", json!({ "id": c2 }));

    // overview + notifications
    let ov = ok(&h, "library_overview", json!({}));
    assert_eq!(ov["totalGames"], 1);
    assert_eq!(ov["favoriteGames"], 1);
    assert_eq!(ov["mostPlayed"], Value::Null);
    let notes = ok(&h, "notifications_list", json!({}));
    assert_eq!(notes[0]["kind"], "game_added");
    assert_eq!(notes[0]["params"]["title"], "Hades");
    ok(&h, "notifications_mark_read", json!({ "id": null }));
    ok(&h, "notifications_clear", json!({ "id": notes[0]["id"] }));

    // launch without executable -> launch/no_launch_profile
    let err = call(&h, "game_launch", json!({ "id": id })).unwrap_err();
    assert_eq!(err["code"], "launch");
    assert_eq!(err["reason"], "no_launch_profile");

    // artwork with a non-image -> validation
    let txt = h._dir.path().join("x.png");
    std::fs::write(&txt, b"nope").unwrap();
    let err = call(
        &h,
        "artwork_set_custom",
        json!({ "gameId": id, "kind": "cover", "sourcePath": txt }),
    )
    .unwrap_err();
    assert_eq!(err["reason"], "unsupported_image");
    ok(
        &h,
        "artwork_reset",
        json!({ "gameId": id, "kind": "background" }),
    );

    // launcher link game (api.addManualGame with launchUri)
    let siege = ok(
        &h,
        "game_add_manual",
        json!({
            "input": { "title": "Rainbow Six Siege", "launch": null, "launchUri": "steam://rungameid/359550" },
            "allowPossibleDuplicate": false
        }),
    );
    assert_eq!(siege["launchUri"], "steam://rungameid/359550");
    assert_eq!(siege["isInstalled"], true);
    let bad = call(&h, "game_add_manual", json!({
        "input": { "title": "X", "launchUri": "https://example.com" }, "allowPossibleDuplicate": true
    })).unwrap_err();
    assert_eq!(bad["field"], "launchUri");
    assert_eq!(bad["reason"], "unsupported_uri");

    // remove (library only)
    ok(&h, "game_remove", json!({ "id": id }));
    assert_eq!(
        call(&h, "game_get", json!({ "id": id })).unwrap_err()["code"],
        "not_found"
    );
}

#[cfg(unix)]
#[test]
fn executable_flow() {
    use std::os::unix::fs::PermissionsExt;
    let h = harness();
    let exe = h._dir.path().join("safe-test-game");
    std::fs::write(&exe, b"#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let exe = exe.to_string_lossy().to_string();

    let check = ok(&h, "game_check_executable", json!({ "path": exe }));
    assert_eq!(check["suggestedTitle"], "safe test game");
    assert_eq!(check["existingGameId"], Value::Null);
    assert_eq!(check["suggestedUri"], Value::Null);

    // An executable inside a Steam library suggests starting through Steam.
    let common = h
        ._dir
        .path()
        .join("lib")
        .join("steamapps")
        .join("common")
        .join("Siege");
    std::fs::create_dir_all(&common).unwrap();
    std::fs::write(
        h._dir.path().join("lib").join("steamapps").join("appmanifest_359550.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"359550\"\n\t\"name\"\t\t\"Rainbow Six Siege\"\n\t\"installdir\"\t\t\"Siege\"\n}\n",
    )
    .unwrap();
    let steam_exe = common.join("RainbowSix.exe");
    std::fs::write(&steam_exe, b"").unwrap();
    std::fs::set_permissions(&steam_exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let check = ok(&h, "game_check_executable", json!({ "path": steam_exe }));
    assert_eq!(check["suggestedUri"], "steam://rungameid/359550");
    assert_eq!(check["launcherTitle"], "Rainbow Six Siege");

    let g = ok(
        &h,
        "game_add_manual",
        json!({
            "input": { "title": "Safe", "launch": { "executablePath": exe, "arguments": "-a", "workingDir": null } },
            "allowPossibleDuplicate": false
        }),
    );
    assert_eq!(g["isInstalled"], true);
    assert_eq!(g["launch"]["executablePath"], exe);
    // The test script ends at once -> the UI is told the game exited early.
    let res = ok(&h, "game_launch", json!({ "id": g["id"] }));
    assert!(res["processId"].as_u64().unwrap() > 0);
    assert_eq!(res["exitedEarly"], true);
    assert_eq!(res["exitCode"], 0);

    let dup = call(&h, "game_add_manual", json!({
        "input": { "title": "Other", "launch": { "executablePath": exe, "arguments": null, "workingDir": null } },
        "allowPossibleDuplicate": true
    })).unwrap_err();
    assert_eq!(dup["code"], "duplicate");
}

/// Writes a minimal Steam library (manifest + game folder) and returns its path.
fn fake_steam_library(root: &std::path::Path) -> std::path::PathBuf {
    let lib = root.join("SteamLibrary");
    let steamapps = lib.join("steamapps");
    std::fs::create_dir_all(steamapps.join("common").join("Siege")).unwrap();
    std::fs::write(
        steamapps.join("appmanifest_359550.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\"359550\"\n\t\"name\"\t\"Rainbow Six Siege\"\n\t\"StateFlags\"\t\"4\"\n\t\"installdir\"\t\"Siege\"\n\t\"SizeOnDisk\"\t\"500\"\n}\n",
    )
    .unwrap();
    lib
}

#[test]
fn steam_scan_and_import_through_ipc() {
    let h = harness();
    // Import before any scan is refused.
    let err = call(
        &h,
        "library_import_no_events",
        json!({ "items": [{ "platformId": "steam", "externalId": "359550", "linkToGameId": null }] }),
    )
    .unwrap_err();
    assert_eq!(err["reason"], "scan_required");

    let lib = fake_steam_library(h._dir.path());
    ok(
        &h,
        "settings_set",
        json!({ "key": "steamExtraLibraries", "value": [lib.to_string_lossy()] }),
    );
    let report = ok(&h, "library_scan", json!({}));
    let games = report["games"].as_array().unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0]["platformId"], "steam");
    assert_eq!(games[0]["externalId"], "359550");
    assert_eq!(games[0]["title"], "Rainbow Six Siege");
    assert_eq!(games[0]["installed"], true);
    assert_eq!(games[0]["existing"], Value::Null);
    assert_eq!(report["steam"]["libraries"][0]["accessible"], true);
    assert_eq!(report["platforms"][0]["status"], "found");
    assert_eq!(report["platforms"].as_array().unwrap().len(), 8);

    let r = ok(
        &h,
        "library_import_no_events",
        json!({ "items": [{ "platformId": "steam", "externalId": "359550", "linkToGameId": null }] }),
    );
    assert_eq!(r["imported"], 1);
    let list = ok(
        &h,
        "library_query",
        json!({ "query": { "platforms": ["steam"] } }),
    );
    assert_eq!(list[0]["title"], "Rainbow Six Siege");
    assert_eq!(list[0]["bannerPath"], Value::Null);
    let g = ok(&h, "game_get", json!({ "id": list[0]["id"] }));
    assert_eq!(g["launchUri"], "steam://rungameid/359550");
    assert_eq!(g["trackingEnabled"], true);
    assert_eq!(g["processNames"], json!([]));
    assert_eq!(g["platformGameId"], "359550");
    assert_eq!(g["trackedSeconds"], 0);

    // Rescan marks it as already imported.
    let again = ok(&h, "library_scan", json!({}));
    assert_eq!(again["games"][0]["existing"]["gameId"], list[0]["id"]);
    ok(&h, "library_scan_cancel", json!({}));

    let info = ok(&h, "integrations_info", json!({}));
    assert_eq!(info["states"][0]["platformId"], "steam");
    assert_eq!(info["states"][0]["gameCount"], 1);
    assert_eq!(info["adapters"][0]["capabilities"]["launching"], true);
    assert_eq!(info["steamApiKeySet"], false);
    let jobs = ok(&h, "jobs_state", json!({}));
    assert_eq!(jobs["enrich"], false);

    // Invalid keys are refused before anything is stored.
    let err = call(&h, "steam_set_api_key", json!({ "key": "nope" })).unwrap_err();
    assert_eq!(err["reason"], "invalid_api_key");
    ok(&h, "steam_set_api_key", json!({ "key": null }));

    // Personal tracking settings via api.updatePersonal
    let p = ok(
        &h,
        "game_update_personal",
        json!({ "id": list[0]["id"], "update": { "trackingEnabled": false, "processNames": ["RainbowSix.exe"] } }),
    );
    assert_eq!(p["trackingEnabled"], false);
    assert_eq!(p["processNames"], json!(["RainbowSix.exe"]));
}

#[test]
fn statistics_challenges_gallery_and_backups_contract() {
    let h = harness();
    let g = ok(
        &h,
        "game_add_manual",
        json!({ "input": { "title": "Hades" }, "allowPossibleDuplicate": false }),
    );
    let d = ok(
        &h,
        "stats_dashboard",
        json!({ "range": { "from": "2026-01-01", "to": null } }),
    );
    assert_eq!(d["playtimeSeconds"], 0);
    assert_eq!(d["library"]["totalGames"], 1);
    assert_eq!(d["daily"], json!([]));
    let err = call(
        &h,
        "stats_dashboard",
        json!({ "range": { "from": "gestern" } }),
    )
    .unwrap_err();
    assert_eq!(err["reason"], "invalid_date");
    assert_eq!(ok(&h, "stats_calendar", json!({ "range": {} })), json!([]));
    let page = ok(
        &h,
        "stats_sessions",
        json!({ "range": {}, "gameId": null, "limit": 50, "offset": 0 }),
    );
    assert_eq!(page["total"], 0);

    let o = ok(&h, "achievements_overview", json!({}));
    assert_eq!(o["total"], 0);
    assert_eq!(
        ok(&h, "achievements_for_game", json!({ "gameId": g["id"] })),
        json!([])
    );

    let c = ok(
        &h,
        "challenge_create",
        json!({ "input": { "gameId": g["id"], "title": "10 Stunden", "kind": "playtime", "targetMinutes": 600, "notes": null } }),
    );
    assert_eq!(c["progress"], 0.0);
    assert_eq!(c["gameTitle"], "Hades");
    let c2 = ok(
        &h,
        "challenge_update",
        json!({ "id": c["id"], "input": { "gameId": null, "title": "Frei", "kind": "custom" } }),
    );
    assert_eq!(c2["kind"], "custom");
    let done = ok(
        &h,
        "challenge_set_done",
        json!({ "id": c["id"], "done": true }),
    );
    assert!(done["completedAt"].is_string());
    assert_eq!(
        ok(&h, "challenges_list", json!({ "gameId": null }))
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok(&h, "challenge_delete", json!({ "id": c["id"] }));

    let m = ok(
        &h,
        "media_query",
        json!({ "query": { "favoritesOnly": false } }),
    );
    assert_eq!(m["total"], 0);
    assert_eq!(ok(&h, "media_games", json!({})), json!([]));
    assert_eq!(
        call(
            &h,
            "media_update",
            json!({ "id": 1, "update": { "isFavorite": true } })
        )
        .unwrap_err()["code"],
        "not_found"
    );
    assert_eq!(ok(&h, "media_remove", json!({ "ids": [1] })), 0);

    let b = ok(&h, "backups_overview", json!({}));
    assert!(b["dir"].as_str().unwrap().ends_with("Backups"));
    assert_eq!(b["backups"], json!([]));
    assert_eq!(b["lastRestore"], Value::Null);
    assert_eq!(
        call(&h, "backup_delete", json!({ "fileName": "../../x.db" })).unwrap_err()["code"],
        "not_found"
    );
}

#[test]
fn sessions_and_updater_contract() {
    let h = harness();
    let g = ok(
        &h,
        "game_add_manual",
        json!({ "input": { "title": "Tracked" }, "allowPossibleDuplicate": false }),
    );
    assert_eq!(ok(&h, "tracking_running", json!({})), json!([]));
    assert_eq!(
        ok(&h, "sessions_list", json!({ "gameId": g["id"] })),
        json!([])
    );
    let err = call(&h, "session_correct", json!({ "id": 999, "minutes": 30 })).unwrap_err();
    assert_eq!(err["code"], "not_found");
    assert_eq!(
        call(&h, "session_delete", json!({ "id": 999 })).unwrap_err()["code"],
        "not_found"
    );

    // The mock config has no updater settings -> reported as not configured, never crashes.
    let status = ok(&h, "update_status", json!({}));
    assert_eq!(status["configured"], false);
    let err = call(&h, "update_check", json!({})).unwrap_err();
    assert_eq!(err["reason"], "not_configured");
}

#[test]
fn mods_and_save_folders_contract() {
    let h = harness();
    let game = ok(
        &h,
        "game_add_manual",
        json!({ "input": { "title": "Red Dead Redemption 2" }, "allowPossibleDuplicate": false }),
    );
    let id = game["id"].clone();
    let mods = h._dir.path().join("rdr2").join("lml");
    std::fs::create_dir_all(mods.join("Better Horses")).unwrap();
    let f = ok(
        &h,
        "folder_add",
        json!({ "gameId": id, "kind": "mods", "path": mods.to_string_lossy() }),
    );
    assert_eq!(f["kind"], "mods");
    assert_eq!(f["exists"], true);
    let list = ok(&h, "mods_list", json!({ "gameId": id }));
    assert_eq!(list[0]["name"], "Better Horses");
    assert_eq!(list[0]["enabled"], true);
    assert_eq!(list[0]["isDir"], true);
    ok(
        &h,
        "mod_set_enabled",
        json!({ "gameId": id, "folderId": f["id"], "name": "Better Horses", "enabled": false }),
    );
    ok(
        &h,
        "mod_notes",
        json!({ "gameId": id, "name": "Better Horses", "notes": "Pferde!" }),
    );
    let list = ok(&h, "mods_list", json!({ "gameId": id }));
    assert_eq!(
        (list[0]["enabled"].clone(), list[0]["notes"].clone()),
        (json!(false), json!("Pferde!"))
    );
    // Drag & drop import: analyse, then install as its own mod folder.
    let zip_path = h._dir.path().join("Horse Mod.zip");
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        for n in ["Horse Mod/stream/a.ytd", "Horse Mod/stream/b.ytd"] {
            z.start_file(n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"x").unwrap();
        }
        z.finish().unwrap();
    }
    let a = ok(
        &h,
        "mods_analyze",
        json!({ "paths": [zip_path.to_string_lossy(), "Z:/missing.zip"] }),
    );
    assert_eq!(a[0]["analysis"]["files"], 2);
    assert!(a[1]["error"].is_string());
    let rep = ok(
        &h,
        "mods_import",
        json!({ "source": zip_path.to_string_lossy(), "gameId": id, "folderId": f["id"] }),
    );
    assert_eq!(rep["placed"][0]["name"], "Horse Mod");
    assert!(mods
        .join("Horse Mod")
        .join("stream")
        .join("a.ytd")
        .is_file());
    assert_eq!(ok(&h, "mods_conflicts", json!({ "gameId": id })), json!([]));
    let badges = ok(&h, "game_badges", json!({ "gameId": id }));
    assert_eq!(badges["isSteam"], false);
    let overview = ok(&h, "folders_overview", json!({}));
    assert_eq!(overview[0]["mods"], 1);
    assert_eq!(
        ok(&h, "save_backups_list", json!({ "gameId": id })),
        json!([])
    );
    let e = call(
        &h,
        "folder_add",
        json!({ "gameId": id, "kind": "saves", "path": "Z:/does/not/exist" }),
    )
    .unwrap_err();
    assert_eq!(e["reason"], "folder_missing");
}

#[test]
fn minecraft_contract() {
    let h = harness();
    let o = ok(&h, "minecraft_overview", json!({}));
    assert!(o["profiles"].is_array() && o["clients"].is_array());
    let dir = h._dir.path().join("my-instance");
    std::fs::create_dir_all(dir.join("mods")).unwrap();
    std::fs::write(dir.join("mods").join("x.jar"), b"not really a jar").unwrap();
    ok(
        &h,
        "minecraft_dir_add",
        json!({ "path": dir.to_string_lossy() }),
    );
    assert_eq!(
        ok(&h, "minecraft_dirs", json!({}))[0],
        json!(dir.to_string_lossy())
    );
    let o = ok(&h, "minecraft_overview", json!({}));
    let p = o["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["client"] == "custom")
        .expect("own folder found")
        .clone();
    assert_eq!(p["mods"], 1);
    let mods = ok(&h, "minecraft_mods", json!({ "profileId": p["id"] }));
    assert_eq!(mods[0]["file"], "x.jar");
    assert!(
        mods[0]["meta"].is_null(),
        "unreadable jar → no invented metadata"
    );
    ok(
        &h,
        "minecraft_dir_remove",
        json!({ "path": dir.to_string_lossy() }),
    );
    let e = call(&h, "minecraft_dir_add", json!({ "path": "Z:/nope" })).unwrap_err();
    assert_eq!(e["reason"], "folder_missing");
}

#[test]
fn hardware_and_storage_contract() {
    let h = harness();
    let info = ok(&h, "hw_info", json!({}));
    assert!(info["cpu"]["threads"].as_u64().unwrap() > 0);
    assert!(info["ramTotal"].as_u64().unwrap() > 0);
    let s = ok(&h, "hw_sample", json!({}));
    assert!(s["perCore"].is_array());
    assert!(
        s.get("cpuTempC").is_some(),
        "unknown values are sent as null, not left out"
    );
    assert!(ok(&h, "hw_history", json!({ "range": "1h" })).is_array());
    assert!(call(&h, "hw_history", json!({ "range": "1y" })).is_err());
    assert!(ok(&h, "hw_sessions", json!({})).is_array());
    ok(&h, "hw_history_clear", json!({}));
    assert!(ok(&h, "storage_drives", json!({})).is_array());
    assert_eq!(ok(&h, "storage_scan_running", json!({})), json!(false));
    ok(&h, "storage_scan_cancel", json!({}));
    assert!(ok(&h, "storage_games", json!({})).is_array());
    assert!(ok(&h, "storage_cleanup_preview", json!({})).is_array());
    assert!(ok(&h, "storage_alerts", json!({})).is_array());
    // Paths outside the cleanup folders are never touched.
    let keep = h._dir.path().join("gamevault.db");
    let r = ok(
        &h,
        "storage_cleanup",
        json!({ "paths": [keep.to_string_lossy()] }),
    );
    assert_eq!(r["moved"], 0);
    assert_eq!(r["skipped"], 1);
    assert!(keep.exists());
    let st = ok(&h, "settings_get_all", json!({}));
    assert_eq!(st["hwHistory"], false);
    ok(
        &h,
        "settings_set",
        json!({ "key": "hwWidgets", "value": ["cpu", "ram"] }),
    );
    assert!(call(
        &h,
        "settings_set",
        json!({ "key": "hwIntervalSec", "value": 0 })
    )
    .is_err());
}

#[test]
fn guardian_and_automation_contract() {
    let h = harness();
    assert!(ok(&h, "guardian_list", json!({}))
        .as_array()
        .unwrap()
        .is_empty());
    assert!(ok(&h, "guardian_suggestions", json!({})).is_array());
    assert!(ok(&h, "guardian_events", json!({ "appId": null })).is_array());
    let body = json!({
        "trigger": { "type": "gameStart", "gameId": null },
        "conditions": [{ "type": "timeBetween", "from": "18:00", "to": "02:00" }],
        "actions": [{ "type": "notify", "title": "Viel Spaß", "body": "" }]
    });
    let id = ok(
        &h,
        "automation_create",
        json!({ "name": "Spielstart", "body": body }),
    );
    let list = ok(&h, "automation_list", json!({}));
    assert_eq!(list[0]["name"], "Spielstart");
    assert_eq!(list[0]["trigger"]["type"], "gameStart");
    assert_eq!(list[0]["critical"], false);
    let critical = json!({
        "trigger": { "type": "appStart" },
        "actions": [{ "type": "closeApp", "name": "OneDrive.exe" }]
    });
    assert!(call(
        &h,
        "automation_create",
        json!({ "name": "x", "body": critical })
    )
    .is_err());
    let copy = ok(
        &h,
        "automation_duplicate",
        json!({ "id": id, "suffix": "(Kopie)" }),
    );
    ok(
        &h,
        "automation_set_enabled",
        json!({ "id": copy, "enabled": true }),
    );
    ok(
        &h,
        "automation_update",
        json!({ "id": id, "name": "Neu", "body": body }),
    );
    ok(&h, "automation_delete", json!({ "id": copy }));
    assert!(ok(&h, "automation_runs", json!({ "ruleId": null })).is_array());
    let st = ok(&h, "settings_get_all", json!({}));
    assert_eq!(st["automationEnabled"], true);
    assert_eq!(st["guardianAutoScan"], "weekly");
    ok(
        &h,
        "settings_set",
        json!({ "key": "playReminderMinutes", "value": 120 }),
    );
    assert!(call(
        &h,
        "settings_set",
        json!({ "key": "playReminderMinutes", "value": 5 })
    )
    .is_err());
}

#[test]
fn downloads_and_remote_contract() {
    let h = harness();
    let st = ok(&h, "remote_status", json!({}));
    assert_eq!(st["running"], false);
    assert!(st["addresses"].is_array());
    assert!(st["connected"].as_array().unwrap().is_empty());
    assert!(st.get("tailscale").is_some());
    assert_eq!(ok(&h, "remote_transfers", json!({})), json!([]));
    // Pairing only works while Remote runs.
    assert!(call(&h, "remote_pairing_start", json!({})).is_err());
    ok(&h, "remote_pairing_cancel", json!({}));
    assert_eq!(
        ok(
            &h,
            "remote_pair_answer",
            json!({ "requestId": 1, "allow": true })
        ),
        false
    );
    assert!(ok(&h, "remote_devices", json!({}))
        .as_array()
        .unwrap()
        .is_empty());
    assert!(call(
        &h,
        "remote_device_permissions",
        json!({ "id": "nope", "permissions": ["view", "power"] })
    )
    .is_err());
    assert!(call(
        &h,
        "remote_device_rename",
        json!({ "id": "nope", "name": "Pixel" })
    )
    .is_err());

    // Remote is off: nothing can be sent to a phone.
    assert!(call(&h, "remote_device_ring", json!({ "id": "nope" })).is_err());
    assert!(call(
        &h,
        "remote_device_send_text",
        json!({ "id": "nope", "text": "hi" })
    )
    .is_err());
    assert_eq!(
        ok(&h, "settings_get_all", json!({}))["mirrorAutoOpen"],
        true
    );

    let exe = h._dir.path().join("Discord.exe");
    std::fs::write(&exe, b"MZ").unwrap();
    let path = exe.to_string_lossy().to_string();
    let id = ok(
        &h,
        "remote_program_add",
        json!({ "name": "Discord", "path": path, "args": ["--start"] }),
    );
    assert!(call(
        &h,
        "remote_program_add",
        json!({ "name": "Notes", "path": h._dir.path().join("x.txt").to_string_lossy(), "args": [] })
    )
    .is_err());
    let list = ok(&h, "remote_programs", json!({}));
    assert_eq!(list[0]["name"], "Discord");
    assert_eq!(list[0]["args"][0], "--start");
    ok(&h, "remote_program_remove", json!({ "id": id }));
    assert!(ok(&h, "remote_programs", json!({}))
        .as_array()
        .unwrap()
        .is_empty());

    assert!(ok(&h, "mirror_status", json!({})).is_null());
    ok(&h, "mirror_detach", json!({}));
    ok(&h, "mirror_keyframe", json!({}));
    assert!(ok(&h, "downloads_list", json!({}))
        .as_array()
        .unwrap()
        .is_empty());

    let st = ok(&h, "settings_get_all", json!({}));
    assert_eq!(st["remoteEnabled"], false);
    assert_eq!(st["remotePort"], 47820);
    assert_eq!(st["downloadParallel"], 2);
    assert!(call(
        &h,
        "settings_set",
        json!({ "key": "downloadParallel", "value": 9 })
    )
    .is_err());
    ok(
        &h,
        "settings_set",
        json!({ "key": "lastPage", "value": { "page": "remote" } }),
    );
}

/// A game with sessions, ready for the extras of 1.0.0.
fn with_game(h: &Harness, title: &str) -> i64 {
    let added = ok(
        h,
        "game_add_manual",
        json!({ "input": { "title": title, "launch": null }, "allowPossibleDuplicate": false }),
    );
    added["id"].as_i64().unwrap()
}

fn sql(h: &Harness, text: &str) {
    let state = tauri::Manager::state::<AppState>(&h.window);
    let db = state.db.clone().unwrap();
    db.conn().unwrap().execute_batch(text).unwrap();
}

#[test]
fn play_times_and_series_contract() {
    let h = harness();
    let one = with_game(&h, "Portal");
    let two = with_game(&h, "Portal 2");
    let empty = ok(&h, "beat_times_get", json!({ "gameId": one }));
    assert_eq!(empty, json!({ "main": null, "extra": null, "full": null }));
    ok(
        &h,
        "beat_times_set",
        json!({ "gameId": one, "times": { "main": 180, "extra": 240, "full": null } }),
    );
    let t = ok(&h, "beat_times_get", json!({ "gameId": one }));
    assert_eq!(
        (t["main"].as_i64(), t["extra"].as_i64()),
        (Some(180), Some(240))
    );
    assert_eq!(ok(&h, "game_get", json!({ "id": one }))["beatMinutes"], 180);

    let list = ok(&h, "series_list", json!({}));
    assert_eq!(list[0]["name"], "Portal");
    assert_eq!(list[0]["games"].as_array().unwrap().len(), 2);
    for key in ["completed", "playtimeSeconds"] {
        assert!(list[0][key].is_number(), "{key}");
    }
    ok(
        &h,
        "series_rename",
        json!({ "gameIds": [one, two], "name": "Aperture" }),
    );
    assert_eq!(ok(&h, "series_list", json!({}))[0]["name"], "Aperture");
    ok(&h, "series_set", json!({ "gameId": two, "name": null }));
    let left = ok(&h, "series_list", json!({}));
    assert_eq!(
        left[0]["games"].as_array().unwrap().len(),
        1,
        "named by hand"
    );
    ok(&h, "series_reset", json!({ "gameId": one }));
    ok(&h, "series_reset", json!({ "gameId": two }));
    assert_eq!(ok(&h, "series_list", json!({}))[0]["name"], "Portal");
}

#[test]
fn moments_and_year_contract() {
    let h = harness();
    let id = with_game(&h, "Hades");
    sql(
        &h,
        &format!(
            "INSERT INTO game_sessions(id, game_id, started_at, ended_at, duration_seconds, status)
             VALUES (50, {id}, '2026-05-05T12:00:00.000Z', '2026-05-05T14:00:00.000Z', 7200, 'completed');"
        ),
    );
    let s = ok(&h, "session_summary", json!({ "sessionId": 50 }));
    assert_eq!(s["game"]["title"], "Hades");
    assert_eq!(
        (s["seconds"].as_i64(), s["sessionCount"].as_i64()),
        (Some(7200), Some(1))
    );
    for key in ["achievementsUnlocked", "achievementsTotal", "mediaTotal"] {
        assert_eq!(s[key], 0, "{key}");
    }
    assert!(s["record"].is_boolean() && s["media"].is_array() && s["achievements"].is_array());
    let e = call(&h, "session_summary", json!({ "sessionId": 999 })).unwrap_err();
    assert_eq!(e["code"], "not_found");

    assert_eq!(ok(&h, "milestones_pending", json!({})), json!([]));
    ok(
        &h,
        "game_update_personal",
        json!({ "id": id, "update": { "completionStatus": "completed" } }),
    );
    let m = ok(&h, "milestones_pending", json!({}));
    assert_eq!(
        (&m[0]["kind"], &m[0]["game"]["id"]),
        (&json!("completed"), &json!(id))
    );
    ok(
        &h,
        "milestone_seen",
        json!({ "gameId": id, "kind": "completed" }),
    );
    assert_eq!(ok(&h, "milestones_pending", json!({})), json!([]));

    let y = ok(&h, "year_review", json!({ "year": 2026 }));
    assert_eq!(
        (y["year"].as_i64(), y["seconds"].as_i64()),
        (Some(2026), Some(7200))
    );
    assert_eq!(y["months"].as_array().unwrap().len(), 12);
    assert_eq!(y["topGames"][0]["title"], "Hades");
    for key in [
        "sessions",
        "gamesPlayed",
        "activeDays",
        "streakDays",
        "completedGames",
        "screenshots",
    ] {
        assert!(y[key].is_number(), "{key}");
    }
}

#[test]
fn designs_contract() {
    let h = harness();
    let png = h._dir.path().join("own.png");
    std::fs::write(&png, PIXEL).unwrap();
    let stored = ok(&h, "appearance_set_background", json!({ "path": png }));
    assert!(stored.as_str().unwrap().ends_with(".png"));
    ok(
        &h,
        "appearance_set_image",
        json!({ "slot": "sidebar", "path": png }),
    );
    let e = call(
        &h,
        "appearance_set_image",
        json!({ "slot": "nowhere", "path": png }),
    )
    .unwrap_err();
    assert_eq!(e["reason"], "unknown_slot");
    let e = call(
        &h,
        "appearance_set_background",
        json!({ "path": h._dir.path().join("gamevault.db") }),
    )
    .unwrap_err();
    assert_eq!(e["reason"], "not_an_image");

    ok(
        &h,
        "settings_set",
        json!({ "key": "accentColor", "value": "#FF7A59" }),
    );
    ok(
        &h,
        "settings_set",
        json!({ "key": "profileName", "value": "Malik" }),
    );
    let s = ok(&h, "design_save", json!({ "name": "Abendrot" }));
    assert_eq!(s["videoLeftOut"], false);
    assert_eq!(s["design"]["file"], "Abendrot.gvdesign");
    assert_eq!(s["design"]["author"], "Malik");
    assert_eq!(s["design"]["look"]["accentColor"], "#FF7A59");
    assert_eq!(s["design"]["pictures"], json!(["background", "sidebar"]));
    for key in ["name", "createdAt", "sizeBytes", "video", "thumb"] {
        assert!(!s["design"][key].is_null(), "{key}");
    }
    ok(&h, "settings_reset", json!({ "key": "accentColor" }));
    ok(&h, "appearance_set_background", json!({ "path": null }));

    let all = ok(&h, "designs_list", json!({}));
    assert_eq!(
        (&all["previous"], all["designs"].as_array().unwrap().len()),
        (&json!(false), 1)
    );
    let folder = std::path::PathBuf::from(all["folder"].as_str().unwrap());
    let file = folder.join("Abendrot.gvdesign");
    assert_eq!(
        ok(&h, "design_read", json!({ "path": file }))["name"],
        "Abendrot"
    );
    ok(&h, "design_apply", json!({ "file": "Abendrot.gvdesign" }));
    let now = ok(&h, "settings_get_all", json!({}));
    assert_eq!(now["accentColor"], "#FF7A59");
    assert!(now["uiBackground"].is_string());
    ok(&h, "design_undo", json!({}));
    assert_eq!(
        ok(&h, "settings_get_all", json!({}))["accentColor"],
        "#8B6CFF"
    );

    let sent = h._dir.path().join("von einem Freund.gvdesign");
    std::fs::copy(&file, &sent).unwrap();
    ok(&h, "design_import", json!({ "path": sent }));
    let all = ok(&h, "designs_list", json!({}));
    assert_eq!(
        (&all["previous"], all["designs"].as_array().unwrap().len()),
        (&json!(true), 2)
    );
    for bad in ["../gamevault.db", "fehlt.gvdesign"] {
        let e = call(&h, "design_apply", json!({ "file": bad })).unwrap_err();
        assert_eq!(e["code"], "not_found");
    }
    let e = call(&h, "design_read", json!({ "path": png })).unwrap_err();
    assert_eq!(e["reason"], "not_a_design");
}

#[test]
fn mods_view_contract() {
    let h = harness();
    let id = with_game(&h, "Game with mods");
    let v = ok(&h, "mods_view", json!({ "gameId": id }));
    assert!(v.is_object());
    assert!(ok(&h, "mods_signature", json!({ "gameId": id })).is_string());
    let d = ok(&h, "discord_status", json!({}));
    assert!(d["state"].is_string());
}

/// A PNG with a single pixel.
const PIXEL: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0D, b'I', b'D', b'A', b'T',
    0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0, 5, 0, 1, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0, 0,
    0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82,
];
