//! Shutting the PC down from the phone: shortly before Windows switches off, GAMEVAULT
//! asks every open program to close normally (like clicking X), so games, launchers and
//! editors can save and end cleanly. Whatever is still open after that is ended by the
//! Windows shutdown itself.

use crate::tracking::Proc;

/// Seconds before the shutdown in which the programs are asked to close.
pub const CLOSE_BEFORE_SECS: u32 = 5;

/// Parts of Windows itself – never closed (the desktop, start menu, input, lock screen).
const KEEP: &[&str] = &[
    "explorer.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "textinputhost.exe",
    "lockapp.exe",
    "dwm.exe",
    "csrss.exe",
    "winlogon.exe",
    "sihost.exe",
    "ctfmon.exe",
    "taskmgr.exe",
    "gamevault.exe",
    "msedgewebview2.exe",
];

/// Launchers that usually sit in the tray without a window – asked to close as well, so
/// they save their state instead of being cut off.
const TRAY_LAUNCHERS: &[&str] = &[
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "battle.net.exe",
    "eadesktop.exe",
    "galaxyclient.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "discord.exe",
    "riotclientservices.exe",
];

/// The programs to ask to close: everything with a visible window plus tray launchers,
/// without Windows' own parts and without GAMEVAULT (`own_pid`) itself.
pub fn apps_to_close(procs: &[Proc], own_pid: u32) -> Vec<u32> {
    let mut v: Vec<u32> = procs
        .iter()
        .filter(|p| p.pid != own_pid && p.pid > 4)
        .filter(|p| {
            let n = p.name.to_ascii_lowercase();
            !KEEP.contains(&n.as_str())
                && (p.has_window == Some(true) || TRAY_LAUNCHERS.contains(&n.as_str()))
        })
        .map(|p| p.pid)
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// `taskkill` arguments for a polite close (no `/F`: the program gets a normal close
/// request and may save). At most 40 processes per call.
pub fn taskkill_batches(pids: &[u32]) -> Vec<Vec<String>> {
    pids.chunks(40)
        .map(|c| {
            c.iter()
                .flat_map(|p| ["/PID".to_string(), p.to_string()])
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, name: &str, win: Option<bool>) -> Proc {
        Proc {
            pid,
            exe: None,
            name: name.into(),
            has_window: win,
        }
    }

    #[test]
    fn closes_programs_but_not_windows_or_gamevault() {
        let list = vec![
            p(4, "System", Some(false)),
            p(100, "explorer.exe", Some(true)),
            p(200, "Cyberpunk2077.exe", Some(true)),
            p(300, "notepad.exe", Some(true)),
            p(400, "Steam.exe", Some(false)),
            p(500, "svchost.exe", Some(false)),
            p(600, "GAMEVAULT.exe", Some(true)),
            p(700, "helper.exe", None),
            p(800, "chrome.exe", Some(true)),
            p(800, "chrome.exe", Some(true)),
        ];
        assert_eq!(apps_to_close(&list, 600), vec![200, 300, 400, 800]);
        // Own process is protected by its id too (renamed exe).
        assert_eq!(
            apps_to_close(&[p(9, "x.exe", Some(true))], 9),
            Vec::<u32>::new()
        );
    }

    #[test]
    fn polite_taskkill_in_batches() {
        let pids: Vec<u32> = (1..=45).collect();
        let b = taskkill_batches(&pids);
        assert_eq!(b.len(), 2);
        assert_eq!(&b[0][..4], &["/PID", "1", "/PID", "2"]);
        assert_eq!(b[1].len(), 10);
        assert!(
            b.iter().flatten().all(|a| a != "/F" && a != "/T"),
            "never forced"
        );
    }
}
