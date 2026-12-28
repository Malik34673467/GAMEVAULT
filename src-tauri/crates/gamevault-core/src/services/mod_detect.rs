//! Mod detection: looks into a game's install folder (and a few known user
//! folders) for mod loaders and mod folders, and suggests them for the Mods page.
//! Read-only – nothing is changed until the user takes a suggestion.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::CoreResult;
use crate::services::saves_mods::{matches_pattern, DISABLED_DIR};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModSuggestion {
    pub path: String,
    /// Name list for folders that also hold game files (e.g. the main game folder).
    pub pattern: Option<String>,
    /// Detected loader / mod type, e.g. "Lenny's Mod Loader".
    pub label: String,
    /// Number of mods found there right now.
    pub mods: usize,
    /// Mod names (first few) – so the user sees what was found.
    pub examples: Vec<String>,
    pub already_added: bool,
    /// Surely a place for mods (taken over without asking).
    #[serde(skip)]
    pub certain: bool,
}

/// Label of plain `mods` folders – some games ship one with their own files.
pub const GENERIC_LABEL: &str = "Mods-Ordner";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameModSuggestions {
    pub game_id: i64,
    pub title: String,
    pub install_dir: String,
    /// Folders taken over just now.
    pub added: usize,
    pub suggestions: Vec<ModSuggestion>,
}

/// Folders inside the install folder that hold mods, with what they mean.
const FOLDER_RULES: &[(&str, &str)] = &[
    ("lml", "Lenny's Mod Loader"),
    ("scripts", "Script Hook / .NET-Skripte"),
    ("mods", "Mods-Ordner"),
    ("Mods", "Mods-Ordner"),
    ("BepInEx/plugins", "BepInEx"),
    ("MelonLoader/Mods", "MelonLoader"),
    ("Mods/MelonLoader", "MelonLoader"),
    ("archive/pc/mod", "Cyberpunk: Archive-Mods"),
    (
        "bin/x64/plugins/cyber_engine_tweaks/mods",
        "Cyber Engine Tweaks",
    ),
    ("r6/scripts", "redscript"),
    ("r6/tweaks", "TweakXL"),
    ("red4ext/plugins", "RED4ext"),
    ("Data/SKSE/Plugins", "SKSE"),
    ("Data/F4SE/Plugins", "F4SE"),
    ("bin/x64/plugins", "Cyberpunk: Plugins (CET, ASI)"),
    ("r6/input", "Cyberpunk: Input Loader"),
    ("ue4ss/Mods", "UE4SS"),
    ("Binaries/Win64/ue4ss/Mods", "UE4SS"),
    ("Binaries/Win64/Mods", "UE4SS"),
    ("Content/Paks/~mods", "Unreal-Paks (~mods)"),
    ("Content/Paks/LogicMods", "Unreal-Logic-Mods"),
    ("nativePC", "Monster Hunter: nativePC"),
    ("reframework/autorun", "REFramework: Skripte"),
    ("reframework/plugins", "REFramework: Plugins"),
    ("Game/mods", "Elden Mod Loader"),
    ("QMods", "QModManager"),
    ("bin/NativeMods", "Native Mods"),
];

/// Unreal games keep these inside a project folder (`Pal\Content\Paks\~mods`).
const UNREAL_RULES: &[(&str, &str)] = &[
    ("Content/Paks/~mods", "Unreal-Paks (~mods)"),
    ("Content/Paks/LogicMods", "Unreal-Logic-Mods"),
    ("Binaries/Win64/ue4ss/Mods", "UE4SS"),
    ("Binaries/Win64/Mods", "UE4SS"),
];

/// Loose mod files in the main folder: (file pattern, what it is).
const LOOSE_RULES: &[(&str, &str)] = &[
    ("*.asi", "ASI-Plugins"),
    ("ScriptHookV.dll", "Script Hook V"),
    ("ScriptHookVDotNet*", "Script Hook V .NET"),
    ("ScriptHookRDR2.dll", "Script Hook RDR2"),
    ("dinput8.dll", "ASI Loader"),
    ("vfs.asi", "Lenny's Mod Loader"),
    ("ReShade.ini", "ReShade"),
    ("reshade-shaders", "ReShade"),
    ("enbseries", "ENB"),
    ("enbseries.ini", "ENB"),
    ("OpenIV.asi", "OpenIV"),
    ("winmm.dll", "Mod-Loader (winmm)"),
    ("menyooStuff", "Menyoo"),
    ("reshade-presets", "ReShade"),
    ("ReShade.log", "ReShade"),
    ("ReShadePreset.ini", "ReShade"),
    ("skse64_*", "SKSE"),
    ("f4se_*", "F4SE"),
    ("sfse_*", "SFSE"),
    ("RAGEPluginHook.exe", "RAGE Plugin Hook"),
    ("modengine2_launcher.exe", "Mod Engine 2"),
];

