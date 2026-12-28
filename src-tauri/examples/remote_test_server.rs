//! Development helper: a GAMEVAULT Remote server with fake data, used to test the
//! Android app's network code on a normal JVM (`android/jvm-test`). Not shipped.
//!
//! cargo run --example remote_test_server -- <port> <pairing code>
//! Prints `READY <port> <fingerprint>` once it listens.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use gamevault_core::services::transfer;
use gamevault_core::Database;
use gamevault_lib::remote::server::{self, AuthedDevice, Backend, Hub, PairWaiters, PairingPhone};
use gamevault_lib::remote::tls;
use serde_json::{json, Value};

struct Fake {
    hub: Arc<Hub>,
    waiters: Arc<PairWaiters>,
    code: String,
    devices: Mutex<Vec<(AuthedDevice, String)>>,
    frames: Mutex<(u64, u64)>,
    hws: Mutex<std::collections::HashMap<String, String>>,
    /// File transfers run through the real transfer code, in a temp folder.
    db: Database,
    dir: std::path::PathBuf,
    /// PC screen test: (sent, acked, highest number of unacknowledged pictures, running)
    screen: Arc<Mutex<(u32, u32, u32, bool)>>,
}

impl Backend for Fake {
    fn authenticate(&self, device: &str, token: &str, _ip: &str) -> Option<AuthedDevice> {
        let list = self.devices.lock().unwrap();
        list.iter()
            .find(|(d, t)| d.id == device && t == token)
            .map(|x| x.0.clone())
    }
    fn pair_begin(&self, code: &str, _p: &PairingPhone, _ip: &str) -> Result<u64, String> {
        if code != self.code {
            return Err("wrong_code".into());
        }
        let (id, rx) = self.hub.new_pair_request();
        self.waiters.put(id, rx);
        let hub = self.hub.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            hub.answer_pair(id, true);
        });
        Ok(id)
    }
    fn pair_finish(&self, p: &PairingPhone, _ip: &str) -> Result<(AuthedDevice, String), String> {
        let mut list = self.devices.lock().unwrap();
        // Same phone identity → same entry with a new secret (like the real app).
        let known =
            p.hw.as_ref()
                .and_then(|h| self.hws.lock().unwrap().get(h).cloned());
        let id = known
            .clone()
            .unwrap_or_else(|| format!("dev{}", list.len() + 1));
        let token = format!("{:064x}", list.len() + 1);
        list.retain(|(d, _)| d.id != id);
        let d = AuthedDevice {
            id: id.clone(),
            name: p.name.clone(),
            permissions: vec![
                "view".into(),
                "mirror".into(),
                "files".into(),
                "screen".into(),
            ],
        };
        list.push((d.clone(), token.clone()));
        if let Some(h) = &p.hw {
            self.hws.lock().unwrap().insert(h.clone(), id);
        }
        Ok((d, token))
    }
    fn welcome(&self, dev: &AuthedDevice) -> Value {
        json!({ "pc": { "name": "TEST-PC", "version": "0.9.0" }, "device": { "id": dev.id, "name": dev.name },
                "perms": dev.permissions, "hosts": ["127.0.0.1", "100.100.1.2"], "tailscale": "100.100.1.2" })
    }
    fn handle(&self, dev: &AuthedDevice, method: &str, p: Value) -> Result<Value, String> {
        let b64 = base64::engine::general_purpose::STANDARD;
        match method {
            "status" => Ok(
                json!({ "pc": "TEST-PC", "uptime": 3600, "runningGames": [], "downloadsActive": 0 }),
            ),
            "echo" => Ok(p),
            "links" => {
                self.hub.ping();
                std::thread::sleep(std::time::Duration::from_millis(300));
                Ok(json!(self
                    .hub
                    .links()
                    .into_iter()
                    .filter(|l| l.device_id == dev.id)
                    .collect::<Vec<_>>()))
            }
            "frames" => {
                let f = self.frames.lock().unwrap();
                Ok(json!({ "count": f.0, "bytes": f.1 }))
            }
            "notifyTest" => {
                self.hub.send_to(
                    &dev.id,
                    "notify",
                    &json!({ "kind": "test", "title": "GAMEVAULT", "body": "ok" }),
                );
                Ok(json!(true))
            }
            "power" if !dev.can("power") => Err("forbidden:power".into()),
            "uploadBegin" => transfer::up_begin(
                &self.db,
                &self.dir.join("in"),
                &dev.id,
                p["name"].as_str().unwrap_or(""),
                p["size"].as_u64().unwrap_or(0),
                p["sha256"].as_str().unwrap_or(""),
            )
            .map(|t| json!(t))
            .map_err(|e| e.to_string()),
            "uploadChunk" => {
                let data = b64
                    .decode(p["data"].as_str().unwrap_or(""))
                    .map_err(|e| e.to_string())?;
                transfer::up_chunk(
                    &self.db,
                    &dev.id,
                    p["id"].as_str().unwrap_or(""),
                    p["offset"].as_u64().unwrap_or(0),
                    &data,
                )
                .map(|d| json!({ "done": d }))
                .map_err(|e| e.to_string())
            }
            "uploadFinish" => transfer::up_finish(
                &self.db,
                &dev.id,
                p["id"].as_str().unwrap_or(""),
                &self.dir.join("in"),
            )
            .map(|t| json!(t))
            .map_err(|e| e.to_string()),
            "filesList" => {
                transfer::shared_list(&self.dir.join("share"), p["path"].as_str().unwrap_or(""))
                    .map(|l| json!(l))
                    .map_err(|e| e.to_string())
            }
            "fileOpen" => {
                transfer::shared_path(&self.dir.join("share"), p["path"].as_str().unwrap_or(""))
                    .and_then(|path| transfer::down_begin(&self.db, &dev.id, &path))
                    .map(|t| json!(t))
                    .map_err(|e| e.to_string())
            }
            "fileRead" => transfer::down_read(
                &self.db,
                &dev.id,
                p["id"].as_str().unwrap_or(""),
                p["offset"].as_u64().unwrap_or(0),
                p["len"].as_u64().unwrap_or(65536) as usize,
            )
            .map(|d| json!({ "data": b64.encode(&d), "len": d.len() }))
            .map_err(|e| e.to_string()),
            "fileHash" => transfer::hash(&self.db, &dev.id, p["id"].as_str().unwrap_or(""))
                .map(|h| json!({ "sha256": h }))
                .map_err(|e| e.to_string()),
            "screenStart" => {
                // Sends small fake pictures, never more than 3 without acknowledgement.
                *self.screen.lock().unwrap() = (0, 0, 0, true);
                let (hub, st, dev) = (self.hub.clone(), self.screen.clone(), dev.id.clone());
                tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(Duration::from_millis(15)).await;
                        let mut g = st.lock().unwrap();
                        if !g.3 || g.0 >= 40 {
                            break;
                        }
                        let unacked = g.0 - g.1;
                        if unacked >= 3 {
                            continue;
                        }
                        g.0 += 1;
                        g.2 = g.2.max(unacked + 1);
                        let pic = vec![0xFF, 0xD8, 1, 2, 3, g.0 as u8];
                        hub.send_binary(
                            &dev,
                            gamevault_core::services::screen::frame_packet(g.0, 1280, 720, &pic),
                        );
                    }
                });
                Ok(
                    json!({ "monitors": [{ "id": 0, "name": "TEST", "x": 0, "y": 0, "width": 1920, "height": 1080, "primary": true }] }),
                )
            }
            "screenAck" => {
                let mut g = self.screen.lock().unwrap();
                g.1 = g.1.max(p["seq"].as_u64().unwrap_or(0) as u32);
                Ok(json!(true))
            }
            "screenStats" => {
                let g = self.screen.lock().unwrap();
                Ok(json!({ "sent": g.0, "acked": g.1, "maxUnacked": g.2 }))
            }
            "screenStop" => {
                self.screen.lock().unwrap().3 = false;
                Ok(json!(true))
            }
            "receivedFile" => {
                // Test helper: what arrived in the inbox.
                let path = self.dir.join("in").join(p["name"].as_str().unwrap_or(""));
                let data = std::fs::read(path).map_err(|e| e.to_string())?;
                Ok(
                    json!({ "sha256": transfer::sha256_file(&self.dir.join("in").join(p["name"].as_str().unwrap_or(""))).unwrap_or_default(), "len": data.len() }),
                )
            }
            _ => Err("unknown_method".into()),
        }
    }
    fn on_binary(&self, _d: &AuthedDevice, data: &[u8]) {
        let mut f = self.frames.lock().unwrap();
        f.0 += 1;
        f.1 += data.len() as u64;
    }
    fn on_connect(&self, _d: &AuthedDevice, _r: &str) {}
    fn on_disconnect(&self, _d: &AuthedDevice) {}
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port: u16 = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(47999);
    let code = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "a1b2c3d4e5f6".into());
    let id = tls::generate().expect("certificate");
    let fp = id.fingerprint();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind");
    let udp = tokio::net::UdpSocket::bind(("0.0.0.0", port + 1))
        .await
        .expect("udp");
    let hub = Hub::new();
    let waiters = Arc::new(PairWaiters::default());
    let backend = Arc::new(Fake {
        hub: hub.clone(),
        waiters: waiters.clone(),
        code,
        devices: Mutex::new(vec![]),
        frames: Mutex::new((0, 0)),
        hws: Mutex::new(Default::default()),
        db: Database::open_in_memory().expect("db"),
        screen: Arc::new(Mutex::new((0, 0, 0, false))),
        dir: {
            let d = std::env::temp_dir().join(format!("gv-test-{port}"));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("share").join("Saves")).unwrap();
            // A file the phone can download (1.5 MB, so it takes several chunks).
            let data: Vec<u8> = (0..1_500_000u32).map(|i| (i % 253) as u8).collect();
            std::fs::write(d.join("share").join("Saves").join("world.zip"), data).unwrap();
            d
        },
    });
    let (_stop, rx) = tokio::sync::watch::channel(false);
    let reply = json!({ "v": 1, "port": port, "fp": fp, "pc": "TEST-PC" })
        .to_string()
        .into_bytes();
    tokio::spawn(server::discovery(udp, reply, rx.clone()));
    // Pushes a "hw" event every 500 ms to subscribers.
    let h2 = hub.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            h2.broadcast("hw", "view", &json!({ "cpuPct": 12.5 }));
        }
    });
    println!("READY {port} {fp}");
    server::run(
        listener,
        id.server_config().unwrap(),
        backend,
        hub,
        waiters,
        rx,
    )
    .await;
}
