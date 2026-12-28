//! Desktop integration: tray icon, running in the background after closing the
//! window, start with Windows, a global shortcut and Windows notifications.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Window, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

use gamevault_core::services::settings;

use crate::background::{self, settings_map};
use crate::state::{payload, ApiResult, AppState};

/// Passed by the Windows autostart entry.
pub const MINIMIZED_ARG: &str = "--minimized";
pub const TRAY_ID: &str = "gamevault";

fn flag(app: &AppHandle<impl Runtime>, key: &str) -> bool {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else {
        return false;
    };
    settings_map(&db)
        .get(key)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn is_german(app: &AppHandle<impl Runtime>) -> bool {
    let state = app.state::<AppState>();
    state
        .db
        .clone()
        .map(|db| background::language(&settings_map(&db)) == "de")
        .unwrap_or(true)
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        // The vault door waits for this when GAMEVAULT started minimised.
        let _ = app.emit("gv://window-shown", ());
        report_visible(app);
    }
}

/// Last state sent to the window (which starts hidden).
static VISIBLE: AtomicBool = AtomicBool::new(false);

/// Tells the interface whether anybody can see it: background videos and falling snow
/// stop while GAMEVAULT is minimised or only in the tray.
fn report_visible<R: Runtime>(app: &AppHandle<R>) {
    let now = main_visible(app);
    if VISIBLE.swap(now, Ordering::Relaxed) != now {
        let _ = app.emit("gv://window-visible", now);
    }
}

fn main_visible<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window("main")
        .map(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
        .unwrap_or(false)
}

pub fn toggle_main<R: Runtime>(app: &AppHandle<R>) {
    if main_visible(app)
        && app
            .get_webview_window("main")
            .and_then(|w| w.is_focused().ok())
            .unwrap_or(false)
    {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
        report_visible(app);
    } else {
        show_main(app);
    }
}

/// Really ends GAMEVAULT (sessions are closed cleanly on exit).
pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    app.exit(0);
}

// ----- Notifications --------------------------------------------------------------

/// Shows a Windows notification if the user allows this kind (`setting`).
/// A Windows notification that cannot be switched off (e.g. "a phone sees your screen").
pub fn notify_always(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::info!("notification not shown: {e}");
    }
}

pub fn notify(app: &AppHandle, setting: &str, title: &str, body: &str) {
    notify_as(app, setting, setting, title, body);
}

/// Like [`notify`], with a more precise kind for paired phones (e.g. "downloadFailed").
pub fn notify_as(app: &AppHandle, setting: &str, phone_kind: &str, title: &str, body: &str) {
    // Paired phones decide themselves which messages they show.
    crate::remote::notify(phone_kind, title, body);
    if !flag(app, setting) {
        return;
    }
    // "Do not disturb while playing": session-end messages still come (the game is over then).
    if setting != "notifySessionEnd" && flag_or(app, "quietWhileGaming", false) && gaming(app) {
        log::info!("notification held back while a game runs: {title}");
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::info!("notification not shown: {e}");
    }
}

fn gaming(app: &AppHandle) -> bool {
    !app.state::<AppState>()
        .tracker
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .running()
        .is_empty()
}

fn flag_or(app: &AppHandle, key: &str, default: bool) -> bool {
    app.state::<AppState>()
        .db
        .as_deref()
        .and_then(|db| {
            crate::background::settings_map(db)
                .get(key)
                .and_then(|v| v.as_bool())
        })
        .unwrap_or(default)
}

/// "You have been playing for 2 hours" – once per session, if the user wants it.
pub fn notify_play_reminder(app: &AppHandle, game_id: i64, minutes: i64) {
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let Ok(game) = gamevault_core::services::library::get_game(&db, game_id) else {
        return;
    };
    let de = is_german(app);
    let body = if de {
        format!(
            "Du spielst seit {} – Zeit für eine kurze Pause?",
            duration_text(minutes * 60, true)
        )
    } else {
        format!(
            "You have been playing for {} – time for a short break?",
            duration_text(minutes * 60, false)
        )
    };
    if let Err(e) = app
        .notification()
        .builder()
        .title(&game.summary.title)
        .body(&body)
        .show()
    {
        log::info!("notification not shown: {e}");
    }
}

fn duration_text(secs: i64, de: bool) -> String {
    let m = (secs / 60).max(1);
    let (h, m) = (m / 60, m % 60);
    match (h, de) {
        (0, _) => format!("{m} min"),
        (h, true) => format!("{h} Std. {m} min"),
        (h, false) => format!("{h} h {m} min"),
    }
}

pub fn notify_session_end(app: &AppHandle, game_id: i64, secs: i64) {
    if !flag(app, "notifySessionEnd") || secs < 60 {
        return;
    }
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else { return };
    let Ok(game) = gamevault_core::services::library::get_game(&db, game_id) else {
        return;
    };
    let de = is_german(app);
    let body = if de {
        format!("Du hast {} gespielt.", duration_text(secs, true))
    } else {
        format!("You played for {}.", duration_text(secs, false))
    };
    notify(app, "notifySessionEnd", &game.summary.title, &body);
}

