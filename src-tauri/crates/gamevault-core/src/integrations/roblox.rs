//! Roblox adapter. Roblox has no list of "installed games" – every experience runs
//! in the same player. GAMEVAULT therefore reads the player's own log files
//! (`%LOCALAPPDATA%\Roblox\logs`): each join line names the place that was played
//! and the timestamps give the play time. Nothing is sent anywhere by this module;
//! names and pictures are looked up separately (see `services::roblox`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{AdapterResult, DetectStatus, DetectedGame};

pub const ID: &str = "roblox";

/// One stay in one place, taken from one log file.
#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub place_id: String,
    pub universe_id: Option<String>,
    /// Unix seconds.
    pub started: i64,
    pub ended: i64,
}

/// Folders where Roblox (or a bootstrapper like Bloxstrap/Fishstrap) keeps its data.
pub fn data_dirs(local_app_data: &Path) -> Vec<PathBuf> {
    ["Roblox", "Bloxstrap", "Fishstrap"]
        .iter()
        .map(|d| local_app_data.join(d))
        .filter(|p| p.is_dir())
        .collect()
}

pub fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

/// True if a Roblox player is installed in one of the folders.
pub fn player_installed(dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|d| {
        std::fs::read_dir(d.join("Versions"))
            .map(|rd| {
                rd.flatten()
                    .any(|v| v.path().join("RobloxPlayerBeta.exe").is_file())
            })
            .unwrap_or(false)
    })
}

/// The newest installed `RobloxPlayerBeta.exe` (Roblox updates into new version folders).
pub fn player_exe(dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d.join("Versions")) else {
            continue;
        };
        for v in rd.flatten() {
            let exe = v.path().join("RobloxPlayerBeta.exe");
            if let Ok(m) = std::fs::metadata(&exe) {
                let t = m.modified().unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                    best = Some((t, exe));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// External ID of the Roblox app itself (experiences use their place ID).
pub const APP_ID: &str = "app";

/// The Roblox app itself – experiences are grouped under it in GAMEVAULT.
pub fn app_entry(exe: &Path) -> DetectedGame {
    DetectedGame {
        platform_id: ID.into(),
        external_id: APP_ID.into(),
        title: "Roblox".into(),
        install_dir: None,
        executable: Some(exe.to_string_lossy().into_owned()),
        working_dir: exe.parent().map(|p| p.to_string_lossy().into_owned()),
        launch_uri: None,
        size_bytes: None,
    }
}

/// Log files (newest last). Roblox itself deletes old logs after a while.
pub fn log_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for d in dirs {
        if let Ok(rd) = std::fs::read_dir(d.join("logs")) {
            for e in rd.flatten() {
                let p = e.path();
                let is_log = p
                    .extension()
                    .map(|x| x.eq_ignore_ascii_case("log"))
                    .unwrap_or(false);
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                // Studio logs belong to game development, not to playing.
                if is_log && !name.contains("studio") {
                    let t = e
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH);
                    out.push((t, p));
                }
            }
        }
    }
    out.sort();
    out.into_iter().map(|(_, p)| p).collect()
}

/// `2025-01-15T18:22:31.476Z` → unix seconds.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (
        n(0..4)?,
        n(5..7)?,
        n(8..10)?,
        n(11..13)?,
        n(14..16)?,
        n(17..19)?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    // Days from civil (Howard Hinnant).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + se)
}

fn digits_after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let i = line.find(marker)? + marker.len();
    let rest = &line[i..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let d = &rest[..end];
    (!d.is_empty() && d.len() <= 20).then_some(d)
}

