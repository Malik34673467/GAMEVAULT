//! Read-only access to the Windows registry for platform adapters.
//! On other systems every lookup returns nothing.

use super::RegEntry;

#[derive(Debug, Clone, Copy)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
}

/// All subkeys of `path` with their string and number values.
/// `None` if the key does not exist.
#[cfg(windows)]
pub fn subkeys(hive: Hive, path: &str) -> Option<Vec<RegEntry>> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let root = RegKey::predef(match hive {
        Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        Hive::CurrentUser => HKEY_CURRENT_USER,
    });
    let key = root.open_subkey(path).ok()?;
    let mut out = Vec::new();
    for name in key.enum_keys().flatten() {
        let Ok(sub) = key.open_subkey(&name) else {
            continue;
        };
        out.push(read_values(&name, &sub));
    }
    Some(out)
}

#[cfg(windows)]
fn read_values(name: &str, key: &winreg::RegKey) -> RegEntry {
    use winreg::types::FromRegValue;
    let mut entry = RegEntry::new(name, &[]);
    for (value_name, value) in key.enum_values().flatten() {
        let text = String::from_reg_value(&value)
            .ok()
            .or_else(|| u32::from_reg_value(&value).ok().map(|n| n.to_string()))
            .or_else(|| u64::from_reg_value(&value).ok().map(|n| n.to_string()));
        if let Some(text) = text {
            entry.insert(&value_name, text);
        }
    }
    entry
}

/// Values of a single key. `None` if it does not exist.
#[cfg(windows)]
pub fn key(hive: Hive, path: &str) -> Option<RegEntry> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let root = RegKey::predef(match hive {
        Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        Hive::CurrentUser => HKEY_CURRENT_USER,
    });
    let k = root.open_subkey(path).ok()?;
    Some(read_values(path.rsplit('\\').next().unwrap_or(path), &k))
}

#[cfg(not(windows))]
pub fn subkeys(_hive: Hive, _path: &str) -> Option<Vec<RegEntry>> {
    None
}

#[cfg(not(windows))]
pub fn key(_hive: Hive, _path: &str) -> Option<RegEntry> {
    None
}

/// Entries of "Apps & Features" (64-bit, 32-bit and per-user).
pub fn uninstall_entries() -> Vec<RegEntry> {
    let mut out = Vec::new();
    for (hive, path) in [
        (
            Hive::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            Hive::LocalMachine,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            Hive::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ] {
        out.extend(subkeys(hive, path).unwrap_or_default());
    }
    out
}
