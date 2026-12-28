//! The look of GAMEVAULT: own pictures and videos behind the app, and whole designs as a
//! file (`.gvdesign`) to keep or to send to friends.
//!
//! A design from somebody else is not trusted: only known settings with valid values are
//! taken over, paths in the file are ignored, and pictures are checked by their content,
//! size and dimensions before they are stored under a name GAMEVAULT chooses itself.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::services::media::unix_to_iso;
use crate::services::saves_mods::safe_name;
use crate::services::settings::{self, UI_IMAGE_SLOTS};

pub const EXTENSION: &str = "gvdesign";
const FORMAT: &str = "gamevault-design";
const FORMAT_VERSION: u32 = 1;

/// Settings that belong to a design. Sizes and switches of the person stay out.
const LOOK_KEYS: &[&str] = &[
    "theme",
    "accentColor",
    "uiColors",
    "uiCorners",
    "uiTint",
    "uiGlass",
    "uiFont",
    "uiBackgroundDim",
    "uiBackgroundBlur",
    "uiImageDim",
    "appIcon",
];

const MB: u64 = 1024 * 1024;
const MAX_IMAGE: u64 = 40 * MB;
const MAX_VIDEO: u64 = 600 * MB;
/// Videos above this stay out of the file – nobody can send it otherwise.
const MAX_SHARED_VIDEO: u64 = 100 * MB;
const MAX_MANIFEST: u64 = 64 * 1024;
const MAX_THUMB: u64 = 200 * 1024;
/// Longest edge of a picture in a foreign design.
const MAX_EDGE: u32 = 10_000;
const MAX_LISTED: usize = 200;

const BACKGROUND: &str = "background";
const PREVIOUS: &str = "ui-previous.json";

// ----- Pictures and videos -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct Kind {
    ext: &'static str,
    video: bool,
}

/// What a file really is, from its first bytes. The name does not matter.
fn sniff(head: &[u8]) -> Option<Kind> {
    let image = |ext| Some(Kind { ext, video: false });
    let video = |ext| Some(Kind { ext, video: true });
    if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        image("png")
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        image("jpg")
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        image("webp")
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        image("gif")
    } else if head.len() >= 26 && head.starts_with(b"BM") {
        image("bmp")
    } else if head.len() >= 12 && &head[4..8] == b"ftyp" {
        video("mp4")
    } else if head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        // The same container is used for .mkv, which the window cannot play.
        head.windows(4).any(|w| w == b"webm").then_some(Kind {
            ext: "webm",
            video: true,
        })
    } else {
        None
    }
}

fn head(path: &Path) -> CoreResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(512);
    File::open(path)?.take(512).read_to_end(&mut buf)?;
    Ok(buf)
}

