//! Keeps the mods of a game up to date (Mods page, label "Gemoddet").
//!
//! * New mod folders are taken over by themselves – unless the user removed them before.
//! * Some games keep mods between their own files (Ghost of Tsushima: `cache_pc\psarc`,
//!   DLLs next to the exe). Dates and the "came from the internet" mark of Windows tell
//!   them apart; where that is not certain, the user is asked once.
//! * Remembers which mods are new and how many are active.
//!
//! Only reads game folders. Files are never moved or changed here.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::{CoreError, CoreResult};
use crate::integrations::vdf;
use crate::services::media::unix_to_iso;
use crate::services::mod_detect::{
    self as md, detect_in, find_sub, installed_games, user_mod_dirs, ModSuggestion,
};
use crate::services::saves_mods::{
    self as sm, matches_pattern, FolderKind, GameFolder, ModEntry, DISABLED_DIR,
};

const DAY: i64 = 86_400;
/// Copying or unpacking keeps the old "modified" date, but creates the file anew.
const COPY_GAP: i64 = 120;
/// A mod counts as "new" for this long.
const NEW_DAYS: i64 = 3;

/// Folders where a game keeps its own files and mods side by side: (folder, label, file types).
const MIXED_RULES: &[(&str, &str, &[&str])] = &[
    (
        "cache_pc/psarc",
        "Ghost of Tsushima: PSARC-Mods",
        &["psarc"],
    ),
    (
        "Data",
        "Bethesda-Plugins",
        &["esp", "esm", "esl", "bsa", "ba2"],
    ),
];
const UNREAL_LABEL: &str = "Unreal-Paks";
const UNREAL_EXT: &[&str] = &["pak", "ucas", "utoc"];

/// System DLLs a game loads from its own folder first – the usual way in for mods.
const PROXY_DLLS: &[&str] = &[
    "version.dll",
    "winmm.dll",
    "dinput8.dll",
    "dxgi.dll",
    "d3d9.dll",
    "d3d11.dll",
    "d3d12.dll",
    "xinput1_3.dll",
    "xinput1_4.dll",
    "xinput9_1_0.dll",
    "winhttp.dll",
    "wininet.dll",
    "dsound.dll",
    "opengl32.dll",
    "hid.dll",
];

/// File types next to the exe that may be a mod. Notes, settings, pictures: never asked about.
const ASK_EXT: &[&str] = &[
    "dll", "asi", "pak", "psarc", "archive", "rpf", "lua", "esp", "esm", "esl", "ba2", "bsa", "jar",
];

/// Names of folders that usually hold the game's exe.
const EXE_DIRS: &[&str] = &[
    "bin", "binaries", "bin64", "game", "x64", "win64", "win_x64", "retail", "system", "release",
    "live", "build", "exe",
];

// ----- What the dates say ---------------------------------------------------------------

/// What is known about one file.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FileFacts {
    pub created: Option<i64>,
    pub modified: Option<i64>,
    /// Windows marked it as downloaded.
    pub from_web: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    /// Came with the game or one of its updates.
    Game,
    /// Appeared later, reason unknown.
    Later,
    /// Downloaded or unpacked by the user.
    Foreign,
    /// One of the game's own files that was overwritten.
    Replaced,
}

/// When the game itself was installed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Baseline {
    /// Most of the game's files were created in this span.
    pub installed: Option<(i64, i64)>,
    /// Last update by the launcher (Steam).
    pub updated_at: Option<i64>,
    /// The whole game was copied (other drive, backup): old "modified" dates say nothing.
    pub copied: bool,
}

impl Baseline {
    pub fn new(samples: &[FileFacts], updated_at: Option<i64>) -> Self {
        let mut created: Vec<i64> = samples.iter().filter_map(|f| f.created).collect();
        created.sort_unstable();
        // The bunch around the middle: files that followed each other closely.
        let installed = (!created.is_empty()).then(|| {
            let mid = created.len() / 2;
            let (mut lo, mut hi) = (mid, mid);
            while lo > 0 && created[lo] - created[lo - 1] <= 600 {
                lo -= 1;
            }
            while hi + 1 < created.len() && created[hi + 1] - created[hi] <= 600 {
                hi += 1;
            }
            (created[lo], created[hi])
        });
        let both: Vec<bool> = samples
            .iter()
            .filter_map(|f| Some(f.modified? + COPY_GAP < f.created?))
            .collect();
        let older = both.iter().filter(|b| **b).count();
        Baseline {
            installed,
            updated_at,
            copied: both.len() >= 3 && older * 2 > both.len(),
        }
    }

    pub fn origin(&self, f: &FileFacts) -> Origin {
        let (Some((from, to)), Some(created)) = (self.installed, f.created) else {
            return if f.from_web {
                Origin::Foreign
            } else {
                Origin::Game
            };
        };
        let with_game = created >= from && created <= to;
        let unpacked = !self.copied && f.modified.map(|m| m + COPY_GAP < created).unwrap_or(false);
        if f.from_web || unpacked {
            return if with_game && !self.copied {
                Origin::Replaced
            } else {
                Origin::Foreign
            };
        }
        if created <= to + DAY {
            return Origin::Game;
        }
        match self.updated_at {
            Some(u) if created <= u + 600 && created + DAY / 4 >= u => Origin::Game,
            _ => Origin::Later,
        }
    }
}