pub fn notify_achievements(app: &AppHandle, count: usize) {
    if count == 0 {
        return;
    }
    let de = is_german(app);
    let (title, body) = if de {
        (
            "Neue Erfolge freigeschaltet".to_string(),
            format!("{count} neue Steam-Erfolge seit der letzten Synchronisierung."),
        )
    } else {
        (
            "New achievements unlocked".to_string(),
            format!("{count} new Steam achievements since the last sync."),
        )
    };
    notify(app, "notifyAchievements", &title, &body);
}

pub fn notify_backup_failed(app: &AppHandle) {
    let de = is_german(app);
    if de {
        notify(
            app,
            "notifyBackups",
            "Datensicherung fehlgeschlagen",
            "Die automatische Sicherung konnte nicht erstellt werden. Details in GAMEVAULT unter Backups.",
        );
    } else {
        notify(
            app,
            "notifyBackups",
            "Backup failed",
            "The automatic backup could not be created. See Backups in GAMEVAULT.",
        );
    }
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
}

pub fn notify_storage(app: &AppHandle, a: &gamevault_core::services::storage::StorageAlert) {
    let de = is_german(app);
    let (title, body) = match (a.kind.as_str(), de) {
        ("fast_growth", true) => (
            format!("{}: Speicher sinkt schnell", a.mount),
            format!(
                "Seit gestern sind {} belegt worden. Frei: {}.",
                gb(a.detail),
                gb(a.free)
            ),
        ),
        ("fast_growth", false) => (
            format!("{}: space is shrinking fast", a.mount),
            format!(
                "{} used since yesterday. Free: {}.",
                gb(a.detail),
                gb(a.free)
            ),
        ),
        (_, true) => (
            format!("{}: Speicher fast voll", a.mount),
            format!(
                "Nur noch {} frei. Im Speicher-Manager siehst du, was Platz belegt.",
                gb(a.free)
            ),
        ),
        (_, false) => (
            format!("{}: drive almost full", a.mount),
            format!(
                "Only {} free. The Storage Manager shows what uses the space.",
                gb(a.free)
            ),
        ),
    };
    notify(app, "storageAlerts", &title, &body);
}

pub fn notify_guardian(app: &AppHandle, count: usize) {
    let (title, body) = if is_german(app) {
        (
            "Guardian: Auffälligkeiten gefunden".to_string(),
            format!("Bei {count} Anwendung(en) fehlen oder ändern sich Programmdateien. Details in GAMEVAULT unter Guardian."),
        )
    } else {
        (
            "Guardian: issues found".to_string(),
            format!("Program files are missing or changed in {count} application(s). See Guardian in GAMEVAULT."),
        )
    };
    notify(app, "notifyGuardian", &title, &body);
}

/// Always shown: the user must see what an automation did (no setting can hide it).
pub fn notify_automation(app: &AppHandle, title: &str, body: &str) {
    crate::remote::notify("automation", title, body);
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::info!("notification not shown: {e}");
    }
}

// ----- Tray --------------------------------------------------------------------

fn tray_menu<R: Runtime>(app: &AppHandle<R>, de: bool) -> tauri::Result<Menu<R>> {
    let t = |de_text: &'static str, en_text: &'static str| if de { de_text } else { en_text };
    let open = MenuItem::with_id(
        app,
        "open",
        t("GAMEVAULT öffnen", "Open GAMEVAULT"),
        true,
        None::<&str>,
    )?;
    let library = MenuItem::with_id(
        app,
        "library",
        t("Bibliothek", "Library"),
        true,
        None::<&str>,
    )?;
    let stats = MenuItem::with_id(
        app,
        "statistics",
        t("Statistiken", "Statistics"),
        true,
        None::<&str>,
    )?;
    let update = MenuItem::with_id(
        app,
        "update",
        t("Nach Updates suchen", "Check for updates"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        t("GAMEVAULT beenden", "Quit GAMEVAULT"),
        true,
        None::<&str>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    Menu::with_items(
        app,
        &[&open, &sep1, &library, &stats, &update, &sep2, &quit],
    )
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let de = is_german(app);
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(crate::app_icon::tray(app)?)
        .tooltip("GAMEVAULT")
        .menu(&tray_menu(app, de)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "library" | "statistics" => {
                show_main(app);
                let _ = app.emit("gv://navigate", event.id().as_ref());
            }
            "update" => {
                show_main(app);
                let _ = app.emit("gv://check-update", ());
            }
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Called when the language changes so the tray speaks it too.
pub fn refresh_tray_language(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(menu) = tray_menu(app, is_german(app)) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

/// Closing the window keeps GAMEVAULT running in the tray (if enabled).
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    if window.label() == crate::remote::mini::LABEL {
        if let WindowEvent::Destroyed = event {
            crate::remote::mini::closed(app);
        }
        return;
    }
    if window.label() != "main" {
        return;
    }
    if let WindowEvent::Resized(_) | WindowEvent::Focused(_) = event {
        report_visible(app);
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        if !flag(app, "closeToTray") {
            // Otherwise the small phone window would keep GAMEVAULT alive.
            crate::remote::mini::close(app);
            return;
        }
        api.prevent_close();
        let _ = window.hide();
        report_visible(app);
        let state = app.state::<AppState>();
        if let Some(db) = state.db.clone() {
            if !flag(app, "trayHintShown") {
                let _ = settings::set(&db, "trayHintShown", serde_json::json!(true));
                let (title, body) = if is_german(app) {
                    (
                        "GAMEVAULT läuft im Hintergrund weiter",
                        "Spielzeit wird weiter erfasst. Über das Symbol unten rechts öffnest oder beendest du GAMEVAULT.",
                    )
                } else {
                    (
                        "GAMEVAULT keeps running in the background",
                        "Play time is still recorded. Use the icon in the taskbar corner to open or quit GAMEVAULT.",
                    )
                };
                if let Err(e) = app.notification().builder().title(title).body(body).show() {
                    log::info!("notification not shown: {e}");
                }
            }
        }
    }
}

// ----- Start with Windows ----------------------------------------------------------

/// Should the window stay hidden at this start (autostart with "start minimized")?
pub fn start_hidden(app: &AppHandle) -> bool {
    std::env::args().any(|a| a == MINIMIZED_ARG) && flag(app, "startMinimized")
}

/// Keeps the Windows autostart entry in line with the setting (e.g. after a reinstall).
pub fn sync_autostart(app: &AppHandle) {
    let want = flag(app, "startWithWindows");
    let launcher = app.autolaunch();
    let has = launcher.is_enabled().unwrap_or(false);
    let res = match (want, has) {
        (true, false) => launcher.enable(),
        (false, true) => launcher.disable(),
        _ => Ok(()),
    };
    if let Err(e) = res {
        log::warn!("autostart: {e}");
    }
}

// ----- Global shortcut ----------------------------------------------------------------

pub fn shortcut_plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_main(app);
            }
        })
        .build()
}