/// Reads all visits from one log file's text.
pub fn parse_log(text: &str) -> Vec<Visit> {
    let mut out: Vec<Visit> = Vec::new();
    let mut open: Option<Visit> = None;
    let mut last_ts: Option<i64> = None;
    for line in text.lines() {
        let ts = parse_ts(line.get(..24).unwrap_or(line));
        if let Some(t) = ts {
            last_ts = Some(t);
            if let Some(v) = open.as_mut() {
                v.ended = t;
            }
        }
        if line.contains("! Joining game") {
            if let (Some(place), Some(t)) = (digits_after(line, " place "), ts) {
                if let Some(v) = open.take() {
                    out.push(v);
                }
                open = Some(Visit {
                    place_id: place.to_string(),
                    universe_id: None,
                    started: t,
                    ended: t,
                });
            }
        } else if line.contains("universeid:") {
            if let (Some(v), Some(u)) = (open.as_mut(), digits_after(line, "universeid:")) {
                if digits_after(line, "placeid:") == Some(v.place_id.as_str()) {
                    v.universe_id = Some(u.to_string());
                }
            }
        } else if line.contains("Client:Disconnect")
            || line.contains("leaveUGCGameInternal")
            || line.contains("Disconnect reason received")
        {
            if let Some(v) = open.take() {
                out.push(v);
            }
        }
    }
    if let Some(mut v) = open {
        if let Some(t) = last_ts {
            v.ended = v.ended.max(t);
        }
        out.push(v);
    }
    // Clock jumps or broken lines never produce negative or absurd times.
    out.retain(|v| v.ended >= v.started && v.ended - v.started < 24 * 3600);
    out
}

pub fn launch_uri(place_id: &str) -> String {
    format!("roblox://experiences/start?placeId={place_id}")
}

/// Experiences played on this PC (one entry per place; titles are filled in later).
pub fn from_visits(visits: &[Visit]) -> Vec<DetectedGame> {
    let mut places: BTreeMap<&str, ()> = BTreeMap::new();
    for v in visits {
        places.insert(&v.place_id, ());
    }
    places
        .keys()
        .map(|p| DetectedGame {
            platform_id: ID.into(),
            external_id: p.to_string(),
            title: format!("Roblox {p}"),
            install_dir: None,
            executable: None,
            working_dir: None,
            launch_uri: Some(launch_uri(p)),
            size_bytes: None,
        })
        .collect()
}

/// Reads every visit from the given folders. `(log file name, visit)`.
pub fn read_visits(dirs: &[PathBuf]) -> Vec<(String, Visit)> {
    let mut out = Vec::new();
    for f in log_files(dirs) {
        // Logs are small text files, but a broken giant file is skipped.
        if std::fs::metadata(&f)
            .map(|m| m.len() > 64 * 1024 * 1024)
            .unwrap_or(true)
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(&f) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for v in parse_log(&text) {
            out.push((name.clone(), v));
        }
    }
    out
}

pub fn detect_in(dirs: &[PathBuf]) -> (AdapterResult, Vec<(String, Visit)>) {
    if dirs.is_empty() || !player_installed(dirs) && log_files(dirs).is_empty() {
        return (
            AdapterResult::new(ID, DetectStatus::NotInstalled),
            Vec::new(),
        );
    }
    let visits = read_visits(dirs);
    let plain: Vec<Visit> = visits.iter().map(|(_, v)| v.clone()).collect();
    let mut games = from_visits(&plain);
    if let Some(exe) = player_exe(dirs) {
        games.insert(0, app_entry(&exe));
    }
    (AdapterResult::found(ID, games, 0), visits)
}

pub fn detect() -> AdapterResult {
    detect_with_visits().0
}

pub fn detect_with_visits() -> (AdapterResult, Vec<(String, Visit)>) {
    match local_app_data() {
        Some(d) => detect_in(&data_dirs(&d)),
        None => (
            AdapterResult::new(ID, DetectStatus::NotInstalled),
            Vec::new(),
        ),
    }
}

