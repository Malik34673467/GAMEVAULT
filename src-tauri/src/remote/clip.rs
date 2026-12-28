//! One clipboard for PC and phone (off by default, "Zwischenablage abgleichen").
//!
//! PC → phone: whatever is copied on the PC goes to every connected phone with the
//! "clipboard" right. Phone → PC: Android only lets the app in front read the clipboard,
//! so the phone sends it while GAMEVAULT Remote is open.
//!
//! Text only. Passwords stay on the PC: password managers mark what they copy, and such
//! entries are skipped. Nothing is written to the log.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::server::Hub;

pub const MAX_CHARS: usize = 100_000;

static ON: AtomicBool = AtomicBool::new(false);
/// What both sides already know, so nothing goes back and forth.
static KNOWN: Mutex<Option<String>> = Mutex::new(None);

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Switches the sync and tells the phones (they only listen while it is on).
pub fn set_on(hub: Option<&Hub>, on: bool) {
    if ON.swap(on, Ordering::Relaxed) == on {
        return;
    }
    // What was copied before switching on is nobody's business.
    *known() = if on { read() } else { None };
    if let Some(h) = hub {
        h.send_all("clipboard", None, "clipSync", &json!({ "on": on }));
    }
}

fn known() -> std::sync::MutexGuard<'static, Option<String>> {
    KNOWN.lock().unwrap_or_else(|p| p.into_inner())
}

/// Puts text from a phone into the PC's clipboard.
pub fn write(text: &str) -> Result<(), String> {
    *known() = Some(text.to_string());
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_string()))
        .map_err(|e| e.to_string())
}

fn read() -> Option<String> {
    if secret() {
        return None;
    }
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .ok()
}

/// Is this new and worth sending? Remembers it.
fn fresh(known: &mut Option<String>, text: Option<String>) -> Option<String> {
    let text = text.filter(|t| !t.trim().is_empty() && t.chars().count() <= MAX_CHARS)?;
    if known.as_deref() == Some(text.as_str()) {
        return None;
    }
    *known = Some(text.clone());
    Some(text)
}

/// Runs while Remote runs. Asks Windows only for a counter; the clipboard itself is
/// opened when it changed.
pub fn watch(hub: Arc<Hub>, shutdown: tokio::sync::watch::Receiver<bool>) {
    let _ = std::thread::Builder::new()
        .name("gv-clipboard".into())
        .spawn(move || {
            let mut last = None;
            while !*shutdown.borrow() && shutdown.has_changed().is_ok() {
                let active = on() && hub.anyone_can("clipboard");
                std::thread::sleep(Duration::from_millis(if active { 700 } else { 2000 }));
                let seq = sequence();
                if !active || (seq.is_some() && seq == last) {
                    // Copied while no phone was there: not sent afterwards.
                    last = seq;
                    continue;
                }
                last = seq;
                let text = read();
                if let Some(t) = fresh(&mut known(), text) {
                    hub.send_all("clipboard", None, "clip", &json!({ "text": t }));
                }
            }
        });
}

#[cfg(windows)]
fn sequence() -> Option<u32> {
    Some(unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() })
}

#[cfg(not(windows))]
fn sequence() -> Option<u32> {
    None
}

/// Marks used by password managers (and Windows itself) for "keep this out of histories".
#[cfg(windows)]
fn secret() -> bool {
    use windows::core::w;
    use windows::Win32::System::DataExchange::{
        IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };
    [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
        w!("Clipboard Viewer Ignore"),
    ]
    .into_iter()
    .any(|name| unsafe {
        let id = RegisterClipboardFormatW(name);
        id != 0 && IsClipboardFormatAvailable(id).is_ok()
    })
}

#[cfg(not(windows))]
fn secret() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_every_text_once() {
        let mut known = None;
        let t = |s: &str| Some(s.to_string());
        assert_eq!(fresh(&mut known, t("hallo")), t("hallo"));
        assert_eq!(fresh(&mut known, t("hallo")), None, "already known");
        assert_eq!(fresh(&mut known, None), None);
        assert_eq!(fresh(&mut known, t("  \n")), None, "empty");
        assert_eq!(fresh(&mut known, t(&"x".repeat(MAX_CHARS + 1))), None);
        // Came from the phone (see `write`): does not go back.
        known = t("vom Handy");
        assert_eq!(fresh(&mut known, t("vom Handy")), None);
        assert_eq!(fresh(&mut known, t("hallo")), t("hallo"));
    }
}
