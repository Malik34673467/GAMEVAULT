//! The phone's newest photos on the Remote page. The phone decides: its owner switches
//! "Fotos am PC zeigen" on in the app and Android asks for the permission. The PC gets
//! small previews; a click lets the phone send the original into "Vom Handy".

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};

use super::server::Hub;

pub const PAGE: usize = 24;
const MAX_THUMB: usize = 120_000;
const WAIT: Duration = Duration::from_secs(15);

type Waiting = HashMap<u64, (String, mpsc::Sender<Value>)>;
static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    /// Number of the photo on the phone (as text: too big for JavaScript numbers).
    pub id: String,
    pub name: String,
    pub size: u64,
    /// Unix milliseconds
    pub taken: i64,
    pub width: u32,
    pub height: u32,
    /// Base64 JPEG
    pub thumb: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub photos: Vec<Photo>,
    pub more: bool,
}

/// Asks the phone and waits for its answer (blocking).
fn ask(hub: &Hub, device: &str, event: &str, mut p: Value) -> Result<Value, String> {
    let req = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    waiting(|w| w.insert(req, (device.to_string(), tx)));
    p["req"] = json!(req);
    let answer = if hub.send_to(device, event, &p) {
        rx.recv_timeout(WAIT).map_err(|_| "no_answer".to_string())
    } else {
        Err("device_offline".into())
    };
    waiting(|w| w.remove(&req));
    let a = answer?;
    match a.get("err").and_then(Value::as_str) {
        // Only codes the interface knows.
        Some(e @ ("off" | "no_permission" | "gone")) => Err(e.into()),
        Some(_) => Err("failed".into()),
        None => Ok(a),
    }
}

fn waiting<T>(f: impl FnOnce(&mut Waiting) -> T) -> T {
    let mut g = WAITING.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// The phone answers (request `photosReply`). Only the phone that was asked counts.
pub fn reply(device: &str, p: &Value) -> bool {
    let Some(req) = p.get("req").and_then(Value::as_u64) else {
        return false;
    };
    waiting(|w| match w.get(&req) {
        Some((d, _)) if d == device => w
            .remove(&req)
            .map(|(_, tx)| tx.send(p.clone()).is_ok())
            .unwrap_or(false),
        _ => false,
    })
}

fn photo(v: &Value) -> Option<Photo> {
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let id = v.get("id")?.as_str()?;
    let thumb = v.get("thumb")?.as_str()?;
    let base64 = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=');
    if id.is_empty()
        || id.len() > 20
        || !id.bytes().all(|b| b.is_ascii_digit())
        || thumb.len() > MAX_THUMB
        || !thumb.bytes().all(base64)
    {
        return None;
    }
    Some(Photo {
        id: id.into(),
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect(),
        size: n("size"),
        taken: v.get("taken").and_then(Value::as_i64).unwrap_or(0),
        width: n("width").min(100_000) as u32,
        height: n("height").min(100_000) as u32,
        thumb: thumb.into(),
    })
}

fn page(a: &Value) -> Page {
    let photos = a
        .get("photos")
        .and_then(Value::as_array)
        .map(|l| l.iter().take(PAGE).filter_map(photo).collect())
        .unwrap_or_default();
    Page {
        photos,
        more: a.get("more").and_then(Value::as_bool).unwrap_or(false),
    }
}

pub fn list(hub: &Hub, device: &str, offset: u32) -> Result<Page, String> {
    let p = json!({ "offset": offset.min(5000), "limit": PAGE });
    ask(hub, device, "photos", p).map(|a| page(&a))
}

/// The phone sends the original as a normal file transfer.
pub fn fetch(hub: &Hub, device: &str, id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 20 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid".into());
    }
    ask(hub, device, "photoGet", json!({ "id": id })).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_clean_photos_get_through() {
        let p = page(&json!({ "more": true, "photos": [
            { "id": "1000", "name": "IMG\n1.jpg", "size": 5, "taken": 7, "width": 4000, "height": 3000, "thumb": "QUJD" },
            { "id": "../x", "thumb": "QUJD" },
            { "id": "2", "thumb": "\"><script>" },
            { "id": "3", "thumb": "A".repeat(MAX_THUMB + 1) },
        ]}));
        assert!(p.more);
        assert_eq!(p.photos.len(), 1);
        assert_eq!(p.photos[0].name, "IMG1.jpg");
    }

    #[test]
    fn only_the_asked_phone_may_answer() {
        let (tx, rx) = mpsc::channel();
        waiting(|w| w.insert(u64::MAX, ("a".into(), tx)));
        assert!(!reply("b", &json!({ "req": u64::MAX })));
        assert!(!reply("a", &json!({ "req": 0 })));
        assert!(reply("a", &json!({ "req": u64::MAX, "x": 1 })));
        assert_eq!(rx.try_recv().unwrap()["x"], 1);
        assert!(!reply("a", &json!({ "req": u64::MAX })), "only once");
    }

    #[test]
    fn nobody_there() {
        let hub = Hub::default();
        assert_eq!(list(&hub, "x", 0).unwrap_err(), "device_offline");
        assert_eq!(fetch(&hub, "x", "1; rm").unwrap_err(), "invalid");
    }
}