/// Registers the shortcut from the settings. `Err(reason)` if Windows refused it
/// (usually because another program already uses it).
pub fn apply_shortcut(app: &AppHandle) -> Result<(), &'static str> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let state = app.state::<AppState>();
    let Some(db) = state.db.clone() else {
        return Ok(());
    };
    let Some(text) = settings_map(&db)
        .get("globalShortcut")
        .and_then(|v| v.as_str())
        .map(str::to_string)
    else {
        return Ok(());
    };
    let shortcut: Shortcut = text.parse().map_err(|_| "shortcut_invalid")?;
    gs.register(shortcut).map_err(|e| {
        log::warn!("global shortcut {text}: {e}");
        "shortcut_taken"
    })
}

// ----- Commands --------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellState {
    pub autostart: bool,
    pub shortcut_ok: bool,
    pub shortcut_error: Option<String>,
}

/// Applies tray language, autostart and shortcut after the settings changed.
#[tauri::command]
pub async fn shell_apply(app: AppHandle, _state: State<'_, AppState>) -> ApiResult<ShellState> {
    refresh_tray_language(&app);
    crate::app_icon::apply(&app);
    crate::discord::wake();
    sync_autostart(&app);
    let shortcut = apply_shortcut(&app);
    Ok(ShellState {
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        shortcut_ok: shortcut.is_ok(),
        shortcut_error: shortcut.err().map(str::to_string),
    })
}

#[tauri::command]
pub async fn shell_test_notification(app: AppHandle) -> ApiResult<()> {
    let (title, body) = if is_german(&app) {
        (
            "GAMEVAULT",
            "So sehen Benachrichtigungen von GAMEVAULT aus.",
        )
    } else {
        ("GAMEVAULT", "This is how GAMEVAULT notifications look.")
    };
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| payload("internal", Some("notification_failed"), e.to_string()))
}

#[tauri::command]
pub async fn app_quit(app: AppHandle) -> ApiResult<()> {
    quit(&app);
    Ok(())
}

// ----- Periodic jobs -------------------------------------------------------------------

/// Light jobs while GAMEVAULT runs (also in the tray): Roblox play time every
/// few minutes, update check and backup check every few hours.
pub fn start_periodic(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("gv-periodic".into())
        .spawn(move || {
            let started = Instant::now();
            let mut last_long = Instant::now();
            // The first update check runs shortly after start.
            let mut update_due = Some(Instant::now() + Duration::from_secs(15));
            loop {
                std::thread::sleep(Duration::from_secs(60));
                if started.elapsed().as_secs() % 300 < 60 {
                    background::sync_roblox_playtime(&app);
                }
                if update_due.map(|d| Instant::now() >= d).unwrap_or(false) {
                    update_due = Some(Instant::now() + Duration::from_secs(6 * 3600));
                    if flag(&app, "autoUpdateCheck") {
                        let a = app.clone();
                        let early = started.elapsed() < Duration::from_secs(120);
                        tauri::async_runtime::spawn(async move {
                            crate::updater::background_check(a, early).await;
                        });
                    }
                }
                if last_long.elapsed() >= Duration::from_secs(6 * 3600) {
                    last_long = Instant::now();
                    background::auto_backup(&app);
                }
            }
        });
}

pub fn window_hidden(app: &AppHandle) -> bool {
    !main_visible(app)
}
