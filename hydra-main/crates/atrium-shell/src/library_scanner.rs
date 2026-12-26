//! Real installed game & app scanner (zero hardcoded demo games).
//!
//! Scans:
//! - Steam library manifests (`libraryfolders.vdf` + `appmanifest_*.acf`) with local + CDN art
//! - Heroic / Legendary Epic installs (`installed.json`)
//! - Atrium / Hydra local manifests (`~/.local/share/atrium/games.json`)
//! - System and user Flatpak apps (`flatpak list --app`), resolving PNG + SVG icons cleanly and
//!   classifying desktop utilities/IDEs so they never pollute the Home gaming hero.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::artwork;

/// True origin storefront / runtime source for monochrome badges and real launcher routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Steam,
    Epic,
    Flathub,
    OpenSource,
    Hydra,
}

impl SourceKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Flathub => "Flathub",
            Self::OpenSource => "Open Source",
            Self::Hydra => "Hydra",
        }
    }

    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Epic => "epic",
            Self::Flathub => "flathub",
            Self::OpenSource => "open-source",
            Self::Hydra => "hydra",
        }
    }
}

/// A real installed game or Flatpak application discovered on the host.
#[derive(Debug, Clone)]
pub struct InstalledItem {
    pub id: String,
    pub title: String,
    pub source: SourceKind,
    pub runtime: String,
    pub size_bytes: u64,
    pub size_label: String,
    pub playtime_label: String,
    pub genre_meta: String,
    pub synopsis: String,
    pub install_dir: Option<PathBuf>,
    pub steam_appid: Option<u32>,
    pub flatpak_id: Option<String>,
    pub exec_cmd: Option<Vec<String>>,
    pub cover_key: Option<String>,
    pub hero_key: Option<String>,
    pub screenshots: Vec<String>,
    pub favorite: bool,
    pub eac_protected: bool,
    pub is_desktop_utility: bool,
    pub steam_achievements: Option<(u32, u32)>,
}

impl InstalledItem {
    /// Returns `true` when this entry should render with Card Type B (tvOS icon tile).
    #[must_use]
    pub const fn is_app_card(&self) -> bool {
        matches!(self.source, SourceKind::Flathub)
    }
}

/// Allowlist of TV/media/gaming Flatpak keywords eligible for Home/media surfaces.
const TV_MEDIA_GAMING_ALLOWLIST: &[&str] = &[
    "jellyfin",
    "moonfin",
    "delfin",
    "kodi",
    "stremio",
    "retroarch",
    "spotify",
    "vesktop",
    "discord",
    "steam",
    "heroic",
    "lutris",
    "bottles",
    "prismlauncher",
    "moonlight",
    "chiaki",
    "plex",
];

fn is_tv_media_or_gaming_flatpak(app_id: &str) -> bool {
    let lower = app_id.to_ascii_lowercase();
    TV_MEDIA_GAMING_ALLOWLIST.iter().any(|k| lower.contains(k))
}

/// Scans all real installed games & apps on the current machine.
#[must_use]
pub fn scan_installed_library() -> Vec<InstalledItem> {
    let mut items = Vec::new();
    let home = std::env::var("HOME").ok().map(PathBuf::from);

    if let Some(h) = &home {
        items.extend(scan_steam_games(h));
        items.extend(scan_heroic_epic(h));
        items.extend(scan_atrium_manifest(
            &h.join(".local/share/atrium/games.json"),
        ));
    }
    items.extend(scan_atrium_manifest(Path::new(
        "/var/lib/atrium/games/manifest.json",
    )));
    items.extend(scan_flatpaks(home.as_deref()));

    // Deduplicate by lowercase id while preserving order.
    let mut seen = std::collections::HashSet::new();
    items.retain(|it| seen.insert(it.id.to_ascii_lowercase()));
    items
}