/// Width and height without decoding the picture.
fn dimensions(path: &Path, kind: Kind) -> Option<(u32, u32)> {
    let h = head(path).ok()?;
    let le16 = |i: usize| {
        Some(u32::from(u16::from_le_bytes(
            h.get(i..i + 2)?.try_into().ok()?,
        )))
    };
    match kind.ext {
        "gif" => Some((le16(6)?, le16(8)?)),
        "bmp" => {
            let le32 = |i: usize| Some(i32::from_le_bytes(h.get(i..i + 4)?.try_into().ok()?));
            Some((le32(18)?.unsigned_abs(), le32(22)?.unsigned_abs()))
        }
        _ => image::ImageReader::open(path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok(),
    }
}

/// Checks a picture (or video) the user picked.
fn check(path: &Path, video_ok: bool) -> CoreResult<Kind> {
    let not_an_image = || CoreError::validation("appearance", "not_an_image");
    let size = std::fs::metadata(path)?.len();
    let kind = sniff(&head(path)?).ok_or_else(not_an_image)?;
    if kind.video && !video_ok {
        return Err(not_an_image());
    }
    let (max, reason) = if kind.video {
        (MAX_VIDEO, "video_too_big")
    } else {
        (MAX_IMAGE, "too_big")
    };
    if size > max {
        return Err(CoreError::validation("appearance", reason));
    }
    Ok(kind)
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Copies a checked file into the app's artwork folder (the window may show that one).
fn store(dir: &Path, slot: &str, src: &Path, video_ok: bool) -> CoreResult<String> {
    let kind = check(src, video_ok)?;
    std::fs::create_dir_all(dir)?;
    let dest = dir.join(format!("ui-{slot}-{}.{}", stamp(), kind.ext));
    if let Err(e) = std::fs::copy(src, &dest) {
        let _ = std::fs::remove_file(&dest);
        return Err(e.into());
    }
    Ok(dest.to_string_lossy().into_owned())
}

/// Picture or video behind the whole app. `None` removes it.
pub fn set_background(db: &Database, dir: &Path, src: Option<&Path>) -> CoreResult<Option<String>> {
    let stored = src.map(|p| store(dir, BACKGROUND, p, true)).transpose()?;
    settings::set(
        db,
        "uiBackground",
        stored.clone().map(Value::String).unwrap_or(Value::Null),
    )?;
    tidy(db, dir);
    Ok(stored)
}

/// Own picture for one place of the app (side bar, top bar, home banner, dialogs).
pub fn set_slot_image(
    db: &Database,
    dir: &Path,
    slot: &str,
    src: Option<&Path>,
) -> CoreResult<Option<String>> {
    if !UI_IMAGE_SLOTS.contains(&slot) {
        return Err(CoreError::validation("appearance", "unknown_slot"));
    }
    let stored = src.map(|p| store(dir, slot, p, false)).transpose()?;
    let mut images = images(&settings::get_all(db)?);
    match &stored {
        Some(p) => images.insert(slot.to_string(), Value::String(p.clone())),
        None => images.remove(slot),
    };
    settings::set(db, "uiImages", Value::Object(images))?;
    tidy(db, dir);
    Ok(stored)
}

fn images(all: &Map<String, Value>) -> Map<String, Value> {
    all.get("uiImages")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

// ----- The current look ------------------------------------------------------------------------

/// Settings and pictures of a look; also what "previous look" is stored as.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Look {
    settings: Map<String, Value>,
    /// Place ("background" or a slot) -> file.
    pictures: BTreeMap<String, String>,
}

fn current(db: &Database) -> CoreResult<Look> {
    let all = settings::get_all(db)?;
    let mut pictures = BTreeMap::new();
    if let Some(p) = all.get("uiBackground").and_then(Value::as_str) {
        pictures.insert(BACKGROUND.to_string(), p.to_string());
    }
    for (slot, p) in images(&all) {
        if let Some(p) = p.as_str() {
            pictures.insert(slot, p.to_string());
        }
    }
    Ok(Look {
        settings: LOOK_KEYS
            .iter()
            .filter_map(|k| Some((k.to_string(), all.get(*k)?.clone())))
            .collect(),
        pictures,
    })
}

fn previous(dir: &Path) -> Option<Look> {
    serde_json::from_slice(&std::fs::read(dir.join(PREVIOUS)).ok()?).ok()
}

pub fn has_previous(dir: &Path) -> bool {
    previous(dir).is_some()
}

/// Deletes own pictures nobody uses any more (only `ui-*` files in the artwork folder).
fn tidy(db: &Database, dir: &Path) {
    let Ok(now) = current(db) else { return };
    let mut used: Vec<String> = now.pictures.into_values().collect();
    used.extend(previous(dir).unwrap_or_default().pictures.into_values());
    let used: Vec<_> = used
        .iter()
        .filter_map(|p| Path::new(p).file_name().map(|n| n.to_owned()))
        .collect();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with("ui-")
            && name != PREVIOUS
            && !used.contains(&name)
            && e.path().is_file()
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Switches to another look and keeps the one before, so there is a way back.
fn switch(db: &Database, dir: &Path, look: Look) -> CoreResult<()> {
    let before = current(db)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(PREVIOUS), serde_json::to_vec(&before)?)?;
    let defaults = settings::defaults();
    for key in LOOK_KEYS {
        let value = look
            .settings
            .get(*key)
            .filter(|v| settings::is_valid(key, v))
            .or_else(|| defaults.get(*key));
        if let Some(v) = value {
            settings::set(db, key, v.clone())?;
        }
    }
    let mut pictures = look.pictures;
    let background = pictures.remove(BACKGROUND);
    settings::set(
        db,
        "uiBackground",
        background.map(Value::String).unwrap_or(Value::Null),
    )?;
    let images = pictures
        .into_iter()
        .filter(|(slot, _)| UI_IMAGE_SLOTS.contains(&slot.as_str()))
        .map(|(slot, p)| (slot, Value::String(p)))
        .collect();
    settings::set(db, "uiImages", Value::Object(images))?;
    tidy(db, dir);
    Ok(())
}

/// Back to the look before the last design. Doing it again brings the design back.
pub fn undo(db: &Database, dir: &Path) -> CoreResult<()> {
    let look = previous(dir).ok_or_else(|| CoreError::not_found("design", "previous"))?;
    switch(db, dir, look)
}

// ----- Files ---------------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: String,
    version: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    app_version: String,
    #[serde(default)]
    look: Map<String, Value>,
    /// Place -> name inside the file.
    #[serde(default)]
    pictures: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    /// File name inside the design folder.
    pub file: String,
    pub name: String,
    pub author: Option<String>,
    pub created_at: Option<String>,
    pub size_bytes: u64,
    /// Checked settings, for the small preview.
    pub look: Map<String, Value>,
    /// Places with an own picture.
    pub pictures: Vec<String>,
    pub video: bool,
    /// Small picture of the background (`data:` address).
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDesign {
    pub design: Design,
    /// The background video was too big to go into the file.
    pub video_left_out: bool,
}

fn broken() -> CoreError {
    CoreError::validation("design", "not_a_design")
}

fn zip_err(e: impl std::fmt::Display) -> CoreError {
    log::info!("design file: {e}");
    broken()
}

/// One line of text without control characters.
fn clean_text(s: &str, max: usize) -> String {
    let line: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = line.split_whitespace().collect();
    words.join(" ").chars().take(max).collect()
}

/// Reads at most `max` bytes of an entry – whatever its header claims.
fn entry(zip: &mut zip::ZipArchive<File>, name: &str, max: u64) -> CoreResult<Vec<u8>> {
    let mut out = Vec::new();
    zip.by_name(name)
        .map_err(zip_err)?
        .take(max + 1)
        .read_to_end(&mut out)?;
    if out.len() as u64 > max {
        return Err(broken());
    }
    Ok(out)
}

fn open(path: &Path) -> CoreResult<(zip::ZipArchive<File>, Manifest)> {
    let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(zip_err)?;
    if zip.len() > 12 {
        return Err(broken());
    }
    let raw = entry(&mut zip, "design.json", MAX_MANIFEST)?;
    let m: Manifest = serde_json::from_slice(&raw).map_err(zip_err)?;
    if m.format != FORMAT {
        return Err(broken());
    }
    if m.version > FORMAT_VERSION {
        return Err(CoreError::validation("design", "newer_version"));
    }
    Ok((zip, m))
}

fn checked(look: &Map<String, Value>) -> Map<String, Value> {
    LOOK_KEYS
        .iter()
        .filter_map(|k| {
            let v = look.get(*k)?;
            settings::is_valid(k, v).then(|| (k.to_string(), v.clone()))
        })
        .collect()
}

/// Reads a design without changing anything.
pub fn read(path: &Path) -> CoreResult<Design> {
    let size_bytes = std::fs::metadata(path)?.len();
    let (mut zip, m) = open(path)?;
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let thumb = entry(&mut zip, "preview.jpg", MAX_THUMB)
        .ok()
        .filter(|b| sniff(b).map(|k| k.ext) == Some("jpg"))
        .map(|b| {
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(b)
            )
        });
    let name = clean_text(&m.name, 60);
    let text = |s: &str, max| Some(clean_text(s, max)).filter(|s| !s.is_empty());
    Ok(Design {
        name: if name.is_empty() {
            clean_text(file.trim_end_matches(&format!(".{EXTENSION}")), 60)
        } else {
            name
        },
        author: text(&m.author, 40),
        created_at: text(&m.created_at, 40),
        size_bytes,
        look: checked(&m.look),
        video: m
            .pictures
            .get(BACKGROUND)
            .is_some_and(|n| n.ends_with(".mp4") || n.ends_with(".webm")),
        pictures: m
            .pictures
            .keys()
            .filter(|k| *k == BACKGROUND || UI_IMAGE_SLOTS.contains(&k.as_str()))
            .cloned()
            .collect(),
        thumb,
        file,
    })
}

/// Everything in the design folder, newest first. Files that are no designs are skipped.
pub fn list(folder: &Path) -> Vec<Design> {
    let mut files: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION))
        })
        .map(|p| {
            let at = std::fs::metadata(&p).and_then(|m| m.modified());
            (at.unwrap_or(UNIX_EPOCH), p)
        })
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    files
        .iter()
        .take(MAX_LISTED)
        .filter_map(|(_, p)| read(p).ok())
        .collect()
}

