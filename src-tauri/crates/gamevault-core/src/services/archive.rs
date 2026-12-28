//! Reading and unpacking mod archives (ZIP, 7z, RAR) – safely.
//!
//! Every entry name goes through [`safe_rel`]: absolute paths, drive letters, `..`,
//! alternate data streams and device names are refused, so an archive can never write
//! outside the target folder ("zip slip"). Sizes and entry counts are limited against
//! archive bombs. Nothing from an archive is ever executed.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use crate::{CoreError, CoreResult};

/// More entries than this is not a mod (or an attack).
pub const MAX_ENTRIES: usize = 200_000;
/// Upper limit for everything unpacked from one archive.
pub const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024 * 1024;
/// Metadata files (manifests) are read only up to this size.
pub const MAX_META_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Zip,
    SevenZ,
    Rar,
}

impl Kind {
    pub fn of(path: &Path) -> Option<Kind> {
        let ext = path.extension()?.to_string_lossy().to_lowercase();
        match ext.as_str() {
            "zip" | "jar" => Some(Kind::Zip),
            "7z" => Some(Kind::SevenZ),
            "rar" => Some(Kind::Rar),
            _ => None,
        }
    }
}

/// Is this file an archive GAMEVAULT can unpack? (`.jar` counts only as a file, it is a Minecraft mod.)
pub fn is_archive(path: &Path) -> bool {
    matches!(Kind::of(path), Some(k) if !is_jar(path) || k != Kind::Zip)
}

pub fn is_jar(path: &Path) -> bool {
    path.extension()
        .map(|e| e.eq_ignore_ascii_case("jar"))
        .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Normalised, safe relative path with `/` separators.
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

fn err(e: impl std::fmt::Display) -> CoreError {
    log::warn!("archive: {e}");
    CoreError::validation("archive", "archive_broken")
}

const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Turns an archive entry name into a safe relative path, or `None` if it must be skipped.
pub fn safe_rel(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.contains(':') || name.contains('\0') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in name.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        let trimmed = part.trim_end_matches(['.', ' ']);
        if trimmed.is_empty() {
            return None;
        }
        let stem = trimmed.split('.').next().unwrap_or("").to_lowercase();
        if RESERVED.contains(&stem.as_str()) {
            return None;
        }
        out.push(trimmed);
    }
    // Belt and braces: the result may only contain normal components.
    if out.as_os_str().is_empty() || !out.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(out)
}

