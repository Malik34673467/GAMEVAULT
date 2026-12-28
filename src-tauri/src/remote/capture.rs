//! Pictures and videos of the shared phone screen. The page that shows the screen makes
//! them; here they are written into `Dokumente\GAMEVAULT\Handy-Aufnahmen` and added to
//! the gallery. A running recording is a `.part` file and gets its name at the end.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State};

use gamevault_core::services::downloads::sanitize_file_name;
use gamevault_core::services::media;

use crate::state::{payload, ApiResult, AppState};

struct Recording {
    file: File,
    part: PathBuf,
    ext: &'static str,
    device: String,
}

static RECORDING: Mutex<Option<Recording>> = Mutex::new(None);

fn recording() -> std::sync::MutexGuard<'static, Option<Recording>> {
    RECORDING.lock().unwrap_or_else(|p| p.into_inner())
}

fn io(e: std::io::Error) -> gamevault_core::ErrorPayload {
    payload("io", None, e.to_string())
}

fn invalid(why: &'static str) -> gamevault_core::ErrorPayload {
    payload("validation", Some(why), why)
}

/// "S24 Ultra 2026-12-28 16-03-22.png"; never replaces a file.
fn free_name(dir: &Path, device: &str, stamp: &str, ext: &str) -> PathBuf {
    let base = sanitize_file_name(&format!("{device} {stamp}"));
    (1..)
        .map(|i| {
            dir.join(if i == 1 {
                format!("{base}.{ext}")
            } else {
                format!("{base} ({i}).{ext}")
            })
        })
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{base}.{ext}")))
}

fn stamp(state: &AppState) -> String {
    state
        .db()
        .ok()
        .and_then(|db| {
            db.conn()
                .ok()?
                .query_row(
                    "SELECT strftime('%Y-%m-%d %H-%M-%S', 'now', 'localtime')",
                    [],
                    |r| r.get(0),
                )
                .ok()
        })
        .unwrap_or_else(|| super::unix_now().to_string())
}

fn body<'a>(r: &'a Request<'_>) -> ApiResult<&'a [u8]> {
    match r.body() {
        InvokeBody::Raw(b) => Ok(b),
        _ => Err(invalid("not_binary")),
    }
}

/// Into the gallery (and visible for it).
fn publish(app: &AppHandle, path: &Path) {
    let _ = app.asset_protocol_scope().allow_file(path);
    if let Ok(db) = app.state::<AppState>().db() {
        if let Err(e) = media::import_files(&db, &[path.to_string_lossy().into_owned()]) {
            log::warn!("capture: not in the gallery: {e}");
        }
    }
    let _ = app.emit("gv://media-changed", ());
}

/// Saves a PNG of the phone screen. Returns the file name.
#[tauri::command]
pub async fn mirror_shot(
    app: AppHandle,
    state: State<'_, AppState>,
    request: Request<'_>,
) -> ApiResult<String> {
    let data = body(&request)?;
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(invalid("not_a_picture"));
    }
    let device = super::mirror::device_name().ok_or_else(|| invalid("not_mirroring"))?;
    let dir = super::extra::captures_dir(&app);
    std::fs::create_dir_all(&dir).map_err(io)?;
    let path = free_name(&dir, &device, &stamp(&state), "png");
    std::fs::write(&path, data).map_err(io)?;
    publish(&app, &path);
    Ok(name(&path))
}

fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Starts a recording; the phone shows that it is being recorded.
#[tauri::command]
pub async fn mirror_record_start(app: AppHandle, ext: String) -> ApiResult<()> {
    let ext = match ext.as_str() {
        "mp4" => "mp4",
        "webm" => "webm",
        _ => return Err(invalid("format")),
    };
    let device = super::mirror::device_name().ok_or_else(|| invalid("not_mirroring"))?;
    let dir = super::extra::captures_dir(&app);
    std::fs::create_dir_all(&dir).map_err(io)?;
    let part = dir.join(format!("aufnahme-{}.part", super::unix_now()));
    let mut r = recording();
    if r.is_some() {
        return Err(invalid("already_recording"));
    }
    let file = File::create(&part).map_err(io)?;
    *r = Some(Recording {
        file,
        part,
        ext,
        device,
    });
    drop(r);
    tell_phone(true);
    Ok(())
}

fn tell_phone(on: bool) {
    if let Some(d) = super::mirror::device() {
        super::broadcast_to(&d, "recording", &json!({ "on": on }));
    }
}

#[tauri::command]
pub async fn mirror_record_chunk(request: Request<'_>) -> ApiResult<()> {
    let data = body(&request)?;
    match recording().as_mut() {
        Some(r) => r.file.write_all(data).map_err(io),
        None => Err(invalid("not_recording")),
    }
}

/// Finishes the recording. Returns the file name (None: there was nothing to keep).
#[tauri::command]
pub async fn mirror_record_stop(
    app: AppHandle,
    state: State<'_, AppState>,
) -> ApiResult<Option<String>> {
    let Some(r) = recording().take() else {
        return Ok(None);
    };
    tell_phone(false);
    let Recording {
        file,
        part,
        ext,
        device,
    } = r;
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = file.sync_all();
    drop(file);
    if size == 0 {
        let _ = std::fs::remove_file(&part);
        return Ok(None);
    }
    let dir = super::extra::captures_dir(&app);
    let path = free_name(&dir, &device, &stamp(&state), ext);
    std::fs::rename(&part, &path).map_err(io)?;
    publish(&app, &path);
    Ok(Some(name(&path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_and_never_overwrite() {
        let t = tempfile::tempdir().unwrap();
        let a = free_name(t.path(), "Malik's S24/Ultra:", "2026-12-28 16-03-22", "png");
        assert_eq!(a.parent().unwrap(), t.path());
        assert!(!name(&a).contains(['/', ':', '\\']));
        std::fs::write(&a, b"x").unwrap();
        let b = free_name(t.path(), "Malik's S24/Ultra:", "2026-12-28 16-03-22", "png");
        assert_ne!(a, b);
        assert!(name(&b).ends_with("(2).png"));
    }
}