fn free_name(folder: &Path, name: &str) -> PathBuf {
    let base = safe_name(name);
    let mut path = folder.join(format!("{base}.{EXTENSION}"));
    let mut n = 2;
    while path.exists() {
        path = folder.join(format!("{base} ({n}).{EXTENSION}"));
        n += 1;
    }
    path
}

/// Saves the current look as a file. `author` is the profile name in GAMEVAULT.
pub fn save(
    db: &Database,
    folder: &Path,
    name: &str,
    author: &str,
    app_version: &str,
) -> CoreResult<SavedDesign> {
    let name = clean_text(name, 60);
    if name.is_empty() {
        return Err(CoreError::validation("name", "empty"));
    }
    let look = current(db)?;
    let mut video_left_out = false;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let mut pictures = BTreeMap::new();
    let mut thumb = None;
    for (slot, path) in &look.pictures {
        let path = PathBuf::from(path);
        // Removed by hand or broken: the design is still worth saving.
        let Ok(kind) = check(&path, slot == BACKGROUND) else {
            continue;
        };
        if kind.video && std::fs::metadata(&path)?.len() > MAX_SHARED_VIDEO {
            video_left_out = true;
            continue;
        }
        if slot == BACKGROUND && !kind.video {
            thumb = crate::services::remote::cover_thumbnail(&path, 360);
        }
        let inside = format!("{slot}.{}", kind.ext);
        pictures.insert(slot.clone(), inside.clone());
        files.push((inside, path));
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        version: FORMAT_VERSION,
        name: name.clone(),
        author: clean_text(author, 40),
        created_at: unix_to_iso(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        ),
        app_version: app_version.into(),
        look: look.settings,
        pictures,
    };
    std::fs::create_dir_all(folder)?;
    let dest = free_name(folder, &name);
    let tmp = dest.with_extension("tmp");
    let write = || -> CoreResult<()> {
        let mut zip = zip::ZipWriter::new(File::create(&tmp)?);
        let text = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        // Pictures and videos are compressed already.
        let raw = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("design.json", text).map_err(zip_err)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
        if let Some(t) = &thumb {
            zip.start_file("preview.jpg", raw).map_err(zip_err)?;
            zip.write_all(t)?;
        }
        for (inside, path) in &files {
            zip.start_file(inside.as_str(), raw).map_err(zip_err)?;
            std::io::copy(&mut File::open(path)?, &mut zip)?;
        }
        zip.finish().map_err(zip_err)?.sync_all()?;
        Ok(())
    };
    let done = write().and_then(|_| Ok(std::fs::rename(&tmp, &dest)?));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(SavedDesign {
        design: read(&dest)?,
        video_left_out,
    })
}

