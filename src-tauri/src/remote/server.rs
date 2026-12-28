//! GAMEVAULT REMOTE connection server: TLS 1.2/1.3 WebSocket on the local network.
//!
//! This part knows nothing about Tauri, so it can be tested with a simulated phone.
//! Protocol (JSON text messages, binary messages only for the screen stream):
//!
//! phone → PC                                   PC → phone
//! `{"t":"pair","code","name","model"}`         `{"t":"pairPending","expiresIn"}`
//!                                              `{"t":"paired","device","token",…welcome}`
//!                                              `{"t":"denied","reason"}`
//! `{"t":"hello","device","token"}`             `{"t":"welcome",…}` or `denied`
//! `{"t":"req","id":1,"m":"hw","p":{}}`         `{"t":"res","id":1,"ok":true,"d":…}`
//! `{"t":"sub","topics":["hw","status"]}`       `{"t":"evt","e":"hw","d":…}`
//! `{"t":"ping"}`                               `{"t":"pong"}`
//! binary: screen frames (only while mirroring is allowed and started)

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

use super::guard::{Guard, Refusal};

/// A phone that proved who it is.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthedDevice {
    pub id: String,
    pub name: String,
    pub permissions: Vec<String>,
}

impl AuthedDevice {
    pub fn can(&self, p: &str) -> bool {
        self.permissions.iter().any(|x| x == p)
    }
}

/// What a phone says about itself when it pairs.
#[derive(Debug, Clone, Default)]
pub struct PairingPhone {
    pub name: String,
    pub model: Option<String>,
    /// Fixed identity of the phone (hash), so a re-paired phone keeps its entry.
    pub hw: Option<String>,
}

/// What the server needs from the app.
pub trait Backend: Send + Sync + 'static {
    fn authenticate(&self, device: &str, token: &str, ip: &str) -> Option<AuthedDevice>;
    /// Checks the pairing code and asks the user. Returns a request id to wait for.
    fn pair_begin(&self, code: &str, phone: &PairingPhone, ip: &str) -> Result<u64, String>;
    /// The user allowed it: store the device. Returns (device, secret token).
    fn pair_finish(&self, phone: &PairingPhone, ip: &str)
        -> Result<(AuthedDevice, String), String>;
    /// The user did not allow it (or not in time): the code may be used again.
    fn pair_cancelled(&self) {}
    fn welcome(&self, dev: &AuthedDevice) -> Value;
    /// Runs a request (blocking is fine – it runs on a worker thread).
    fn handle(&self, dev: &AuthedDevice, method: &str, params: Value) -> Result<Value, String>;
    fn on_binary(&self, dev: &AuthedDevice, data: &[u8]);
    /// `route`: see [`route`].
    fn on_connect(&self, dev: &AuthedDevice, route: &str);
    fn on_disconnect(&self, dev: &AuthedDevice);
}

struct Conn {
    device: AuthedDevice,
    topics: HashSet<String>,
    tx: mpsc::Sender<Message>,
    route: &'static str,
    since: Instant,
    link: Arc<Link>,
}

/// Measured values of one connection.
#[derive(Default)]
struct Link {
    sent: AtomicU64,
    received: AtomicU64,
    /// Round trip in µs; 0 = not measured yet.
    rtt_us: AtomicU64,
}

/// How a phone is connected right now (shown on the Remote page).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
    pub device_id: String,
    pub route: &'static str,
    pub delay_ms: Option<f64>,
    /// Bytes since the connection started (the page makes a speed out of it).
    pub sent: u64,
    pub received: u64,
    pub seconds: u64,
}

/// The way a phone comes in: USB cable (adb forwards to the PC itself), Tailscale or the
/// network at home.
pub fn route(ip: IpAddr) -> &'static str {
    let ip = match ip {
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(IpAddr::V4)
            .unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    };
    match ip {
        ip if ip.is_loopback() => "usb",
        IpAddr::V4(v4) if v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]) => {
            "tailscale"
        }
        // Tailscale's own IPv6 range.
        IpAddr::V6(v6) if v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0] => "tailscale",
        _ => "wlan",
    }
}

