//! Epic catalog cache: the Epic launcher keeps the catalog entries of the user's
//! library in `catcache.bin` (base64-encoded JSON). It holds the official
//! artwork (tall box art, wide key art, logo), descriptions and which add-ons /
//! DLCs belong to which game – all offline, no Epic account access needed.

use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CatalogItem {
    pub id: String,
    pub namespace: String,
    pub title: String,
    pub description: Option<String>,
    pub developer: Option<String>,
    /// Launcher app names (`AppName` in the install manifests).
    pub app_ids: Vec<String>,
    /// `(type, url)`, e.g. `("DieselGameBoxTall", "https://cdn1.epicgames.com/…")`.
    pub images: Vec<(String, String)>,
    /// Set for DLCs / add-ons: catalog id of the main game.
    pub main_game: Option<String>,
    pub is_addon: bool,
}

pub fn catcache_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    // Newer launchers keep a cache per user as well.
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        out.push(
            PathBuf::from(&la)
                .join("EpicGamesLauncher")
                .join("Saved")
                .join("Data")
                .join("Catalog")
                .join("catcache.bin"),
        );
    }
    if let Some(pd) = std::env::var_os("PROGRAMDATA") {
        out.push(
            PathBuf::from(pd)
                .join("Epic")
                .join("EpicGamesLauncher")
                .join("Data")
                .join("Catalog")
                .join("catcache.bin"),
        );
    }
    out
}

/// Minimal standard base64 decoder (whitespace is ignored).
pub fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        })
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for &c in input {
        if c == b'=' {
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        acc = (acc << 6) | val(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn parse_items(v: &Value) -> Vec<CatalogItem> {
    let Some(arr) = v.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|it| {
            let categories: Vec<String> = it
                .get("categories")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c.get("path").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let main_game = it
                .pointer("/mainGameItem/id")
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(CatalogItem {
                id: text(it, "id")?,
                namespace: text(it, "namespace").unwrap_or_default(),
                title: text(it, "title")?,
                description: text(it, "description"),
                developer: text(it, "developer"),
                app_ids: it
                    .get("releaseInfo")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|r| r.get("appId").and_then(Value::as_str))
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
                images: it
                    .get("keyImages")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|i| Some((text(i, "type")?, text(i, "url")?)))
                            .filter(|(_, u)| is_epic_image_url(u))
                            .collect()
                    })
                    .unwrap_or_default(),
                is_addon: main_game.is_some()
                    || categories
                        .iter()
                        .any(|c| c == "addons" || c == "dlc" || c.starts_with("addons/")),
                main_game,
            })
        })
        .collect()
}

pub fn read_catcache(path: &Path) -> Vec<CatalogItem> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    if bytes.len() > 200 * 1024 * 1024 {
        return Vec::new();
    }
    let json = if bytes.first() == Some(&b'[') {
        Some(bytes)
    } else {
        base64_decode(&bytes)
    };
    json.and_then(|j| serde_json::from_slice::<Value>(&j).ok())
        .map(|v| parse_items(&v))
        .unwrap_or_default()
}

/// All catalog items from every cache found on this PC.
pub fn load() -> Vec<CatalogItem> {
    load_with_report().0
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheReport {
    pub path: String,
    pub exists: bool,
    pub items: usize,
}

/// Items plus which cache files were found (for the diagnostics in the settings).
pub fn load_with_report() -> (Vec<CatalogItem>, Vec<CacheReport>) {
    let mut out: Vec<CatalogItem> = Vec::new();
    let mut report = Vec::new();
    for p in catcache_paths() {
        let items = read_catcache(&p);
        report.push(CacheReport {
            path: p.to_string_lossy().into_owned(),
            exists: p.is_file(),
            items: items.len(),
        });
        for it in items {
            if !out.iter().any(|o| o.id == it.id) {
                out.push(it);
            }
        }
    }
    (out, report)
}

pub fn is_epic_image_url(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|r| r.split('/').next())
        .map(|h| h.ends_with(".epicgames.com") || h.ends_with(".unrealengine.com"))
        .unwrap_or(false)
}

