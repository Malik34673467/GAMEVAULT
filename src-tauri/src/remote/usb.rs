//! Phone over the USB cable: with "USB debugging" on, `adb reverse` makes the PC's
//! Remote port reachable on the phone as 127.0.0.1 – fast, stable and without Wi-Fi.
//! adb comes from Android Studio (Android SDK) or the Android platform tools.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsbStatus {
    /// Path of adb, if found.
    pub adb: Option<String>,
    /// Phones adb sees right now (serial, state, connected through reverse).
    pub devices: Vec<UsbDevice>,
    /// Last problem (e.g. "unauthorized": the phone has not allowed USB debugging yet).
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsbDevice {
    pub serial: String,
    pub model: Option<String>,
    /// device · unauthorized · offline …
    pub state: String,
    pub reversed: bool,
}

static STATUS: Mutex<Option<UsbStatus>> = Mutex::new(None);

pub fn status() -> UsbStatus {
    STATUS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Where adb usually is on Windows (Android Studio puts the SDK in %LOCALAPPDATA%).
pub fn find_adb() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "adb.exe" } else { "adb" };
    let mut dirs: Vec<PathBuf> = Vec::new();
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(v) = std::env::var_os(var) {
            dirs.push(PathBuf::from(v).join("platform-tools"));
        }
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        let l = PathBuf::from(l);
        dirs.push(l.join("Android").join("Sdk").join("platform-tools"));
        // "winget install Google.PlatformTools"
        dirs.push(l.join("Microsoft").join("WinGet").join("Links"));
        if let Ok(rd) = std::fs::read_dir(l.join("Microsoft").join("WinGet").join("Packages")) {
            for e in rd.flatten() {
                if e.file_name()
                    .to_string_lossy()
                    .starts_with("Google.PlatformTools")
                {
                    dirs.push(e.path().join("platform-tools"));
                }
            }
        }
    }
    if let Some(h) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let h = PathBuf::from(h);
        dirs.push(h.join("AppData/Local/Android/Sdk/platform-tools"));
        dirs.push(h.join("Android/Sdk/platform-tools"));
        dirs.push(h.join("platform-tools"));
    }
    for d in ["C:\\platform-tools", "C:\\Android\\platform-tools"] {
        dirs.push(PathBuf::from(d));
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}

fn run(adb: &PathBuf, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(adb);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Parses `adb devices -l`.
pub fn parse_devices(out: &str) -> Vec<(String, String, Option<String>)> {
    out.lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let serial = parts.next()?.to_string();
            let state = parts.next()?.to_string();
            let model = parts
                .find_map(|p| p.strip_prefix("model:"))
                .map(|m| m.replace('_', " "));
            Some((serial, state, model))
        })
        .collect()
}

/// One round: finds phones and points their 127.0.0.1:port at this PC.
fn round(port: u16, reversed: &mut std::collections::HashSet<String>) {
    let Some(adb) = find_adb() else {
        *STATUS.lock().unwrap_or_else(|p| p.into_inner()) = Some(UsbStatus::default());
        return;
    };
    let mut st = UsbStatus {
        adb: Some(adb.to_string_lossy().into_owned()),
        ..Default::default()
    };
    match run(&adb, &["devices", "-l"]) {
        None => st.problem = Some("adb_failed".into()),
        Some(out) => {
            let devs = parse_devices(&out);
            reversed.retain(|s| devs.iter().any(|d| &d.0 == s && d.1 == "device"));
            for (serial, state, model) in devs {
                let mut ok = reversed.contains(&serial);
                if state == "device" && !ok {
                    let spec = format!("tcp:{port}");
                    ok = run(&adb, &["-s", &serial, "reverse", &spec, &spec]).is_some();
                    if ok {
                        log::info!("remote: USB connection ready for {serial}");
                        reversed.insert(serial.clone());
                    } else {
                        st.problem = Some("reverse_failed".into());
                    }
                }
                if state == "unauthorized" {
                    st.problem = Some("unauthorized".into());
                }
                st.devices.push(UsbDevice {
                    serial,
                    model,
                    state,
                    reversed: ok,
                });
            }
        }
    }
    *STATUS.lock().unwrap_or_else(|p| p.into_inner()) = Some(st);
}

/// Runs while Remote is on (`stop` turns true when it is switched off).
pub async fn watch(port: u16, mut stop: tokio::sync::watch::Receiver<bool>) {
    let mut reversed = std::collections::HashSet::new();
    let mut idle_rounds = 0u32;
    loop {
        // Without adb there is nothing to do – look again only every minute.
        let has_adb = find_adb().is_some();
        if has_adb || idle_rounds % 12 == 0 {
            let r = std::mem::take(&mut reversed);
            reversed = tokio::task::spawn_blocking(move || {
                let mut r = r;
                round(port, &mut r);
                r
            })
            .await
            .unwrap_or_default();
        }
        idle_rounds = idle_rounds.wrapping_add(1);
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(5)) => {}
            _ = stop.changed() => {}
        }
        if *stop.borrow() {
            break;
        }
    }
    *STATUS.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_adb_devices() {
        let out = "* daemon started successfully\nList of devices attached\nR5CT1234ABC    device usb:1-1 product:dm3qxxx model:SM_S918B device:dm3q transport_id:2\nemulator-5554  unauthorized transport_id:1\n\n";
        let d = super::parse_devices(out);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].0, "R5CT1234ABC");
        assert_eq!(d[0].1, "device");
        assert_eq!(d[0].2.as_deref(), Some("SM S918B"));
        assert_eq!(d[1].1, "unauthorized");
        assert_eq!(d[1].2, None);
    }
}