/// Uses a design. Its pictures are unpacked and checked first; if one of them is not what
/// it claims to be, nothing changes.
pub fn apply(db: &Database, dir: &Path, path: &Path) -> CoreResult<Design> {
    let design = read(path)?;
    let (mut zip, m) = open(path)?;
    std::fs::create_dir_all(dir)?;
    let mut pictures = BTreeMap::new();
    let mut unpack = || -> CoreResult<()> {
        for (slot, inside) in &m.pictures {
            let background = slot == BACKGROUND;
            if !background && !UI_IMAGE_SLOTS.contains(&slot.as_str()) {
                continue;
            }
            let dest = dir.join(format!("ui-{slot}-{}.part", stamp()));
            let result = (|| {
                let max = if background {
                    MAX_SHARED_VIDEO
                } else {
                    MAX_IMAGE
                };
                let mut from = zip.by_name(inside).map_err(zip_err)?.take(max + 1);
                let mut to = File::create(&dest)?;
                if std::io::copy(&mut from, &mut to)? > max {
                    return Err(broken());
                }
                drop(to);
                let kind = check(&dest, background)?;
                if !kind.video {
                    let (w, h) = dimensions(&dest, kind).ok_or_else(broken)?;
                    if w == 0 || h == 0 || w > MAX_EDGE || h > MAX_EDGE {
                        return Err(CoreError::validation("design", "picture_too_big"));
                    }
                }
                let done = dest.with_extension(kind.ext);
                std::fs::rename(&dest, &done)?;
                Ok(done)
            })();
            match result {
                Ok(p) => pictures.insert(slot.clone(), p.to_string_lossy().into_owned()),
                Err(e) => {
                    let _ = std::fs::remove_file(&dest);
                    return Err(e);
                }
            };
        }
        Ok(())
    };
    if let Err(e) = unpack() {
        for p in pictures.values() {
            let _ = std::fs::remove_file(p);
        }
        return Err(e);
    }
    switch(
        db,
        dir,
        Look {
            settings: design.look.clone(),
            pictures,
        },
    )?;
    Ok(design)
}

