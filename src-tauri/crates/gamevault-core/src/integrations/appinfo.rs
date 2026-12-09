//! Reader for Steam's binary `appcache/appinfo.vdf`.
//!
//! The Steam client keeps name and type of every app it knows in this file.
//! GAMEVAULT only reads the entries it needs (name, type) and skips the rest
//! without loading the whole file. Supported formats: v27, v28, v29.
//! An unknown format is reported, never guessed.

use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAGIC_27: u32 = 0x0756_4427;
const MAGIC_28: u32 = 0x0756_4428;
const MAGIC_29: u32 = 0x0756_4429;

#[derive(Debug, Clone, PartialEq)]
pub struct AppMeta {
    pub name: String,
    /// Lower-case Steam type: `game`, `tool`, `application`, `dlc`, `demo` …
    pub kind: String,
    /// Library images as Steam lists them (relative CDN paths, often with a hash folder).
    pub assets: AppAssets,
    /// App IDs of the game's DLCs (`extended > listofdlc`).
    pub dlcs: Vec<u32>,
}

/// Relative CDN paths like `0a1b…/library_capsule_2x.jpg` (English variant first).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppAssets {
    pub capsule: Vec<String>,
    pub hero: Vec<String>,
    pub logo: Vec<String>,
    pub header: Vec<String>,
}

impl AppAssets {
    pub fn for_kind(&self, kind: &str) -> &[String] {
        match kind {
            "cover" => &self.capsule,
            "background" => &self.hero,
            "logo" => &self.logo,
            "banner" => &self.header,
            _ => &[],
        }
    }
}

/// Picks the English (or first) entry of a per-language value map.
fn localized(node: Option<&Node>) -> Option<String> {
    match node? {
        Node::Value(s) if !s.is_empty() => Some(s.clone()),
        Node::Value(_) => None,
        Node::Map(items) => node?
            .str("english")
            .map(str::to_string)
            .or_else(|| {
                items.iter().find_map(|(_, v)| match v {
                    Node::Value(s) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                })
            })
            .filter(|s| !s.is_empty()),
    }
}

fn read_assets(common: &Node) -> AppAssets {
    let full = common.get("library_assets_full");
    let pick = |key: &str| -> Vec<String> {
        let Some(n) = full.and_then(|f| f.get(key)) else {
            return Vec::new();
        };
        ["image2x", "image"]
            .iter()
            .filter_map(|v| localized(n.get(v)))
            .filter(|p| is_safe_asset_path(p))
            .collect()
    };
    let mut header = pick("library_header");
    if let Some(h) = localized(common.get("header_image")).filter(|p| is_safe_asset_path(p)) {
        header.push(h);
    }
    AppAssets {
        capsule: pick("library_capsule"),
        hero: pick("library_hero"),
        logo: pick("library_logo"),
        header,
    }
}

/// Only plain relative file paths (`hash/name.jpg`) are used to build URLs.
pub fn is_safe_asset_path(p: &str) -> bool {
    !p.is_empty()
        && p.len() < 200
        && !p.starts_with('/')
        && !p.contains("..")
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AppInfoError {
    #[error("appinfo.vdf could not be read")]
    Unreadable,
    #[error("unsupported appinfo.vdf format {0:#x}")]
    UnsupportedVersion(u32),
}

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Value(String),
    Map(Vec<(String, Node)>),
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(items) => items
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Node::Value(_) => None,
        }
    }
    fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Node::Value(s)) => Some(s),
            _ => None,
        }
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.data.get(self.pos..self.pos.checked_add(n)?)?;
        self.pos += n;
        Some(s)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn cstr(&mut self) -> Option<String> {
        let rest = self.data.get(self.pos..)?;
        let end = rest.iter().position(|b| *b == 0)?;
        let s = String::from_utf8_lossy(&rest[..end]).into_owned();
        self.pos += end + 1;
        Some(s)
    }
}

/// Parses a binary KeyValues block. `strings` is the v29 key table.
fn parse_kv(c: &mut Cursor<'_>, strings: Option<&[String]>, depth: u32) -> Option<Node> {
    if depth > 32 {
        return None;
    }
    let mut items = Vec::new();
    loop {
        let ty = c.u8()?;
        if ty == 0x08 || ty == 0x0B {
            return Some(Node::Map(items));
        }
        let key = match strings {
            Some(table) => table.get(c.u32()? as usize)?.clone(),
            None => c.cstr()?,
        };
        let value = match ty {
            0x00 => parse_kv(c, strings, depth + 1)?,
            0x01 => Node::Value(c.cstr()?),
            0x02 => Node::Value(i32::from_le_bytes(c.take(4)?.try_into().ok()?).to_string()),
            0x03 => Node::Value(f32::from_le_bytes(c.take(4)?.try_into().ok()?).to_string()),
            0x04 | 0x06 => {
                c.take(4)?;
                Node::Value(String::new())
            }
            0x07 => Node::Value(u64::from_le_bytes(c.take(8)?.try_into().ok()?).to_string()),
            0x0A => Node::Value(i64::from_le_bytes(c.take(8)?.try_into().ok()?).to_string()),
            _ => return None,
        };
        items.push((key, value));
    }
}