/// The main game entry for an installed app (by app name, then by exact title).
pub fn find_game<'a>(
    items: &'a [CatalogItem],
    app_name: &str,
    title: &str,
) -> Option<&'a CatalogItem> {
    items
        .iter()
        .filter(|i| !i.is_addon)
        .find(|i| i.app_ids.iter().any(|a| a.eq_ignore_ascii_case(app_name)))
        .or_else(|| {
            let t = crate::integrations::steam_web::normalize_title(title);
            items
                .iter()
                .filter(|i| !i.is_addon)
                .find(|i| crate::integrations::steam_web::normalize_title(&i.title) == t)
        })
}

/// DLCs / add-ons of a game that are in the user's catalog (= owned).
pub fn dlcs_of<'a>(items: &'a [CatalogItem], game: &CatalogItem) -> Vec<&'a CatalogItem> {
    items
        .iter()
        .filter(|i| i.is_addon && i.id != game.id)
        .filter(|i| match &i.main_game {
            Some(m) => *m == game.id,
            None => !game.namespace.is_empty() && i.namespace == game.namespace,
        })
        .collect()
}

/// Image URLs for an artwork kind, best first.
pub fn image_urls(item: &CatalogItem, kind: &str) -> Vec<String> {
    let order: &[&str] = match kind {
        "cover" => &[
            "DieselGameBoxTall",
            "OfferImageTall",
            "DieselStoreFrontTall",
            "CodeRedemption_340x440",
        ],
        "background" => &[
            "DieselGameBox",
            "OfferImageWide",
            "DieselStoreFrontWide",
            "featuredMedia",
        ],
        "banner" => &["OfferImageWide", "DieselGameBox", "DieselStoreFrontWide"],
        "logo" => &["DieselGameBoxLogo", "ProductLogo"],
        _ => &[],
    };
    order
        .iter()
        .flat_map(|t| {
            item.images
                .iter()
                .filter(move |(it, _)| it == t)
                .map(|(_, u)| u.clone())
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub fn sample() -> Value {
        json!([
            {"id": "g1", "namespace": "ns1", "title": "Hades", "developer": "Supergiant",
             "description": "Defy the god of the dead.",
             "categories": [{"path": "games"}, {"path": "applications"}],
             "releaseInfo": [{"appId": "Min", "platform": ["Windows"]}],
             "keyImages": [
                {"type": "DieselGameBoxTall", "url": "https://cdn1.epicgames.com/tall.jpg"},
                {"type": "DieselGameBox", "url": "https://cdn1.epicgames.com/wide.jpg"},
                {"type": "DieselGameBoxLogo", "url": "https://cdn1.epicgames.com/logo.png"},
                {"type": "Thumbnail", "url": "https://evil.example.com/x.jpg"}]},
            {"id": "d1", "namespace": "ns1", "title": "Hades Soundtrack",
             "categories": [{"path": "addons"}], "mainGameItem": {"id": "g1", "namespace": "ns1"}},
            {"id": "o1", "namespace": "ns2", "title": "Other Game", "categories": [{"path": "games"}]}
        ])
    }

    #[test]
    fn reads_base64_catalog_and_finds_games_and_dlcs() {
        let raw = serde_json::to_vec(&sample()).unwrap();
        // encode with a tiny encoder to test the decoder
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut enc = String::new();
        for c in raw.chunks(3) {
            let n = (c[0] as u32) << 16
                | (*c.get(1).unwrap_or(&0) as u32) << 8
                | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() {
                    enc.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    enc.push('=');
                }
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("catcache.bin");
        std::fs::write(&p, enc).unwrap();
        let items = read_catcache(&p);
        assert_eq!(items.len(), 3);
        let g = find_game(&items, "Min", "x").unwrap();
        assert_eq!(g.title, "Hades");
        assert_eq!(
            find_game(&items, "nope", "HADES").unwrap().id,
            "g1",
            "title fallback"
        );
        assert_eq!(dlcs_of(&items, g).len(), 1);
        assert_eq!(
            image_urls(g, "cover"),
            vec!["https://cdn1.epicgames.com/tall.jpg"]
        );
        assert_eq!(image_urls(g, "logo").len(), 1);
        assert!(g.images.iter().all(|(_, u)| !u.contains("evil")));
    }
}