/// Fetches Steam CDN vertical `library_600x900_2x.jpg` and 16:9 `library_hero.jpg` / `header.jpg`
/// for any installed Steam game missing local artwork.
pub async fn prefetch_missing_steam_art(
    items: &[InstalledItem],
) -> Vec<(String, Option<String>, Option<String>)> {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(6))
        .build()
    else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for item in items {
        let Some(appid) = item.steam_appid else {
            continue;
        };
        let mut new_cover = None;
        let mut new_hero = None;

        if item.cover_key.is_none() {
            let key = format!("steam:cover:{appid}");
            let urls = [
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                ),
            ];
            for url in &urls {
                if let Some(k) = artwork::fetch_remote_image(&client, &key, url).await {
                    new_cover = Some(k);
                    break;
                }
            }
        }
        if item.hero_key.is_none() {
            let key = format!("steam:hero:{appid}");
            let urls = [
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                ),
            ];
            for url in &urls {
                if let Some(k) = artwork::fetch_remote_image(&client, &key, url).await {
                    new_hero = Some(k);
                    break;
                }
            }
        }
        if new_cover.is_some() || new_hero.is_some() {
            out.push((item.id.clone(), new_cover, new_hero));
        }
    }
    out
}

fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "Installed".to_string();
    }
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gib >= 1.0 {
        format!("{gib:.1} GB")
    } else {
        let mib = bytes as f64 / (1024.0 * 1024.0);
        format!("{mib:.0} MB")
    }
}

pub(crate) fn parse_vdf_kv(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&needle) {
            let parts: Vec<&str> = rest.split('"').collect();
            if parts.len() >= 2 {
                return Some(parts[1].to_string());
            }
        }
    }
    None
}

pub(crate) fn is_steam_runtime_or_tool(name: &str, appid: u32) -> bool {
    let lower = name.to_ascii_lowercase();
    appid == 228980
        || lower.contains("steamworks common redistributables")
        || lower.starts_with("proton ")
        || lower.starts_with("proton-")
        || lower.contains("steam linux runtime")
        || lower.contains("steamvr")
        || lower.contains("shader")
}

/// Reads local Steam achievement stats only if verified counts can be parsed.
/// NEVER fabricates placeholder denominators like `0 / 100`.
#[must_use]
pub fn read_local_steam_achievement_stats(appid: u32) -> Option<(u32, u32)> {
    let home = std::env::var("HOME").ok()?;
    let stats_dir = PathBuf::from(home).join(".local/share/Steam/appcache/stats");
    let schema = stats_dir.join(format!("UserGameStatsSchema_{appid}.bin"));
    if !schema.is_file() {
        return None;
    }
    // Steam stores UserGameStats in Valve binary VDF. Until a full binary VDF parser decodes
    // verified unlocked/total counts, return `None` rather than showing a fabricated ratio.
    let _ = fs::metadata(&schema).ok()?;
    None
}

/// Background sync helper for the Trophies modal `"Sync Steam"` button.
#[must_use]
pub fn sync_steam_achievements(appids: &[u32]) -> Vec<(u32, Option<(u32, u32)>)> {
    appids
        .iter()
        .copied()
        .map(|appid| (appid, read_local_steam_achievement_stats(appid)))
        .collect()
}

pub(crate) fn steam_library_dirs(home: &Path) -> Vec<PathBuf> {
    let mut roots = vec![
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    let mut steamapps = Vec::new();
    for root in roots.drain(..) {
        let vdf = root.join("steamapps/libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf) {
            for line in content.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                    let parts: Vec<&str> = rest.split('"').collect();
                    if parts.len() >= 2 {
                        let p = PathBuf::from(parts[1]).join("steamapps");
                        if p.is_dir() && !steamapps.contains(&p) {
                            steamapps.push(p);
                        }
                    }
                }
            }
        }
        let default_apps = root.join("steamapps");
        if default_apps.is_dir() && !steamapps.contains(&default_apps) {
            steamapps.push(default_apps);
        }
    }
    steamapps
}