fn message_len(m: &Message) -> u64 {
    match m {
        Message::Text(t) => t.len() as u64,
        Message::Binary(b) => b.len() as u64,
        _ => 0,
    }
}

/// Shared state: open connections and pairing requests waiting for the user.
pub struct Hub {
    /// Zero point of the ping timestamps.
    born: Instant,
    conns: Mutex<HashMap<u64, Conn>>,
    pending: Mutex<HashMap<u64, oneshot::Sender<bool>>>,
    next: AtomicU64,
    /// Against guessing and flooding.
    pub guard: Arc<Guard>,
}

pub const PAIR_WAIT: Duration = Duration::from_secs(90);
const AUTH_WAIT: Duration = Duration::from_secs(20);
const IDLE: Duration = Duration::from_secs(60);
pub const MAX_MESSAGE: usize = 8 << 20;

fn evt(e: &str, d: Value) -> Message {
    Message::text(json!({ "t": "evt", "e": e, "d": d }).to_string())
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            born: Instant::now(),
            conns: Default::default(),
            pending: Default::default(),
            next: Default::default(),
            guard: Default::default(),
        }
    }
}

impl Hub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Asks every phone for a sign of life; the answers fill [`Hub::links`].
    pub fn ping(&self) {
        let now = (self.born.elapsed().as_micros() as u64).to_be_bytes();
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        for c in conns.values() {
            let _ = c.tx.try_send(Message::Ping(now.to_vec().into()));
        }
    }

    fn pong(&self, link: &Link, payload: &[u8]) {
        let Ok(b) = <[u8; 8]>::try_from(payload) else {
            return;
        };
        let now = self.born.elapsed().as_micros() as u64;
        // A made-up time stamp of a phone must not show nonsense.
        if let Some(us) = now
            .checked_sub(u64::from_be_bytes(b))
            .filter(|u| *u < 60_000_000)
        {
            link.rtt_us.store(us.max(1), Ordering::Relaxed);
        }
    }

    /// The connected phones with their newest connection each.
    pub fn links(&self) -> Vec<LinkView> {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        let mut ids: Vec<&u64> = conns.keys().collect();
        ids.sort();
        let mut out: Vec<LinkView> = Vec::new();
        for id in ids.into_iter().rev() {
            let c = &conns[id];
            if out.iter().any(|v| v.device_id == c.device.id) {
                continue;
            }
            let us = c.link.rtt_us.load(Ordering::Relaxed);
            out.push(LinkView {
                device_id: c.device.id.clone(),
                route: c.route,
                delay_ms: (us > 0).then(|| (us as f64 / 100.0).round() / 10.0),
                sent: c.link.sent.load(Ordering::Relaxed),
                received: c.link.received.load(Ordering::Relaxed),
                seconds: c.since.elapsed().as_secs(),
            });
        }
        out
    }

    /// Sends an event to every connected phone with `perm`, except `skip`.
    pub fn send_all(&self, perm: &str, skip: Option<&str>, e: &str, d: &Value) {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        for c in conns
            .values()
            .filter(|c| c.device.can(perm) && skip != Some(c.device.id.as_str()))
        {
            let _ = c.tx.try_send(evt(e, d.clone()));
        }
    }

    /// Is a phone with this right connected?
    pub fn anyone_can(&self, perm: &str) -> bool {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        conns.values().any(|c| c.device.can(perm))
    }

    fn id(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Sends an event to every phone that subscribed to `topic` and has `perm`.
    /// Slow phones skip events instead of slowing the PC down.
    pub fn broadcast(&self, topic: &str, perm: &str, d: &Value) {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        for c in conns
            .values()
            .filter(|c| c.topics.contains(topic) && c.device.can(perm))
        {
            let _ = c.tx.try_send(evt(topic, d.clone()));
        }
    }

    /// Like [`Hub::broadcast`], but leaves out the devices in `skip`.
    pub fn broadcast_except(&self, topic: &str, perm: &str, d: &Value, skip: &HashSet<String>) {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        for c in conns.values().filter(|c| {
            c.topics.contains(topic) && c.device.can(perm) && !skip.contains(&c.device.id)
        }) {
            let _ = c.tx.try_send(evt(topic, d.clone()));
        }
    }

    /// Sends an event to one phone (all its connections).
    pub fn send_to(&self, device: &str, e: &str, d: &Value) -> bool {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        let mut sent = false;
        for c in conns.values().filter(|c| c.device.id == device) {
            sent |= c.tx.try_send(evt(e, d.clone())).is_ok();
        }
        sent
    }

    /// Sends a binary frame (PC screen) to one phone. `false` if its queue is full.
    pub fn send_binary(&self, device: &str, data: Vec<u8>) -> bool {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        let mut sent = false;
        for c in conns.values().filter(|c| c.device.id == device) {
            sent |= c.tx.try_send(Message::binary(data.clone())).is_ok();
        }
        sent
    }

    pub fn has_topic(&self, topic: &str) -> bool {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        conns.values().any(|c| c.topics.contains(topic))
    }

    pub fn connected(&self) -> Vec<String> {
        let conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        let mut v: Vec<String> = conns.values().map(|c| c.device.id.clone()).collect();
        v.sort();
        v.dedup();
        v
    }

    /// New rights take effect at once (and the phone is told).
    pub fn update_permissions(&self, device: &str, perms: &[String]) {
        let mut conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        for c in conns.values_mut().filter(|c| c.device.id == device) {
            c.device.permissions = perms.to_vec();
            let _ = c.tx.try_send(evt("perms", json!(perms)));
        }
    }

    /// Ends all connections of a device (e.g. after removing it).
    pub fn disconnect(&self, device: &str) {
        let mut conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        conns.retain(|_, c| {
            if c.device.id == device {
                let _ = c.tx.try_send(Message::Close(None));
                false
            } else {
                true
            }
        });
    }

    pub fn disconnect_all(&self) {
        let mut conns = self.conns.lock().unwrap_or_else(|p| p.into_inner());
        for c in conns.values() {
            let _ = c.tx.try_send(Message::Close(None));
        }
        conns.clear();
    }

    pub fn new_pair_request(&self) -> (u64, oneshot::Receiver<bool>) {
        let id = self.id();
        let (tx, rx) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, tx);
        (id, rx)
    }

    /// The user's answer to a pairing request.
    pub fn answer_pair(&self, request: u64, allow: bool) -> bool {
        match self
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&request)
        {
            Some(tx) => tx.send(allow).is_ok(),
            None => false,
        }
    }

    fn drop_pending(&self, request: u64) {
        self.pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&request);
    }
}

