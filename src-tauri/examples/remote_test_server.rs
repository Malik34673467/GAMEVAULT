//! Development helper: a GAMEVAULT Remote server with fake data, used to test the
//! Android app's network code on a normal JVM (`android/jvm-test`). Not shipped.
//!
//! cargo run --example remote_test_server -- <port> <pairing code>
//! Prints `READY <port> <fingerprint>` once it listens.

use std::sync::{Arc, Mutex};
use std::time::Duration;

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
            permissions: vec!["view".into(), "mirror".into()],
        };
        list.push((d.clone(), token.clone()));
        if let Some(h) = &p.hw {
            self.hws.lock().unwrap().insert(h.clone(), id);
        }
        Ok((d, token))
    }
    fn welcome(&self, dev: &AuthedDevice) -> Value {
        json!({ "pc": { "name": "TEST-PC", "version": "0.8.0" }, "device": { "id": dev.id, "name": dev.name }, "perms": dev.permissions })
    }
    fn handle(&self, dev: &AuthedDevice, method: &str, p: Value) -> Result<Value, String> {
        match method {
            "status" => Ok(
                json!({ "pc": "TEST-PC", "uptime": 3600, "runningGames": [], "downloadsActive": 0 }),
            ),
            "echo" => Ok(p),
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
            _ => Err("unknown_method".into()),
        }
    }
    fn on_binary(&self, _d: &AuthedDevice, data: &[u8]) {
        let mut f = self.frames.lock().unwrap();
        f.0 += 1;
        f.1 += data.len() as u64;
    }
    fn on_connect(&self, _d: &AuthedDevice) {}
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
