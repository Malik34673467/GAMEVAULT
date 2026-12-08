//! Path helpers: normalization for duplicate detection and validation of
//! user-provided executable paths.

use std::path::{Path, PathBuf};

use crate::error::{CoreError, CoreResult};

/// Normalizes a path for equality checks. Windows paths are case-insensitive
/// and accept both separators, so they are lowercased and unified.
pub fn normalize_for_compare(path: &str, case_insensitive: bool) -> String {
    let mut p = path.trim().replace('/', "\\");
    while p.len() > 3 && p.ends_with('\\') {
        p.pop();
    }
    if case_insensitive {
        p.to_lowercase()
    } else {
        p
    }
}

pub fn normalize(path: &str) -> String {
    normalize_for_compare(path, cfg!(windows))
}

/// Allowed extensions for directly launched executables.
#[cfg(windows)]
const EXECUTABLE_EXTENSIONS: &[&str] = &["exe"];

/// Checks that `path` points to an existing, launchable executable file.
/// Returns the canonical path.
pub fn validate_executable(path: &str) -> CoreResult<PathBuf> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(CoreError::validation("executablePath", "empty"));
    }
    let p = Path::new(trimmed);
    if !p.is_absolute() {
        return Err(CoreError::validation("executablePath", "not_absolute"));
    }
    let meta =
        std::fs::metadata(p).map_err(|_| CoreError::validation("executablePath", "not_found"))?;
    if !meta.is_file() {
        return Err(CoreError::validation("executablePath", "not_a_file"));
    }
    #[cfg(windows)]
    {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        if !ext
            .map(|e| EXECUTABLE_EXTENSIONS.contains(&e.as_str()))
            .unwrap_or(false)
        {
            return Err(CoreError::validation("executablePath", "not_executable"));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err(CoreError::validation("executablePath", "not_executable"));
        }
    }
    Ok(p.to_path_buf())
}

/// Checks that `path` is an existing directory.
pub fn validate_directory(path: &str, field: &'static str) -> CoreResult<PathBuf> {
    let p = Path::new(path.trim());
    if !p.is_absolute() {
        return Err(CoreError::validation(field, "not_absolute"));
    }
    if !p.is_dir() {
        return Err(CoreError::validation(field, "not_found"));
    }
    Ok(p.to_path_buf())
}

/// Turns an executable name into a readable title suggestion:
/// `Cyberpunk2077.exe` -> `Cyberpunk2077`, `my_cool-game.exe` -> `my cool game`.
pub fn title_from_executable(path: &str) -> String {
    // Split on both separators so Windows paths work regardless of the build platform.
    let file = path.trim().rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = match file.rfind('.') {
        Some(i) if i > 0 => &file[..i],
        _ => file,
    };
    stem.replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_paths_case_insensitively() {
        let a = normalize_for_compare("C:/Games/Witcher3/bin/witcher3.EXE", true);
        let b = normalize_for_compare(r"c:\games\witcher3\BIN\Witcher3.exe ", true);
        assert_eq!(a, b);
    }

    #[test]
    fn keeps_drive_root_and_strips_trailing_separators() {
        assert_eq!(normalize_for_compare(r"D:\Games\\", true), r"d:\games");
        assert_eq!(normalize_for_compare(r"D:\", true), r"d:\");
    }

    #[test]
    fn case_sensitive_mode_keeps_case() {
        assert_eq!(normalize_for_compare("/opt/Game", false), r"\opt\Game");
    }

    #[test]
    fn rejects_invalid_executable_paths() {
        assert_eq!(
            validate_executable("").unwrap_err().to_string(),
            "invalid executablePath: empty"
        );
        assert!(matches!(
            validate_executable("relative/game.exe"),
            Err(CoreError::Validation {
                reason: "not_absolute",
                ..
            })
        ));
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.exe");
        assert!(matches!(
            validate_executable(&missing.to_string_lossy()),
            Err(CoreError::Validation {
                reason: "not_found",
                ..
            })
        ));
        assert!(matches!(
            validate_executable(&dir.path().to_string_lossy()),
            Err(CoreError::Validation {
                reason: "not_a_file",
                ..
            })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn accepts_executable_file_on_unix() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("game");
        std::fs::write(&f, b"#!/bin/sh\n").unwrap();
        assert!(
            validate_executable(&f.to_string_lossy()).is_err(),
            "not yet executable"
        );
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(validate_executable(&f.to_string_lossy()).is_ok());
    }

    #[test]
    fn suggests_title_from_executable_name() {
        assert_eq!(
            title_from_executable(r"C:\Games\my_cool-game.exe"),
            "my cool game"
        );
        assert_eq!(
            title_from_executable("/x/Cyberpunk2077.exe"),
            "Cyberpunk2077"
        );
    }
}