/// Requests waiting for the user to answer (used by the backend to wait on).
pub fn ws_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE))
        .read_buffer_size(64 * 1024)
        .write_buffer_size(0)
}

/// Accepts connections until `shutdown` turns true.
pub async fn run(
    listener: TcpListener,
    tls: Arc<rustls::ServerConfig>,
    backend: Arc<dyn Backend>,
    hub: Arc<Hub>,
    pair_waiters: Arc<PairWaiters>,
    mut shutdown: watch::Receiver<bool>,
) {
    let acceptor = TlsAcceptor::from(tls);
    let guard = hub.guard.clone();
    loop {
        tokio::select! {
            r = listener.accept() => {
                let Ok((stream, addr)) = r else {
                    // E.g. no more file handles: do not spin.
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                // Refused before any of the caller's data is read.
                let permit = match guard.enter(addr.ip()) {
                    Ok(p) => p,
                    Err(why) => {
                        if why == Refusal::NotLocal {
                            log::warn!("remote: refused {} (not from the own network)", addr.ip());
                        }
                        continue;
                    }
                };
                let guard = guard.clone();
                let _ = stream.set_nodelay(true);
                let acceptor = acceptor.clone();
                let backend = backend.clone();
                let hub = hub.clone();
                let waiters = pair_waiters.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    if let Err(e) = connection(stream, addr, acceptor, backend, hub, waiters, guard).await {
                        log::info!("remote connection from {} ended: {e}", addr.ip());
                    }
                });
            }
            _ = shutdown.changed() => {
                if *shutdown.borrow() { break; }
            }
        }
    }
    hub.disconnect_all();
}