/// DLL names that are only mods when a matching loader/config is next to them.
fn conditional_dlls(present: &HashSet<String>) -> Vec<&'static str> {
    let mut out = Vec::new();
    if present.iter().any(|n| n.starts_with("reshade")) {
        out.extend(["dxgi.dll", "d3d11.dll", "d3d9.dll", "opengl32.dll"]);
    }
    if present
        .iter()
        .any(|n| n.starts_with("enbseries") || n == "enblocal.ini")
    {
        out.extend([
            "d3d11.dll",
            "d3d9.dll",
            "enblocal.ini",
            "d3dcompiler_46e.dll",
        ]);
    }
    out
}

pub(crate) fn names_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n != DISABLED_DIR && !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default()
}

fn suggestion(path: PathBuf, pattern: Option<String>, label: &str) -> Option<ModSuggestion> {
    let mut names = names_in(&path);
    names.extend(
        names_in(&path.join(DISABLED_DIR))
            .into_iter()
            .map(|n| format!("{n} (aus)")),
    );
    if let Some(p) = &pattern {
        names.retain(|n| matches_pattern(p, n.trim_end_matches(" (aus)")));
    }
    if names.is_empty() {
        return None;
    }
    names.sort_by_key(|n| n.to_lowercase());
    Some(ModSuggestion {
        path: path.to_string_lossy().into_owned(),
        pattern,
        label: label.to_string(),
        mods: names.len(),
        examples: names.into_iter().take(5).collect(),
        already_added: false,
        certain: true,
    })
}

/// Joins `a/b/c` case-insensitively (Windows folders differ in case between games).
pub(crate) fn find_sub(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut cur = base.to_path_buf();
    for part in rel.split('/') {
        let exact = cur.join(part);
        if exact.is_dir() {
            cur = exact;
            continue;
        }
        let found = fs::read_dir(&cur).ok()?.flatten().find(|e| {
            e.file_name().to_string_lossy().eq_ignore_ascii_case(part) && e.path().is_dir()
        })?;
        cur = found.path();
    }
    Some(cur)
}

/// Script Hook or an ASI loader is installed (then `scripts` holds mods).
fn has_script_hook(install_dir: &Path) -> bool {
    names_in(install_dir).iter().any(|n| {
        let n = n.to_lowercase();
        n.ends_with(".asi") || n.starts_with("scripthook") || n == "dinput8.dll"
    })
}