/// Copies a design from anywhere into the design folder. Returns the entry there.
pub fn add(folder: &Path, path: &Path) -> CoreResult<Design> {
    let design = read(path)?;
    let inside = match (
        path.parent().and_then(|p| p.canonicalize().ok()),
        folder.canonicalize(),
    ) {
        (Some(a), Ok(b)) => a == b,
        _ => false,
    };
    if inside {
        return Ok(design);
    }
    std::fs::create_dir_all(folder)?;
    let dest = free_name(folder, &design.name);
    std::fs::copy(path, &dest)?;
    read(&dest)
}

/// Path of a design in the folder. Only plain file names – never a way out of the folder.
pub fn locate(folder: &Path, file: &str) -> CoreResult<PathBuf> {
    let path = folder.join(file);
    let plain = Path::new(file).file_name().is_some_and(|n| n == file)
        && path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION));
    if !plain || !path.is_file() {
        return Err(CoreError::not_found("design", file));
    }
    Ok(path)
}

/// Moves a design to the Recycle Bin.
pub fn remove(folder: &Path, file: &str) -> CoreResult<()> {
    let path = locate(folder, file)?;
    trash::delete(&path).map_err(|e| CoreError::Io(std::io::Error::other(e.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Env {
        tmp: tempfile::TempDir,
        db: Database,
    }
    impl Env {
        fn new() -> Self {
            Env {
                tmp: tempfile::tempdir().unwrap(),
                db: Database::open_in_memory().unwrap(),
            }
        }
        fn art(&self) -> PathBuf {
            self.tmp.path().join("artwork")
        }
        fn designs(&self) -> PathBuf {
            self.tmp.path().join("Designs")
        }
        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let p = self.tmp.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        }
        fn png(&self, name: &str, w: u32, h: u32) -> PathBuf {
            let p = self.tmp.path().join(name);
            image::RgbImage::from_pixel(w, h, image::Rgb([90, 60, 200]))
                .save_with_format(&p, image::ImageFormat::Png)
                .unwrap();
            p
        }
        fn get(&self, key: &str) -> Value {
            settings::get_all(&self.db).unwrap()[key].clone()
        }
        fn pictures(&self) -> usize {
            std::fs::read_dir(self.art())
                .map(|d| d.flatten().filter(|e| e.file_name() != PREVIOUS).count())
                .unwrap_or(0)
        }
        fn design(&self, name: &str, manifest: Value, files: &[(&str, &[u8])]) -> PathBuf {
            let p = self.tmp.path().join(name);
            let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("design.json", o).unwrap();
            z.write_all(manifest.to_string().as_bytes()).unwrap();
            for (n, b) in files {
                z.start_file(*n, o).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
            p
        }
    }

    fn mp4() -> Vec<u8> {
        let mut v = vec![0, 0, 0, 24];
        v.extend_from_slice(b"ftypisom\0\0\x02\0isommp41");
        v.resize(4096, 7);
        v
    }

    #[test]
    fn background_can_be_a_picture_or_a_video() {
        let e = Env::new();
        let png = e.png("a.png", 20, 10);
        let first = set_background(&e.db, &e.art(), Some(&png))
            .unwrap()
            .unwrap();
        assert!(first.ends_with(".png"));
        let clip = e.file("clip.mov", &mp4());
        let second = set_background(&e.db, &e.art(), Some(&clip))
            .unwrap()
            .unwrap();
        assert!(second.ends_with(".mp4"), "by content, not by name");
        assert!(!Path::new(&first).exists(), "the old one is gone");
        assert_eq!(e.get("uiBackground"), json!(second));

        // A bad file changes nothing.
        let text = e.file("trick.png", b"<html>hello</html>");
        assert!(set_background(&e.db, &e.art(), Some(&text)).is_err());
        let mkv = e.file("a.webm", b"\x1A\x45\xDF\xA3\x01\x42\x82\x88matroska");
        assert!(set_background(&e.db, &e.art(), Some(&mkv)).is_err());
        assert!(Path::new(&second).exists());
        assert_eq!(e.get("uiBackground"), json!(second));

        // Videos only behind the whole app.
        assert!(set_slot_image(&e.db, &e.art(), "sidebar", Some(&clip)).is_err());
        assert!(set_slot_image(&e.db, &e.art(), "../x", Some(&png)).is_err());
        set_slot_image(&e.db, &e.art(), "sidebar", Some(&png)).unwrap();
        assert_eq!(e.pictures(), 2);
        set_background(&e.db, &e.art(), None).unwrap();
        set_slot_image(&e.db, &e.art(), "sidebar", None).unwrap();
        assert_eq!(e.pictures(), 0);
    }

    #[test]
    fn a_design_travels_as_a_file() {
        let me = Env::new();
        settings::set(&me.db, "accentColor", json!("#FF7A59")).unwrap();
        settings::set(&me.db, "uiFont", json!("gaming")).unwrap();
        settings::set(&me.db, "uiColors", json!({ "bg": "#102030" })).unwrap();
        settings::set(&me.db, "uiScale", json!(125)).unwrap();
        set_background(&me.db, &me.art(), Some(&me.png("b.png", 640, 360))).unwrap();
        set_slot_image(&me.db, &me.art(), "home", Some(&me.png("h.png", 8, 8))).unwrap();
        let s = save(&me.db, &me.designs(), " Mein / Design ", "Malik", "1.0.0").unwrap();
        assert!(!s.video_left_out);
        assert_eq!(s.design.name, "Mein / Design");
        assert_eq!(s.design.file, "Mein Design.gvdesign");
        assert_eq!(s.design.pictures, ["background", "home"]);
        assert!(s.design.thumb.unwrap().starts_with("data:image/jpeg"));
        let again = save(&me.db, &me.designs(), "Mein Design", "", "1.0.0").unwrap();
        assert_eq!(again.design.file, "Mein Design (2).gvdesign");
        assert_eq!(list(&me.designs()).len(), 2);

        let friend = Env::new();
        settings::set(&friend.db, "theme", json!("light")).unwrap();
        settings::set(&friend.db, "uiGlass", json!(true)).unwrap();
        let own = friend.png("own.png", 5, 5);
        set_background(&friend.db, &friend.art(), Some(&own)).unwrap();
        let old = friend.get("uiBackground");
        let there = add(
            &friend.designs(),
            &me.designs().join("Mein Design.gvdesign"),
        )
        .unwrap();
        let d = apply(
            &friend.db,
            &friend.art(),
            &friend.designs().join(there.file),
        )
        .unwrap();
        assert_eq!(d.author.as_deref(), Some("Malik"));
        assert_eq!(friend.get("accentColor"), json!("#FF7A59"));
        assert_eq!(friend.get("uiFont"), json!("gaming"));
        assert_eq!(friend.get("theme"), json!("dark"), "the whole look");
        assert_eq!(friend.get("uiGlass"), json!(false));
        assert_eq!(friend.get("uiScale"), json!(100), "sizes stay personal");
        let bg = friend.get("uiBackground");
        assert!(Path::new(bg.as_str().unwrap()).starts_with(friend.art()));
        assert!(friend.get("uiImages")["home"].is_string());

        // The way back, and forward again.
        assert!(has_previous(&friend.art()));
        undo(&friend.db, &friend.art()).unwrap();
        assert_eq!(friend.get("theme"), json!("light"));
        assert_eq!(friend.get("uiBackground"), old);
        assert!(Path::new(old.as_str().unwrap()).exists());
        undo(&friend.db, &friend.art()).unwrap();
        assert_eq!(friend.get("uiFont"), json!("gaming"));
        assert!(Path::new(bg.as_str().unwrap()).exists());
        assert_eq!(friend.pictures(), 3, "nothing piles up");
    }

    #[test]
    fn a_bad_design_changes_nothing() {
        let e = Env::new();
        let ok = json!({ "format": FORMAT, "version": 1, "name": "x\u{0}\ny",
            "look": { "theme": "light", "accentColor": "url(evil)", "remoteEnabled": true,
                      "uiBackground": "C:\\secret.png", "uiColors": { "bg": "red" } },
            "pictures": { "background": "background.png", "everywhere": "e.png" } });
        let png = std::fs::read(e.png("p.png", 4, 4)).unwrap();
        let good = e.design("good.gvdesign", ok.clone(), &[("background.png", &png)]);
        let d = apply(&e.db, &e.art(), &good).unwrap();
        assert_eq!(d.name, "x y");
        assert_eq!(
            d.look.keys().collect::<Vec<_>>(),
            ["theme"],
            "only valid ones"
        );
        assert_eq!(e.get("theme"), json!("light"));
        assert_eq!(e.get("remoteEnabled"), json!(false), "never other settings");
        assert_eq!(e.get("accentColor"), json!("#8B6CFF"));
        assert!(Path::new(e.get("uiBackground").as_str().unwrap()).starts_with(e.art()));

        // Script instead of a picture, missing picture, other files, newer format.
        let before = (e.get("uiBackground"), e.pictures());
        for (i, bad) in [
            e.design(
                "1.gvdesign",
                ok.clone(),
                &[("background.png", b"MZ\x90 program")],
            ),
            e.design("2.gvdesign", ok.clone(), &[]),
            e.design(
                "3.gvdesign",
                json!({ "format": "other", "version": 1 }),
                &[],
            ),
            e.design("4.gvdesign", json!({ "format": FORMAT, "version": 9 }), &[]),
            e.file("5.gvdesign", b"not a zip"),
        ]
        .iter()
        .enumerate()
        {
            assert!(apply(&e.db, &e.art(), bad).is_err(), "file {}", i + 1);
        }
        assert_eq!((e.get("uiBackground"), e.pictures()), before);

        // A picture that would fill the memory.
        let mut huge = png.clone();
        huge[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        let bomb = e.design("bomb.gvdesign", ok, &[("background.png", &huge)]);
        assert!(apply(&e.db, &e.art(), &bomb).is_err());
        assert_eq!((e.get("uiBackground"), e.pictures()), before);
    }

    #[test]
    fn only_files_of_the_folder() {
        let e = Env::new();
        std::fs::create_dir_all(e.designs()).unwrap();
        let outside = e.design(
            "out.gvdesign",
            json!({ "format": FORMAT, "version": 1 }),
            &[],
        );
        std::fs::write(e.designs().join("notes.txt"), "x").unwrap();
        assert!(outside.is_file());
        for bad in ["../out.gvdesign", "notes.txt", "", "..", "missing.gvdesign"] {
            assert!(locate(&e.designs(), bad).is_err(), "{bad}");
        }
        let d = add(&e.designs(), &outside).unwrap();
        assert_eq!(d.name, "out");
        assert!(locate(&e.designs(), &d.file).is_ok());
        assert!(list(&e.designs()).len() == 1);
    }

    #[test]
    fn videos_that_are_too_big_stay_out() {
        let e = Env::new();
        let clip = e.file("clip.mp4", &mp4());
        let stored = set_background(&e.db, &e.art(), Some(&clip))
            .unwrap()
            .unwrap();
        let s = save(&e.db, &e.designs(), "klein", "", "1.0.0").unwrap();
        assert!(s.design.video && !s.video_left_out);
        // Grows the file without writing the bytes.
        File::options()
            .write(true)
            .open(&stored)
            .unwrap()
            .set_len(MAX_SHARED_VIDEO + 1)
            .unwrap();
        let s = save(&e.db, &e.designs(), "gross", "", "1.0.0").unwrap();
        assert!(s.video_left_out && !s.design.video);
        assert!(s.design.pictures.is_empty());
    }
}
