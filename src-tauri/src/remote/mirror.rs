//! Screen from the phone: the phone encodes its screen as H.264 (hardware) and
//! sends each encoded frame as a binary message:
//!
//! `[1 byte flags][8 bytes timestamp µs, big endian][data]`
//! flags: 1 = codec configuration, 2 = key frame, 4 = audio (Opus or AAC packet;
//! without 4 the data is H.264 Annex-B video).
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

use gamevault_core::services::remote::DeviceSettings;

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
    /// "opus" or "aac" when the phone sends sound.
    pub audio_codec: Option<String>,
    pub sample_rate: u32,
    pub channels: u32,
}

#[derive(Clone)]
struct Audio {
    codec: String,
    sample_rate: u32,
    channels: u32,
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
    audio: Option<Audio>,
    audio_config: Option<Vec<u8>>,
    /// Since when the phone's connection is gone (None = connected).
    offline: Option<Instant>,
}

/// Lost connection: the sharing waits this long for the phone to come back.
const OFFLINE_GRACE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

struct State {
    session: Option<Session>,
    /// The window that shows the screen ("main" or the small one) and its channel.
    channel: Option<(String, Channel<InvokeResponseBody>)>,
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
        audio_codec: s.audio.as_ref().map(|a| a.codec.clone()),
        sample_rate: s.audio.as_ref().map(|a| a.sample_rate).unwrap_or(0),
        channels: s.audio.as_ref().map(|a| a.channels).unwrap_or(0),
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

pub fn device_name() -> Option<String> {
    STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .session
        .as_ref()
        .map(|s| s.device_name.clone())
}

pub fn size() -> Option<(u32, u32)> {
    STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .session
        .as_ref()
        .map(|s| (s.width, s.height))
}

fn num(p: &Value, k: &str, min: u32, max: u32, default: u32) -> u32 {
    p.get(k)
        .and_then(Value::as_u64)
        .map(|v| (v as u32).clamp(min, max))
        .unwrap_or(default)
}

/// Picture size after the PC's limit for this phone (short side ≤ `max_short`).
pub fn limit_size(w: u32, h: u32, max_short: u32) -> (u32, u32) {
    let short = w.min(h);
    if max_short == 0 || short <= max_short {
        return (w, h);
    }
    let scale = max_short as f64 / short as f64;
    let r16 = |v: u32| (((v as f64 * scale) / 16.0).round() as u32 * 16).max(160);
    (r16(w), r16(h))
}

/// The phone asks to start sending its screen. Answers with the values the phone
/// must use (the PC may lower size, frame rate and switch sound off).
pub fn start(
    app: &AppHandle,
    dev: &AuthedDevice,
    p: &Value,
    limits: &DeviceSettings,
) -> Result<Value, String> {
    let mut st = STATE.lock().unwrap_or_else(|x| x.into_inner());
    if let Some(s) = &st.session {
        if s.device_id != dev.id {
            return Err("busy".into());
        }
    }
    let (w0, h0) = (
        num(p, "width", 160, 3840, 1280),
        num(p, "height", 160, 3840, 720),
    );
    let (width, height) = limit_size(w0, h0, limits.max_height);
    let mut fps = num(p, "fps", 5, 120, 30);
    if limits.max_fps > 0 {
        fps = fps.min(limits.max_fps);
    }
    // Fewer pixels/frames need fewer bits.
    let area = (width * height) as f64 / (w0 * h0) as f64;
    let rate = fps as f64 / num(p, "fps", 5, 120, 30) as f64;
    let bitrate_kbps =
        ((num(p, "bitrateKbps", 500, 40_000, 6_000) as f64 * area * rate.max(0.5)) as u32).max(500);
    let audio = p.get("audio").filter(|_| limits.audio).and_then(|a| {
        let codec = a.get("codec")?.as_str()?;
        if codec != "opus" && codec != "aac" {
            return None;
        }
        Some(Audio {
            codec: codec.into(),
            sample_rate: num(a, "sampleRate", 8_000, 48_000, 48_000),
            channels: num(a, "channels", 1, 2, 2),
        })
    });
    let answer = json!({
        "accepted": true, "width": width, "height": height, "fps": fps,
        "bitrateKbps": bitrate_kbps, "audio": audio.is_some(),
    });
    // The same phone again after a reconnect, same picture: just continue (the viewer
    // keeps its decoder; the phone sends a fresh key frame).
    if let Some(cur) = st.session.as_mut() {
        if cur.device_id == dev.id
            && (cur.width, cur.height, cur.fps) == (width, height, fps)
            && cur.audio.as_ref().map(|a| &a.codec) == audio.as_ref().map(|a| &a.codec)
        {
            cur.offline = None;
            log::info!("mirror: {} continues", dev.name);
            return Ok(answer);
        }
    }
    let s = Session {
        device_id: dev.id.clone(),
        device_name: dev.name.clone(),
        width,
        height,
        fps,
        bitrate_kbps,
        started: Instant::now(),
        bytes: 0,
        frames: 0,
        config: None,
        audio: audio.clone(),
        audio_config: None,
        offline: None,
    };
    let v = view(&s);
    st.session = Some(s);
    drop(st);
    let _ = app.emit("gv://mirror", json!({ "state": "live", "session": v }));
    Ok(answer)
}

/// The sharing phone lost its connection: keep the session for a while.
pub fn phone_offline(app: &AppHandle, device_id: &str) {
    let since = {
        let mut st = STATE.lock().unwrap_or_else(|p| p.into_inner());
        match st.session.as_mut() {
            Some(s) if s.device_id == device_id && s.offline.is_none() => {
                let now = Instant::now();
                s.offline = Some(now);
                now
            }
            _ => return,
        }
    };
    log::info!("mirror: phone disconnected – waiting for it to come back");
    let (app, device) = (app.clone(), device_id.to_string());
    let _ = std::thread::Builder::new()
        .name("gv-mirror-grace".into())
        .spawn(move || {
            std::thread::sleep(OFFLINE_GRACE);
            let still = STATE
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .session
                .as_ref()
                .map(|s| s.device_id == device && s.offline == Some(since))
                .unwrap_or(false);
            if still {
                end(&app, "disconnected");
            }
        });
}

pub fn phone_online(device_id: &str) {
    let mut st = STATE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(s) = st.session.as_mut().filter(|s| s.device_id == device_id) {
        s.offline = None;
    }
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
    let audio = data[0] & 4 != 0;
    if audio && s.audio.is_none() {
        return;
    }
    s.bytes += data.len() as u64;
    if !audio {
        s.frames += 1;
    }
    if data[0] & 1 == 1 {
        if audio {
            s.audio_config = Some(data.to_vec());
        } else {
            s.config = Some(data.to_vec());
        }
    }
    if let Some((_, ch)) = &st.channel {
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
        super::mini::close(app);
        // Control of the phone ends with the sharing.
        super::extra::set_control(None);
        let _ = app.emit(
            "gv://remote-control",
            json!({ "deviceId": s.device_id, "state": "stopped" }),
        );
    }
}

// ----- Commands --------------------------------------------------------------------

/// The Mirror page (or the small window) receives the frames through this channel.
#[tauri::command]
pub fn mirror_attach(
    window: tauri::WebviewWindow,
    channel: Channel<InvokeResponseBody>,
) -> Option<SessionView> {
    let mut st = STATE.lock().unwrap_or_else(|p| p.into_inner());
    // Send the last codec configuration first, then ask the phone for a key frame.
    if let Some(s) = st.session.as_ref() {
        for cfg in [s.config.clone(), s.audio_config.clone()]
            .into_iter()
            .flatten()
        {
            let _ = channel.send(InvokeResponseBody::Raw(cfg));
        }
    }
    st.channel = Some((window.label().to_string(), channel));
    let v = st.session.as_ref().map(view);
    if let Some(s) = &st.session {
        super::broadcast_to(&s.device_id, "keyframe", &json!({}));
    }
    v
}

#[tauri::command]
pub fn mirror_detach<R: tauri::Runtime>(window: tauri::WebviewWindow<R>) {
    let mut st = STATE.lock().unwrap_or_else(|p| p.into_inner());
    // The other window may have taken over in the meantime.
    if st.channel.as_ref().map(|(w, _)| w == window.label()) == Some(true) {
        st.channel = None;
    }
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

#[cfg(test)]
mod tests {
    use super::limit_size;

    #[test]
    fn size_limit_keeps_shape() {
        assert_eq!(limit_size(1080, 2400, 0), (1080, 2400));
        assert_eq!(limit_size(1080, 2400, 1080), (1080, 2400));
        assert_eq!(limit_size(1080, 2400, 720), (720, 1600));
        assert_eq!(limit_size(2400, 1080, 480), (1072, 480));
    }
}
