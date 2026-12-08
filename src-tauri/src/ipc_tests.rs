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
        log_dir: dir.path().join("logs"),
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
            commands::integrations_info,
            commands::steam_scan,
            commands::steam_scan_cancel,
            commands::steam_import,
            commands::tracking_running,
            commands::sessions_list,
            commands::session_delete,
            commands::session_correct,
            crate::updater::update_status,
            crate::updater::update_check,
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
        9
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
        "steam_import",
        json!({ "items": [{ "appId": "359550", "linkToGameId": null }] }),
    )
    .unwrap_err();
    assert_eq!(err["reason"], "scan_required");

    let lib = fake_steam_library(h._dir.path());
    ok(
        &h,
        "settings_set",
        json!({ "key": "steamExtraLibraries", "value": [lib.to_string_lossy()] }),
    );
    let report = ok(&h, "steam_scan", json!({}));
    let games = report["games"].as_array().unwrap();
    assert_eq!(games.len(), 1);
    assert_eq!(games[0]["appId"], "359550");
    assert_eq!(games[0]["name"], "Rainbow Six Siege");
    assert_eq!(games[0]["existing"], Value::Null);
    assert_eq!(report["libraries"][0]["accessible"], true);

    let r = ok(
        &h,
        "steam_import",
        json!({ "items": [{ "appId": "359550", "linkToGameId": null }] }),
    );
    assert_eq!(r["imported"], 1);
    let list = ok(
        &h,
        "library_query",
        json!({ "query": { "platforms": ["steam"] } }),
    );
    assert_eq!(list[0]["title"], "Rainbow Six Siege");
    let g = ok(&h, "game_get", json!({ "id": list[0]["id"] }));
    assert_eq!(g["launchUri"], "steam://rungameid/359550");
    assert_eq!(g["trackingEnabled"], true);
    assert_eq!(g["processNames"], json!([]));

    // Rescan marks it as already imported.
    let again = ok(&h, "steam_scan", json!({}));
    assert_eq!(again["games"][0]["existing"]["gameId"], list[0]["id"]);
    ok(&h, "steam_scan_cancel", json!({}));

    let info = ok(&h, "integrations_info", json!({}));
    assert_eq!(info["steam"]["gameCount"], 1);
    assert_eq!(info["adapters"][0]["capabilities"]["launching"], true);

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
