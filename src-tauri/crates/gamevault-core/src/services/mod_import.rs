//! Mod import: recognise which game a mod belongs to, place it correctly, keep
//! unknown mods in an inbox, and find conflicts.
//!
//! Detection looks only at names, folder structure and small manifest files
//! (never runs anything). Every guess comes with a confidence:
//! * ≥ 85 and clearly ahead → assigned automatically (the user still presses "Import"),
//! * 50–84 → the user confirms,
//! * below → "Nicht zugeordnet" (inbox).
//!
//! Installing never overwrites: if any target exists, nothing is written.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use crate::db::Database;
use crate::services::archive;
use crate::services::saves_mods::{self as sm, FolderKind, GameFolder};
use crate::{CoreError, CoreResult};

const MAX_DIR_FILES: usize = 20_000;
const AUTO: u8 = 85;
const CONFIRM: u8 = 50;

// ----- Metadata of a single mod -----------------------------------------------------------

/// What a Minecraft mod file says about itself.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JarMeta {
    /// Fabric, Quilt, Forge, NeoForge or "Forge (alt)".
    pub loader: String,
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    /// Minecraft version (range) the mod asks for.
    pub minecraft: Option<String>,
    pub depends: Vec<String>,
}

/// Metadata found in an installed or imported mod.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModMeta {
    pub loader: Option<String>,
    pub mod_id: Option<String>,
    pub display_name: Option<String>,
    pub version: Option<String>,
    pub dependencies: Vec<String>,
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty() && !x.starts_with("${"))
        .map(str::to_string)
}

