//! The phone screen in a small window that stays above all others.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::state::{payload, ApiResult};

pub const LABEL: &str = "mirror-mini";

/// Where the user put it last (logical x, y, width, height) – until GAMEVAULT is closed.
static PLACE: Mutex<Option<(f64, f64, f64, f64)>> = Mutex::new(None);

fn place() -> std::sync::MutexGuard<'static, Option<(f64, f64, f64, f64)>> {
    PLACE.lock().unwrap_or_else(|p| p.into_inner())
}

/// First size: the phone's shape, 460 px on the long side.
fn first_size(w: u32, h: u32) -> (f64, f64) {
    const LONG: f64 = 460.0;
    let (w, h) = (w.max(1) as f64, h.max(1) as f64);
    let k = LONG / w.max(h);
    ((w * k).round().max(200.0), (h * k).round().max(200.0))
}

/// Opens or closes the small window; `back` also shows the big one with the phone page. (Async on purpose: creating a window from a
/// blocking command freezes WebView2.)
#[tauri::command]
pub async fn mirror_mini(app: AppHandle, open: bool, back: Option<bool>) -> ApiResult<bool> {
    if !open {
        close(&app);
        if back == Some(true) {
            let _ = app.emit("gv://mirror-back", ());
            crate::shell::show_main(&app);
        }
        return Ok(false);
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        return Ok(true);
    }
    let (sw, sh) = super::mirror::size().ok_or_else(|| {
        payload(
            "validation",
            Some("not_mirroring"),
            "no phone shares its screen",
        )
    })?;
    let (x, y, w, h) = (*place()).unwrap_or_else(|| {
        let (w, h) = first_size(sw, sh);
        let (mw, mh) = app
            .get_webview_window("main")
            .and_then(|m| m.current_monitor().ok().flatten())
            .map(|m| {
                let s = m.size().to_logical::<f64>(m.scale_factor());
                let p = m.position().to_logical::<f64>(m.scale_factor());
                (p.x + s.width, p.y + s.height)
            })
            .unwrap_or((1920.0, 1080.0));
        // Bottom right, above the taskbar.
        (mw - w - 24.0, mh - h - 72.0, w, h)
    });
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
        .title("GAMEVAULT")
        .inner_size(w, h)
        .min_inner_size(160.0, 160.0)
        .position(x, y)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        .maximizable(false)
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .build()
        .map_err(|e| payload("internal", Some("window"), e.to_string()))?;
    let _ = app.emit("gv://mirror-mini", true);
    Ok(true)
}

pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL).is_some()
}

#[tauri::command]
pub fn mirror_mini_open(app: AppHandle) -> bool {
    is_open(&app)
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let k = w.scale_factor().unwrap_or(1.0);
        if let (Ok(p), Ok(s)) = (w.outer_position(), w.inner_size()) {
            let (p, s) = (p.to_logical::<f64>(k), s.to_logical::<f64>(k));
            *place() = Some((p.x, p.y, s.width, s.height));
        }
        let _ = w.close();
    }
}

/// The window is gone: the page in the main window may show the screen again.
pub fn closed(app: &AppHandle) {
    let _ = app.emit("gv://mirror-mini", false);
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_the_shape_of_the_phone() {
        assert_eq!(super::first_size(1080, 2340), (212.0, 460.0));
        assert_eq!(super::first_size(2340, 1080), (460.0, 212.0));
        assert_eq!(super::first_size(0, 0), (460.0, 460.0));
    }
}
