//! Real installed game & app scanner (zero hardcoded demo games).
//!
//! Scans:
//! - Steam library manifests (`libraryfolders.vdf` + `appmanifest_*.acf`) and local artwork
//! - Heroic / Legendary Epic installs (`installed.json`)
//! - Atrium / Hydra local manifests (`~/.local/share/atrium/games.json`)
//! - System and user Flatpak apps (`flatpak list --app --columns=application,name`)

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
    pub favorite: bool,
    pub eac_protected: bool,
}

/// Scans all real installed games & apps on the current machine.
#[must_use]
pub fn scan_installed_library() -> Vec<InstalledItem> {
    let mut items = Vec::new();
    let home = std::env::var("HOME").ok().map(PathBuf::from);

    if let Some(h) = &home {
        items.extend(scan_steam_games(h));
        items.extend(scan_heroic_epic(h));
        items.extend(scan_atrium_manifest(&h.join(".local/share/atrium/games.json")));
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

fn parse_vdf_kv(raw: &str, key: &str) -> Option<String> {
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

fn is_steam_runtime_or_tool(name: &str, appid: u32) -> bool {
    let lower = name.to_ascii_lowercase();
    appid == 228980
        || lower.contains("steamworks common redistributables")
        || lower.starts_with("proton ")
        || lower.starts_with("proton-")
        || lower.contains("steam linux runtime")
        || lower.contains("steamvr")
}

fn steam_library_dirs(home: &Path) -> Vec<PathBuf> {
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
        // Steam's newer layout places hashed subdirectories under `<appid>/`.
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
    // Legacy flat layout: `<appid>_library_600x900.jpg`, `<appid>_header.jpg`, etc.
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
                            "library_600x900.jpg",
                            "library_capsule.jpg",
                            "header.jpg",
                            "library_hero.jpg",
                        ],
                    )
                {
                    let key = format!("steam:cover:{appid}");
                    cover_key = artwork::load_local_image(&key, &p);
                }
                if hero_key.is_none()
                    && let Some(p) = find_steam_art(
                        root,
                        appid,
                        &["library_hero.jpg", "header.jpg", "library_600x900.jpg"],
                    )
                {
                    let key = format!("steam:hero:{appid}");
                    hero_key = artwork::load_local_image(&key, &p);
                }
            }
            if hero_key.is_none() {
                hero_key.clone_from(&cover_key);
            }

            out.push(InstalledItem {
                id: format!("steam:{appid}"),
                title: name.clone(),
                source: SourceKind::Steam,
                runtime: "Proton / Steam".to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Steam Library".to_string(),
                genre_meta: "Installed Game".to_string(),
                synopsis: format!("Installed via Steam at app ID {appid}. Ready to launch."),
                install_dir,
                steam_appid: Some(appid),
                flatpak_id: None,
                exec_cmd: Some(vec!["steam".into(), format!("steam://rungameid/{appid}")]),
                cover_key,
                hero_key,
                favorite: false,
                eac_protected: false,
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
                runtime: "Proton / Legendary".to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Epic Library".to_string(),
                genre_meta: "Installed Game".to_string(),
                synopsis: format!("Installed from Epic Games ({app_name})."),
                install_dir,
                steam_appid: None,
                flatpak_id: None,
                exec_cmd: Some(vec!["heroic".into(), format!("heroic://launch/{app_name}")]),
                cover_key: None,
                hero_key: None,
                favorite: false,
                eac_protected: false,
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
                title: title.clone(),
                source: SourceKind::Hydra,
                runtime: v["runtime"]
                    .as_str()
                    .unwrap_or("Native / Proton")
                    .to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Hydra Library".to_string(),
                genre_meta: "Installed Game".to_string(),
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
                favorite: false,
                eac_protected: v["eac"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

fn find_flatpak_icon(app_id: &str, home: Option<&Path>) -> Option<PathBuf> {
    let mut roots = vec![PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor")];
    if let Some(h) = home {
        roots.push(h.join(".local/share/flatpak/exports/share/icons/hicolor"));
    }
    for root in roots {
        for size in ["512x512", "256x256", "128x128", "64x64"] {
            let png = root.join(size).join("apps").join(format!("{app_id}.png"));
            if png.is_file() {
                return Some(png);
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
        items.push(InstalledItem {
            id: format!("flatpak:{app_id}"),
            title: name.to_string(),
            source: SourceKind::Flathub,
            runtime: "Flatpak".to_string(),
            size_bytes: 0,
            size_label: "Flatpak App".to_string(),
            playtime_label: "Installed App".to_string(),
            genre_meta: "Flatpak Application".to_string(),
            synopsis: format!("Installed Flatpak application ({app_id})."),
            install_dir: None,
            steam_appid: None,
            flatpak_id: Some(app_id.to_string()),
            exec_cmd: Some(vec!["flatpak".into(), "run".into(), app_id.to_string()]),
            cover_key: cover_key.clone(),
            hero_key: cover_key,
            favorite: false,
            eac_protected: false,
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
        assert!(!is_steam_runtime_or_tool("Operation: Harsh Doorstop", 736590));
    }
}
