//! Screen from the phone: the phone encodes its screen as H.264 (hardware) and
//! sends each encoded frame as a binary message:
//!
//! `[1 byte flags][8 bytes timestamp µs, big endian][H.264 Annex-B data]`
//! flags: 1 = codec configuration (SPS/PPS), 2 = key frame.
//!
//! The PC does not decode anything here: frames go unchanged to the Mirror page,
//! which decodes them with the hardware decoder of the web view (WebCodecs).
//! A session exists only after the phone asked for it and the device has the
//! "mirror" right; the user started it on the phone and confirmed Android's dialog.

use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter};

use super::server::AuthedDevice;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub device_id: String,
    pub device_name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub seconds: u64,
    pub bytes: u64,
    pub frames: u64,
}

struct Session {
    device_id: String,
    device_name: String,
    width: u32,
    height: u32,
    fps: u32,
    bitrate_kbps: u32,
    started: Instant,
    bytes: u64,
    frames: u64,
    /// The last codec configuration, so a viewer that opens later can start.
    config: Option<Vec<u8>>,
}

struct State {
    session: Option<Session>,
    channel: Option<Channel<InvokeResponseBody>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    session: None,
    channel: None,
});

const MAX_FRAME: usize = 4 << 20;

fn view(s: &Session) -> SessionView {
    SessionView {
        device_id: s.device_id.clone(),
        device_name: s.device_name.clone(),
        width: s.width,
        height: s.height,
        fps: s.fps,
        bitrate_kbps: s.bitrate_kbps,
        seconds: s.started.elapsed().as_secs(),
        bytes: s.bytes,
        frames: s.frames,
    }
}

pub fn device() -> Option<String> {
    STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .session
        .as_ref()
        .map(|s| s.device_id.clone())
}

fn num(p: &Value, k: &str, min: u32, max: u32, default: u32) -> u32 {
    p.get(k)
        .and_then(Value::as_u64)
        .map(|v| (v as u32).clamp(min, max))
        .unwrap_or(default)
}

/// The phone asks to start sending its screen.
pub fn start(app: &AppHandle, dev: &AuthedDevice, p: &Value) -> Result<Value, String> {
    let mut st = STATE.lock().unwrap_or_else(|x| x.into_inner());
    if let Some(s) = &st.session {
        if s.device_id != dev.id {
            return Err("busy".into());
        }
    }
    let s = Session {
        device_id: dev.id.clone(),
        device_name: dev.name.clone(),
        width: num(p, "width", 160, 3840, 1280),
        height: num(p, "height", 160, 3840, 720),
        fps: num(p, "fps", 5, 60, 30),
        bitrate_kbps: num(p, "bitrateKbps", 500, 40_000, 6_000),
        started: Instant::now(),
        bytes: 0,
        frames: 0,
        config: None,
    };
    let v = view(&s);
    st.session = Some(s);
    drop(st);
    let _ = app.emit("gv://mirror", json!({ "state": "live", "session": v }));
    Ok(json!({ "accepted": true }))
}

/// A frame from the phone.
pub fn frame(device_id: &str, data: &[u8]) {
    if data.len() < 9 || data.len() > MAX_FRAME {
        return;
    }
    let mut st = STATE.lock().unwrap_or_else(|p| p.into_inner());
    let Some(s) = st.session.as_mut() else { return };
    if s.device_id != device_id {
        return;
    }
    s.bytes += data.len() as u64;
    s.frames += 1;
    if data[0] & 1 == 1 {
        s.config = Some(data.to_vec());
    }
    if let Some(ch) = &st.channel {
        if ch.send(InvokeResponseBody::Raw(data.to_vec())).is_err() {
            st.channel = None;
        }
    }
}

/// Ends the session (phone stopped, PC stopped, disconnect, rights removed).
pub fn end(app: &AppHandle, reason: &str) {
    let ended = STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .session
        .take();
    if let Some(s) = ended {
        if reason != "phone" && reason != "disconnected" {
            super::broadcast_to(&s.device_id, "mirrorStop", &json!({ "reason": reason }));
        }
        let _ = app.emit("gv://mirror", json!({ "state": "ended", "reason": reason }));
    }
}

// ----- Commands --------------------------------------------------------------------

/// The Mirror page receives the frames through this channel.
#[tauri::command]
pub fn mirror_attach(channel: Channel<InvokeResponseBody>) -> Option<SessionView> {
    let mut st = STATE.lock().unwrap_or_else(|p| p.into_inner());
    // Send the last codec configuration first, then ask the phone for a key frame.
    if let Some(cfg) = st.session.as_ref().and_then(|s| s.config.clone()) {
        let _ = channel.send(InvokeResponseBody::Raw(cfg));
    }
    st.channel = Some(channel);
    let v = st.session.as_ref().map(view);
    if let Some(s) = &st.session {
        super::broadcast_to(&s.device_id, "keyframe", &json!({}));
    }
    v
}

#[tauri::command]
pub fn mirror_detach() {
    STATE.lock().unwrap_or_else(|p| p.into_inner()).channel = None;
}

#[tauri::command]
pub fn mirror_status() -> Option<SessionView> {
    STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .session
        .as_ref()
        .map(view)
}

/// The decoder lost track (or a viewer joined): ask the phone for a key frame.
#[tauri::command]
pub fn mirror_keyframe() {
    if let Some(d) = device() {
        super::broadcast_to(&d, "keyframe", &json!({}));
    }
}

#[tauri::command]
pub fn mirror_stop(app: AppHandle) {
    end(&app, "pc");
}