/// Place ID from a Roblox link (`roblox.com/games/123/...`) or a plain number.
pub fn place_id_from_input(input: &str) -> Option<String> {
    let s = input.trim();
    if !s.is_empty() && s.len() <= 20 && s.chars().all(|c| c.is_ascii_digit()) {
        return Some(s.to_string());
    }
    let lower = s.to_ascii_lowercase();
    let host_ok = lower.starts_with("https://www.roblox.com/")
        || lower.starts_with("https://roblox.com/")
        || lower.starts_with("www.roblox.com/")
        || lower.starts_with("roblox.com/");
    if !host_ok {
        return None;
    }
    digits_after(&lower, "/games/")
        .or_else(|| digits_after(&lower, "placeid="))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
2025-01-15T18:00:00.000Z,0.1,1b44,6 [FLog::Output] Settings loaded
2025-01-15T18:00:10.476Z,10.47,1b44,6 [FLog::Output] ! Joining game '7f7b-aa' place 2753915549 at 128.116.0.1
2025-01-15T18:00:20.000Z,20.0,1b44,6 [FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:2753915549, universeid:994732206, loadtime:9
2025-01-15T18:30:10.000Z,1800.0,1b44,6 [FLog::Network] Client:Disconnect 128.116.0.1|55432
2025-01-15T18:31:00.000Z,1850.0,1b44,6 [FLog::Output] ! Joining game 'aa-bb' place 920587237 at 128.116.0.2
2025-01-15T18:41:00.000Z,2450.0,1b44,6 [FLog::Output] heartbeat
";

    #[test]
    fn reads_visits_and_play_time_from_logs() {
        let v = parse_log(LOG);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].place_id, "2753915549");
        assert_eq!(v[0].universe_id.as_deref(), Some("994732206"));
        assert_eq!(v[0].ended - v[0].started, 30 * 60, "until the disconnect");
        assert_eq!(v[1].ended - v[1].started, 10 * 60, "until the last line");
        let games = from_visits(&v);
        assert_eq!(games.len(), 2);
        assert_eq!(
            games[0].launch_uri.as_deref(),
            Some("roblox://experiences/start?placeId=2753915549")
        );
        assert!(crate::launchers::validate_uri(games[0].launch_uri.as_deref().unwrap()).is_ok());
    }

    #[test]
    fn timestamps_and_links() {
        assert_eq!(parse_ts("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_ts("2025-01-15T18:00:00.000Z"), Some(1_736_964_000));
        assert_eq!(parse_ts("garbage"), None);
        assert_eq!(
            place_id_from_input("https://www.roblox.com/games/920587237/Adopt-Me").as_deref(),
            Some("920587237")
        );
        assert_eq!(
            place_id_from_input(" 2753915549 ").as_deref(),
            Some("2753915549")
        );
        assert_eq!(place_id_from_input("https://evil.com/games/1"), None);
    }

    #[test]
    fn detects_from_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Roblox");
        std::fs::create_dir_all(root.join("Versions").join("version-1")).unwrap();
        std::fs::write(
            root.join("Versions")
                .join("version-1")
                .join("RobloxPlayerBeta.exe"),
            b"x",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("logs")).unwrap();
        std::fs::write(root.join("logs").join("0.650_Player_last.log"), LOG).unwrap();
        std::fs::write(root.join("logs").join("0.650_Studio_x.log"), LOG).unwrap();
        let (r, visits) = detect_in(&data_dirs(tmp.path()));
        assert_eq!(r.status, DetectStatus::Found);
        assert_eq!(r.games.len(), 3, "the Roblox app + two experiences");
        let app = r.games.iter().find(|g| g.external_id == APP_ID).unwrap();
        assert_eq!(app.title, "Roblox");
        assert!(app
            .executable
            .as_deref()
            .unwrap()
            .ends_with("RobloxPlayerBeta.exe"));
        assert_eq!(visits.len(), 2, "studio logs are ignored");
        let (none, _) = detect_in(&[]);
        assert_eq!(none.status, DetectStatus::NotInstalled);
    }
}