fn to_slash(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Lists an archive without unpacking it. Unsafe names are left out.
pub fn list(path: &Path) -> CoreResult<Vec<Entry>> {
    let kind = Kind::of(path).ok_or_else(|| CoreError::validation("archive", "unsupported"))?;
    let mut out = Vec::new();
    let mut push = |name: &str, size: u64, is_dir: bool| -> CoreResult<()> {
        if out.len() >= MAX_ENTRIES {
            return Err(CoreError::validation("archive", "too_many_entries"));
        }
        if let Some(rel) = safe_rel(name) {
            out.push(Entry {
                path: to_slash(&rel),
                size,
                is_dir,
            });
        }
        Ok(())
    };
    match kind {
        Kind::Zip => {
            let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(err)?;
            for i in 0..zip.len() {
                let e = zip.by_index_raw(i).map_err(err)?;
                // An unreadable name is left out, like an unsafe one.
                let Ok(name) = e.name().map(|n| n.into_owned()) else {
                    continue;
                };
                push(&name, e.size(), e.is_dir())?;
            }
        }
        Kind::SevenZ => {
            let a = sevenz_rust2::Archive::open(path).map_err(err)?;
            for e in &a.files {
                if e.is_anti_item {
                    continue;
                }
                push(&e.name, e.size, e.is_directory)?;
            }
        }
        Kind::Rar => {
            let a = unrar::Archive::new(path).open_for_listing().map_err(err)?;
            for h in a {
                let h = h.map_err(err)?;
                if h.is_encrypted() {
                    return Err(CoreError::validation("archive", "encrypted"));
                }
                push(
                    &h.filename.to_string_lossy(),
                    h.unpacked_size,
                    h.is_directory(),
                )?;
            }
        }
    }
    let total: u64 = out.iter().map(|e| e.size).sum();
    if total > MAX_TOTAL_BYTES {
        return Err(CoreError::validation("archive", "too_large"));
    }
    Ok(out)
}

/// Reads one small file (a manifest) from an archive. `name` is a path from [`list`].
pub fn read_small(path: &Path, name: &str) -> Option<Vec<u8>> {
    let mut found = None;
    let _ = for_each_file(path, &mut |rel, size, r| {
        if rel == name {
            if size <= MAX_META_BYTES {
                let mut buf = Vec::new();
                r.take(MAX_META_BYTES).read_to_end(&mut buf)?;
                found = Some(buf);
            }
            return Ok(false);
        }
        Ok(true)
    });
    found
}

type Visit<'a> = dyn FnMut(&str, u64, &mut dyn Read) -> std::io::Result<bool> + 'a;

/// Calls `visit(safe_path, size, reader)` for every file. Return `false` to stop.
fn for_each_file(path: &Path, visit: &mut Visit<'_>) -> CoreResult<()> {
    let kind = Kind::of(path).ok_or_else(|| CoreError::validation("archive", "unsupported"))?;
    match kind {
        Kind::Zip => {
            let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(err)?;
            for i in 0..zip.len() {
                let mut e = zip.by_index(i).map_err(err)?;
                if e.is_dir() {
                    continue;
                }
                let Some(rel) = e.name().ok().and_then(|n| safe_rel(&n)) else {
                    continue;
                };
                let size = e.size();
                if !visit(&to_slash(&rel), size, &mut e)? {
                    break;
                }
            }
        }
        Kind::SevenZ => {
            let mut r = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())
                .map_err(err)?;
            let mut stop = false;
            r.for_each_entries(|e, rd| {
                if stop || e.is_directory || e.is_anti_item {
                    // Must still drain the stream of solid blocks.
                    std::io::copy(rd, &mut std::io::sink())?;
                    return Ok(true);
                }
                match safe_rel(&e.name) {
                    Some(rel) => {
                        if !visit(&to_slash(&rel), e.size, rd)? {
                            stop = true;
                        }
                        std::io::copy(rd, &mut std::io::sink())?;
                    }
                    None => {
                        std::io::copy(rd, &mut std::io::sink())?;
                    }
                }
                Ok(true)
            })
            .map_err(err)?;
        }
        Kind::Rar => {
            let mut a = unrar::Archive::new(path)
                .open_for_processing()
                .map_err(err)?;
            while let Some(h) = a.read_header().map_err(err)? {
                let e = h.entry();
                if e.is_directory() || e.is_encrypted() {
                    a = h.skip().map_err(err)?;
                    continue;
                }
                let Some(rel) = safe_rel(&e.filename.to_string_lossy()) else {
                    a = h.skip().map_err(err)?;
                    continue;
                };
                let size = e.unpacked_size;
                let (data, next) = h.read().map_err(err)?;
                let go_on = visit(&to_slash(&rel), size, &mut data.as_slice())?;
                a = next;
                if !go_on {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// Unpacks every file for which `map(path)` returns a target (relative to `dest`).
/// Returns the number of files written. Existing files are never overwritten.
pub fn extract(
    path: &Path,
    dest: &Path,
    map: &dyn Fn(&str) -> Option<PathBuf>,
) -> CoreResult<usize> {
    let mut written = 0usize;
    let mut total = 0u64;
    let mut fail: Option<CoreError> = None;
    for_each_file(path, &mut |rel, size, r| {
        let Some(target_rel) = map(rel) else {
            return Ok(true);
        };
        let target_rel = match safe_rel(&target_rel.to_string_lossy()) {
            Some(t) => t,
            None => return Ok(true),
        };
        total += size;
        if total > MAX_TOTAL_BYTES {
            fail = Some(CoreError::validation("archive", "too_large"));
            return Ok(false);
        }
        let out = dest.join(&target_rel);
        if out.exists() {
            fail = Some(CoreError::validation("name", "mod_conflict"));
            return Ok(false);
        }
        if let Some(p) = out.parent() {
            fs::create_dir_all(p)?;
        }
        let mut f = File::create(&out)?;
        // Never trust the size in the header: stop at the limit.
        let copied = std::io::copy(&mut r.take(MAX_TOTAL_BYTES - (total - size)), &mut f)?;
        f.flush()?;
        if copied < size {
            fail = Some(CoreError::validation("archive", "archive_broken"));
            return Ok(false);
        }
        written += 1;
        Ok(true)
    })?;
    match fail {
        Some(e) => Err(e),
        None => Ok(written),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_names_are_refused() {
        for bad in [
            "../evil.dll",
            "a/../../evil",
            "/etc/passwd",
            "C:/Windows/x.dll",
            "C:\\x",
            "mod/file.txt:stream",
            "NUL.txt",
            "mods/com1",
            "..",
            "",
        ] {
            assert!(safe_rel(bad).is_none(), "{bad} must be refused");
        }
        assert_eq!(
            safe_rel("a\\b/./c.esp").unwrap(),
            PathBuf::from("a").join("b").join("c.esp")
        );
        assert_eq!(
            safe_rel("Mod Name /x.dll ").unwrap(),
            PathBuf::from("Mod Name").join("x.dll")
        );
    }

    pub(crate) fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn zip_list_read_and_extract() {
        let tmp = tempfile::tempdir().unwrap();
        let z = tmp.path().join("m.zip");
        make_zip(
            &z,
            &[
                ("Mod/info.json", b"{\"v\":1}"),
                ("Mod/data/a.bin", b"aaaa"),
                ("../escape.txt", b"no"),
            ],
        );
        let l = list(&z).unwrap();
        assert_eq!(l.len(), 2, "the escaping entry is not listed");
        assert_eq!(read_small(&z, "Mod/info.json").unwrap(), b"{\"v\":1}");
        let out = tmp.path().join("out");
        let n = extract(&z, &out, &|p| p.strip_prefix("Mod/").map(PathBuf::from)).unwrap();
        assert_eq!(n, 2);
        assert_eq!(fs::read(out.join("data").join("a.bin")).unwrap(), b"aaaa");
        assert!(!tmp.path().join("escape.txt").exists());
        // Never overwrites.
        assert!(extract(&z, &out, &|p| Some(PathBuf::from(p))).is_ok());
        let again = extract(&z, &out, &|p| p.strip_prefix("Mod/").map(PathBuf::from));
        assert!(again.is_err());
    }

    #[test]
    fn sevenz_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(src.join("r6").join("scripts")).unwrap();
        fs::write(src.join("r6").join("scripts").join("x.reds"), b"module X").unwrap();
        let a = tmp.path().join("m.7z");
        sevenz_rust2::compress_to_path(&src, &a).unwrap();
        let l = list(&a).unwrap();
        assert!(l.iter().any(|e| e.path == "r6/scripts/x.reds"), "{l:?}");
        assert_eq!(read_small(&a, "r6/scripts/x.reds").unwrap(), b"module X");
        let out = tmp.path().join("out");
        assert_eq!(extract(&a, &out, &|p| Some(PathBuf::from(p))).unwrap(), 1);
        assert!(out.join("r6/scripts/x.reds").exists());
    }
}