fn unix(t: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    t.ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

/// Dates of a file. `web`: also look for the download mark (opens the file's side stream).
fn file_facts(path: &Path, meta: &fs::Metadata, web: bool) -> FileFacts {
    FileFacts {
        created: unix(meta.created()),
        modified: unix(meta.modified()),
        from_web: web && downloaded(path),
    }
}

/// Windows keeps `Zone.Identifier` next to files that came from the internet; Explorer and
/// 7-Zip pass it on when unpacking. Files a launcher installs never have it.
fn downloaded(path: &Path) -> bool {
    let marked = |suffix: &str| {
        let mut side = path.as_os_str().to_owned();
        side.push(suffix);
        let Ok(f) = fs::File::open(PathBuf::from(side)) else {
            return false;
        };
        let mut text = String::new();
        let _ = f.take(512).read_to_string(&mut text);
        text.contains("ZoneId=3") || text.contains("ZoneId=4")
    };
    // The tests put the same text into an ordinary file, so they run on every system.
    (cfg!(windows) && marked(":Zone.Identifier")) || (cfg!(test) && marked(".zone-identifier-test"))
}

/// A folder is judged by the files in it.
fn dir_facts(path: &Path, meta: &fs::Metadata) -> FileFacts {
    let mut inner: Vec<FileFacts> = Vec::new();
    let mut todo = vec![(path.to_path_buf(), 0)];
    while let Some((dir, depth)) = todo.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten().take(40) {
            if inner.len() >= 12 {
                break;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && depth < 2 {
                todo.push((e.path(), depth + 1));
            } else if m.is_file() {
                inner.push(file_facts(&e.path(), &m, true));
            }
        }
    }
    let created = unix(meta.created());
    let unpacked = inner
        .iter()
        .filter(|f| matches!((f.modified, f.created), (Some(m), Some(c)) if m + COPY_GAP < c))
        .count();
    FileFacts {
        created,
        modified: if !inner.is_empty() && unpacked * 2 > inner.len() {
            created.map(|c| c - DAY)
        } else {
            created
        },
        from_web: inner.iter().any(|f| f.from_web),
    }
}

// ----- Folders ---------------------------------------------------------------------------

fn lower(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn sub_dirs(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .take(120)
        .map(|e| e.path())
        .collect()
}

fn has_exe(dir: &Path) -> bool {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| ext_of(&e.file_name().to_string_lossy()) == "exe")
}

/// The install folder and the folders that hold the game's exe.
fn exe_dirs(install: &Path) -> Vec<PathBuf> {
    let likely = |p: &Path| {
        let n = p
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        EXE_DIRS.contains(&n.as_str())
    };
    let mut out = vec![install.to_path_buf()];
    let mut add = |p: PathBuf| {
        if has_exe(&p) && !out.contains(&p) {
            out.push(p);
        }
    };
    for a in sub_dirs(install) {
        if let Some(unreal) = find_sub(&a, "Binaries/Win64") {
            add(unreal);
        }
        if likely(&a) {
            for b in sub_dirs(&a).into_iter().filter(|p| likely(p)) {
                add(b);
            }
            add(a);
        }
    }
    out.truncate(5);
    out
}

/// Folders with game files and mods side by side: (folder, label, file types).
fn mixed_dirs(install: &Path) -> Vec<(PathBuf, String, &'static [&'static str])> {
    let mut out: Vec<(PathBuf, String, &'static [&'static str])> = Vec::new();
    for (rel, label, ext) in MIXED_RULES {
        if *rel == "Data" && !bethesda(install) {
            continue;
        }
        if let Some(d) = find_sub(install, rel) {
            out.push((d, label.to_string(), ext));
        }
    }
    for d in std::iter::once(install.to_path_buf()).chain(sub_dirs(install)) {
        if let Some(paks) = find_sub(&d, "Content/Paks") {
            out.push((paks, UNREAL_LABEL.to_string(), UNREAL_EXT));
        }
    }
    out
}

/// Skyrim, Fallout, Starfield …: their `Data` folder holds the game's own `.esm` file.
fn bethesda(install: &Path) -> bool {
    find_sub(install, "Data")
        .map(|d| {
            fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| ext_of(&e.file_name().to_string_lossy()) == "esm")
        })
        .unwrap_or(false)
}

/// Last update of a Steam game (from the manifest next to `common`).
fn steam_updated_at(install: &Path, app_id: &str) -> Option<i64> {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let steamapps = install.parent()?.parent()?;
    let text = fs::read_to_string(steamapps.join(format!("appmanifest_{app_id}.acf"))).ok()?;
    vdf::parse(&text)?
        .get("AppState")?
        .str("LastUpdated")?
        .parse()
        .ok()
        .filter(|t| *t > 0)
}

// ----- Files between game files ------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UnknownFile {
    pub folder: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub created_at: Option<String>,
}

struct Loose {
    dir: PathBuf,
    label: String,
    mods: Vec<String>,
    unknown: Vec<UnknownFile>,
}

