//! "Playing …" in Discord. Talks to the Discord app on this PC over its local interface –
//! nothing goes over the internet from here, no login and no token are involved. Only the
//! public Application ID is needed (it gives the name shown above the game).
//!
//! Messages are JSON with an 8 byte header: type and length, both little-endian.

use std::io::{self, Read, Write};

use serde::Serialize;
use serde_json::{json, Value};

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// Discord answers with a few hundred bytes; more would be somebody else's program.
const MAX_FRAME: u32 = 256 * 1024;

/// What friends see.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    pub title: String,
    pub started_at_unix: i64,
    /// Public picture (Steam's servers).
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DiscordError {
    /// Discord is not open (or the connection broke).
    #[error("discord is not reachable: {0}")]
    Unavailable(String),
    /// Discord does not know this Application ID.
    #[error("unknown application id")]
    UnknownApp,
    #[error("discord said no: {0}")]
    Refused(String),
}

impl From<io::Error> for DiscordError {
    fn from(e: io::Error) -> Self {
        DiscordError::Unavailable(e.kind().to_string())
    }
}

/// 17 to 20 digits – the shape of every Discord ID.
pub fn valid_app_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn frame(op: u32, payload: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload.as_bytes());
    out
}

/// The activity shown in the profile. The game title also stands in the member list.
fn activity(p: &Playing) -> Value {
    // Discord wants 2 to 128 characters.
    let mut title: String = p.title.trim().chars().take(128).collect();
    if title.chars().count() < 2 {
        title.push('\u{2800}');
    }
    let mut a = json!({
        "type": 0,
        "details": title,
        "status_display_type": 2,
        "timestamps": { "start": p.started_at_unix.max(1) },
        "instance": false,
    });
    if let Some(url) = p
        .cover_url
        .as_deref()
        .filter(|u| u.starts_with("https://") && u.len() <= 256)
    {
        a["assets"] = json!({ "large_image": url, "large_text": title });
    }
    a
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscordUser {
    pub name: String,
}

/// One connection to the Discord app.
pub struct Client<S: Read + Write> {
    stream: S,
    pid: u32,
    nonce: u64,
    pub user: DiscordUser,
}

impl<S: Read + Write> Client<S> {
    /// Introduces GAMEVAULT. `stream` must give up on its own when nothing comes back.
    pub fn connect(mut stream: S, app_id: &str, pid: u32) -> Result<Self, DiscordError> {
        if !valid_app_id(app_id) {
            return Err(DiscordError::UnknownApp);
        }
        let hello = json!({ "v": 1, "client_id": app_id }).to_string();
        stream.write_all(&frame(HANDSHAKE, &hello))?;
        let mut client = Client {
            stream,
            pid,
            nonce: 0,
            user: DiscordUser::default(),
        };
        let ready = client.answer()?;
        let user = &ready["data"]["user"];
        client.user.name = user["global_name"]
            .as_str()
            .or_else(|| user["username"].as_str())
            .unwrap_or_default()
            .chars()
            .take(64)
            .collect();
        Ok(client)
    }

    /// `None` clears the status.
    pub fn show(&mut self, playing: Option<&Playing>) -> Result<(), DiscordError> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        let msg = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": self.pid, "activity": playing.map(activity) },
            "nonce": nonce,
        });
        self.stream.write_all(&frame(FRAME, &msg.to_string()))?;
        // Other messages may come first; the answer carries our number.
        for _ in 0..8 {
            let v = self.answer()?;
            if v["nonce"].as_str() != Some(nonce.as_str()) {
                continue;
            }
            if v["evt"] == "ERROR" {
                let why = v["data"]["message"].as_str().unwrap_or("?");
                return Err(DiscordError::Refused(why.chars().take(200).collect()));
            }
            return Ok(());
        }
        Err(DiscordError::Unavailable("no answer".into()))
    }

    fn answer(&mut self) -> Result<Value, DiscordError> {
        for _ in 0..8 {
            let mut head = [0u8; 8];
            self.stream.read_exact(&mut head)?;
            let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
            let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
            if len > MAX_FRAME {
                return Err(DiscordError::Unavailable("not discord".into()));
            }
            let mut body = vec![0u8; len as usize];
            self.stream.read_exact(&mut body)?;
            match op {
                FRAME => {
                    return serde_json::from_slice(&body)
                        .map_err(|_| DiscordError::Unavailable("not discord".into()))
                }
                PING => {
                    let text = String::from_utf8_lossy(&body).into_owned();
                    self.stream.write_all(&frame(PONG, &text))?;
                }
                CLOSE => {
                    let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    let why = v["message"].as_str().unwrap_or("closed");
                    return Err(if v["code"] == 4000 {
                        DiscordError::UnknownApp
                    } else {
                        DiscordError::Refused(why.chars().take(200).collect())
                    });
                }
                _ => {}
            }
        }
        Err(DiscordError::Unavailable("no answer".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const APP: &str = "123456789012345678";

    /// Plays back prepared answers and keeps what was written.
    struct Fake {
        input: Cursor<Vec<u8>>,
        out: Vec<u8>,
    }
    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            // In small pieces, as pipes do.
            let n = buf.len().min(3);
            self.input.read(&mut buf[..n])
        }
    }
    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.out.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    fn fake(answers: &[(u32, Value)]) -> Fake {
        let input: Vec<u8> = answers
            .iter()
            .flat_map(|(op, v)| frame(*op, &v.to_string()))
            .collect();
        Fake {
            input: Cursor::new(input),
            out: Vec::new(),
        }
    }
    fn sent(out: &[u8]) -> Vec<(u32, Value)> {
        let mut rest = out;
        let mut list = Vec::new();
        while !rest.is_empty() {
            let op = u32::from_le_bytes(rest[..4].try_into().unwrap());
            let len = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
            list.push((op, serde_json::from_slice(&rest[8..8 + len]).unwrap()));
            rest = &rest[8 + len..];
        }
        list
    }
    fn ready() -> (u32, Value) {
        (
            FRAME,
            json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1, "user": { "username": "malik", "global_name": "Malik" } } }),
        )
    }
    fn game() -> Playing {
        Playing {
            title: "Ghost of Tsushima DIRECTOR'S CUT".into(),
            started_at_unix: 1_800_000_000,
            cover_url: Some("https://shared.steamstatic.com/x/library_600x900.jpg".into()),
        }
    }

    #[test]
    fn shows_and_clears_a_game() {
        let f = fake(&[
            ready(),
            (PING, json!({ "n": 1 })),
            (
                FRAME,
                json!({ "cmd": "DISPATCH", "evt": "OTHER", "nonce": null }),
            ),
            (
                FRAME,
                json!({ "cmd": "SET_ACTIVITY", "nonce": "1", "evt": null }),
            ),
            (
                FRAME,
                json!({ "cmd": "SET_ACTIVITY", "nonce": "2", "evt": null }),
            ),
        ]);
        let mut c = Client::connect(f, APP, 77).unwrap();
        assert_eq!(c.user.name, "Malik");
        c.show(Some(&game())).unwrap();
        c.show(None).unwrap();
        let s = sent(&c.stream.out);
        assert_eq!(s[0], (HANDSHAKE, json!({ "v": 1, "client_id": APP })));
        assert_eq!(s[1].1["cmd"], "SET_ACTIVITY");
        assert_eq!(s[1].1["args"]["pid"], 77);
        let a = &s[1].1["args"]["activity"];
        assert_eq!(a["details"], "Ghost of Tsushima DIRECTOR'S CUT");
        assert_eq!(a["timestamps"]["start"], 1_800_000_000);
        assert_eq!(a["status_display_type"], 2);
        assert!(a["assets"]["large_image"]
            .as_str()
            .unwrap()
            .starts_with("https://shared"));
        assert_eq!(s[2], (PONG, json!({ "n": 1 })), "answers a ping");
        assert!(s[3].1["args"]["activity"].is_null());
    }

    #[test]
    fn tells_a_wrong_id_from_a_missing_discord() {
        let bad = fake(&[(
            CLOSE,
            json!({ "code": 4000, "message": "Invalid Client ID" }),
        )]);
        assert_eq!(
            Client::connect(bad, APP, 1).err(),
            Some(DiscordError::UnknownApp)
        );
        assert_eq!(
            Client::connect(fake(&[]), "abc", 1).err(),
            Some(DiscordError::UnknownApp)
        );
        assert!(matches!(
            Client::connect(fake(&[]), APP, 1).err(),
            Some(DiscordError::Unavailable(_))
        ));
        let no = fake(&[
            ready(),
            (
                FRAME,
                json!({ "evt": "ERROR", "nonce": "1", "data": { "message": "child \"activity\" fails" } }),
            ),
        ]);
        let mut c = Client::connect(no, APP, 1).unwrap();
        assert!(matches!(
            c.show(Some(&game())),
            Err(DiscordError::Refused(_))
        ));
    }

    #[test]
    fn strange_answers_do_no_harm() {
        // A length that would eat all memory.
        let mut evil = frame(FRAME, "{}");
        evil[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        let f = Fake {
            input: Cursor::new(evil),
            out: Vec::new(),
        };
        assert!(Client::connect(f, APP, 1).is_err());
        let only_pings: Vec<_> = (0..20).map(|i| (PING, json!({ "n": i }))).collect();
        assert!(Client::connect(fake(&only_pings), APP, 1).is_err());
        let garbage = Fake {
            input: Cursor::new(frame(FRAME, "not json")),
            out: Vec::new(),
        };
        assert!(Client::connect(garbage, APP, 1).is_err());
    }

    #[test]
    fn titles_fit_the_limits() {
        let long = Playing {
            title: "ü".repeat(300),
            started_at_unix: 0,
            cover_url: Some("http://insecure/x.jpg".into()),
        };
        let a = activity(&long);
        assert_eq!(a["details"].as_str().unwrap().chars().count(), 128);
        assert!(a.get("assets").is_none());
        let short = Playing {
            title: "N".into(),
            started_at_unix: 5,
            cover_url: None,
        };
        assert_eq!(
            activity(&short)["details"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            2
        );
    }
}
