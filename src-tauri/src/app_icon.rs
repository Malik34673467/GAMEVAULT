//! Colour of the vault logo outside the window contents: title bar, taskbar, tray and the
//! GAMEVAULT shortcuts (desktop, start menu, pinned to the taskbar).
//!
//! The pictures come from `scripts/app-icons.py`.

use tauri::image::Image;
use tauri::{AppHandle, Manager};

use crate::background::{settings_map, text};
use crate::state::AppState;

struct Look {
    name: &'static str,
    ico: &'static [u8],
    png: &'static [u8],
}

macro_rules! looks {
    ($($name:literal),+ $(,)?) => {
        &[$(Look {
            name: $name,
            ico: include_bytes!(concat!("../icons/colors/", $name, ".ico")),
            png: include_bytes!(concat!("../icons/colors/", $name, ".png")),
        }),+]
    };
}

/// The first one is the colour GAMEVAULT ships with.
const LOOKS: &[Look] =
    looks!["violet", "blue", "cyan", "green", "gold", "orange", "red", "pink", "dark", "light",];

fn chosen(app: &AppHandle) -> &'static Look {
    let state = app.state::<AppState>();
    let name = state
        .db
        .clone()
        .and_then(|db| text(&settings_map(&db), "appIcon"))
        .unwrap_or_default();
    LOOKS.iter().find(|l| l.name == name).unwrap_or(&LOOKS[0])
}

/// Picture for the tray (next to the clock).
pub fn tray(app: &AppHandle) -> tauri::Result<Image<'static>> {
    Image::from_bytes(chosen(app).png)
}

/// Uses the chosen colour everywhere. Nothing happens to files of other programs.
pub fn apply(app: &AppHandle) {
    let look = chosen(app);
    if let (Some(tray), Ok(img)) = (app.tray_by_id(crate::shell::TRAY_ID), tray(app)) {
        let _ = tray.set_icon(Some(img));
    }
    let dir = app.state::<AppState>().paths.data_dir.join("icons");
    let file = dir.join(format!("gamevault-{}.ico", look.name));
    let same = std::fs::read(&file).map(|b| b == look.ico).unwrap_or(false);
    let written = same
        || std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&file, look.ico))
            .inspect_err(|e| log::warn!("app icon could not be written: {e}"))
            .is_ok();
    #[cfg(not(windows))]
    let _ = written;
    #[cfg(windows)]
    if written {
        if let Some(w) = app.get_webview_window("main") {
            if let Ok(hwnd) = w.hwnd() {
                win::window_icons(hwnd, &file);
            }
        }
        // The default colour is the one inside the program itself.
        let own = (look.name != LOOKS[0].name).then_some(file);
        let links = shortcuts(app);
        let _ = std::thread::Builder::new()
            .name("gv-icon".into())
            .spawn(move || win::shortcut_icons(&links, own.as_deref()));
    }
}

/// Places where a GAMEVAULT shortcut can be.
#[cfg(windows)]
fn shortcuts(app: &AppHandle) -> Vec<std::path::PathBuf> {
    let p = app.path();
    let name = "GAMEVAULT.lnk";
    let mut out = Vec::new();
    if let Ok(d) = p.desktop_dir() {
        out.push(d.join(name));
    }
    if let Ok(roaming) = p.config_dir() {
        let menu = roaming
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        out.push(menu.join(name));
        out.push(menu.join("GAMEVAULT").join(name));
        out.push(
            roaming
                .join("Microsoft")
                .join("Internet Explorer")
                .join("Quick Launch")
                .join("User Pinned")
                .join("TaskBar")
                .join(name),
        );
    }
    out.retain(|l| l.is_file());
    out
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_UPDATEITEM, SHCNF_PATHW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON,
        LR_LOADFROMFILE, SM_CXICON, SM_CXSMICON, WM_SETICON,
    };

    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    fn text(buf: &[u16]) -> String {
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    /// Title bar and taskbar.
    pub fn window_icons(hwnd: HWND, ico: &Path) {
        let path = wide(ico);
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            // SAFETY: `path` is a valid zero-terminated string; Windows owns the icon while
            // the window uses it.
            unsafe {
                let size = GetSystemMetrics(metric).clamp(16, 256);
                match LoadImageW(
                    None,
                    PCWSTR(path.as_ptr()),
                    IMAGE_ICON,
                    size,
                    size,
                    LR_LOADFROMFILE,
                ) {
                    Ok(icon) => {
                        SendMessageW(
                            hwnd,
                            WM_SETICON,
                            Some(WPARAM(kind as usize)),
                            Some(LPARAM(icon.0 as isize)),
                        );
                    }
                    Err(e) => log::warn!("app icon could not be loaded: {e}"),
                }
            }
        }
    }

    /// `icon`: own picture, `None`: the one inside the program.
    pub fn shortcut_icons(links: &[PathBuf], icon: Option<&Path>) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        // SAFETY: COM is started and ended on this short-lived thread only.
        unsafe {
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                return;
            }
        }
        for link in links {
            match change(link, &exe, icon) {
                Ok(true) => log::info!("shortcut icon changed: {}", link.display()),
                Ok(false) => {}
                Err(e) => log::warn!("shortcut icon of {}: {e}", link.display()),
            }
        }
        // SAFETY: matches the successful CoInitializeEx above.
        unsafe { CoUninitialize() };
    }

    fn change(link: &Path, exe: &Path, icon: Option<&Path>) -> windows::core::Result<bool> {
        // SAFETY: plain COM calls with buffers that outlive them.
        unsafe {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = shell.cast()?;
            file.Load(&HSTRING::from(link.as_os_str()), STGM_READWRITE)?;
            let mut buf = [0u16; 1024];
            shell.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
            // Only shortcuts that start this very program.
            if !text(&buf).eq_ignore_ascii_case(&exe.to_string_lossy()) {
                return Ok(false);
            }
            let mut now = [0u16; 1024];
            let mut index = 0i32;
            shell.GetIconLocation(&mut now, &mut index)?;
            let now = text(&now);
            let want = icon.unwrap_or(exe).to_string_lossy().into_owned();
            if now.eq_ignore_ascii_case(&want) || (icon.is_none() && now.is_empty()) {
                return Ok(false);
            }
            shell.SetIconLocation(&HSTRING::from(want.as_str()), 0)?;
            file.Save(PCWSTR::null(), true)?;
            let path = wide(link);
            SHChangeNotify(
                SHCNE_UPDATEITEM,
                SHCNF_PATHW,
                Some(path.as_ptr().cast()),
                None,
            );
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_of_the_settings_has_a_picture() {
        let names: Vec<&str> = LOOKS.iter().map(|l| l.name).collect();
        assert_eq!(names, gamevault_core::services::settings::APP_ICONS);
        for l in LOOKS {
            assert!(l.ico.starts_with(&[0, 0, 1, 0]), "{} is an .ico", l.name);
            let img = Image::from_bytes(l.png).unwrap();
            assert_eq!((img.width(), img.height()), (32, 32));
        }
    }
}
