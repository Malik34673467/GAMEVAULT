//! Commands for Minecraft clients, profiles and their mods.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime, State};

use gamevault_core::integrations::minecraft::{self as mc, McEnv, McMod, McOverview, McProfile};
use gamevault_core::{CoreError, Database};

use crate::commands::open_path;
use crate::state::{payload, ApiResult, AppState};

fn extra_dirs(db: &Database) -> Vec<PathBuf> {
    db.conn()
        .and_then(|c| {
            let mut st = c.prepare("SELECT path FROM minecraft_dirs ORDER BY added_at")?;
            let rows = st.query_map([], |r| r.get::<_, String>(0))?;
            Ok(rows.flatten().map(PathBuf::from).collect())
        })
        .unwrap_or_default()
}

fn env<R: Runtime>(app: &AppHandle<R>, db: &Database) -> McEnv {
    let p = app.path();
    let home = p.home_dir().unwrap_or_default();
    let mut program_dirs: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    program_dirs.push(PathBuf::from(r"C:\XboxGames"));
    program_dirs.dedup();
    McEnv {
        // On Windows data_dir() is %APPDATA% (Roaming) and local_data_dir() %LOCALAPPDATA%.
        appdata: p
            .data_dir()
            .unwrap_or_else(|_| home.join("AppData").join("Roaming")),
        local_appdata: p
            .local_data_dir()
            .unwrap_or_else(|_| home.join("AppData").join("Local")),
        home,
        program_dirs,
        extra_dirs: extra_dirs(db),
    }
}

fn removed_root(state: &AppState) -> PathBuf {
    state
        .paths
        .default_backup_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.data_dir.clone())
        .join("Entfernte Mods")
        .join("Minecraft")
}

/// Runs `f` with the environment and one profile, off the UI thread.
async fn with_profile<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    state: &AppState,
    id: String,
    f: impl FnOnce(&McEnv, &McProfile) -> gamevault_core::CoreResult<T> + Send + 'static,
) -> ApiResult<T> {
    let app = app.clone();
    state
        .with_db(move |db| {
            let e = env(&app, db);
            let p = mc::find_profile(&e, &id)?;
            f(&e, &p)
        })
        .await
}

#[tauri::command]
pub async fn minecraft_overview<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> ApiResult<McOverview> {
    state.with_db(move |db| Ok(mc::scan(&env(&app, db)))).await
}

#[tauri::command]
pub async fn minecraft_mods<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    profile_id: String,
) -> ApiResult<Vec<McMod>> {
    with_profile(&app, &state, profile_id, |_, p| mc::list_mods(p)).await
}

#[tauri::command]
pub async fn minecraft_set_mods_enabled<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    profile_id: String,
    files: Vec<String>,
    enabled: bool,
) -> ApiResult<usize> {
    with_profile(&app, &state, profile_id, move |_, p| {
        mc::set_enabled(p, &files, enabled)
    })
    .await
}

#[tauri::command]
pub async fn minecraft_install_mods<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    profile_id: String,
    sources: Vec<String>,
) -> ApiResult<Vec<String>> {
    let sources: Vec<PathBuf> = sources.into_iter().map(PathBuf::from).collect();
    with_profile(&app, &state, profile_id, move |_, p| {
        mc::install_mods(p, &sources)
    })
    .await
}

#[tauri::command]
pub async fn minecraft_remove_mod<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    profile_id: String,
    file: String,
) -> ApiResult<String> {
    let root = removed_root(&state);
    with_profile(&app, &state, profile_id, move |_, p| {
        mc::remove_mod(p, &file, &root)
    })
    .await
}

/// Starts a profile (or its launcher, where the launcher cannot start a profile directly).
/// `launcher_only` opens the launcher without starting anything.
#[tauri::command]
pub async fn minecraft_launch<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    profile_id: String,
    launcher_only: Option<bool>,
) -> ApiResult<String> {
    let launcher_only = launcher_only.unwrap_or(false);
    let (exe, args, mode, name) = with_profile(&app, &state, profile_id, move |e, p| {
        let (exe, args) = mc::launch_command(e, p, launcher_only)?;
        // Official launcher: open it with this profile already chosen.
        let mode = if launcher_only {
            "launcher"
        } else if p.launch_direct {
            "direct"
        } else if mc::preselect(p).unwrap_or_else(|err| {
            log::warn!("minecraft: could not preselect {}: {err}", p.name);
            false
        }) {
            "preselected"
        } else {
            "launcher"
        };
        Ok((exe, args, mode, p.name.clone()))
    })
    .await?;
    log::info!(
        "minecraft: starting {name} via {} {:?}",
        exe.display(),
        args
    );
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(&args);
    if let Some(dir) = exe.parent().filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(|e| {
        log::error!("minecraft launch failed: {e}");
        payload("launch", Some("launch_failed"), e.to_string())
    })?;
    Ok(mode.to_string())
}

#[tauri::command]
pub async fn minecraft_open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> ApiResult<()> {
    let dir = with_profile(&app, &state, profile_id, |_, p| {
        Ok(p.mods_dir.clone().unwrap_or_else(|| p.game_dir.clone()))
    })
    .await?;
    open_path(&app, &dir)
}

#[tauri::command]
pub async fn minecraft_dirs(state: State<'_, AppState>) -> ApiResult<Vec<String>> {
    state
        .with_db(|db| {
            Ok(extra_dirs(db)
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect())
        })
        .await
}

#[tauri::command]
pub async fn minecraft_dir_add(state: State<'_, AppState>, path: String) -> ApiResult<()> {
    if !std::path::Path::new(&path).is_dir() {
        return Err(payload(
            "validation",
            Some("folder_missing"),
            "folder missing",
        ));
    }
    state
        .with_db(move |db| {
            db.conn()?.execute(
                "INSERT OR IGNORE INTO minecraft_dirs(path) VALUES (?1)",
                [&path],
            )?;
            Ok(())
        })
        .await
}

#[tauri::command]
pub async fn minecraft_dir_remove(state: State<'_, AppState>, path: String) -> ApiResult<()> {
    state
        .with_db(move |db| {
            let n = db
                .conn()?
                .execute("DELETE FROM minecraft_dirs WHERE path = ?1", [&path])?;
            if n == 0 {
                return Err(CoreError::not_found("folder", &path));
            }
            Ok(())
        })
        .await
}