fn json(bytes: &[u8]) -> Option<Value> {
    // Some manifests carry a BOM or trailing commas; be tolerant with the BOM.
    let text = String::from_utf8_lossy(bytes);
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Values of `key = "value"` lines in the first block that has `key` (enough for mods.toml).
fn toml_value(text: &str, block: &str, key: &str) -> Option<String> {
    let mut in_block = block.is_empty();
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_block = l.trim_matches(['[', ']']).trim() == block;
            continue;
        }
        if !in_block {
            continue;
        }
        if let Some(rest) = l.strip_prefix(key) {
            let rest = rest.trim_start();
            if let Some(v) = rest.strip_prefix('=') {
                let v = v.trim().trim_matches(['"', '\'']).trim();
                if !v.is_empty() && !v.starts_with("${") {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// Minecraft version range from mods.toml: the `versionRange` of the `modId="minecraft"` dependency.
fn toml_minecraft(text: &str) -> Option<String> {
    let mut lines = text.lines().peekable();
    while let Some(l) = lines.next() {
        if l.trim().replace(' ', "").contains("modId=\"minecraft\"") {
            for l2 in lines.by_ref().take(6) {
                if let Some(v) = toml_value(l2, "", "versionRange") {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn manifest_version(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes).lines().find_map(|l| {
        l.strip_prefix("Implementation-Version:")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    })
}

/// Reads Fabric / Quilt / Forge / NeoForge metadata through `read(name)`.
pub fn jar_meta(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<JarMeta> {
    if let Some(v) = read("fabric.mod.json").and_then(|b| json(&b)) {
        let depends: Vec<String> = v
            .get("depends")
            .and_then(Value::as_object)
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        let minecraft = v
            .get("depends")
            .and_then(|d| d.get("minecraft"))
            .and_then(|m| match m {
                Value::String(x) => Some(x.clone()),
                Value::Array(a) => a.first().and_then(Value::as_str).map(str::to_string),
                _ => None,
            });
        return Some(JarMeta {
            loader: "Fabric".into(),
            id: s(&v, "id"),
            name: s(&v, "name"),
            version: s(&v, "version"),
            minecraft,
            depends: depends
                .into_iter()
                .filter(|d| !matches!(d.as_str(), "minecraft" | "java" | "fabricloader"))
                .collect(),
        });
    }
    if let Some(v) = read("quilt.mod.json").and_then(|b| json(&b)) {
        let q = v.get("quilt_loader").cloned().unwrap_or(Value::Null);
        return Some(JarMeta {
            loader: "Quilt".into(),
            id: s(&q, "id"),
            name: q.get("metadata").and_then(|m| s(m, "name")),
            version: s(&q, "version"),
            minecraft: None,
            depends: Vec::new(),
        });
    }
    for (file, loader) in [
        ("META-INF/neoforge.mods.toml", "NeoForge"),
        ("META-INF/mods.toml", "Forge"),
    ] {
        if let Some(b) = read(file) {
            let t = String::from_utf8_lossy(&b).into_owned();
            let version = toml_value(&t, "mods", "version")
                .or_else(|| read("META-INF/MANIFEST.MF").and_then(|m| manifest_version(&m)));
            // A mods.toml that depends on neoforge is a NeoForge mod.
            let loader = if loader == "Forge" && t.contains("modId=\"neoforge\"") {
                "NeoForge"
            } else {
                loader
            };
            return Some(JarMeta {
                loader: loader.into(),
                id: toml_value(&t, "mods", "modId"),
                name: toml_value(&t, "mods", "displayName"),
                version,
                minecraft: toml_minecraft(&t),
                depends: Vec::new(),
            });
        }
    }
    if let Some(v) = read("mcmod.info").and_then(|b| json(&b)) {
        let first = v
            .as_array()
            .and_then(|a| a.first().cloned())
            .or_else(|| {
                v.get("modList")
                    .and_then(|l| l.as_array())
                    .and_then(|a| a.first().cloned())
            })
            .unwrap_or(Value::Null);
        return Some(JarMeta {
            loader: "Forge (alt)".into(),
            id: s(&first, "modid"),
            name: s(&first, "name"),
            version: s(&first, "version"),
            minecraft: s(&first, "mcversion"),
            depends: Vec::new(),
        });
    }
    None
}

/// Metadata of a `.jar` on disk.
pub fn read_jar(path: &Path) -> Option<JarMeta> {
    let file = fs::File::open(path).ok()?;
    let zip = std::cell::RefCell::new(zip::ZipArchive::new(file).ok()?);
    jar_meta(&|name| {
        let mut z = zip.borrow_mut();
        let e = z.by_name(name).ok()?;
        if e.size() > archive::MAX_META_BYTES {
            return None;
        }
        let mut buf = Vec::new();
        e.take(archive::MAX_META_BYTES).read_to_end(&mut buf).ok()?;
        Some(buf)
    })
}

/// A version number in a file name ("SkyUI_5_2_SE.7z" → "5.2", "mod-v1.4.0.zip" → "1.4.0").
pub fn version_in_name(name: &str) -> Option<String> {
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string());
    // Nexus style: Name-12345-1-2-3-1700000000
    if let Some((_, _, v)) = nexus_parts(&stem) {
        return Some(v);
    }
    let chars: Vec<char> = stem.chars().collect();
    let mut best: Option<String> = None;
    let mut i = 0;
    while i < chars.len() {
        let at_start = i == 0
            || !chars[i - 1].is_ascii_alphanumeric()
            || chars[i - 1] == 'v'
            || chars[i - 1] == 'V';
        if chars[i].is_ascii_digit() && at_start {
            let mut j = i;
            let mut dots = 0;
            while j < chars.len()
                && (chars[j].is_ascii_digit()
                    || (chars[j] == '.' && j + 1 < chars.len() && chars[j + 1].is_ascii_digit()))
            {
                if chars[j] == '.' {
                    dots += 1;
                }
                j += 1;
            }
            if dots >= 1 {
                let v: String = chars[i..j].iter().collect();
                if best.as_ref().map(|b| v.len() > b.len()).unwrap_or(true) {
                    best = Some(v);
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    best
}

/// Nexus Mods download names: `Name-<modid>-<version with dashes>-<unix time>`.
fn nexus_parts(stem: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = stem.split('-').collect();
    if parts.len() < 4 {
        return None;
    }
    let last = parts[parts.len() - 1];
    if !(last.len() >= 9 && last.len() <= 10 && last.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    // Find the mod id: the first all-digit part after the name.
    let id_pos = (1..parts.len() - 1).find(|&i| {
        parts[i].len() >= 2 && parts[i].len() <= 7 && parts[i].chars().all(|c| c.is_ascii_digit())
    })?;
    let version: Vec<&str> = parts[id_pos + 1..parts.len() - 1].to_vec();
    if version.is_empty()
        || !version
            .iter()
            .all(|p| p.chars().all(|c| c.is_ascii_alphanumeric()))
    {
        return None;
    }
    Some((
        parts[..id_pos].join("-").replace('_', " "),
        parts[id_pos].to_string(),
        version.join("."),
    ))
}

// ----- Reading a source (archive, folder or file) ----------------------------------------

/// A mod to import: an archive, a folder or a single file.
struct Source {
    path: PathBuf,
    kind: SourceKind,
    /// Files (relative, `/`-separated, original case).
    files: Vec<(String, u64)>,
}

#[derive(Clone, Copy, PartialEq)]
enum SourceKind {
    Archive,
    Folder,
    File,
}

fn walk_files(base: &Path, dir: &Path, out: &mut Vec<(String, u64)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= MAX_DIR_FILES {
            return;
        }
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk_files(base, &p, out);
        } else if ft.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                let rel = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((rel, e.metadata().map(|m| m.len()).unwrap_or(0)));
            }
        }
    }
}

impl Source {
    fn open(path: &Path) -> CoreResult<Source> {
        if path.is_dir() {
            let mut files = Vec::new();
            walk_files(path, path, &mut files);
            return Ok(Source {
                path: path.into(),
                kind: SourceKind::Folder,
                files,
            });
        }
        if !path.is_file() {
            return Err(CoreError::not_found("file", path.to_string_lossy()));
        }
        if archive::is_archive(path) {
            let files = archive::list(path)?
                .into_iter()
                .filter(|e| !e.is_dir)
                .map(|e| (e.path, e.size))
                .collect();
            return Ok(Source {
                path: path.into(),
                kind: SourceKind::Archive,
                files,
            });
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        Ok(Source {
            path: path.into(),
            kind: SourceKind::File,
            files: vec![(name, size)],
        })
    }

    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        match self.kind {
            SourceKind::Archive => archive::read_small(&self.path, rel),
            SourceKind::Folder => {
                let p = self.path.join(rel);
                (fs::metadata(&p).ok()?.len() <= archive::MAX_META_BYTES)
                    .then(|| fs::read(p).ok())?
            }
            SourceKind::File => None,
        }
    }

    /// Finds a file by its lower-case path (exact) and reads it.
    fn read_ci(&self, lower: &str) -> Option<Vec<u8>> {
        let f = self.files.iter().find(|(p, _)| p.to_lowercase() == lower)?;
        self.read(&f.0)
    }

    fn name(&self) -> String {
        let n = self
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if self.kind == SourceKind::Archive {
            Path::new(&n)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            n
        }
    }

    /// Copies (folder/file) or unpacks (archive) every file `map` places, into `dest`.
    fn place(&self, dest: &Path, map: &dyn Fn(&str) -> Option<PathBuf>) -> CoreResult<usize> {
        match self.kind {
            SourceKind::Archive => archive::extract(&self.path, dest, map),
            SourceKind::Folder | SourceKind::File => {
                let mut n = 0;
                for (rel, _) in &self.files {
                    let Some(t) = map(rel) else { continue };
                    let Some(t) = archive::safe_rel(&t.to_string_lossy()) else {
                        continue;
                    };
                    let out = dest.join(t);
                    if out.exists() {
                        return Err(CoreError::validation("name", "mod_conflict"));
                    }
                    if let Some(p) = out.parent() {
                        fs::create_dir_all(p)?;
                    }
                    let from = if self.kind == SourceKind::File {
                        self.path.clone()
                    } else {
                        self.path.join(rel)
                    };
                    fs::copy(from, out)?;
                    n += 1;
                }
                Ok(n)
            }
        }
    }
}

// ----- Detection --------------------------------------------------------------------------

/// A guess "this mod is for game X".
#[derive(Debug, Clone)]
struct Hint {
    /// Steam app ids of the game (all editions).
    app_ids: &'static [&'static str],
    /// Normalised title fragments ("cyberpunk2077").
    titles: Vec<String>,
    /// Display name of the game, if the hint is specific.
    game: Option<&'static str>,
    score: u8,
    reason: String,
}

fn hint(
    app_ids: &'static [&'static str],
    titles: &[&str],
    game: &'static str,
    score: u8,
    reason: &str,
) -> Hint {
    Hint {
        app_ids,
        titles: titles.iter().map(|t| t.to_string()).collect(),
        game: Some(game),
        score,
        reason: reason.to_string(),
    }
}

/// Lower-case, letters and digits only ("Grand Theft Auto V" → "grandtheftautov").
pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

const CYBERPUNK: &[&str] = &["1091500"];
const RDR2: &[&str] = &["1174180"];
const GTAV: &[&str] = &["271590", "3240220"];
const SKYRIM: &[&str] = &["489830", "72850", "611670"];
const FALLOUT4: &[&str] = &["377160"];
const STARFIELD: &[&str] = &["1716740"];
const OBLIVION: &[&str] = &["22330", "2623190"];
const FNV: &[&str] = &["22380"];
const STARDEW: &[&str] = &["413150"];
const FACTORIO: &[&str] = &["427520"];
const RIMWORLD: &[&str] = &["294100"];
const TERRARIA: &[&str] = &["105600", "1281930"];
const BG3: &[&str] = &["1086940"];
const ELDEN: &[&str] = &["1245620"];
const WITCHER3: &[&str] = &["292030", "499450"];
const NONE: &[&str] = &[];

/// Short names people use in file names.
const ABBREVIATIONS: &[(&str, &str)] = &[
    ("gta5", "grandtheftautov"),
    ("gtav", "grandtheftautov"),
    ("rdr2", "reddeadredemption2"),
    ("cp2077", "cyberpunk2077"),
    ("bg3", "baldursgate3"),
    ("fo4", "fallout4"),
    ("fnv", "falloutnewvegas"),
    ("sse", "skyrim"),
    ("skyrimse", "skyrim"),
    ("sdv", "stardewvalley"),
    ("w3", "witcher3"),
    ("tw3", "witcher3"),
    ("ets2", "eurotrucksimulator2"),
];

const DOC_EXT: &[&str] = &[
    "txt", "md", "pdf", "png", "jpg", "jpeg", "gif", "webp", "url", "nfo", "html", "htm", "rtf",
    "docx", "bmp",
];
const PROGRAM_EXT: &[&str] = &[
    "exe", "bat", "cmd", "ps1", "vbs", "scr", "msi", "com", "js", "jse", "wsf", "lnk",
];

fn ext(p: &str) -> String {
    Path::new(p)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn is_doc(p: &str) -> bool {
    let l = p.to_lowercase();
    DOC_EXT.contains(&ext(&l).as_str()) || l.starts_with("fomod/") || l.contains("/fomod/")
}

/// Everything detected about one source (before matching against the library).
#[derive(Debug, Default)]
struct Detected {
    hints: Vec<Hint>,
    meta: ModMeta,
    minecraft: Option<JarMeta>,
    warnings: BTreeSet<String>,
}

fn has_prefix(files: &[String], prefixes: &[&str]) -> bool {
    files.iter().any(|f| {
        prefixes
            .iter()
            .any(|p| f.starts_with(p) || f.contains(&format!("/{p}")))
    })
}

fn detect(src: &Source) -> Detected {
    let mut d = Detected::default();
    let lower: Vec<String> = src.files.iter().map(|(p, _)| p.to_lowercase()).collect();
    let names: Vec<String> = lower
        .iter()
        .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
        .collect();
    let exts: BTreeSet<String> = lower.iter().map(|p| ext(p)).collect();
    let has_name = |n: &str| names.iter().any(|x| x == n);
    let has_ext = |e: &str| exts.contains(e);

    if lower.iter().any(|p| PROGRAM_EXT.contains(&ext(p).as_str())) {
        d.warnings.insert("contains_programs".into());
    }

    // --- Minecraft ---
    if src.kind == SourceKind::File && archive::is_jar(&src.path) {
        if let Some(m) = read_jar(&src.path) {
            d.meta.loader = Some(m.loader.clone());
            d.meta.mod_id = m.id.clone();
            d.meta.display_name = m.name.clone();
            d.meta.version = m.version.clone();
            d.meta.dependencies = m.depends.clone();
            d.minecraft = Some(m);
        }
    } else if src.kind != SourceKind::File
        && lower.iter().any(|p| {
            matches!(
                p.as_str(),
                "fabric.mod.json"
                    | "quilt.mod.json"
                    | "meta-inf/mods.toml"
                    | "meta-inf/neoforge.mods.toml"
                    | "mcmod.info"
            )
        })
    {
        // Unpacked mod folder or an archive holding jar mods (a mod pack).
        if let Some(m) = jar_meta(&|n| src.read_ci(&n.to_lowercase())) {
            d.meta.loader = Some(m.loader.clone());
            d.meta.mod_id = m.id.clone();
            d.meta.version = m.version.clone();
            d.minecraft = Some(m);
        }
    } else if src.kind != SourceKind::File
        && !lower.is_empty()
        && lower.iter().all(|p| p.ends_with(".jar") || is_doc(p))
        && has_ext("jar")
    {
        d.minecraft = Some(JarMeta {
            loader: "Minecraft".into(),
            ..Default::default()
        });
        d.meta.loader = Some("Minecraft".into());
    }
    if d.minecraft.is_some() {
        return d;
    }

    // --- Cyberpunk 2077 ---
    if has_prefix(
        &lower,
        &[
            "archive/pc/mod/",
            "r6/scripts/",
            "r6/tweaks/",
            "red4ext/",
            "bin/x64/plugins/cyber_engine_tweaks/",
        ],
    ) && (has_ext("archive")
        || has_ext("reds")
        || has_ext("lua")
        || has_ext("yaml")
        || has_ext("xl")
        || has_prefix(&lower, &["red4ext/"]))
    {
        d.hints.push(hint(
            CYBERPUNK,
            &["cyberpunk2077"],
            "Cyberpunk 2077",
            95,
            "structure",
        ));
        d.meta.loader = Some(
            if has_prefix(&lower, &["bin/x64/plugins/cyber_engine_tweaks/"]) {
                "Cyber Engine Tweaks"
            } else if has_prefix(&lower, &["red4ext/"]) {
                "RED4ext"
            } else if has_prefix(&lower, &["r6/scripts/"]) {
                "redscript"
            } else {
                "ArchiveXL / REDmod"
            }
            .into(),
        );
    } else if has_ext("archive") || has_ext("reds") {
        d.hints.push(hint(
            CYBERPUNK,
            &["cyberpunk2077"],
            "Cyberpunk 2077",
            80,
            "files",
        ));
    }

    // --- Red Dead Redemption 2 / GTA V ---
    if has_prefix(&lower, &["lml/"]) || has_name("scripthookrdr2.dll") || has_name("vfs.asi") {
        d.hints.push(hint(
            RDR2,
            &["reddeadredemption2"],
            "Red Dead Redemption 2",
            92,
            "structure",
        ));
        d.meta.loader = Some(
            if has_prefix(&lower, &["lml/"]) {
                "Lenny's Mod Loader"
            } else {
                "Script Hook RDR2"
            }
            .into(),
        );
    }
    if has_name("scripthookv.dll")
        || has_name("scripthookvdotnet.asi")
        || has_ext("oiv")
        || has_prefix(
            &lower,
            &["mods/update/", "dlcpacks/", "update/x64/dlcpacks/"],
        )
    {
        d.hints.push(hint(
            GTAV,
            &["grandtheftautov", "gtav"],
            "Grand Theft Auto V",
            90,
            "structure",
        ));
        d.meta.loader = Some(
            if has_ext("oiv") {
                "OpenIV-Paket"
            } else {
                "Script Hook V"
            }
            .into(),
        );
    } else if has_ext("asi") && !d.hints.iter().any(|h| h.app_ids == RDR2) {
        d.hints.push(hint(
            GTAV,
            &["grandtheftautov", "gtav"],
            "Grand Theft Auto V",
            45,
            "asi",
        ));
        d.hints.push(hint(
            RDR2,
            &["reddeadredemption2"],
            "Red Dead Redemption 2",
            45,
            "asi",
        ));
    }

    // --- Bethesda games ---
    let script_extenders: [(&str, &'static [&'static str], &str, &'static str); 5] = [
        ("skse/", SKYRIM, "skyrim", "Skyrim"),
        ("f4se/", FALLOUT4, "fallout4", "Fallout 4"),
        ("sfse/", STARFIELD, "starfield", "Starfield"),
        ("obse/", OBLIVION, "oblivion", "Oblivion"),
        ("nvse/", FNV, "falloutnewvegas", "Fallout: New Vegas"),
    ];
    let mut bethesda = false;
    for (prefix, ids, title, game) in script_extenders {
        if has_prefix(&lower, &[prefix])
            || names
                .iter()
                .any(|n| n.starts_with(&prefix[..4]) && n.ends_with("_loader.exe"))
        {
            d.hints
                .push(hint(ids, &[title], game, 92, "script_extender"));
            bethesda = true;
        }
    }
    if !bethesda
        && (has_ext("esp") || has_ext("esm") || has_ext("esl") || has_ext("bsa") || has_ext("ba2"))
    {
        d.meta.loader = Some("Bethesda-Plugin".into());
        if has_ext("ba2") {
            d.hints
                .push(hint(FALLOUT4, &["fallout4"], "Fallout 4", 60, "ba2"));
            d.hints
                .push(hint(STARFIELD, &["starfield"], "Starfield", 50, "ba2"));
        } else {
            d.hints
                .push(hint(SKYRIM, &["skyrim"], "Skyrim", 50, "plugin"));
            d.hints
                .push(hint(FALLOUT4, &["fallout4"], "Fallout 4", 45, "plugin"));
            d.hints
                .push(hint(OBLIVION, &["oblivion"], "Oblivion", 40, "plugin"));
            d.hints.push(hint(
                FNV,
                &["falloutnewvegas"],
                "Fallout: New Vegas",
                40,
                "plugin",
            ));
        }
    }

    // --- Manifests ---
    let manifest = lower
        .iter()
        .position(|p| {
            p == "manifest.json" || (p.ends_with("/manifest.json") && p.matches('/').count() == 1)
        })
        .and_then(|i| src.read(&src.files[i].0))
        .and_then(|b| json(&b));
    if let Some(m) = &manifest {
        if m.get("UniqueID").is_some() {
            d.hints.push(hint(
                STARDEW,
                &["stardewvalley"],
                "Stardew Valley",
                95,
                "smapi_manifest",
            ));
            d.meta.loader = Some("SMAPI".into());
            d.meta.mod_id = s(m, "UniqueID");
            d.meta.display_name = s(m, "Name");
            d.meta.version = s(m, "Version");
            let mut deps: Vec<String> = m
                .get("Dependencies")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| s(x, "UniqueID")).collect())
                .unwrap_or_default();
            if let Some(cp) = m.get("ContentPackFor").and_then(|c| s(c, "UniqueID")) {
                deps.push(cp);
            }
            d.meta.dependencies = deps;
        } else if m.get("version_number").is_some() {
            // Thunderstore (r2modman) package: the BepInEx pack names the game.
            d.meta.loader = Some("BepInEx (Thunderstore)".into());
            d.meta.display_name = s(m, "name");
            d.meta.version = s(m, "version_number");
            let deps: Vec<String> = m
                .get("dependencies")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            for dep in &deps {
                if let Some(pos) = dep.find("BepInExPack_") {
                    let game = dep[pos + "BepInExPack_".len()..]
                        .split('-')
                        .next()
                        .unwrap_or("");
                    if game.len() >= 3 {
                        d.hints.push(Hint {
                            app_ids: NONE,
                            titles: vec![norm(game)],
                            game: None,
                            score: 88,
                            reason: format!("thunderstore:{game}"),
                        });
                    }
                }
            }
            d.meta.dependencies = deps;
        }
    }
    if let Some(info) = lower
        .iter()
        .position(|p| {
            p == "info.json" || (p.ends_with("/info.json") && p.matches('/').count() == 1)
        })
        .and_then(|i| src.read(&src.files[i].0))
        .and_then(|b| json(&b))
    {
        if info.get("factorio_version").is_some() {
            d.hints.push(hint(
                FACTORIO,
                &["factorio"],
                "Factorio",
                95,
                "factorio_info",
            ));
            d.meta.loader = Some("Factorio".into());
            d.meta.mod_id = s(&info, "name");
            d.meta.display_name = s(&info, "title");
            d.meta.version = s(&info, "version");
            d.meta.dependencies = info
                .get("dependencies")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
        } else if info.get("Mods").is_some() && has_ext("pak") {
            d.hints.push(hint(
                BG3,
                &["baldursgate3"],
                "Baldur's Gate 3",
                92,
                "bg3_info",
            ));
            d.meta.loader = Some("BG3 Mod Manager".into());
        }
    }
    if lower
        .iter()
        .any(|p| p == "about/about.xml" || p.ends_with("/about/about.xml"))
    {
        d.hints
            .push(hint(RIMWORLD, &["rimworld"], "RimWorld", 95, "about_xml"));
        d.meta.loader = Some("RimWorld".into());
        if let Some(i) = lower.iter().position(|p| p.ends_with("about/about.xml")) {
            if let Some(b) = src.read(&src.files[i].0) {
                let t = String::from_utf8_lossy(&b);
                d.meta.mod_id = xml_tag(&t, "packageId");
                d.meta.display_name = xml_tag(&t, "name");
                d.meta.version = xml_tag(&t, "modVersion");
            }
        }
    }
    if has_ext("tmod") {
        d.hints.push(hint(
            TERRARIA,
            &["terraria", "tmodloader"],
            "Terraria (tModLoader)",
            92,
            "tmod",
        ));
        d.meta.loader = Some("tModLoader".into());
    }
    if has_ext("pak") && lower.iter().any(|p| p.ends_with("meta.lsx")) {
        d.hints.push(hint(
            BG3,
            &["baldursgate3"],
            "Baldur's Gate 3",
            90,
            "meta_lsx",
        ));
    }
    if has_name("regulation.bin") || names.iter().any(|n| n.starts_with("config_eldenring")) {
        d.hints
            .push(hint(ELDEN, &["eldenring"], "Elden Ring", 85, "elden"));
        d.meta.loader = Some("Mod Engine 2".into());
    }
    if has_ext("bundle")
        && lower
            .iter()
            .any(|p| p.contains("/content/") && (p.starts_with("mod") || p.contains("/mod")))
    {
        d.hints.push(hint(
            WITCHER3,
            &["witcher3", "thewitcher3"],
            "The Witcher 3",
            85,
            "witcher_bundle",
        ));
    }

    // --- Mod loaders without a game ---
    if d.meta.loader.is_none() {
        if has_prefix(&lower, &["bepinex/"])
            || lower
                .iter()
                .any(|p| p.starts_with("plugins/") && p.ends_with(".dll"))
        {
            d.meta.loader = Some("BepInEx".into());
        } else if has_prefix(&lower, &["melonloader/"]) {
            d.meta.loader = Some("MelonLoader".into());
        }
    }

    // --- FOMOD installer ---
    if lower.iter().any(|p| p.ends_with("fomod/moduleconfig.xml")) {
        d.warnings.insert("fomod".into());
        if let Some(i) = lower.iter().position(|p| p.ends_with("fomod/info.xml")) {
            if let Some(b) = src.read(&src.files[i].0) {
                let t = decode_xml(&b);
                if d.meta.display_name.is_none() {
                    d.meta.display_name = xml_tag(&t, "Name");
                }
                if d.meta.version.is_none() {
                    d.meta.version = xml_tag(&t, "Version");
                }
            }
        }
    }

    // --- File name ---
    let file_name = src
        .path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if let Some((name, id, version)) = nexus_parts(
        &Path::new(&file_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy(),
    ) {
        d.meta.display_name.get_or_insert(name);
        d.meta.version.get_or_insert(version);
        d.meta.mod_id.get_or_insert(format!("nexus:{id}"));
    }
    if d.meta.version.is_none() {
        d.meta.version = version_in_name(&file_name);
    }
    d
}

fn xml_tag(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&format!("</{tag}>"))? + start;
    let v = text[start..end].trim();
    (!v.is_empty() && v.len() < 200).then(|| v.to_string())
}

/// FOMOD info.xml is often UTF-16.
fn decode_xml(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(b)
        .trim_start_matches('\u{feff}')
        .to_string()
}

// ----- Matching against the library ----------------------------------------------------

#[derive(Debug, Clone)]
struct LibGame {
    id: i64,
    title: String,
    norm: String,
    steam_id: Option<String>,
    install_dir: Option<String>,
}

fn library(db: &Database) -> CoreResult<Vec<LibGame>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, CASE WHEN g.platform_id = 'steam' THEN g.platform_game_id END,
                COALESCE(NULLIF(i.install_path, ''), i.executable_path)
         FROM games g LEFT JOIN installations i ON i.game_id = g.id AND i.is_installed = 1",
    )?;
    let rows = stmt.query_map([], |r| {
        let title: String = r.get(1)?;
        Ok(LibGame {
            id: r.get(0)?,
            norm: norm(&title),
            title,
            steam_id: r.get(2)?,
            install_dir: r.get(3)?,
        })
    })?;
    let mut out: Vec<LibGame> = rows.collect::<Result<_, _>>()?;
    for g in &mut out {
        if let Some(d) = &g.install_dir {
            let p = Path::new(d);
            if p.is_file() {
                g.install_dir = p.parent().map(|x| x.to_string_lossy().into_owned());
            }
        }
    }
    Ok(out)
}

fn hint_matches(h: &Hint, g: &LibGame) -> bool {
    if let Some(id) = &g.steam_id {
        if h.app_ids.contains(&id.as_str()) {
            return true;
        }
    }
    h.titles.iter().any(|t| g.norm.contains(t.as_str()))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameCandidate {
    pub game_id: i64,
    pub title: String,
    pub confidence: u8,
    pub reason: String,
    /// Suggested mod folder (None: the game has no mod folder yet).
    pub folder_id: Option<i64>,
    pub folder_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModAnalysis {
    pub source: String,
    pub name: String,
    /// archive | folder | file
    pub kind: String,
    pub files: usize,
    pub size_bytes: u64,
    pub meta: ModMeta,
    /// Set for Minecraft mods – they go into a Minecraft profile, not a game.
    pub minecraft: Option<JarMeta>,
    /// Game the files point to, even if it is not in the library.
    pub detected_game: Option<String>,
    pub candidates: Vec<GameCandidate>,
    /// auto | confirm | unknown | minecraft
    pub decision: String,
    pub warnings: Vec<String>,
}

fn candidates(d: &Detected, file_name: &str, games: &[LibGame]) -> Vec<(i64, u8, String)> {
    let mut best: HashMap<i64, (u8, String, usize)> = HashMap::new();
    let mut bump = |id: i64, score: u8, reason: &str| {
        let e = best.entry(id).or_insert((0, String::new(), 0));
        e.2 += 1;
        if score > e.0 {
            e.0 = score;
            e.1 = reason.to_string();
        }
    };
    for h in &d.hints {
        for g in games {
            if hint_matches(h, g) {
                bump(g.id, h.score, &h.reason);
            }
        }
    }
    // File name: full title or a common abbreviation.
    let fname = norm(
        &Path::new(file_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy(),
    );
    for g in games {
        if g.norm.len() >= 5 && fname.contains(&g.norm) {
            bump(g.id, 60, "file_name");
        }
    }
    for (abbr, full) in ABBREVIATIONS {
        if fname.starts_with(abbr) || fname.contains(&format!("{abbr}mod")) {
            for g in games.iter().filter(|g| g.norm.contains(full)) {
                bump(g.id, 50, "abbreviation");
            }
        }
    }
    let mut out: Vec<(i64, u8, String)> = best
        .into_iter()
        // Several independent signs that agree raise the confidence a little.
        .map(|(id, (score, reason, n))| {
            (
                id,
                (score as usize + (n.saturating_sub(1)) * 5).min(99) as u8,
                reason,
            )
        })
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

fn rel_slash(base: &Path, p: &Path) -> Option<String> {
    let r = p.strip_prefix(base).ok()?;
    Some(
        r.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// Mod folders of a game with their path relative to the install folder (lower case, `/`).
fn game_mod_folders(db: &Database, g: &LibGame) -> CoreResult<Vec<(GameFolder, Option<String>)>> {
    let base = g.install_dir.as_ref().map(PathBuf::from);
    Ok(sm::folders(db, g.id, FolderKind::Mods)?
        .into_iter()
        .filter(|f| f.exists)
        .map(|f| {
            let rel = base.as_ref().and_then(|b| rel_slash(b, Path::new(&f.path)));
            (f, rel)
        })
        .collect())
}

fn folder_label(f: &GameFolder) -> String {
    f.label.clone().unwrap_or_else(|| {
        f.path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(&f.path)
            .to_string()
    })
}

/// Picks the best mod folder for these files.
fn pick_folder(
    files: &[String],
    folders: &[(GameFolder, Option<String>)],
) -> Option<(i64, String)> {
    // A folder whose game-relative path appears inside the archive wins.
    let structured = folders.iter().filter(|(_, rel)| {
        rel.as_ref()
            .map(|r| {
                !r.is_empty()
                    && files
                        .iter()
                        .any(|f| f.starts_with(&format!("{r}/")) || f.contains(&format!("/{r}/")))
            })
            .unwrap_or(false)
    });
    if let Some((f, _)) =
        structured.max_by_key(|(_, rel)| rel.as_ref().map(|r| r.len()).unwrap_or(0))
    {
        return Some((f.id, folder_label(f)));
    }
    // Otherwise a folder without a name list (a pure mod folder) before the main game folder.
    folders
        .iter()
        .find(|(f, _)| f.pattern.is_none())
        .or_else(|| folders.first())
        .map(|(f, _)| (f.id, folder_label(f)))
}

fn analyze_source(db: &Database, src: &Source, games: &[LibGame]) -> CoreResult<ModAnalysis> {
    let d = detect(src);
    let file_name = src
        .path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let lower: Vec<String> = src.files.iter().map(|(p, _)| p.to_lowercase()).collect();
    let mut cands = Vec::new();
    if d.minecraft.is_none() {
        for (id, conf, reason) in candidates(&d, &file_name, games).into_iter().take(5) {
            let Some(g) = games.iter().find(|g| g.id == id) else {
                continue;
            };
            let folders = game_mod_folders(db, g)?;
            let pick = pick_folder(&lower, &folders);
            cands.push(GameCandidate {
                game_id: id,
                title: g.title.clone(),
                confidence: conf,
                reason,
                folder_id: pick.as_ref().map(|p| p.0),
                folder_label: pick.map(|p| p.1),
            });
        }
    }
    let detected_game = d
        .hints
        .iter()
        .filter(|h| h.score >= 80)
        .max_by_key(|h| h.score)
        .and_then(|h| h.game.map(str::to_string));
    let mut warnings: Vec<String> = d.warnings.iter().cloned().collect();
    if cands.is_empty() && detected_game.is_some() {
        warnings.push("game_not_in_library".into());
    }
    let decision = if d.minecraft.is_some() {
        "minecraft"
    } else {
        match (cands.first(), cands.get(1)) {
            // Automatic only with a clear winner that already has a mod folder.
            (Some(a), b)
                if a.confidence >= AUTO
                    && a.folder_id.is_some()
                    && b.map(|b| a.confidence >= b.confidence + 15).unwrap_or(true) =>
            {
                "auto"
            }
            (Some(a), _) if a.confidence >= CONFIRM => "confirm",
            _ => "unknown",
        }
    };
    Ok(ModAnalysis {
        source: src.path.to_string_lossy().into_owned(),
        name: d.meta.display_name.clone().unwrap_or_else(|| src.name()),
        kind: match src.kind {
            SourceKind::Archive => "archive",
            SourceKind::Folder => "folder",
            SourceKind::File => "file",
        }
        .into(),
        files: src.files.len(),
        size_bytes: src.files.iter().map(|f| f.1).sum(),
        meta: d.meta,
        minecraft: d.minecraft,
        detected_game,
        candidates: cands,
        decision: decision.into(),
        warnings,
    })
}

/// Analyses dropped or picked files. Unreadable ones come back with an error entry.
pub fn analyze(db: &Database, paths: &[String]) -> CoreResult<Vec<Result<ModAnalysis, String>>> {
    let games = library(db)?;
    Ok(paths
        .iter()
        .map(|p| {
            Source::open(Path::new(p))
                .and_then(|src| analyze_source(db, &src, &games))
                .map_err(|e| format!("{p}: {e}"))
        })
        .collect())
}

// ----- Installing ------------------------------------------------------------------------

/// Where each file goes: (folder id, path relative to that folder).
#[derive(Debug, PartialEq)]
struct Plan {
    items: Vec<(i64, String, String)>,
    skipped: usize,
}

fn strip_folder(file_lower: &str, rel: &str) -> Option<usize> {
    let pat = format!("{rel}/");
    if file_lower.starts_with(&pat) {
        return Some(pat.len());
    }
    // One wrapper folder around the game structure ("ModName/archive/pc/mod/x.archive").
    let first = file_lower.find('/')?;
    file_lower[first + 1..]
        .starts_with(&pat)
        .then(|| first + 1 + pat.len())
}

fn plan(
    files: &[String],
    folders: &[(GameFolder, Option<String>)],
    fallback: &GameFolder,
    stem: &str,
) -> Plan {
    // 1. Game structure inside the archive → each part into its own mod folder.
    let mut items = Vec::new();
    let mut matched_any = false;
    let structured: Vec<&(GameFolder, Option<String>)> = folders
        .iter()
        .filter(|(_, r)| r.as_ref().map(|r| !r.is_empty()).unwrap_or(false))
        .collect();
    for f in files {
        let l = f.to_lowercase();
        let hit = structured
            .iter()
            .filter_map(|(gf, rel)| {
                strip_folder(&l, rel.as_deref().unwrap_or("")).map(|cut| (gf, cut))
            })
            .max_by_key(|(_, cut)| *cut);
        if let Some((gf, cut)) = hit {
            matched_any = true;
            items.push((gf.id, f.clone(), f[cut..].to_string()));
        }
    }
    if matched_any {
        let placed: BTreeSet<&String> = items.iter().map(|i| &i.1).collect();
        let skipped = files
            .iter()
            .filter(|f| !placed.contains(f) && !is_doc(f))
            .count();
        return Plan { items, skipped };
    }

    // 2. One wrapper folder around everything → use its name.
    let first: BTreeSet<&str> = files
        .iter()
        .map(|f| f.split('/').next().unwrap_or(""))
        .collect();
    let wrapped = first.len() == 1 && files.iter().all(|f| f.contains('/'));
    let (inner, name): (Vec<(String, String)>, String) = if wrapped {
        let w = first.iter().next().unwrap().to_string();
        (
            files
                .iter()
                .map(|f| (f.clone(), f[w.len() + 1..].to_string()))
                .collect(),
            w,
        )
    } else {
        (
            files.iter().map(|f| (f.clone(), f.clone())).collect(),
            stem.to_string(),
        )
    };
    let payload: Vec<&(String, String)> = inner.iter().filter(|(_, i)| !is_doc(i)).collect();

    // 3. A single real file (plus readmes) → place the file itself.
    if payload.len() == 1 {
        let (orig, i) = payload[0];
        let file = i.rsplit('/').next().unwrap_or(i).to_string();
        return Plan {
            items: vec![(fallback.id, orig.clone(), file)],
            skipped: 0,
        };
    }
    // 4. Main game folder (with a name list): mods sit there loose, keep the layout.
    if fallback.pattern.is_some() {
        return Plan {
            items: payload
                .iter()
                .map(|(o, i)| (fallback.id, o.clone(), i.clone()))
                .collect(),
            skipped: 0,
        };
    }
    // 5. Otherwise the mod gets its own folder.
    Plan {
        items: inner
            .iter()
            .map(|(o, i)| (fallback.id, o.clone(), format!("{name}/{i}")))
            .collect(),
        skipped: 0,
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    /// Top-level names that were created, per folder id.
    pub placed: Vec<PlacedMod>,
    /// Files that fit none of the game's mod folders (and were not copied).
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlacedMod {
    pub folder_id: i64,
    pub name: String,
}

fn top(rel: &str) -> &str {
    rel.split('/').next().unwrap_or(rel)
}

/// Installs one mod source into a game. `folder_id` is used when the files do not
/// follow the game's folder structure. Never overwrites; on an error everything
/// written so far is removed again.
pub fn install(
    db: &Database,
    source: &Path,
    game_id: i64,
    folder_id: Option<i64>,
) -> CoreResult<InstallReport> {
    let src = Source::open(source)?;
    let games = library(db)?;
    let g = games
        .iter()
        .find(|g| g.id == game_id)
        .ok_or_else(|| CoreError::not_found("game", game_id))?;
    let folders = game_mod_folders(db, g)?;
    if folders.is_empty() {
        return Err(CoreError::validation("folder", "no_mod_folder"));
    }
    let files: Vec<String> = src.files.iter().map(|f| f.0.clone()).collect();
    let lower: Vec<String> = files.iter().map(|f| f.to_lowercase()).collect();
    let fallback_id = folder_id
        .or_else(|| pick_folder(&lower, &folders).map(|p| p.0))
        .ok_or_else(|| CoreError::validation("folder", "no_mod_folder"))?;
    let fallback = folders
        .iter()
        .find(|(f, _)| f.id == fallback_id)
        .map(|(f, _)| f.clone())
        .ok_or_else(|| CoreError::not_found("folder", fallback_id))?;
    let p = plan(&files, &folders, &fallback, &src.name());
    if p.items.is_empty() {
        return Err(CoreError::validation("archive", "empty"));
    }

    // Check every target first – nothing is written if one exists.
    let folder_path = |id: i64| {
        folders
            .iter()
            .find(|(f, _)| f.id == id)
            .map(|(f, _)| PathBuf::from(&f.path))
    };
    let mut tops: BTreeSet<(i64, String)> = BTreeSet::new();
    for (fid, _, rel) in &p.items {
        let base = folder_path(*fid).ok_or_else(|| CoreError::not_found("folder", fid))?;
        let Some(t) = archive::safe_rel(rel) else {
            continue;
        };
        let target = base.join(&t);
        let t_top = top(rel).to_string();
        // A loose file into an existing folder (structure mods) is fine; the file itself must be new.
        if target.exists() {
            log::info!("mod import refused: {} exists", target.display());
            return Err(CoreError::validation("name", "mod_conflict"));
        }
        if !base.join(&t_top).exists() {
            tops.insert((*fid, t_top));
        }
    }

    let mut written: Vec<PathBuf> = tops
        .iter()
        .filter_map(|(fid, t)| folder_path(*fid).map(|b| b.join(t)))
        .collect();
    let by_folder: BTreeSet<i64> = p.items.iter().map(|i| i.0).collect();
    let mut result = Ok(0usize);
    for fid in &by_folder {
        let base = folder_path(*fid).unwrap();
        let map: HashMap<String, String> = p
            .items
            .iter()
            .filter(|i| i.0 == *fid)
            .map(|i| (i.1.clone(), i.2.clone()))
            .collect();
        match src.place(&base, &|f| map.get(f).map(PathBuf::from)) {
            Ok(n) => {
                if let Ok(t) = &mut result {
                    *t += n;
                }
            }
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }
    if let Err(e) = result {
        // Roll back: new top-level items go completely, loose files inside existing folders one by one.
        for (fid, _, rel) in &p.items {
            if let (Some(base), Some(t)) = (folder_path(*fid), archive::safe_rel(rel)) {
                let path = base.join(t);
                if !written.iter().any(|w| path.starts_with(w)) && path.is_file() {
                    let _ = fs::remove_file(path);
                }
            }
        }
        for w in written.drain(..) {
            if w.is_dir() {
                let _ = fs::remove_dir_all(&w);
            } else {
                let _ = fs::remove_file(&w);
            }
        }
        return Err(e);
    }
    log::info!(
        "mod import: {} → game {game_id}: {} items, {} skipped",
        source.display(),
        tops.len(),
        p.skipped
    );
    let mut placed: Vec<PlacedMod> = p
        .items
        .iter()
        .map(|(fid, _, rel)| PlacedMod {
            folder_id: *fid,
            name: top(rel).to_string(),
        })
        .collect();
    placed.sort_by(|a, b| (a.folder_id, &a.name).cmp(&(b.folder_id, &b.name)));
    placed.dedup();
    Ok(InstallReport {
        placed,
        skipped: p.skipped,
    })
}

// ----- Inbox ("Nicht zugeordnet") ---------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub added_at: String,
    pub analysis: Option<ModAnalysis>,
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            let ft = e.file_type()?;
            if ft.is_symlink() {
                continue;
            }
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

/// Keeps a copy of an unassigned mod in `root` (the source may be deleted later).
pub fn inbox_add(db: &Database, root: &Path, source: &Path) -> CoreResult<i64> {
    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| CoreError::validation("path", "invalid"))?;
    if !source.exists() {
        return Err(CoreError::not_found("file", source.to_string_lossy()));
    }
    fs::create_dir_all(root)?;
    let conn = db.conn()?;
    conn.execute(
        "INSERT INTO mod_inbox(name, stored_path) VALUES (?1, '')",
        params![name],
    )?;
    let id = conn.last_insert_rowid();
    // Keep the extension: it decides how the file is read later.
    let path_name = Path::new(&name);
    let ext = path_name
        .extension()
        .map(|e| format!(".{}", sm::safe_name(&e.to_string_lossy()).to_lowercase()))
        .filter(|_| source.is_file())
        .unwrap_or_default();
    let stem = path_name.file_stem().unwrap_or_default().to_string_lossy();
    let target = root.join(format!("{id}-{}{ext}", sm::safe_name(&stem)));
    if let Err(e) = copy_tree(source, &target) {
        conn.execute("DELETE FROM mod_inbox WHERE id = ?1", [id])?;
        let _ = fs::remove_dir_all(&target).or_else(|_| fs::remove_file(&target));
        return Err(e.into());
    }
    let size = if target.is_dir() {
        let mut v = Vec::new();
        walk_files(&target, &target, &mut v);
        v.iter().map(|x| x.1).sum()
    } else {
        fs::metadata(&target).map(|m| m.len()).unwrap_or(0)
    };
    conn.execute(
        "UPDATE mod_inbox SET stored_path = ?1, size_bytes = ?2 WHERE id = ?3",
        params![target.to_string_lossy(), size as i64, id],
    )?;
    Ok(id)
}

pub fn inbox_list(db: &Database) -> CoreResult<Vec<InboxItem>> {
    let rows: Vec<(i64, String, String, i64, String)> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, stored_path, size_bytes, added_at FROM mod_inbox ORDER BY added_at DESC, id DESC",
        )?;
        let r = stmt.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?;
        r.collect::<Result<_, _>>()?
    };
    let games = library(db)?;
    Ok(rows
        .into_iter()
        .map(|(id, name, path, size, added_at)| {
            // Re-analysed every time: a game added to the library later is matched now.
            let analysis = Source::open(Path::new(&path))
                .and_then(|s| analyze_source(db, &s, &games))
                .ok();
            InboxItem {
                id,
                name,
                path,
                size_bytes: size.max(0) as u64,
                added_at,
                analysis,
            }
        })
        .collect())
}

fn inbox_path(db: &Database, id: i64) -> CoreResult<PathBuf> {
    db.conn()?
        .query_row(
            "SELECT stored_path FROM mod_inbox WHERE id = ?1",
            [id],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .map(PathBuf::from)
        .ok_or_else(|| CoreError::not_found("inbox", id))
}

/// Deletes the stored copy (to the recycle bin where possible) and the entry.
pub fn inbox_remove(db: &Database, id: i64) -> CoreResult<()> {
    let p = inbox_path(db, id)?;
    if p.exists() && trash::delete(&p).is_err() {
        if p.is_dir() {
            fs::remove_dir_all(&p)?;
        } else {
            fs::remove_file(&p)?;
        }
    }
    db.conn()?
        .execute("DELETE FROM mod_inbox WHERE id = ?1", [id])?;
    Ok(())
}

/// Installs an inbox item into a game and removes it from the inbox.
pub fn inbox_assign(
    db: &Database,
    id: i64,
    game_id: i64,
    folder_id: Option<i64>,
) -> CoreResult<InstallReport> {
    let p = inbox_path(db, id)?;
    let report = install(db, &p, game_id, folder_id)?;
    inbox_remove(db, id)?;
    Ok(report)
}

/// The stored file of an inbox item (for installing it somewhere else, e.g. Minecraft).
pub fn inbox_file(db: &Database, id: i64) -> CoreResult<PathBuf> {
    inbox_path(db, id)
}

// ----- Installed mods: metadata and conflicts ---------------------------------------------

/// Metadata of an installed mod (file or folder) – cheap, reads only small files.
pub fn inspect_installed(path: &Path) -> ModMeta {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if path.is_file() {
        if archive::is_jar(path) {
            if let Some(m) = read_jar(path) {
                return ModMeta {
                    loader: Some(m.loader),
                    mod_id: m.id,
                    display_name: m.name,
                    version: m.version,
                    dependencies: m.depends,
                };
            }
        }
        return ModMeta {
            version: version_in_name(&name),
            ..Default::default()
        };
    }
    if path.is_dir() {
        let files: Vec<(String, u64)> = [
            "manifest.json",
            "info.json",
            "About/About.xml",
            "fomod/info.xml",
            "fabric.mod.json",
        ]
        .iter()
        .filter(|f| path.join(f).is_file())
        .map(|f| (f.to_string(), 0))
        .collect();
        if !files.is_empty() {
            let src = Source {
                path: path.into(),
                kind: SourceKind::Folder,
                files,
            };
            let d = detect(&src);
            let mut m = d.meta;
            if m.version.is_none() {
                m.version = version_in_name(&name);
            }
            return m;
        }
        return ModMeta {
            version: version_in_name(&name),
            ..Default::default()
        };
    }
    ModMeta::default()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModConflict {
    /// file: two mods bring the same file · duplicate: the same mod twice
    pub kind: String,
    pub path: String,
    pub mods: Vec<String>,
}

/// Conflicts between the enabled mods of a game.
pub fn conflicts(db: &Database, game_id: i64) -> CoreResult<Vec<ModConflict>> {
    let mods = sm::list_mods(db, game_id)?;
    let mut by_file: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut by_id: HashMap<String, BTreeSet<String>> = HashMap::new();
    for m in mods.iter().filter(|m| m.enabled) {
        let p = Path::new(&m.folder).join(&m.name);
        if m.is_dir {
            let mut files = Vec::new();
            walk_files(&p, &p, &mut files);
            for (rel, _) in files.into_iter().take(5_000) {
                if is_doc(&rel)
                    || matches!(
                        rel.to_lowercase().as_str(),
                        "manifest.json" | "info.json" | "about/about.xml"
                    )
                {
                    continue;
                }
                by_file
                    .entry(rel.to_lowercase())
                    .or_default()
                    .insert(m.name.clone());
            }
        }
        if let Some(id) = &m.mod_id {
            by_id
                .entry(id.to_lowercase())
                .or_default()
                .insert(m.name.clone());
        }
    }
    let mut out: Vec<ModConflict> = by_id
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(id, v)| ModConflict {
            kind: "duplicate".into(),
            path: id,
            mods: v.into_iter().collect(),
        })
        .collect();
    let mut files: Vec<ModConflict> = by_file
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(path, v)| ModConflict {
            kind: "file".into(),
            path,
            mods: v.into_iter().collect(),
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    out.extend(files.into_iter().take(500));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_at(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (n, d) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap();
    }

    fn add_game(db: &Database, id: i64, title: &str, steam: Option<&str>, dir: &Path) {
        let c = db.conn().unwrap();
        c.execute(
            "INSERT INTO games(id, title, sort_title, platform_id, platform_game_id) VALUES (?1, ?2, ?2, ?3, ?4)",
            params![id, title, if steam.is_some() { "steam" } else { "manual" }, steam],
        )
        .unwrap();
        c.execute(
            "INSERT INTO installations(game_id, install_path) VALUES (?1, ?2)",
            params![id, dir.to_string_lossy()],
        )
        .unwrap();
    }

    #[test]
    fn version_from_names() {
        assert_eq!(version_in_name("SkyUI_5.2_SE.7z").as_deref(), Some("5.2"));
        assert_eq!(version_in_name("mod-v1.4.0.zip").as_deref(), Some("1.4.0"));
        assert_eq!(
            version_in_name("Better Hair-12345-2-1-1-1700000000.zip").as_deref(),
            Some("2.1.1")
        );
        assert_eq!(version_in_name("readme.txt"), None);
        assert_eq!(
            nexus_parts("Better_Hair-12345-2-1-1-1700000000").unwrap().0,
            "Better Hair"
        );
    }

    #[test]
    fn minecraft_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let fabric = tmp.path().join("sodium.jar");
        zip_at(&fabric, &[("fabric.mod.json", br#"{"id":"sodium","name":"Sodium","version":"0.5.8","depends":{"minecraft":"1.20.1","fabricloader":">=0.14","fabric-api":"*"}}"#)]);
        let m = read_jar(&fabric).unwrap();
        assert_eq!(
            (
                m.loader.as_str(),
                m.id.as_deref(),
                m.version.as_deref(),
                m.minecraft.as_deref()
            ),
            ("Fabric", Some("sodium"), Some("0.5.8"), Some("1.20.1"))
        );
        assert_eq!(m.depends, vec!["fabric-api"]);

        let neo = tmp.path().join("jei.jar");
        zip_at(&neo, &[
            ("META-INF/neoforge.mods.toml", b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"jei\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Just Enough Items\"\n[[dependencies.jei]]\n    modId=\"minecraft\"\n    type=\"required\"\n    versionRange=\"[1.21,1.21.2)\"\n"),
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\nImplementation-Version: 19.5.0.33\n"),
        ]);
        let m = read_jar(&neo).unwrap();
        assert_eq!(m.loader, "NeoForge");
        assert_eq!(m.id.as_deref(), Some("jei"));
        assert_eq!(m.version.as_deref(), Some("19.5.0.33"));
        assert_eq!(m.name.as_deref(), Some("Just Enough Items"));
        assert_eq!(m.minecraft.as_deref(), Some("[1.21,1.21.2)"));
    }

    #[test]
    fn detects_games_and_decides() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let cp = tmp.path().join("Cyberpunk 2077");
        fs::create_dir_all(cp.join("archive/pc/mod")).unwrap();
        fs::create_dir_all(cp.join("r6/scripts")).unwrap();
        add_game(&db, 1, "Cyberpunk 2077", Some("1091500"), &cp);
        add_game(
            &db,
            2,
            "Stardew Valley",
            Some("413150"),
            &tmp.path().join("sdv"),
        );
        sm::add_folder(
            &db,
            1,
            FolderKind::Mods,
            &cp.join("archive/pc/mod").to_string_lossy(),
            None,
            None,
        )
        .unwrap();
        sm::add_folder(
            &db,
            1,
            FolderKind::Mods,
            &cp.join("r6/scripts").to_string_lossy(),
            None,
            None,
        )
        .unwrap();

        let a = tmp.path().join("Better Vehicles-1234-1-2-1700000000.zip");
        zip_at(
            &a,
            &[
                ("archive/pc/mod/better_vehicles.archive", b"x"),
                ("r6/scripts/BetterVehicles/main.reds", b"y"),
                ("readme.txt", b"hi"),
            ],
        );
        let sdv = tmp.path().join("CJB Cheats.zip");
        zip_at(&sdv, &[("CJBCheatsMenu/manifest.json", br#"{"Name":"CJB Cheats Menu","UniqueID":"CJBok.CheatsMenu","Version":"1.36.0","Dependencies":[{"UniqueID":"Pathoschild.ContentPatcher"}]}"#), ("CJBCheatsMenu/CJBCheatsMenu.dll", b"z")]);
        let unknown = tmp.path().join("whatever.zip");
        zip_at(&unknown, &[("data/thing.bin", b"q")]);
        let skyrim = tmp.path().join("SkyUI.7z");
        let skysrc = tmp.path().join("skysrc");
        fs::create_dir_all(skysrc.join("SKSE/Plugins")).unwrap();
        fs::write(skysrc.join("SkyUI_SE.esp"), b"e").unwrap();
        fs::write(skysrc.join("SKSE/Plugins/skyui.dll"), b"d").unwrap();
        sevenz_rust2::compress_to_path(&skysrc, &skyrim).unwrap();

        let r = analyze(
            &db,
            &[a, sdv, unknown, skyrim].map(|p| p.to_string_lossy().into_owned()),
        )
        .unwrap();
        let r: Vec<ModAnalysis> = r.into_iter().map(Result::unwrap).collect();
        assert_eq!(r[0].decision, "auto");
        assert_eq!(r[0].candidates[0].game_id, 1);
        assert!(r[0].candidates[0].folder_id.is_some());
        assert_eq!(r[0].meta.version.as_deref(), Some("1.2"));
        assert_eq!(
            r[1].decision, "confirm",
            "Stardew matches, but it has no mod folder yet → the user confirms"
        );
        assert_eq!(r[1].candidates[0].game_id, 2);
        assert_eq!(r[1].meta.mod_id.as_deref(), Some("CJBok.CheatsMenu"));
        assert_eq!(r[1].meta.dependencies, vec!["Pathoschild.ContentPatcher"]);
        assert_eq!(r[2].decision, "unknown");
        assert_eq!(r[3].decision, "unknown", "Skyrim is not in the library");
        assert_eq!(r[3].detected_game.as_deref(), Some("Skyrim"));
        assert!(r[3].warnings.contains(&"game_not_in_library".to_string()));
    }

    #[test]
    fn installs_into_the_game_structure_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let cp = tmp.path().join("Cyberpunk 2077");
        fs::create_dir_all(cp.join("archive/pc/mod")).unwrap();
        fs::create_dir_all(cp.join("r6/scripts")).unwrap();
        add_game(&db, 1, "Cyberpunk 2077", Some("1091500"), &cp);
        let f1 = sm::add_folder(
            &db,
            1,
            FolderKind::Mods,
            &cp.join("archive/pc/mod").to_string_lossy(),
            None,
            None,
        )
        .unwrap();
        let f2 = sm::add_folder(
            &db,
            1,
            FolderKind::Mods,
            &cp.join("r6/scripts").to_string_lossy(),
            None,
            None,
        )
        .unwrap();

        let a = tmp.path().join("bv.zip");
        zip_at(
            &a,
            &[
                ("BV/archive/pc/mod/better_vehicles.archive", b"x"),
                ("BV/r6/scripts/BetterVehicles/main.reds", b"y"),
                ("BV/readme.txt", b"hi"),
            ],
        );
        let rep = install(&db, &a, 1, None).unwrap();
        assert_eq!(rep.skipped, 0);
        assert!(cp.join("archive/pc/mod/better_vehicles.archive").is_file());
        assert!(cp.join("r6/scripts/BetterVehicles/main.reds").is_file());
        assert!(rep.placed.contains(&PlacedMod {
            folder_id: f1.id,
            name: "better_vehicles.archive".into()
        }));
        assert!(rep.placed.contains(&PlacedMod {
            folder_id: f2.id,
            name: "BetterVehicles".into()
        }));
        // Same mod again → refused, nothing changed.
        fs::write(cp.join("archive/pc/mod/better_vehicles.archive"), b"mine").unwrap();
        assert!(install(&db, &a, 1, None).is_err());
        assert_eq!(
            fs::read(cp.join("archive/pc/mod/better_vehicles.archive")).unwrap(),
            b"mine"
        );

        // A plain mod without game structure gets its own folder in the chosen mod folder.
        let b = tmp.path().join("Plain Mod.zip");
        zip_at(&b, &[("a.archive", b"1"), ("b.archive", b"2")]);
        install(&db, &b, 1, Some(f1.id)).unwrap();
        assert!(cp.join("archive/pc/mod/Plain Mod/a.archive").is_file());
        // A single file (plus readme) is placed directly.
        let c = tmp.path().join("one.zip");
        zip_at(
            &c,
            &[
                ("Wrapper/single.archive", b"1"),
                ("Wrapper/readme.md", b"r"),
            ],
        );
        install(&db, &c, 1, Some(f1.id)).unwrap();
        assert!(cp.join("archive/pc/mod/single.archive").is_file());
        assert!(!cp.join("archive/pc/mod/readme.md").exists());

        // Conflict detection: two folder mods bring the same file.
        fs::create_dir_all(cp.join("r6/scripts/Other")).unwrap();
        fs::write(cp.join("r6/scripts/Other/main.reds"), b"z").unwrap();
        fs::create_dir_all(cp.join("r6/scripts/Third/x")).unwrap();
        let c = conflicts(&db, 1).unwrap();
        assert!(
            c.iter()
                .any(|c| c.kind == "file" && c.path == "main.reds" && c.mods.len() == 2),
            "{c:?}"
        );
    }

    #[test]
    fn inbox_keeps_a_copy_and_assigns_later() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let src = tmp.path().join("mystery.zip");
        zip_at(&src, &[("stuff/file.dat", b"1")]);
        let root = tmp.path().join("inbox");
        let id = inbox_add(&db, &root, &src).unwrap();
        fs::remove_file(&src).unwrap();
        let l = inbox_list(&db).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].analysis.as_ref().unwrap().decision, "unknown");
        let game_dir = tmp.path().join("Game");
        fs::create_dir_all(game_dir.join("mods")).unwrap();
        add_game(&db, 5, "Some Game", None, &game_dir);
        let f = sm::add_folder(
            &db,
            5,
            FolderKind::Mods,
            &game_dir.join("mods").to_string_lossy(),
            None,
            None,
        )
        .unwrap();
        inbox_assign(&db, id, 5, Some(f.id)).unwrap();
        assert!(game_dir.join("mods/file.dat").is_file());
        assert!(inbox_list(&db).unwrap().is_empty());
    }
}