fn find_steam_art(steam_root: &Path, appid: u32, candidates: &[&str]) -> Option<PathBuf> {
    let base = steam_root.join("appcache/librarycache");
    let direct = base.join(appid.to_string());
    if direct.is_dir() {
        for name in candidates {
            let p = direct.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
        if let Ok(entries) = fs::read_dir(&direct) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    for name in candidates {
                        let p = entry.path().join(name);
                        if p.is_file() {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    for name in candidates {
        let p = base.join(format!("{appid}_{name}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn scan_steam_games(home: &Path) -> Vec<InstalledItem> {
    let mut out = Vec::new();
    let app_dirs = steam_library_dirs(home);
    let art_roots = [
        home.join(".local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];

    for apps_dir in app_dirs {
        let Ok(entries) = fs::read_dir(&apps_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Some(appid) = parse_vdf_kv(&raw, "appid").and_then(|v| v.parse::<u32>().ok())
            else {
                continue;
            };
            let Some(name) = parse_vdf_kv(&raw, "name") else {
                continue;
            };
            if is_steam_runtime_or_tool(&name, appid) {
                continue;
            }
            let size_bytes = parse_vdf_kv(&raw, "SizeOnDisk")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let install_dir =
                parse_vdf_kv(&raw, "installdir").map(|d| apps_dir.join("common").join(d));

            let mut cover_key = None;
            let mut hero_key = None;
            for root in &art_roots {
                if cover_key.is_none()
                    && let Some(p) = find_steam_art(
                        root,
                        appid,
                        &[
                            "library_600x900_2x.jpg",
                            "library_600x900.jpg",
                            "library_capsule.jpg",
                        ],
                    )
                {
                    let key = format!("steam:cover:{appid}");
                    cover_key = artwork::load_local_image(&key, &p);
                }
                if hero_key.is_none()
                    && let Some(p) =
                        find_steam_art(root, appid, &["library_hero.jpg", "header.jpg"])
                {
                    let key = format!("steam:hero:{appid}");
                    hero_key = artwork::load_local_image(&key, &p);
                }
            }

            out.push(InstalledItem {
                id: format!("steam:{appid}"),
                title: name,
                source: SourceKind::Steam,
                runtime: "Proton".to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Installed".to_string(),
                genre_meta: "Game".to_string(),
                synopsis: String::new(),
                install_dir,
                steam_appid: Some(appid),
                flatpak_id: None,
                exec_cmd: Some(vec![
                    "steam".into(),
                    "-gamepadui".into(),
                    "-tenfoot".into(),
                    format!("steam://rungameid/{appid}"),
                ]),
                cover_key,
                hero_key,
                screenshots: Vec::new(),
                favorite: false,
                eac_protected: false,
                is_desktop_utility: false,
                steam_achievements: read_local_steam_achievement_stats(appid),
            });
        }
    }
    out
}

fn scan_heroic_epic(home: &Path) -> Vec<InstalledItem> {
    let paths = [
        home.join(".config/heroic/legendaryConfig/legendary/installed.json"),
        home.join(".config/legendary/installed.json"),
    ];
    let mut out = Vec::new();
    for path in paths {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let Some(map) = val.as_object() else {
            continue;
        };
        for (app_name, entry) in map {
            let title = entry["title"].as_str().unwrap_or(app_name).to_string();
            let size_bytes = entry["install_size"].as_u64().unwrap_or(0);
            let install_dir = entry["install_path"].as_str().map(PathBuf::from);
            out.push(InstalledItem {
                id: format!("epic:{app_name}"),
                title,
                source: SourceKind::Epic,
                runtime: "Legendary".to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Installed".to_string(),
                genre_meta: "Game".to_string(),
                synopsis: format!("Installed from Epic Games ({app_name})."),
                install_dir,
                steam_appid: None,
                flatpak_id: None,
                exec_cmd: Some(vec!["heroic".into(), format!("heroic://launch/{app_name}")]),
                cover_key: None,
                hero_key: None,
                screenshots: Vec::new(),
                favorite: false,
                eac_protected: false,
                is_desktop_utility: false,
                steam_achievements: None,
            });
        }
    }
    out
}

fn scan_atrium_manifest(path: &Path) -> Vec<InstalledItem> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
        return Vec::new();
    };
    arr.into_iter()
        .filter_map(|v| {
            let title = v["title"].as_str()?.to_string();
            let id = v["id"]
                .as_str()
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("hydra:{title}"));
            let exec_cmd = v["exec"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect::<Vec<_>>()
                })
                .filter(|a| !a.is_empty());
            let size_bytes = v["size_bytes"].as_u64().unwrap_or(0);
            Some(InstalledItem {
                id,
                title,
                source: SourceKind::Hydra,
                runtime: v["runtime"].as_str().unwrap_or("Native").to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Installed".to_string(),
                genre_meta: "Game".to_string(),
                synopsis: v["description"]
                    .as_str()
                    .unwrap_or("Installed via Atrium / Hydra.")
                    .to_string(),
                install_dir: v["install_dir"].as_str().map(PathBuf::from),
                steam_appid: None,
                flatpak_id: None,
                exec_cmd,
                cover_key: None,
                hero_key: None,
                screenshots: Vec::new(),
                favorite: false,
                eac_protected: v["eac"].as_bool().unwrap_or(false),
                is_desktop_utility: false,
                steam_achievements: None,
            })
        })
        .collect()
}

fn find_flatpak_icon(app_id: &str, home: Option<&Path>) -> Option<PathBuf> {
    let mut roots = vec![PathBuf::from(
        "/var/lib/flatpak/exports/share/icons/hicolor",
    )];
    if let Some(h) = home {
        roots.push(h.join(".local/share/flatpak/exports/share/icons/hicolor"));
    }
    roots.push(PathBuf::from("/usr/share/icons/hicolor"));

    let rel_candidates = [
        format!("512x512/apps/{app_id}.png"),
        format!("256x256/apps/{app_id}.png"),
        format!("128x128/apps/{app_id}.png"),
        format!("scalable/apps/{app_id}.svg"),
        format!("64x64/apps/{app_id}.png"),
    ];
    for root in roots {
        for rel in &rel_candidates {
            let p = root.join(rel);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn scan_flatpaks(home: Option<&Path>) -> Vec<InstalledItem> {
    let Ok(out) = Command::new("flatpak")
        .args(["list", "--app", "--columns=application,name"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut items = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        let Some(app_id) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let name = parts
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(app_id);
        let cover_key = find_flatpak_icon(app_id, home).and_then(|p| {
            let key = format!("flatpak:icon:{app_id}");
            artwork::load_local_image(&key, &p)
        });
        let is_utility = !is_tv_media_or_gaming_flatpak(app_id);
        items.push(InstalledItem {
            id: format!("flatpak:{app_id}"),
            title: name.to_string(),
            source: SourceKind::Flathub,
            runtime: if is_utility {
                "Desktop".to_string()
            } else {
                "Media".to_string()
            },
            size_bytes: 0,
            size_label: "Installed".to_string(),
            playtime_label: "App".to_string(),
            genre_meta: if is_utility {
                "Utility".to_string()
            } else {
                "Media".to_string()
            },
            synopsis: format!("Installed application ({app_id})."),
            install_dir: None,
            steam_appid: None,
            flatpak_id: Some(app_id.to_string()),
            exec_cmd: Some(vec!["flatpak".into(), "run".into(), app_id.to_string()]),
            cover_key: cover_key.clone(),
            hero_key: cover_key,
            screenshots: Vec::new(),
            favorite: false,
            eac_protected: false,
            is_desktop_utility: is_utility,
            steam_achievements: None,
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_acf_and_filters_runtimes() {
        let acf = r#"
"AppState"
{
    "appid" "736590"
    "name" "Operation: Harsh Doorstop"
    "installdir" "Harsh Doorstop"
    "SizeOnDisk" "61284686421"
}
"#;
        assert_eq!(parse_vdf_kv(acf, "appid").as_deref(), Some("736590"));
        assert_eq!(
            parse_vdf_kv(acf, "name").as_deref(),
            Some("Operation: Harsh Doorstop")
        );
        assert_eq!(
            parse_vdf_kv(acf, "SizeOnDisk").as_deref(),
            Some("61284686421")
        );
        assert!(is_steam_runtime_or_tool("Proton Experimental", 1493710));
        assert!(is_steam_runtime_or_tool(
            "Steamworks Common Redistributables",
            228980
        ));
        assert!(!is_steam_runtime_or_tool(
            "Operation: Harsh Doorstop",
            736590
        ));
    }

    #[test]
    fn classifies_desktop_utilities_out_of_home_hero() {
        assert!(!is_tv_media_or_gaming_flatpak("com.visualstudio.code"));
        assert!(!is_tv_media_or_gaming_flatpak("org.videolan.VLC"));
        assert!(is_tv_media_or_gaming_flatpak("cafe.avery.Delfin"));
        assert!(is_tv_media_or_gaming_flatpak("com.spotify.Client"));
        assert!(is_tv_media_or_gaming_flatpak("io.moonfin.Moonfin"));
    }
}