enum LooseKind {
    /// Next to the exe.
    Exe,
    /// A folder of the game that also takes mods of these file types.
    Mixed(&'static [&'static str]),
}

fn verdicts(db: &Database, game_id: i64, path: &str) -> CoreResult<HashMap<String, String>> {
    let conn = db.conn()?;
    let mut stmt =
        conn.prepare("SELECT name, verdict FROM mod_files WHERE game_id = ?1 AND path = ?2")?;
    let rows = stmt.query_map(params![game_id, path], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Sorts the entries of one folder into mods, game files and "please ask".
fn look_into(
    db: &Database,
    game_id: i64,
    dir: &Path,
    label: String,
    kind: LooseKind,
    base: &Baseline,
    rule_pattern: Option<&str>,
) -> CoreResult<Loose> {
    let key = lower(dir);
    let stored = verdicts(db, game_id, &key)?;
    let first_look = stored.is_empty();
    let mut present: HashSet<String> = HashSet::new();
    let mut save: Vec<(String, &'static str)> = Vec::new();
    let mut out = Loose {
        dir: dir.to_path_buf(),
        label,
        mods: Vec::new(),
        unknown: Vec::new(),
    };
    for from in [dir.to_path_buf(), dir.join(DISABLED_DIR)] {
        for e in fs::read_dir(&from).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name == DISABLED_DIR || name.starts_with('.') || name.ends_with("-identifier-test") {
                continue;
            }
            if rule_pattern
                .map(|p| matches_pattern(p, &name))
                .unwrap_or(false)
            {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            let low = name.to_lowercase();
            present.insert(low.clone());
            let ext = ext_of(&name);
            let possible = match &kind {
                LooseKind::Exe => meta.is_dir() || ASK_EXT.contains(&ext.as_str()),
                LooseKind::Mixed(list) => meta.is_file() && list.contains(&ext.as_str()),
            };
            let before = stored.get(&low).map(String::as_str);
            if !possible {
                if before.is_none() {
                    save.push((low, "known"));
                }
                continue;
            }
            if before == Some("mod") {
                out.mods.push(name);
                continue;
            }
            if before == Some("game") {
                continue;
            }
            // Folders are only looked at once (reading into them costs time).
            if meta.is_dir() && before == Some("known") {
                continue;
            }
            let facts = if meta.is_dir() {
                dir_facts(&e.path(), &meta)
            } else {
                file_facts(&e.path(), &meta, true)
            };
            let mut origin = base.origin(&facts);
            // No dates on this drive: whatever turns up later is asked about.
            if origin == Origin::Game && facts.created.is_none() && before.is_none() && !first_look
            {
                origin = Origin::Later;
            }
            // It was not there at the last look, so it cannot have replaced anything.
            if origin == Origin::Replaced && before.is_none() && !first_look {
                origin = Origin::Foreign;
            }
            let certain = match &kind {
                LooseKind::Exe => PROXY_DLLS.contains(&low.as_str()) || ext == "asi",
                LooseKind::Mixed(_) => true,
            };
            match (before, origin) {
                // Steam put the original back.
                (Some("replaced"), Origin::Game) => save.push((low, "known")),
                (Some("replaced"), _) => out.mods.push(name),
                (_, Origin::Game) => {
                    if before.is_none() {
                        save.push((low, "known"));
                    }
                }
                (Some("known"), Origin::Later) => {}
                (_, Origin::Foreign | Origin::Later) if certain && origin == Origin::Foreign => {
                    save.push((low, if before.is_some() { "replaced" } else { "mod" }));
                    out.mods.push(name);
                }
                (_, Origin::Replaced) if certain => {
                    save.push((low, "replaced"));
                    out.mods.push(name);
                }
                // Folders the game makes while it runs (logs, caches) are no mods.
                (_, Origin::Later) if meta.is_dir() => save.push((low, "known")),
                _ => out.unknown.push(UnknownFile {
                    folder: dir.to_string_lossy().into_owned(),
                    name,
                    is_dir: meta.is_dir(),
                    size_bytes: if meta.is_dir() { 0 } else { meta.len() },
                    created_at: facts.created.map(unix_to_iso),
                }),
            }
        }
    }
    let gone: Vec<&String> = stored.keys().filter(|n| !present.contains(*n)).collect();
    if !save.is_empty() || !gone.is_empty() {
        let mut conn = db.conn()?;
        let tx = conn.transaction()?;
        for (name, verdict) in &save {
            tx.execute(
                "INSERT INTO mod_files(game_id, path, name, verdict) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(game_id, path, name) DO UPDATE SET verdict = excluded.verdict",
                params![game_id, key, name, verdict],
            )?;
        }
        for name in gone {
            tx.execute(
                "DELETE FROM mod_files WHERE game_id = ?1 AND path = ?2 AND name = ?3",
                params![game_id, key, name],
            )?;
        }
        tx.commit()?;
    }
    out.mods.sort_by_key(|n| n.to_lowercase());
    out.unknown.sort_by_key(|u| u.name.to_lowercase());
    Ok(out)
}

/// File names become a name list (`a.psarc;b.psarc`).
fn as_pattern(names: &[String]) -> String {
    names
        .iter()
        .map(|n| n.replace(';', "*"))
        .collect::<Vec<_>>()
        .join(";")
}

// ----- One look at a game ---------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Look {
    pub game_id: i64,
    pub title: String,
    pub install_dir: String,
    /// Everything found, with `already_added` set for folders on the Mods page.
    pub suggestions: Vec<ModSuggestion>,
    pub unknown: Vec<UnknownFile>,
    /// Labels of folders taken over just now.
    pub added: Vec<String>,
    /// Mods that were not there at the last look.
    pub new_mods: Vec<String>,
    pub active: usize,
    pub total: usize,
}

fn ignored(db: &Database, game_id: i64) -> CoreResult<HashSet<String>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare("SELECT path FROM mod_folder_ignored WHERE game_id = ?1")?;
    let rows = stmt.query_map([game_id], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn platform_id(db: &Database, game_id: i64) -> CoreResult<Option<(String, String)>> {
    let conn = db.conn()?;
    Ok(conn
        .query_row(
            "SELECT platform_id, COALESCE(platform_game_id, '') FROM games WHERE id = ?1",
            [game_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok())
}

/// `mods` and similar names can also belong to the game itself.
fn generic(s: &ModSuggestion) -> bool {
    s.pattern.is_none() && s.label == md::GENERIC_LABEL
}

/// Looks at one game: finds mods, takes over new folders, notes what is new.
/// `None`: the game is not installed (or its folder is gone).
pub fn look(
    db: &Database,
    game_id: i64,
    documents: &Path,
    local_app_data: &Path,
) -> CoreResult<Option<Look>> {
    let Some((_, title, dir)) = installed_games(db, Some(game_id))?.into_iter().next() else {
        return Ok(None);
    };
    let install = PathBuf::from(&dir);
    let extra = user_mod_dirs(&title, documents, local_app_data);
    let mut suggestions = detect_in(&install, &extra);
    let skip = ignored(db, game_id)?;
    let mut unknown = Vec::new();
    let mut looked: HashSet<String> = HashSet::new();
    if install.is_dir() {
        let exe = exe_dirs(&install);
        let mixed = mixed_dirs(&install);
        let mut samples: Vec<FileFacts> = Vec::new();
        for d in exe.iter().chain(mixed.iter().map(|m| &m.0)) {
            for e in fs::read_dir(d).into_iter().flatten().flatten().take(400) {
                if let Ok(m) = e.metadata() {
                    if m.is_file() {
                        samples.push(file_facts(&e.path(), &m, false));
                    }
                }
            }
        }
        let updated = platform_id(db, game_id)?
            .filter(|(p, _)| p == "steam")
            .and_then(|(_, id)| steam_updated_at(&install, &id));
        let base = Baseline::new(&samples, updated);
        // A plain "mods" folder that came with the game is only suggested.
        for s in suggestions.iter_mut().filter(|s| generic(s)) {
            s.certain = fs::read_dir(&s.path)
                .into_iter()
                .flatten()
                .flatten()
                .take(60)
                .any(|e| {
                    e.metadata()
                        .map(|m| {
                            let f = if m.is_dir() {
                                dir_facts(&e.path(), &m)
                            } else {
                                file_facts(&e.path(), &m, true)
                            };
                            base.origin(&f) != Origin::Game
                        })
                        .unwrap_or(false)
                });
        }
        let places = mixed
            .into_iter()
            .map(|(d, label, ext)| (d, label, LooseKind::Mixed(ext)))
            .chain(
                exe.into_iter()
                    .map(|d| (d, "Mod-Dateien im Spielordner".to_string(), LooseKind::Exe)),
            )
            .collect::<Vec<_>>();
        for (d, label, kind) in places {
            let key = lower(&d);
            if skip.contains(&key) || !looked.insert(key.clone()) {
                continue;
            }
            let existing = suggestions
                .iter()
                .position(|s| s.path.to_lowercase() == key);
            // The whole folder already counts as mods.
            if existing
                .map(|i| suggestions[i].pattern.is_none())
                .unwrap_or(false)
            {
                continue;
            }
            let rule = existing.and_then(|i| suggestions[i].pattern.clone());
            let found = look_into(db, game_id, &d, label, kind, &base, rule.as_deref())?;
            unknown.extend(found.unknown);
            if found.mods.is_empty() {
                continue;
            }
            let names = as_pattern(&found.mods);
            match existing {
                Some(i) => {
                    let s = &mut suggestions[i];
                    s.pattern = Some(match &s.pattern {
                        Some(p) => format!("{p};{names}"),
                        None => names,
                    });
                    s.mods += found.mods.len();
                    s.examples.extend(
                        found
                            .mods
                            .into_iter()
                            .take(5usize.saturating_sub(s.examples.len())),
                    );
                }
                None => suggestions.push(ModSuggestion {
                    path: found.dir.to_string_lossy().into_owned(),
                    pattern: Some(names),
                    label: found.label,
                    mods: found.mods.len(),
                    examples: found.mods.into_iter().take(5).collect(),
                    already_added: false,
                    certain: true,
                }),
            }
        }
    }

    // Take over what is certain and new.
    let mut added = Vec::new();
    let known: HashMap<String, GameFolder> = sm::folders(db, game_id, FolderKind::Mods)?
        .into_iter()
        .map(|f| (f.path.to_lowercase(), f))
        .collect();
    // Folders with a list of single files: when the last of them is gone, so is the entry.
    for (key, f) in &known {
        let list = f.pattern.as_deref().is_some_and(|p| !p.contains('*'));
        if list
            && looked.contains(key)
            && !suggestions.iter().any(|s| s.path.to_lowercase() == *key)
        {
            db.conn()?
                .execute("DELETE FROM game_folders WHERE id = ?1", [f.id])?;
        }
    }
    for s in &mut suggestions {
        let key = s.path.to_lowercase();
        if let Some(f) = known.get(&key) {
            s.already_added = true;
            // Newly recognised files in an added main folder are taken over.
            if f.pattern.is_some() && s.pattern.is_some() && f.pattern != s.pattern {
                db.conn()?.execute(
                    "UPDATE game_folders SET pattern = ?1, label = ?2 WHERE id = ?3",
                    params![s.pattern, s.label, f.id],
                )?;
            }
            continue;
        }
        if !s.certain || skip.contains(&key) {
            continue;
        }
        match sm::add_folder(
            db,
            game_id,
            FolderKind::Mods,
            &s.path,
            s.pattern.as_deref(),
            Some(&s.label),
        ) {
            Ok(_) => {
                s.already_added = true;
                added.push(s.label.clone());
            }
            Err(e) => log::info!("mod folder not taken over: {e}"),
        }
    }
    let (new_mods, active, total) = remember(db, game_id)?;
    Ok(Some(Look {
        game_id,
        title,
        install_dir: dir,
        suggestions,
        unknown,
        added,
        new_mods,
        active,
        total,
    }))
}

/// Names of all mods of a game: (folder, name, on).
fn names(db: &Database, game_id: i64) -> CoreResult<Vec<(String, String, bool)>> {
    let mut out = Vec::new();
    for f in sm::folders(db, game_id, FolderKind::Mods)?
        .into_iter()
        .filter(|f| f.exists)
    {
        let base = PathBuf::from(&f.path);
        for (dir, on) in [(base.clone(), true), (base.join(DISABLED_DIR), false)] {
            for n in md::names_in(&dir) {
                if f.pattern
                    .as_deref()
                    .map(|p| matches_pattern(p, &n))
                    .unwrap_or(true)
                {
                    out.push((f.path.to_lowercase(), n, on));
                }
            }
        }
    }
    Ok(out)
}

/// Notes first sightings and the number of active mods. Returns (new names, active, all).
pub fn remember(db: &Database, game_id: i64) -> CoreResult<(Vec<String>, usize, usize)> {
    let list = names(db, game_id)?;
    let active = list.iter().filter(|m| m.2).count();
    let mut conn = db.conn()?;
    let tx = conn.transaction()?;
    let first: bool = tx.query_row(
        "SELECT COUNT(*) FROM mod_state WHERE game_id = ?1",
        [game_id],
        |r| r.get::<_, i64>(0),
    )? == 0;
    let before: HashSet<(String, String)> = {
        let mut stmt = tx.prepare("SELECT path, name FROM mod_seen WHERE game_id = ?1")?;
        let rows = stmt.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let now: HashSet<(String, String)> = list
        .iter()
        .map(|(p, n, _)| (p.clone(), n.to_lowercase()))
        .collect();
    let mut new_names = Vec::new();
    for (path, name, _) in &list {
        let low = name.to_lowercase();
        if before.contains(&(path.clone(), low.clone())) {
            continue;
        }
        tx.execute(
            "INSERT OR IGNORE INTO mod_seen(game_id, path, name, fresh) VALUES (?1, ?2, ?3, ?4)",
            params![game_id, path, low, !first as i64],
        )?;
        if !first {
            new_names.push(name.clone());
        }
    }
    for (path, name) in before.difference(&now) {
        tx.execute(
            "DELETE FROM mod_seen WHERE game_id = ?1 AND path = ?2 AND name = ?3",
            params![game_id, path, name],
        )?;
    }
    tx.execute(
        "INSERT INTO mod_state(game_id, active, total) VALUES (?1, ?2, ?3)
         ON CONFLICT(game_id) DO UPDATE SET active = excluded.active, total = excluded.total,
           checked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![game_id, active as i64, list.len() as i64],
    )?;
    tx.commit()?;
    Ok((new_names, active, list.len()))
}

/// Everything the Mods page shows for one game – always the current state.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModView {
    pub game_id: i64,
    pub folders: Vec<GameFolder>,
    pub mods: Vec<ModEntry>,
    /// "Ist das eine Mod?"
    pub unknown: Vec<UnknownFile>,
    /// Found, but not taken over (removed by the user, or not certain).
    pub suggestions: Vec<ModSuggestion>,
    pub added: Vec<String>,
    pub new_mods: usize,
    /// Changes whenever a watched folder changes.
    pub signature: String,
}

pub fn view(
    db: &Database,
    game_id: i64,
    documents: &Path,
    local_app_data: &Path,
) -> CoreResult<ModView> {
    let signature = signature(db, game_id, documents, local_app_data)?;
    let found = look(db, game_id, documents, local_app_data)?;
    if found.is_none() {
        remember(db, game_id)?;
    }
    let found = found.unwrap_or_default();
    Ok(ModView {
        game_id,
        folders: sm::folders(db, game_id, FolderKind::Mods)?,
        mods: sm::list_mods(db, game_id)?,
        unknown: found.unknown,
        suggestions: found
            .suggestions
            .into_iter()
            .filter(|s| !s.already_added)
            .collect(),
        added: found.added,
        new_mods: found.new_mods.len(),
        signature,
    })
}

/// The user's answer to "Ist das eine Mod?".
pub fn answer(
    db: &Database,
    game_id: i64,
    folder: &str,
    name: &str,
    is_mod: bool,
) -> CoreResult<()> {
    if name.is_empty() || name.contains(['/', '\\', ':']) || name == "." || name == ".." {
        return Err(CoreError::validation("name", "invalid"));
    }
    let dir = Path::new(folder);
    if !dir.join(name).exists() && !dir.join(DISABLED_DIR).join(name).exists() {
        return Err(CoreError::not_found("mod", name));
    }
    db.conn()?.execute(
        "INSERT INTO mod_files(game_id, path, name, verdict) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(game_id, path, name) DO UPDATE SET verdict = excluded.verdict",
        params![
            game_id,
            folder.to_lowercase(),
            name.to_lowercase(),
            if is_mod { "mod" } else { "game" }
        ],
    )?;
    Ok(())
}

/// Names of mods that overwrote a file of the game (they cannot simply be switched off).
pub fn replaced(db: &Database, game_id: i64) -> CoreResult<HashSet<(String, String)>> {
    let conn = db.conn()?;
    let mut stmt = conn
        .prepare("SELECT path, name FROM mod_files WHERE game_id = ?1 AND verdict = 'replaced'")?;
    let rows = stmt.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Mods first seen in the last days.
pub fn fresh(db: &Database, game_id: i64) -> CoreResult<HashSet<(String, String)>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT path, name FROM mod_seen WHERE game_id = ?1 AND fresh = 1
           AND seen_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?2)",
    )?;
    let rows = stmt.query_map(params![game_id, format!("-{NEW_DAYS} days")], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// All installed games with a folder.
pub fn games(db: &Database) -> CoreResult<Vec<(i64, String)>> {
    Ok(installed_games(db, None)?
        .into_iter()
        .map(|(id, title, _)| (id, title))
        .collect())
}

/// A short fingerprint of all folders that can hold mods. Cheap: only reads names, sizes
/// and dates – so the page can ask every few seconds whether something changed.
pub fn signature(
    db: &Database,
    game_id: i64,
    documents: &Path,
    local_app_data: &Path,
) -> CoreResult<String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some((_, title, dir)) = installed_games(db, Some(game_id))?.into_iter().next() {
        let install = PathBuf::from(dir);
        if install.is_dir() {
            dirs.extend(exe_dirs(&install));
            dirs.extend(mixed_dirs(&install).into_iter().map(|m| m.0));
            dirs.extend(md::rule_dirs(&install));
        }
        dirs.extend(
            user_mod_dirs(&title, documents, local_app_data)
                .into_iter()
                .map(|d| d.0),
        );
    }
    dirs.extend(
        sm::folders(db, game_id, FolderKind::Mods)?
            .into_iter()
            .map(|f| PathBuf::from(f.path)),
    );
    let mut seen = HashSet::new();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |bytes: &[u8]| {
        for b in bytes {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for d in dirs {
        if !seen.insert(lower(&d)) {
            continue;
        }
        for dir in [d.clone(), d.join(DISABLED_DIR)] {
            let mut list: Vec<(String, u64, i64)> = fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let name = e.file_name().to_string_lossy().into_owned();
                    // Log files grow all the time while a game runs.
                    if matches!(ext_of(&name).as_str(), "log" | "tmp") {
                        return None;
                    }
                    let (len, time) = if m.is_dir() {
                        (0, 0)
                    } else {
                        (m.len(), unix(m.modified()).unwrap_or(0))
                    };
                    Some((name, len, time))
                })
                .collect();
            if list.is_empty() {
                continue;
            }
            list.sort();
            mix(lower(&dir).as_bytes());
            for (n, len, time) in list {
                mix(n.as_bytes());
                mix(&len.to_le_bytes());
                mix(&time.to_le_bytes());
            }
        }
    }
    Ok(format!("{hash:016x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: i64 = 1_750_000_000;

    fn f(created: i64, modified: i64) -> FileFacts {
        FileFacts {
            created: Some(created),
            modified: Some(modified),
            from_web: false,
        }
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    fn mark_downloaded(p: &Path) {
        let mut side = p.as_os_str().to_owned();
        side.push(".zone-identifier-test");
        fs::write(PathBuf::from(side), b"[ZoneTransfer]\nZoneId=3\n").unwrap();
    }

    fn library(title: &str, dir: &Path) -> Database {
        let db = Database::open_in_memory().unwrap();
        {
            let c = db.conn().unwrap();
            c.execute(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, ?1, ?1, 'manual')",
                [title],
            )
            .unwrap();
            c.execute(
                "INSERT INTO installations(game_id, install_path, is_installed) VALUES (1, ?1, 1)",
                [dir.to_string_lossy()],
            )
            .unwrap();
        }
        db
    }

    #[test]
    fn dates_tell_game_files_and_mods_apart() {
        // Installed by Steam: written while it was created.
        let game: Vec<FileFacts> = (0..20).map(|i| f(T + i, T + i + 5)).collect();
        let base = Baseline::new(&game, Some(T + 40 * DAY));
        assert!(!base.copied);
        assert_eq!(base.origin(&f(T + 60, T + 90)), Origin::Game);
        // Unpacked two weeks later, older content.
        assert_eq!(
            base.origin(&f(T + 14 * DAY, T - 100 * DAY)),
            Origin::Foreign
        );
        // Moved in from a download folder: nothing to go by.
        assert_eq!(
            base.origin(&f(T + 14 * DAY, T + 14 * DAY + 3)),
            Origin::Later
        );
        // Came with the update.
        assert_eq!(
            base.origin(&f(T + 40 * DAY - 300, T + 40 * DAY - 200)),
            Origin::Game
        );
        // An original file that was overwritten keeps its "created" date.
        assert_eq!(base.origin(&f(T + 3, T - 200 * DAY)), Origin::Replaced);
        // A mod unpacked an hour after the installation did not replace anything.
        assert_eq!(base.origin(&f(T + 3600, T - 200 * DAY)), Origin::Foreign);
        // The download mark always counts.
        let web = FileFacts {
            from_web: true,
            ..f(T + 20 * DAY, T + 20 * DAY + 1)
        };
        assert_eq!(base.origin(&web), Origin::Foreign);

        // The whole game was copied to another drive: old dates are normal there.
        let copied: Vec<FileFacts> = (0..20).map(|i| f(T + i, T - 300 * DAY)).collect();
        let base = Baseline::new(&copied, None);
        assert!(base.copied);
        assert_eq!(base.origin(&f(T + 5, T - 300 * DAY)), Origin::Game);
        assert_eq!(base.origin(&f(T + 9 * DAY, T - 300 * DAY)), Origin::Later);
    }

    #[test]
    fn psarc_mods_between_game_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Ghost of Tsushima DIRECTOR'S CUT");
        let psarc = dir.join("cache_pc").join("psarc");
        touch(&dir.join("GhostOfTsushima.exe"));
        for n in ["game.psarc", "sound.psarc", "video.psarc"] {
            touch(&psarc.join(n));
        }
        let db = library("Ghost of Tsushima DIRECTOR'S CUT", &dir);
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert_eq!((l.active, l.total), (0, 0), "{l:?}");
        assert!(l.unknown.is_empty() && l.suggestions.is_empty());

        // Two mods arrive: one next to the exe, one between the game files.
        touch(&psarc.join("zz_black_armor.psarc"));
        mark_downloaded(&psarc.join("zz_black_armor.psarc"));
        touch(&dir.join("version.dll"));
        mark_downloaded(&dir.join("version.dll"));
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert_eq!(l.added.len(), 2, "{l:?}");
        assert_eq!(l.active, 2);
        assert_eq!(l.new_mods.len(), 2);
        let mods = sm::list_mods(&db, 1).unwrap();
        let names: Vec<&str> = mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["version.dll", "zz_black_armor.psarc"]);
        assert!(mods.iter().all(|m| m.is_new));
        // The game's own files can never be moved.
        let folder = sm::folders(&db, 1, FolderKind::Mods)
            .unwrap()
            .into_iter()
            .find(|f| f.path.ends_with("psarc"))
            .unwrap();
        assert!(sm::set_mod_enabled(&db, 1, folder.id, "game.psarc", false).is_err());

        // A third one later on: the name list grows.
        touch(&psarc.join("zz_mask.psarc"));
        mark_downloaded(&psarc.join("zz_mask.psarc"));
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert_eq!(l.new_mods, ["zz_mask.psarc"]);
        assert_eq!(l.active, 3);
        // Switched off: still a mod, but not active.
        sm::set_mod_enabled(&db, 1, folder.id, "zz_mask.psarc", false).unwrap();
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert_eq!((l.active, l.total), (2, 3));
        assert!(l.new_mods.is_empty());
    }

    /// The real mark of Windows (only on drives that can store it, e.g. NTFS).
    #[cfg(windows)]
    #[test]
    fn the_download_mark_of_windows_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("mod.psarc");
        touch(&file);
        assert!(!downloaded(&file));
        let mut stream = file.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        if fs::write(PathBuf::from(stream), b"[ZoneTransfer]\r\nZoneId=3\r\n").is_ok() {
            assert!(downloaded(&file));
        }
    }

    #[test]
    fn a_mod_that_overwrote_a_game_file_cannot_be_switched_off() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Ghost of Tsushima DIRECTOR'S CUT");
        let psarc = dir.join("cache_pc").join("psarc");
        touch(&dir.join("GhostOfTsushima.exe"));
        for n in ["game.psarc", "sound.psarc", "video.psarc"] {
            touch(&psarc.join(n));
        }
        let db = library("Ghost of Tsushima DIRECTOR'S CUT", &dir);
        look(&db, 1, tmp.path(), tmp.path()).unwrap();
        mark_downloaded(&psarc.join("sound.psarc"));
        let v = view(&db, 1, tmp.path(), tmp.path()).unwrap();
        assert_eq!(v.mods.len(), 1);
        assert!(v.mods[0].replaces_original);
        assert!(sm::set_mod_enabled(&db, 1, v.folders[0].id, "sound.psarc", false).is_err());
        assert!(psarc.join("sound.psarc").exists());
        // "Verify files" in Steam brings the original back.
        fs::remove_file(psarc.join("sound.psarc.zone-identifier-test")).unwrap();
        let v = view(&db, 1, tmp.path(), tmp.path()).unwrap();
        assert!(v.mods.is_empty(), "{:?}", v.mods);
    }

    #[test]
    fn unknown_files_are_asked_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Game");
        touch(&dir.join("game.exe"));
        touch(&dir.join("engine.dll"));
        let db = library("Game", &dir);
        look(&db, 1, tmp.path(), tmp.path()).unwrap();
        for n in ["helper.dll", "extra.pak", "readme.txt"] {
            touch(&dir.join(n));
            mark_downloaded(&dir.join(n));
        }
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        let asked: Vec<&str> = l.unknown.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(asked, ["extra.pak", "helper.dll"], "no question for notes");
        let folder = l.unknown[0].folder.clone();
        answer(&db, 1, &folder, "extra.pak", true).unwrap();
        answer(&db, 1, &folder, "helper.dll", false).unwrap();
        assert!(answer(&db, 1, &folder, "../x", true).is_err());
        assert!(answer(&db, 1, &folder, "missing.dll", true).is_err());
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert!(l.unknown.is_empty());
        assert_eq!(l.active, 1);
        assert_eq!(sm::list_mods(&db, 1).unwrap()[0].name, "extra.pak");
    }

    #[test]
    fn removed_folders_stay_away_and_changes_are_seen() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("RDR2");
        touch(&dir.join("RDR2.exe"));
        touch(&dir.join("lml").join("Better Horses").join("install.xml"));
        let db = library("Red Dead Redemption 2", &dir);
        let s1 = signature(&db, 1, tmp.path(), tmp.path()).unwrap();
        let v = view(&db, 1, tmp.path(), tmp.path()).unwrap();
        assert_eq!(v.folders.len(), 1);
        assert_eq!(v.mods.len(), 1);
        assert!(!v.mods[0].is_new, "was there before the first look");
        assert_eq!(
            signature(&db, 1, tmp.path(), tmp.path()).unwrap(),
            s1,
            "nothing changed"
        );

        touch(&dir.join("lml").join("New Hats").join("install.xml"));
        assert_ne!(signature(&db, 1, tmp.path(), tmp.path()).unwrap(), s1);
        let v = view(&db, 1, tmp.path(), tmp.path()).unwrap();
        assert_eq!(v.new_mods, 1);
        assert!(v.mods.iter().any(|m| m.name == "New Hats" && m.is_new));

        sm::remove_folder(&db, v.folders[0].id).unwrap();
        let v = view(&db, 1, tmp.path(), tmp.path()).unwrap();
        assert!(v.folders.is_empty(), "removed by the user: stays away");
        assert_eq!(v.suggestions.len(), 1, "but can be taken again");
        let s = &v.suggestions[0];
        sm::add_folder(&db, 1, FolderKind::Mods, &s.path, None, Some(&s.label)).unwrap();
        let v = view(&db, 1, tmp.path(), tmp.path()).unwrap();
        assert_eq!(v.folders.len(), 1);
    }

    #[test]
    fn a_mods_folder_of_the_game_is_only_suggested() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Strategy");
        touch(&dir.join("game.exe"));
        touch(&dir.join("mods").join("base").join("data.bin"));
        let db = library("Strategy", &dir);
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert!(l.added.is_empty(), "{l:?}");
        assert_eq!(l.suggestions.len(), 1);
        let p = dir.join("mods").join("cool").join("mod.bin");
        touch(&p);
        mark_downloaded(&p);
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert_eq!(l.added.len(), 1);
    }

    #[test]
    fn unreal_games_with_a_project_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Palworld");
        let paks = dir.join("Pal").join("Content").join("Paks");
        touch(&paks.join("Pal-Windows.pak"));
        touch(
            &dir.join("Pal")
                .join("Binaries")
                .join("Win64")
                .join("Pal.exe"),
        );
        touch(&paks.join("~mods").join("NicerUI_P.pak"));
        let db = library("Palworld", &dir);
        let l = look(&db, 1, tmp.path(), tmp.path()).unwrap().unwrap();
        assert_eq!(l.active, 1, "{l:?}");
        assert!(l.suggestions.iter().any(|s| s.path.ends_with("~mods")));
    }
}
