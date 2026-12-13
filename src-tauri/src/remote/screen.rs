//! The PC screen on a phone (only with the phone's "screen" right). One phone at a time.
//!
//! Visible on the PC the whole time: a Windows notification at the start and a banner in
//! GAMEVAULT with "Beenden". The phone acknowledges every picture; the PC never has more
//! than [`MAX_UNACKED`] unacknowledged pictures on the way, so a slow connection (mobile
//! data) gets fewer pictures and lower quality instead of a growing delay.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use gamevault_core::services::screen::{self as sc, Pace};

use super::server::AuthedDevice;

pub const MAX_UNACKED: u32 = 3;

/// Pictures that may be on the way at once: more at high frame rates, so the
/// round trip of the acknowledgement does not limit the rate (USB/Wi-Fi ~5–15 ms).
pub fn max_unacked(fps: u32) -> u32 {
    match fps {
        0..=30 => MAX_UNACKED,
        31..=60 => 4,
        _ => 6,
    }
}
/// No acknowledgement for this long → the phone is gone.
const ACK_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub monitor: Option<usize>,
    pub max_height: u32,
    pub fps: u32,
    pub quality: u8,
}

impl Settings {
    pub fn from_json(p: &Value, base: Settings) -> Settings {
        Settings {
            monitor: p
                .get("monitor")
                .and_then(Value::as_u64)
                .map(|m| m as usize)
                .or(base.monitor),
            max_height: p
                .get("maxHeight")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(240, 1440) as u32)
                .unwrap_or(base.max_height),
            fps: p
                .get("fps")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(1, 120) as u32)
                .unwrap_or(base.fps),
            quality: p
                .get("quality")
                .and_then(Value::as_u64)
                .map(|v| v.clamp(30, 90) as u8)
                .unwrap_or(base.quality),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            monitor: None,
            max_height: 720,
            fps: 24,
            quality: 70,
        }
    }
}