/// Answers discovery broadcasts (`GVDISCOVER`) so a phone finds the PC again
/// when its address changed. Tells only port, certificate fingerprint and name.
pub async fn discovery(socket: UdpSocket, reply: Vec<u8>, mut shutdown: watch::Receiver<bool>) {
    let mut buf = [0u8; 64];
    loop {
        tokio::select! {
            r = socket.recv_from(&mut buf) => {
                if let Ok((n, from)) = r {
                    // Never answers the open internet.
                    if &buf[..n.min(10)] == b"GVDISCOVER" && super::guard::is_own_network(from.ip()) {
                        let _ = socket.send_to(&reply, from).await;
                    }
                }
            }
            _ = shutdown.changed() => {
                if *shutdown.borrow() { break; }
            }
        }
    }
}

/// Pairing requests: the backend registers a request id, the connection waits on it.
#[derive(Default)]
pub struct PairWaiters {
    inner: Mutex<HashMap<u64, oneshot::Receiver<bool>>>,
}

impl PairWaiters {
    pub fn put(&self, id: u64, rx: oneshot::Receiver<bool>) {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, rx);
    }
    fn take(&self, id: u64) -> Option<oneshot::Receiver<bool>> {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id)
    }
}

async fn connection(
    stream: tokio::net::TcpStream,
    addr: SocketAddr,
    acceptor: TlsAcceptor,
    backend: Arc<dyn Backend>,
    hub: Arc<Hub>,
    waiters: Arc<PairWaiters>,
    guard: Arc<Guard>,
) -> Result<(), String> {
    let ip = addr.ip().to_string();
    let wrong = |what: &str| {
        if guard.failed(addr.ip()) {
            log::warn!("remote: too many wrong logins from {ip} ({what}) – locked for a while");
        }
    };
    let tls = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream))
        .await
        .map_err(|_| "tls timeout")?
        .map_err(|e| format!("tls: {e}"))?;
    let ws = tokio::time::timeout(
        Duration::from_secs(10),
        tokio_tungstenite::accept_async_with_config(tls, Some(ws_config())),
    )
    .await
    .map_err(|_| "handshake timeout")?
    .map_err(|e| format!("handshake: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let (tx, mut rx) = mpsc::channel::<Message>(256);
    let link = Arc::new(Link::default());
    let out = link.clone();
    let writer = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            let close = matches!(m, Message::Close(_));
            let len = message_len(&m);
            if sink.send(m).await.is_err() || close {
                break;
            }
            out.sent.fetch_add(len, Ordering::Relaxed);
        }
        let _ = sink.close().await;
    });
    let send = |v: Value| {
        let tx = tx.clone();
        async move {
            let _ = tx.send(Message::text(v.to_string())).await;
        }
    };

    // --- Who is this? -------------------------------------------------------------
    let first = tokio::time::timeout(AUTH_WAIT, stream.next())
        .await
        .map_err(|_| "no hello")?;
    let Some(Ok(Message::Text(text))) = first else {
        return Err("closed before hello".into());
    };
    let msg: Value = serde_json::from_str(text.as_str()).map_err(|_| {
        wrong("no login message");
        "bad json"
    })?;
    let s = |k: &str| msg.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let device = match s("t").as_str() {
        "hello" => match backend.authenticate(&s("device"), &s("token"), &ip) {
            Some(d) => {
                guard.succeeded(addr.ip());
                log::info!("remote: {} connected from {ip}", d.name);
                send(json!({ "t": "welcome", "d": backend.welcome(&d) })).await;
                d
            }
            None => {
                wrong("unknown device");
                send(json!({ "t": "denied", "reason": "unknown_device" })).await;
                let _ = tx.send(Message::Close(None)).await;
                drop(tx);
                let _ = writer.await;
                return Err("unknown device".into());
            }
        },
        "pair" => {
            let phone = PairingPhone {
                name: s("name"),
                model: msg.get("model").and_then(Value::as_str).map(str::to_string),
                hw: msg.get("hw").and_then(Value::as_str).map(str::to_string),
            };
            let req = match backend.pair_begin(&s("code"), &phone, &ip) {
                Ok(r) => r,
                Err(reason) => {
                    if reason == "wrong_code" {
                        wrong("pairing code");
                    }
                    send(json!({ "t": "denied", "reason": reason })).await;
                    let _ = tx.send(Message::Close(None)).await;
                    drop(tx);
                    let _ = writer.await;
                    return Err("pairing refused".into());
                }
            };
            send(json!({ "t": "pairPending", "expiresIn": PAIR_WAIT.as_secs() })).await;
            let allowed = match waiters.take(req) {
                Some(rx) => matches!(tokio::time::timeout(PAIR_WAIT, rx).await, Ok(Ok(true))),
                None => false,
            };
            hub.drop_pending(req);
            if !allowed {
                backend.pair_cancelled();
                send(json!({ "t": "denied", "reason": "not_allowed" })).await;
                let _ = tx.send(Message::Close(None)).await;
                drop(tx);
                let _ = writer.await;
                return Err("pairing not allowed".into());
            }
            let (d, token) = backend.pair_finish(&phone, &ip)?;
            guard.succeeded(addr.ip());
            send(
                json!({ "t": "paired", "device": d.id, "token": token, "d": backend.welcome(&d) }),
            )
            .await;
            d
        }
        _ => {
            wrong("no login message");
            return Err("expected hello".into());
        }
    };

    let conn_id = hub.id();
    hub.conns.lock().unwrap_or_else(|p| p.into_inner()).insert(
        conn_id,
        Conn {
            device: device.clone(),
            topics: HashSet::new(),
            tx: tx.clone(),
            route: route(addr.ip()),
            since: Instant::now(),
            link: link.clone(),
        },
    );
    backend.on_connect(&device, route(addr.ip()));

    // --- Session ------------------------------------------------------------------
    let current = |hub: &Hub| -> Option<AuthedDevice> {
        hub.conns
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&conn_id)
            .map(|c| c.device.clone())
    };
    loop {
        let next = match tokio::time::timeout(IDLE, stream.next()).await {
            Ok(n) => n,
            Err(_) => break, // silent for a minute → gone
        };
        let Some(Ok(m)) = next else { break };
        link.received.fetch_add(message_len(&m), Ordering::Relaxed);
        // Rights can change while connected; a removed device is cut off.
        let Some(dev) = current(&hub) else { break };
        match m {
            Message::Text(t) => {
                let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else {
                    continue;
                };
                match v.get("t").and_then(Value::as_str).unwrap_or("") {
                    "ping" => send(json!({ "t": "pong" })).await,
                    "sub" => {
                        let topics: HashSet<String> = v
                            .get("topics")
                            .and_then(Value::as_array)
                            .map(|a| {
                                a.iter()
                                    .filter_map(|x| x.as_str().map(str::to_string))
                                    .take(16)
                                    .collect()
                            })
                            .unwrap_or_default();
                        if let Some(c) = hub
                            .conns
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .get_mut(&conn_id)
                        {
                            c.topics = topics;
                        }
                    }
                    "req" => {
                        let id = v.get("id").cloned().unwrap_or(Value::Null);
                        let method = v
                            .get("m")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .chars()
                            .take(40)
                            .collect::<String>();
                        let params = v.get("p").cloned().unwrap_or(Value::Null);
                        let backend = backend.clone();
                        let tx = tx.clone();
                        tokio::spawn(async move {
                            let r = tokio::task::spawn_blocking(move || {
                                backend.handle(&dev, &method, params)
                            })
                            .await
                            .unwrap_or_else(|_| Err("internal".into()));
                            let reply = match r {
                                Ok(d) => json!({ "t": "res", "id": id, "ok": true, "d": d }),
                                Err(e) => json!({ "t": "res", "id": id, "ok": false, "err": e }),
                            };
                            let _ = tx.send(Message::text(reply.to_string())).await;
                        });
                    }
                    _ => {}
                }
            }
            Message::Binary(b) => backend.on_binary(&dev, &b),
            Message::Pong(p) => hub.pong(&link, &p),
            Message::Close(_) => break,
            _ => {}
        }
    }
    hub.conns
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(&conn_id);
    backend.on_disconnect(&device);
    let _ = tx.send(Message::Close(None)).await;
    drop(tx);
    let _ = writer.await;
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, SignatureScheme};
    use sha2::{Digest, Sha256};

    /// Trusts exactly one certificate, like the phone does.
    #[derive(Debug)]
    pub struct Pinned(pub String, pub Arc<rustls::crypto::CryptoProvider>);

    impl ServerCertVerifier for Pinned {
        fn verify_server_cert(
            &self,
            end: &CertificateDer<'_>,
            _: &[CertificateDer<'_>],
            _: &ServerName<'_>,
            _: &[u8],
            _: UnixTime,
        ) -> Result<ServerCertVerified, rustls::Error> {
            let fp: String = Sha256::digest(end.as_ref())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            if fp == self.0 {
                Ok(ServerCertVerified::assertion())
            } else {
                Err(rustls::Error::General("wrong certificate".into()))
            }
        }
        fn verify_tls12_signature(
            &self,
            m: &[u8],
            c: &CertificateDer<'_>,
            d: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls12_signature(
                m,
                c,
                d,
                &self.1.signature_verification_algorithms,
            )
        }
        fn verify_tls13_signature(
            &self,
            m: &[u8],
            c: &CertificateDer<'_>,
            d: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls13_signature(
                m,
                c,
                d,
                &self.1.signature_verification_algorithms,
            )
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            self.1.signature_verification_algorithms.supported_schemes()
        }
    }

    struct TestBackend {
        hub: Arc<Hub>,
        waiters: Arc<PairWaiters>,
        frames: Mutex<Vec<usize>>,
        devices: Mutex<Vec<(AuthedDevice, String)>>,
    }

    impl Backend for TestBackend {
        fn authenticate(&self, device: &str, token: &str, _ip: &str) -> Option<AuthedDevice> {
            self.devices
                .lock()
                .unwrap()
                .iter()
                .find(|(d, t)| d.id == device && t == token)
                .map(|x| x.0.clone())
        }
        fn pair_begin(&self, code: &str, _p: &PairingPhone, _ip: &str) -> Result<u64, String> {
            if code != "abc123" {
                return Err("wrong_code".into());
            }
            let (id, rx) = self.hub.new_pair_request();
            self.waiters.put(id, rx);
            // The "user" clicks allow a moment later.
            let hub = self.hub.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(100)).await;
                hub.answer_pair(id, true);
            });
            Ok(id)
        }
        fn pair_finish(
            &self,
            p: &PairingPhone,
            _ip: &str,
        ) -> Result<(AuthedDevice, String), String> {
            assert_eq!(
                p.hw.as_deref(),
                Some("cd".repeat(32).as_str()),
                "identity reaches the backend"
            );
            let d = AuthedDevice {
                id: "dev1".into(),
                name: p.name.clone(),
                permissions: vec!["view".into()],
            };
            self.devices
                .lock()
                .unwrap()
                .push((d.clone(), "t".repeat(64)));
            Ok((d, "t".repeat(64)))
        }
        fn welcome(&self, dev: &AuthedDevice) -> Value {
            json!({ "perms": dev.permissions })
        }
        fn handle(&self, dev: &AuthedDevice, method: &str, _p: Value) -> Result<Value, String> {
            match method {
                "status" => Ok(json!({ "pc": "Test-PC" })),
                "power" if !dev.can("power") => Err("forbidden:power".into()),
                _ => Err("unknown_method".into()),
            }
        }
        fn on_binary(&self, _d: &AuthedDevice, data: &[u8]) {
            self.frames.lock().unwrap().push(data.len());
        }
        fn on_connect(&self, _d: &AuthedDevice, _r: &str) {}
        fn on_disconnect(&self, _d: &AuthedDevice) {}
    }

    type Ws =
        tokio_tungstenite::WebSocketStream<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>;

    async fn connect(port: u16, fp: &str) -> Result<Ws, String> {
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let cfg = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pinned(fp.into(), provider)))
            .with_no_client_auth();
        let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|e| e.to_string())?;
        let tls = tokio_rustls::TlsConnector::from(Arc::new(cfg))
            .connect(ServerName::try_from("gamevault.local").unwrap(), tcp)
            .await
            .map_err(|e| e.to_string())?;
        let (ws, _) = tokio_tungstenite::client_async(format!("wss://127.0.0.1:{port}/"), tls)
            .await
            .map_err(|e| e.to_string())?;
        Ok(ws)
    }

    async fn recv(ws: &mut Ws) -> Value {
        loop {
            match tokio::time::timeout(Duration::from_secs(5), ws.next())
                .await
                .expect("answer in time")
            {
                Some(Ok(Message::Text(t))) => return serde_json::from_str(t.as_str()).unwrap(),
                Some(Ok(_)) => continue,
                other => panic!("connection ended: {other:?}"),
            }
        }
    }

    async fn send(ws: &mut Ws, v: Value) {
        ws.send(Message::text(v.to_string())).await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn pairing_login_requests_events_and_frames() {
        let id = crate::remote::tls::generate().unwrap();
        let fp = id.fingerprint();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let hub = Hub::new();
        let waiters = Arc::new(PairWaiters::default());
        let backend = Arc::new(TestBackend {
            hub: hub.clone(),
            waiters: waiters.clone(),
            frames: Mutex::new(vec![]),
            devices: Mutex::new(vec![]),
        });
        let (_stop, rx) = watch::channel(false);
        tokio::spawn(run(
            listener,
            id.server_config().unwrap(),
            backend.clone(),
            hub.clone(),
            waiters,
            rx,
        ));

        // A phone with the wrong certificate fingerprint does not connect at all.
        assert!(connect(port, &"0".repeat(64)).await.is_err());

        // Wrong pairing code → denied.
        let mut ws = connect(port, &fp).await.unwrap();
        send(
            &mut ws,
            json!({ "t": "pair", "code": "nope", "name": "Pixel" }),
        )
        .await;
        assert_eq!(recv(&mut ws).await["reason"], "wrong_code");

        // Right code → waits for the user → paired, with a token.
        let mut ws = connect(port, &fp).await.unwrap();
        send(
            &mut ws,
            json!({ "t": "pair", "code": "abc123", "name": "Pixel", "model": "Pixel 8", "hw": "cd".repeat(32) }),
        )
        .await;
        assert_eq!(recv(&mut ws).await["t"], "pairPending");
        let paired = recv(&mut ws).await;
        assert_eq!(paired["t"], "paired");
        let token = paired["token"].as_str().unwrap().to_string();
        drop(ws);

        // Unknown token → denied; right token → welcome.
        let mut ws = connect(port, &fp).await.unwrap();
        send(
            &mut ws,
            json!({ "t": "hello", "device": "dev1", "token": "x" }),
        )
        .await;
        assert_eq!(recv(&mut ws).await["t"], "denied");
        let mut ws = connect(port, &fp).await.unwrap();
        send(
            &mut ws,
            json!({ "t": "hello", "device": "dev1", "token": token }),
        )
        .await;
        assert_eq!(recv(&mut ws).await["t"], "welcome");

        send(
            &mut ws,
            json!({ "t": "req", "id": 7, "m": "status", "p": {} }),
        )
        .await;
        let r = recv(&mut ws).await;
        assert_eq!(
            (r["id"].as_i64(), r["ok"].as_bool(), r["d"]["pc"].as_str()),
            (Some(7), Some(true), Some("Test-PC"))
        );
        send(
            &mut ws,
            json!({ "t": "req", "id": 8, "m": "power", "p": { "action": "shutdown" } }),
        )
        .await;
        assert_eq!(
            recv(&mut ws).await["err"],
            "forbidden:power",
            "rights are checked"
        );

        // Subscriptions: only subscribed topics arrive.
        send(&mut ws, json!({ "t": "sub", "topics": ["hw"] })).await;
        send(&mut ws, json!({ "t": "ping" })).await;
        assert_eq!(recv(&mut ws).await["t"], "pong");
        hub.broadcast("downloads", "view", &json!(1));
        hub.broadcast("hw", "view", &json!({ "cpu": 12 }));
        let e = recv(&mut ws).await;
        assert_eq!(
            (e["e"].as_str(), e["d"]["cpu"].as_i64()),
            (Some("hw"), Some(12))
        );

        // Delay and amount of data of the connection (answers to pings come by themselves).
        hub.ping();
        send(&mut ws, json!({ "t": "ping" })).await;
        assert_eq!(recv(&mut ws).await["t"], "pong");
        send(&mut ws, json!({ "t": "ping" })).await;
        assert_eq!(recv(&mut ws).await["t"], "pong");
        let l = hub.links();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].device_id.as_str(), l[0].route), ("dev1", "usb"));
        assert!(l[0].delay_ms.is_some_and(|ms| ms < 5000.0), "{l:?}");
        assert!(l[0].sent > 0 && l[0].received > 0);

        // Video frames are passed on.
        ws.send(Message::binary(vec![3u8; 5000])).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(*backend.frames.lock().unwrap(), vec![5000]);

        // New rights are pushed; removing the device closes the connection.
        hub.update_permissions("dev1", &["view".into(), "power".into()]);
        assert_eq!(recv(&mut ws).await["e"], "perms");
        assert_eq!(hub.connected(), vec!["dev1".to_string()]);
        hub.disconnect("dev1");
        let end = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                match ws.next().await {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        })
        .await;
        assert!(end.is_ok(), "connection closed after removal");
    }

    #[test]
    fn knows_the_way_in() {
        let r = |s: &str| route(s.parse().unwrap());
        assert_eq!(r("127.0.0.1"), "usb");
        assert_eq!(r("192.168.178.31"), "wlan");
        assert_eq!(r("100.101.7.8"), "tailscale");
        assert_eq!(r("100.20.7.8"), "wlan");
        assert_eq!(r("::ffff:100.101.7.8"), "tailscale");
        assert_eq!(r("fd7a:115c:a1e0::1"), "tailscale");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn guessing_locks_the_address() {
        let id = crate::remote::tls::generate().unwrap();
        let fp = id.fingerprint();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let hub = Hub::new();
        let waiters = Arc::new(PairWaiters::default());
        let backend = Arc::new(TestBackend {
            hub: hub.clone(),
            waiters: waiters.clone(),
            frames: Mutex::new(vec![]),
            devices: Mutex::new(vec![]),
        });
        let (_stop, rx) = watch::channel(false);
        tokio::spawn(run(
            listener,
            id.server_config().unwrap(),
            backend,
            hub,
            waiters,
            rx,
        ));
        for i in 0..super::super::guard::MAX_FAILS {
            let mut ws = connect(port, &fp)
                .await
                .unwrap_or_else(|e| panic!("try {i}: {e}"));
            send(
                &mut ws,
                json!({ "t": "hello", "device": "dev1", "token": format!("guess{i}") }),
            )
            .await;
            assert_eq!(recv(&mut ws).await["reason"], "unknown_device");
        }
        assert!(
            connect(port, &fp).await.is_err(),
            "after too many guesses nothing is answered any more"
        );
    }
}