fn read_u32<R: Read>(r: &mut R) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_string_table<R: Read + Seek>(r: &mut R, offset: u64) -> Option<Vec<String>> {
    r.seek(SeekFrom::Start(offset)).ok()?;
    let count = read_u32(r)? as usize;
    if count > 5_000_000 {
        return None;
    }
    let mut rest = Vec::new();
    r.read_to_end(&mut rest).ok()?;
    let mut c = Cursor {
        data: &rest,
        pos: 0,
    };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(c.cstr()?);
    }
    Some(out)
}

/// Reads name and type for the wanted App IDs. Other entries are skipped.
pub fn read(path: &Path, wanted: &HashSet<u32>) -> Result<HashMap<u32, AppMeta>, AppInfoError> {
    let file = std::fs::File::open(path).map_err(|_| AppInfoError::Unreadable)?;
    let mut r = BufReader::with_capacity(1 << 16, file);
    let magic = read_u32(&mut r).ok_or(AppInfoError::Unreadable)?;
    let header_len: u32 = match magic {
        MAGIC_27 => 40,
        MAGIC_28 | MAGIC_29 => 60,
        other => return Err(AppInfoError::UnsupportedVersion(other)),
    };
    let _universe = read_u32(&mut r).ok_or(AppInfoError::Unreadable)?;
    let strings = if magic == MAGIC_29 {
        let mut b = [0u8; 8];
        r.read_exact(&mut b).map_err(|_| AppInfoError::Unreadable)?;
        let offset = i64::from_le_bytes(b);
        if offset <= 0 {
            return Err(AppInfoError::Unreadable);
        }
        let here = r.stream_position().map_err(|_| AppInfoError::Unreadable)?;
        let table = read_string_table(&mut r, offset as u64).ok_or(AppInfoError::Unreadable)?;
        r.seek(SeekFrom::Start(here))
            .map_err(|_| AppInfoError::Unreadable)?;
        Some(table)
    } else {
        None
    };

    let mut out = HashMap::new();
    while let Some(app_id) = read_u32(&mut r) {
        if app_id == 0 {
            break;
        }
        let size = read_u32(&mut r).ok_or(AppInfoError::Unreadable)?;
        if size < header_len || size > 64 * 1024 * 1024 {
            return Err(AppInfoError::Unreadable);
        }
        if !wanted.contains(&app_id) {
            r.seek_relative(size as i64)
                .map_err(|_| AppInfoError::Unreadable)?;
            continue;
        }
        let mut entry = vec![0u8; size as usize];
        r.read_exact(&mut entry)
            .map_err(|_| AppInfoError::Unreadable)?;
        let mut c = Cursor {
            data: &entry[header_len as usize..],
            pos: 0,
        };
        let Some(root) = parse_kv(&mut c, strings.as_deref(), 0) else {
            log::debug!("appinfo entry {app_id} could not be parsed");
            continue;
        };
        let info = root.get("appinfo").unwrap_or(&root);
        let Some(common) = info.get("common") else {
            continue;
        };
        let name = common.str("name").unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        out.insert(
            app_id,
            AppMeta {
                name,
                kind: common.str("type").unwrap_or("").to_ascii_lowercase(),
                assets: read_assets(common),
                dlcs: info
                    .get("extended")
                    .and_then(|e| e.str("listofdlc"))
                    .map(|l| l.split(',').filter_map(|x| x.trim().parse().ok()).collect())
                    .unwrap_or_default(),
            },
        );
        if out.len() == wanted.len() {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a binary appinfo.vdf with the given (id, name, type) entries.
    pub fn build(version: u32, apps: &[(u32, &str, &str)]) -> Vec<u8> {
        let mut table: Vec<String> = Vec::new();
        let mut key = |k: &str, out: &mut Vec<u8>| {
            if version == 29 {
                let idx = table.iter().position(|t| t == k).unwrap_or_else(|| {
                    table.push(k.to_string());
                    table.len() - 1
                });
                out.extend((idx as u32).to_le_bytes());
            } else {
                out.extend(k.as_bytes());
                out.push(0);
            }
        };
        let mut body = Vec::new();
        for (id, name, kind) in apps {
            let mut kv = Vec::new();
            kv.push(0x00);
            key("appinfo", &mut kv);
            kv.push(0x02);
            key("appid", &mut kv);
            kv.extend((*id as i32).to_le_bytes());
            kv.push(0x00);
            key("common", &mut kv);
            kv.push(0x01);
            key("name", &mut kv);
            kv.extend(name.as_bytes());
            kv.push(0);
            kv.push(0x01);
            key("type", &mut kv);
            kv.extend(kind.as_bytes());
            kv.push(0);
            kv.push(0x07);
            key("gameid", &mut kv);
            kv.extend((*id as u64).to_le_bytes());
            if *id == 1174180 {
                // common > library_assets_full > library_capsule > image2x > english
                kv.push(0x00);
                key("library_assets_full", &mut kv);
                kv.push(0x00);
                key("library_capsule", &mut kv);
                kv.push(0x00);
                key("image2x", &mut kv);
                kv.push(0x01);
                key("english", &mut kv);
                kv.extend(b"abc123/library_capsule_2x.jpg\0");
                kv.push(0x08);
                kv.push(0x08);
                kv.push(0x08);
                kv.push(0x00);
                key("header_image", &mut kv);
                kv.push(0x01);
                key("english", &mut kv);
                kv.extend(b"header.jpg\0");
                kv.push(0x08);
            }
            kv.push(0x08); // end common
            kv.push(0x08); // end appinfo
            kv.push(0x08); // end root
            let header = if version == 27 { 40 } else { 60 };
            body.extend(id.to_le_bytes());
            body.extend(((header + kv.len()) as u32).to_le_bytes());
            body.extend(vec![0u8; header]);
            body.extend(kv);
        }
        body.extend(0u32.to_le_bytes());

        let magic = match version {
            27 => MAGIC_27,
            28 => MAGIC_28,
            _ => MAGIC_29,
        };
        let mut file = Vec::new();
        file.extend(magic.to_le_bytes());
        file.extend(1u32.to_le_bytes());
        if version == 29 {
            let offset = 16 + body.len() as i64;
            file.extend(offset.to_le_bytes());
            file.extend(body);
            file.extend((table.len() as u32).to_le_bytes());
            for t in &table {
                file.extend(t.as_bytes());
                file.push(0);
            }
        } else {
            file.extend(body);
        }
        file
    }

    #[test]
    fn reads_wanted_entries_in_all_versions() {
        for v in [27, 28, 29] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("appinfo.vdf");
            std::fs::write(
                &path,
                build(
                    v,
                    &[
                        (10, "Counter-Strike", "Game"),
                        (228980, "Steamworks Common Redistributables", "Tool"),
                        (1174180, "Red Dead Redemption 2", "Game"),
                    ],
                ),
            )
            .unwrap();
            let wanted: HashSet<u32> = [1174180, 228980, 5].into_iter().collect();
            let got = read(&path, &wanted).unwrap();
            assert_eq!(got.len(), 2, "version {v}");
            assert_eq!(got[&1174180].name, "Red Dead Redemption 2");
            assert_eq!(got[&1174180].kind, "game");
            assert_eq!(
                got[&1174180].assets.capsule,
                vec!["abc123/library_capsule_2x.jpg"]
            );
            assert_eq!(got[&1174180].assets.header, vec!["header.jpg"]);
            assert!(got[&228980].assets.capsule.is_empty());
            assert_eq!(got[&228980].kind, "tool");
            assert!(!got.contains_key(&10), "unwanted entries are skipped");
        }
    }

    #[test]
    fn reports_unknown_formats() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("appinfo.vdf");
        std::fs::write(&path, [0x99, 0x44, 0x56, 0x07, 1, 0, 0, 0]).unwrap();
        assert_eq!(
            read(&path, &HashSet::new()),
            Err(AppInfoError::UnsupportedVersion(0x0756_4499))
        );
        std::fs::write(&path, b"xx").unwrap();
        assert_eq!(read(&path, &HashSet::new()), Err(AppInfoError::Unreadable));
        assert_eq!(
            read(&dir.path().join("missing"), &HashSet::new()),
            Err(AppInfoError::Unreadable)
        );
    }

    #[test]
    fn truncated_files_do_not_panic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("appinfo.vdf");
        let full = build(28, &[(1, "A", "Game"), (2, "B", "Game")]);
        for cut in [9, 20, 50, full.len() - 5] {
            std::fs::write(&path, &full[..cut]).unwrap();
            let wanted: HashSet<u32> = [1, 2].into_iter().collect();
            let _ = read(&path, &wanted);
        }
    }
}