struct Session {
    device: String,
    name: String,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    acked: Arc<AtomicU32>,
    settings: Arc<Mutex<Settings>>,
    started: Instant,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn viewer() -> Option<(String, String, u64)> {
    lock().as_ref().map(|s| {
        (
            s.device.clone(),
            s.name.clone(),
            s.started.elapsed().as_secs(),
        )
    })
}

/// Starts sending the screen to `dev` (ends another phone's view first).
pub fn start(app: &AppHandle, dev: &AuthedDevice, p: &Value) -> Result<Value, String> {
    let settings = Settings::from_json(p, Settings::default());
    // Opened here so the phone gets a clear error right away (e.g. no monitor).
    let grabber = sc::grabber(settings.monitor)?;
    stop(app, None, "other_viewer");
    let s = Session {
        device: dev.id.clone(),
        name: dev.name.clone(),
        stop: Arc::new(AtomicBool::new(false)),
        paused: Arc::new(AtomicBool::new(false)),
        acked: Arc::new(AtomicU32::new(0)),
        settings: Arc::new(Mutex::new(settings)),
        started: Instant::now(),
    };
    let (stop_flag, paused, acked, set) = (
        s.stop.clone(),
        s.paused.clone(),
        s.acked.clone(),
        s.settings.clone(),
    );
    let (device, name) = (s.device.clone(), s.name.clone());
    *lock() = Some(s);
    let app2 = app.clone();
    std::thread::Builder::new()
        .name("gv-screen".into())
        .spawn(move || {
            let reason = run(grabber, &device, &stop_flag, &paused, &acked, &set);
            // Ended by itself (error, phone gone) → clean up and tell everyone.
            let mut guard = lock();
            if guard
                .as_ref()
                .map(|x| Arc::ptr_eq(&x.stop, &stop_flag))
                .unwrap_or(false)
            {
                *guard = None;
                drop(guard);
                ended(&app2, &device, reason);
            }
        })
        .map_err(|e| e.to_string())?;
    log::info!("screen: {name} watches the PC screen ({settings:?})");
    let de = crate::shell::is_german(app);
    crate::shell::notify_always(
        app,
        if de {
            "Bildschirm wird geteilt"
        } else {
            "Screen is shared"
        },
        &if de {
            format!("{name} sieht jetzt deinen PC-Bildschirm. Beenden: GAMEVAULT → Remote.")
        } else {
            format!("{name} now sees your PC screen. Stop: GAMEVAULT → Remote.")
        },
    );
    let _ = app.emit(
        "gv://screen-share",
        json!({ "state": "live", "deviceId": dev.id, "deviceName": dev.name }),
    );
    Ok(json!({ "monitors": sc::monitors(), "settings": settings_json(&settings) }))
}

fn settings_json(s: &Settings) -> Value {
    json!({ "monitor": s.monitor, "maxHeight": s.max_height, "fps": s.fps, "quality": s.quality })
}

fn run(
    mut grabber: Box<dyn sc::Grabber>,
    device: &str,
    stop: &AtomicBool,
    paused: &AtomicBool,
    acked: &AtomicU32,
    settings: &Mutex<Settings>,
) -> &'static str {
    let mut seq: u32 = 0;
    let mut pace = Pace::new(settings.lock().map(|s| s.quality).unwrap_or(70));
    let mut last_fp = 0u64;
    let mut last_sent = Instant::now() - Duration::from_secs(10);
    let mut last_ack_change = Instant::now();
    let mut last_acked = 0;
    let mut errors = 0;
    let mut monitor = settings.lock().map(|s| s.monitor).unwrap_or(None);
    while !stop.load(Ordering::Relaxed) {
        let s = *settings.lock().unwrap_or_else(|p| p.into_inner());
        if s.quality != pace.target_quality {
            pace = Pace::new(s.quality);
        }
        if s.monitor != monitor {
            monitor = s.monitor;
            match sc::grabber(monitor) {
                Ok(g) => {
                    grabber = g;
                    last_fp = 0;
                }
                Err(_) => return "capture_failed",
            }
        }
        let tick = Duration::from_millis(1000 / s.fps.max(1) as u64);
        let t0 = Instant::now();
        if paused.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
            last_ack_change = Instant::now();
            continue;
        }
        let a = acked.load(Ordering::Relaxed);
        if a != last_acked {
            last_acked = a;
            last_ack_change = Instant::now();
        }
        if seq.wrapping_sub(a) >= max_unacked(s.fps) {
            pace.tick(true);
            if last_ack_change.elapsed() > ACK_TIMEOUT {
                return "phone_gone";
            }
            std::thread::sleep(Duration::from_millis(8));
            continue;
        }
        let frame = match grabber.grab() {
            Ok(f) => {
                errors = 0;
                f
            }
            Err(e) => {
                errors += 1;
                if errors > 50 {
                    log::warn!("screen capture keeps failing: {e}");
                    return "capture_failed";
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let (w, h, rgb) = sc::scale_to_rgb(&frame, s.max_height);
        let fp = sc::fingerprint(&rgb);
        // Nothing changed: send nothing (but a picture every 2 s, so the phone knows we live).
        if fp == last_fp && last_sent.elapsed() < Duration::from_secs(2) {
            pace.tick(false);
            std::thread::sleep(tick.saturating_sub(t0.elapsed()));
            continue;
        }
        let jpg = match sc::encode_jpeg(w, h, &rgb, pace.quality) {
            Ok(j) => j,
            Err(_) => return "encode_failed",
        };
        seq = seq.wrapping_add(1);
        let Some(hub) = super::hub() else {
            return "remote_off";
        };
        if !hub.send_binary(device, sc::frame_packet(seq, w as u16, h as u16, &jpg)) {
            // Queue full or phone gone – the acknowledgement check sorts it out.
            seq = seq.wrapping_sub(1);
        } else {
            last_fp = fp;
            last_sent = Instant::now();
        }
        pace.tick(false);
        std::thread::sleep(tick.saturating_sub(t0.elapsed()));
    }
    "stopped"
}

fn ended(app: &AppHandle, device: &str, reason: &str) {
    log::info!("screen: ended ({reason})");
    super::broadcast_to(device, "screenStop", &json!({ "reason": reason }));
    let _ = app.emit(
        "gv://screen-share",
        json!({ "state": "ended", "deviceId": device, "reason": reason }),
    );
}

/// Stops the view (of `device`, or whoever watches).
pub fn stop(app: &AppHandle, device: Option<&str>, reason: &str) {
    let s = {
        let mut g = lock();
        match g.as_ref() {
            Some(s) if device.map(|d| d == s.device).unwrap_or(true) => g.take(),
            _ => None,
        }
    };
    if let Some(s) = s {
        s.stop.store(true, Ordering::Relaxed);
        if reason != "phone" {
            ended(app, &s.device, reason);
        } else {
            let _ = app.emit(
                "gv://screen-share",
                json!({ "state": "ended", "deviceId": s.device, "reason": reason }),
            );
        }
    }
}

fn mine(dev: &AuthedDevice) -> Result<(), String> {
    match lock().as_ref() {
        Some(s) if s.device == dev.id => Ok(()),
        _ => Err("not_watching".into()),
    }
}

pub fn ack(dev: &AuthedDevice, seq: u32) -> Result<Value, String> {
    let g = lock();
    match g.as_ref() {
        Some(s) if s.device == dev.id => {
            // Only forward: an old, late acknowledgement must not undo a newer one.
            let cur = s.acked.load(Ordering::Relaxed);
            if seq.wrapping_sub(cur) < u32::MAX / 2 {
                s.acked.store(seq, Ordering::Relaxed);
            }
            Ok(json!(true))
        }
        _ => Err("not_watching".into()),
    }
}

pub fn set(dev: &AuthedDevice, p: &Value) -> Result<Value, String> {
    mine(dev)?;
    let g = lock();
    let s = g.as_ref().ok_or("not_watching")?;
    let mut cur = s.settings.lock().unwrap_or_else(|x| x.into_inner());
    *cur = Settings::from_json(p, *cur);
    if let Some(paused) = p.get("paused").and_then(Value::as_bool) {
        s.paused.store(paused, Ordering::Relaxed);
    }
    Ok(settings_json(&cur))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_clamped() {
        let s = Settings::from_json(
            &json!({ "maxHeight": 99999, "fps": 0, "quality": 5, "monitor": 1 }),
            Settings::default(),
        );
        assert_eq!(
            s,
            Settings {
                monitor: Some(1),
                max_height: 1440,
                fps: 1,
                quality: 30
            }
        );
        let keep = Settings::from_json(&json!({ "fps": 12 }), s);
        assert_eq!((keep.max_height, keep.fps), (1440, 12));
    }
}
