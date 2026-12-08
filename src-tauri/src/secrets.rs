//! Secure storage for the user's Steam Web API key.
//!
//! On Windows the key lives in the Windows Credential Manager (encrypted per
//! Windows user) – never in the database, the backups or the log.
//! Other systems (development only) keep it in memory for the session.

const SERVICE: &str = "GAMEVAULT";
const STEAM_KEY: &str = "steam-web-api-key";

#[cfg(windows)]
fn entry() -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, STEAM_KEY).ok()
}

#[cfg(windows)]
pub fn steam_key() -> Option<String> {
    entry()?
        .get_password()
        .ok()
        .filter(|k| !k.trim().is_empty())
}

#[cfg(windows)]
pub fn set_steam_key(key: Option<&str>) -> Result<(), String> {
    let e = entry().ok_or("credential store unavailable")?;
    match key {
        Some(k) => e.set_password(k).map_err(|e| e.to_string()),
        None => match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        },
    }
}

#[cfg(not(windows))]
static MEMORY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(not(windows))]
pub fn steam_key() -> Option<String> {
    let _ = (SERVICE, STEAM_KEY);
    MEMORY.lock().ok()?.clone()
}

#[cfg(not(windows))]
pub fn set_steam_key(key: Option<&str>) -> Result<(), String> {
    *MEMORY.lock().map_err(|e| e.to_string())? = key.map(str::to_string);
    Ok(())
}