/// Existing mod folders of a game: the known places, also inside an Unreal project folder.
fn rule_places(install_dir: &Path) -> Vec<(PathBuf, &'static str)> {
    let script_hook = has_script_hook(install_dir);
    let mut out: Vec<(PathBuf, &'static str)> = FOLDER_RULES
        .iter()
        // Some games keep their own scripts in "scripts" – only a mod folder with Script Hook.
        .filter(|(rel, _)| *rel != "scripts" || script_hook)
        .filter_map(|(rel, label)| Some((find_sub(install_dir, rel)?, *label)))
        .collect();
    let projects = fs::read_dir(install_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .take(120);
    for p in projects {
        for (rel, label) in UNREAL_RULES {
            if let Some(d) = find_sub(&p.path(), rel) {
                out.push((d, label));
            }
        }
    }
    let mut seen = HashSet::new();
    out.retain(|(d, _)| seen.insert(d.to_string_lossy().to_lowercase()));
    out
}

pub(crate) fn rule_dirs(install_dir: &Path) -> Vec<PathBuf> {
    rule_places(install_dir).into_iter().map(|p| p.0).collect()
}

/// Mod suggestions for one install folder (plus user folders like
/// `Documents\…\Mods` the caller passes in `extra`).
pub fn detect_in(install_dir: &Path, extra: &[(PathBuf, &str)]) -> Vec<ModSuggestion> {
    let mut out: Vec<ModSuggestion> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if install_dir.is_dir() {
        for (dir, label) in rule_places(install_dir) {
            seen.insert(dir.to_string_lossy().to_lowercase());
            if let Some(s) = suggestion(dir, None, label) {
                out.push(s);
            }
        }
        // Loose files in the main folder: build a name list from what is really there.
        let root_names: Vec<String> = names_in(install_dir)
            .into_iter()
            .chain(names_in(&install_dir.join(DISABLED_DIR)))
            .collect();
        let lower: HashSet<String> = root_names.iter().map(|n| n.to_lowercase()).collect();
        let mut patterns: Vec<String> = Vec::new();
        let mut labels: Vec<&str> = Vec::new();
        // An ASI plugin often brings a config file or folder with the same name.
        for n in &root_names {
            let lower = n.to_lowercase();
            if let Some(stem) = lower.strip_suffix(".asi") {
                if stem.len() >= 3 {
                    let orig = &n[..stem.len()];
                    for p in [
                        format!("{orig}.ini"),
                        format!("{orig}.json"),
                        format!("{orig}.log"),
                        orig.to_string(),
                    ] {
                        if root_names.iter().any(|x| x.eq_ignore_ascii_case(&p))
                            && !patterns.contains(&p)
                        {
                            patterns.push(p);
                        }
                    }
                }
            }
        }
        for (pat, label) in LOOSE_RULES {
            if root_names.iter().any(|n| matches_pattern(pat, n)) {
                patterns.push(pat.to_string());
                if !labels.contains(label) {
                    labels.push(label);
                }
            }
        }
        // An ASI loader only counts when ASI plugins or Script Hook are there too.
        let has_asi = lower
            .iter()
            .any(|n| n.ends_with(".asi") || n.starts_with("scripthook"));
        if !has_asi {
            patterns.retain(|p| p != "dinput8.dll" && p != "winmm.dll");
            labels.retain(|l| *l != "ASI Loader" && *l != "Mod-Loader (winmm)");
        }
        for dll in conditional_dlls(&lower) {
            if lower.contains(dll) && !patterns.iter().any(|p| p == dll) {
                patterns.push(dll.to_string());
            }
        }
        // Cyberpunk: loader DLLs of Cyber Engine Tweaks / RED4ext in bin\x64.
        if let Some(x64) = find_sub(install_dir, "bin/x64") {
            let has_loader = find_sub(&x64, "plugins/cyber_engine_tweaks").is_some()
                || find_sub(install_dir, "red4ext").is_some();
            if has_loader && seen.insert(x64.to_string_lossy().to_lowercase()) {
                if let Some(s) = suggestion(
                    x64,
                    Some("version.dll;winmm.dll;*.asi;global.ini".into()),
                    "Cyberpunk: Loader (CET, RED4ext)",
                ) {
                    out.push(s);
                }
            }
        }
        if !patterns.is_empty() {
            let label = labels.join(", ");
            if let Some(s) = suggestion(install_dir.to_path_buf(), Some(patterns.join(";")), &label)
            {
                out.push(s);
            }
        }
    }
    for (dir, label) in extra {
        if dir.is_dir() && seen.insert(dir.to_string_lossy().to_lowercase()) {
            if let Some(s) = suggestion(dir.clone(), None, label) {
                out.push(s);
            }
        }
    }
    out
}

/// Known mod folders outside the install folder, by game title.
pub fn user_mod_dirs(
    title: &str,
    documents: &Path,
    local_app_data: &Path,
) -> Vec<(PathBuf, &'static str)> {
    let t = crate::integrations::steam_web::normalize_title(title);
    let mut out = Vec::new();
    if t.contains("baldur s gate 3") {
        out.push((
            local_app_data
                .join("Larian Studios")
                .join("Baldur's Gate 3")
                .join("Mods"),
            "BG3-Mods",
        ));
    }
    if t.contains("sims 4") {
        for name in ["The Sims 4", "Die Sims 4"] {
            out.push((
                documents.join("Electronic Arts").join(name).join("Mods"),
                "Sims-4-Mods & CC",
            ));
        }
    }
    if t.contains("stardew valley") {
        // SMAPI uses the install folder; nothing extra.
    }
    if t.contains("euro truck simulator 2") {
        out.push((
            documents.join("Euro Truck Simulator 2").join("mod"),
            "ETS2-Mods",
        ));
    }
    if t.contains("american truck simulator") {
        out.push((
            documents.join("American Truck Simulator").join("mod"),
            "ATS-Mods",
        ));
    }
    if t.contains("cities skylines") {
        out.push((
            local_app_data
                .join("Colossal Order")
                .join("Cities_Skylines")
                .join("Addons")
                .join("Mods"),
            "Cities-Mods",
        ));
    }
    out
}

/// Installed games and their install folders (manual games use their exe folder).
pub(crate) fn installed_games(
    db: &Database,
    game_id: Option<i64>,
) -> CoreResult<Vec<(i64, String, String)>> {
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title,
           COALESCE(NULLIF(i.install_path, ''), i.executable_path)
         FROM games g JOIN installations i ON i.game_id = g.id
         WHERE i.is_installed = 1 AND (?1 IS NULL OR g.id = ?1)
           AND COALESCE(NULLIF(i.install_path, ''), i.executable_path) IS NOT NULL
         ORDER BY g.sort_title",
    )?;
    let rows = stmt.query_map(params![game_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let mut out: Vec<(i64, String, String)> = rows.collect::<Result<_, _>>()?;
    for g in &mut out {
        let p = Path::new(&g.2);
        if p.is_file() {
            if let Some(parent) = p.parent() {
                g.2 = parent.to_string_lossy().into_owned();
            }
        }
    }
    Ok(out)
}

/// Looks at one game or all installed games. Certain places are taken over right away;
/// the result also names those the user removed before (not `already_added`).
pub fn detect(
    db: &Database,
    game_id: Option<i64>,
    documents: &Path,
    local_app_data: &Path,
) -> CoreResult<Vec<GameModSuggestions>> {
    let mut out = Vec::new();
    for (id, _, _) in installed_games(db, game_id)? {
        let Some(l) = crate::services::mod_watch::look(db, id, documents, local_app_data)? else {
            continue;
        };
        if l.suggestions.is_empty() {
            continue;
        }
        out.push(GameModSuggestions {
            game_id: id,
            title: l.title,
            install_dir: l.install_dir,
            added: l.added.len(),
            suggestions: l.suggestions,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::saves_mods::{self as sm, FolderKind};

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    #[test]
    fn detects_rdr2_gta_and_cyberpunk_layouts() {
        let tmp = tempfile::tempdir().unwrap();
        let rdr = tmp.path().join("Red Dead Redemption 2");
        touch(&rdr.join("RDR2.exe"));
        touch(&rdr.join("dinput8.dll"));
        touch(&rdr.join("ScriptHookRDR2.dll"));
        touch(&rdr.join("vfs.asi"));
        touch(&rdr.join("BountiesExpansion.asi"));
        touch(&rdr.join("BountiesExpansion.ini"));
        touch(&rdr.join("lml").join("Better Horses").join("install.xml"));
        let s = detect_in(&rdr, &[]);
        let lml = s
            .iter()
            .find(|x| x.label == "Lenny's Mod Loader" && x.pattern.is_none())
            .unwrap();
        assert_eq!(lml.mods, 1);
        let root = s.iter().find(|x| x.pattern.is_some()).unwrap();
        let pat = root.pattern.as_deref().unwrap();
        assert!(matches_pattern(pat, "dinput8.dll") && matches_pattern(pat, "vfs.asi"));
        assert!(
            !matches_pattern(pat, "RDR2.exe"),
            "game files are never mods"
        );
        assert!(
            matches_pattern(pat, "BountiesExpansion.ini"),
            "config of an ASI mod"
        );
        assert_eq!(root.mods, 5);

        // dinput8.dll alone (no ASI, no Script Hook) is not a mod
        let plain = tmp.path().join("Plain");
        touch(&plain.join("dinput8.dll"));
        touch(&plain.join("game.exe"));
        assert!(detect_in(&plain, &[]).is_empty());

        let cp = tmp.path().join("Cyberpunk 2077");
        touch(
            &cp.join("archive")
                .join("pc")
                .join("mod")
                .join("nicer_cars.archive"),
        );
        touch(
            &cp.join("bin")
                .join("x64")
                .join("plugins")
                .join("cyber_engine_tweaks")
                .join("mods")
                .join("Teleport")
                .join("init.lua"),
        );
        touch(
            &cp.join("archive")
                .join("pc")
                .join("content")
                .join("basegame_1.archive"),
        );
        touch(&cp.join("bin").join("x64").join("version.dll"));
        touch(&cp.join("bin").join("x64").join("Cyberpunk2077.exe"));
        let s = detect_in(&cp, &[]);
        let labels: Vec<&str> = s.iter().map(|x| x.label.as_str()).collect();
        assert!(labels.contains(&"Cyberpunk: Archive-Mods"));
        let loader = s
            .iter()
            .find(|x| x.label.starts_with("Cyberpunk: Loader"))
            .unwrap();
        assert_eq!(loader.mods, 1, "only version.dll, not the game exe");
        assert!(labels.contains(&"Cyber Engine Tweaks"));
        assert!(
            s.iter().all(|x| !x.path.contains("content")),
            "game archives are not mods"
        );

        // ReShade: dxgi.dll only counts next to ReShade files
        let rs = tmp.path().join("Shaded");
        touch(&rs.join("dxgi.dll"));
        touch(&rs.join("ReShade.ini"));
        let s = detect_in(&rs, &[]);
        assert!(matches_pattern(
            s[0].pattern.as_deref().unwrap(),
            "dxgi.dll"
        ));
    }

    #[test]
    fn suggestions_for_the_library_and_pattern_folders_protect_game_files() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let gta = tmp.path().join("GTAV");
        touch(&gta.join("GTA5.exe"));
        touch(&gta.join("ScriptHookV.dll"));
        touch(&gta.join("NativeTrainer.asi"));
        touch(&gta.join("dinput8.dll"));
        touch(&gta.join("scripts").join("SimpleTrainer.dll"));
        {
            let c = db.conn().unwrap();
            c.execute("INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'GTA V', 'gta v', 'manual')", []).unwrap();
            c.execute(
                "INSERT INTO installations(game_id, install_path, is_installed) VALUES (1, ?1, 1)",
                [gta.to_string_lossy()],
            )
            .unwrap();
        }
        let found = detect(&db, None, tmp.path(), tmp.path()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].suggestions.len(), 2);
        assert_eq!(found[0].added, 2, "both are taken over by themselves");
        let root = found[0]
            .suggestions
            .iter()
            .find(|s| s.pattern.is_some())
            .unwrap()
            .clone();

        let f = sm::add_folder(
            &db,
            1,
            FolderKind::Mods,
            &root.path,
            root.pattern.as_deref(),
            Some(&root.label),
        )
        .unwrap();
        let mods: Vec<_> = sm::list_mods(&db, 1)
            .unwrap()
            .into_iter()
            .filter(|m| m.folder_id == f.id)
            .collect();
        assert_eq!(mods.len(), 3, "{mods:?}");
        assert!(mods.iter().all(|m| m.name != "GTA5.exe"));
        assert!(
            sm::set_mod_enabled(&db, 1, f.id, "GTA5.exe", false).is_err(),
            "game files stay untouched"
        );
        sm::set_mod_enabled(&db, 1, f.id, "NativeTrainer.asi", false).unwrap();
        assert!(gta.join(DISABLED_DIR).join("NativeTrainer.asi").is_file());
        let again = detect(&db, Some(1), tmp.path(), tmp.path()).unwrap();
        let r = again[0]
            .suggestions
            .iter()
            .find(|s| s.pattern.is_some())
            .unwrap();
        assert!(r.already_added);
        assert_eq!(r.mods, 3, "disabled mods still count");
    }

    #[test]
    fn glob_matching() {
        assert!(matches_pattern("*.asi;dinput8.dll", "Trainer.ASI"));
        assert!(matches_pattern(
            "ScriptHookVDotNet*",
            "ScriptHookVDotNet3.dll"
        ));
        assert!(!matches_pattern("*.asi", "asi.txt"));
        assert!(matches_pattern("a*b*c", "axxbyyc"));
    }
}
