//! Real installed game & app scanner (zero hardcoded demo games).
//!
//! Scans:
//! - Steam library manifests (`libraryfolders.vdf` + `appmanifest_*.acf`) with local + CDN art
//! - Native Legendary Epic installs (`~/.config/atrium/legendary/installed.json`)
//! - Imported Drive Scanner & Steam Web API owned entries from `atrium.db`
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
    pub epic_app_name: Option<String>,
    pub executable_path: Option<PathBuf>,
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
        items.extend(scan_legendary_epic(h));
        items.extend(scan_atrium_manifest(
            &h.join(".local/share/atrium/games.json"),
        ));
    }
    items.extend(scan_db_imported_games());
    items.extend(scan_db_roms_and_recomps());
    items.extend(scan_atrium_manifest(Path::new(
        "/var/lib/atrium/games/manifest.json",
    )));
    items.extend(scan_flatpaks(home.as_deref()));

    // Deduplicate by lowercase id while preserving order.
    let mut seen = std::collections::HashSet::new();
    items.retain(|it| seen.insert(it.id.to_ascii_lowercase()));
    items
}

/// Fetches Hydra Launcher assets (`coverImageUrl`, `libraryHeroImageUrl`) with Steam CDN
/// `library_600x900_2x.jpg` / `library_hero_2x.jpg` / `library_hero.jpg` / `capsule_616x353.jpg`
/// fallbacks for any installed Steam game missing local artwork.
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

        // Query Hydra's curated asset API first for matching Hydra Launcher quality.
        let mut hydra_cover: Option<String> = None;
        let mut hydra_hero: Option<String> = None;
        if item.cover_key.is_none() || item.hero_key.is_none() {
            let api_url =
                format!("https://hydra-api-us-east-1.losbroxas.org/games/steam/{appid}/assets");
            if let Ok(resp) = client.get(&api_url).send().await
                && resp.status().is_success()
                && let Ok(val) = resp.json::<serde_json::Value>().await
            {
                hydra_cover = val["coverImageUrl"].as_str().map(ToString::to_string);
                hydra_hero = val["libraryHeroImageUrl"].as_str().map(ToString::to_string);
            }
        }

        if item.cover_key.is_none() {
            let key = format!("steam:cover:{appid}");
            let mut urls = Vec::new();
            if let Some(hc) = hydra_cover {
                urls.push(hc);
            }
            urls.extend([
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/capsule_616x353.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                ),
            ]);
            for url in &urls {
                if let Some(k) = artwork::fetch_remote_image(&client, &key, url).await {
                    new_cover = Some(k);
                    break;
                }
            }
        }
        if item.hero_key.is_none() {
            let key = format!("steam:hero:{appid}");
            let mut urls = Vec::new();
            if let Some(hh) = hydra_hero {
                urls.push(hh);
            }
            urls.extend([
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero_2x.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/capsule_616x353.jpg"
                ),
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                ),
            ]);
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
                epic_app_name: None,
                executable_path: None,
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

fn scan_legendary_epic(home: &Path) -> Vec<InstalledItem> {
    let mut paths = vec![home.join(".config/atrium/legendary/installed.json")];
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        paths.insert(
            0,
            PathBuf::from(xdg).join("atrium/legendary/installed.json"),
        );
    }
    paths.push(home.join(".config/legendary/installed.json"));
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
            let executable_path = match (&install_dir, entry["executable"].as_str()) {
                (Some(d), Some(e)) => Some(d.join(e.replace('\\', "/"))),
                _ => None,
            };
            out.push(InstalledItem {
                id: format!("epic:{app_name}"),
                title,
                source: SourceKind::Epic,
                runtime: "UMU / Legendary".to_string(),
                size_bytes,
                size_label: format_bytes(size_bytes),
                playtime_label: "Installed".to_string(),
                genre_meta: "Game".to_string(),
                synopsis: format!("Installed from Epic Games ({app_name})."),
                install_dir,
                steam_appid: None,
                epic_app_name: Some(app_name.clone()),
                executable_path,
                flatpak_id: None,
                exec_cmd: None,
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

fn scan_db_imported_games() -> Vec<InstalledItem> {
    let Ok((db, _)) = atrium_db::AtriumDb::open_default() else {
        return Vec::new();
    };
    let Ok(rows) = db.list_games() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for g in rows {
        let source = match g.source.to_ascii_lowercase().as_str() {
            "steam" => SourceKind::Steam,
            "epic" => SourceKind::Epic,
            "flathub" => SourceKind::Flathub,
            "open source" => SourceKind::OpenSource,
            _ => SourceKind::Hydra,
        };
        if source == SourceKind::Flathub {
            continue;
        }
        let steam_appid = (source == SourceKind::Steam)
            .then(|| g.external_id.parse::<u32>().ok())
            .flatten();
        let epic_app_name = (source == SourceKind::Epic).then(|| g.external_id.clone());
        let executable_path = g.executable.as_deref().map(PathBuf::from);
        let install_dir = g.install_path.as_deref().map(PathBuf::from);
        let runtime = match source {
            SourceKind::Steam => "Proton",
            SourceKind::Epic => "UMU / Legendary",
            _ => "UMU / Proton",
        };
        out.push(InstalledItem {
            id: g.id,
            title: g.title,
            source,
            runtime: runtime.to_string(),
            size_bytes: 0,
            size_label: if install_dir.is_some() {
                "Installed".to_string()
            } else {
                "Owned".to_string()
            },
            playtime_label: if g.playtime_secs > 0 {
                format!("{:.1} hrs", g.playtime_secs as f64 / 3600.0)
            } else {
                "Library".to_string()
            },
            genre_meta: "Game".to_string(),
            synopsis: String::new(),
            install_dir,
            steam_appid,
            epic_app_name,
            executable_path,
            flatpak_id: None,
            exec_cmd: None,
            cover_key: None,
            hero_key: None,
            screenshots: Vec::new(),
            favorite: g.is_favorite,
            eac_protected: false,
            is_desktop_utility: false,
            steam_achievements: None,
        });
    }
    out
}

fn scan_db_roms_and_recomps() -> Vec<InstalledItem> {
    let Ok((db, _)) = atrium_db::AtriumDb::open_default() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Ok(roms) = db.list_rom_entries() {
        for r in roms {
            let display_title = r.matched_title.unwrap_or(r.title);
            let region = r.region.unwrap_or_default();
            out.push(InstalledItem {
                id: format!("rom:{}", r.id),
                title: display_title,
                source: SourceKind::OpenSource,
                runtime: r.system.to_ascii_uppercase(),
                size_bytes: 0,
                size_label: if region.is_empty() {
                    "ROM".to_string()
                } else {
                    region
                },
                playtime_label: r.emulator_id,
                genre_meta: "Classic".to_string(),
                synopsis: String::new(),
                install_dir: None,
                steam_appid: None,
                epic_app_name: None,
                executable_path: None,
                flatpak_id: None,
                exec_cmd: None,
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
    if let Ok(recomps) = db.list_recomp_installs() {
        for rc in recomps {
            out.push(InstalledItem {
                id: format!("recomp:{}", rc.slug),
                title: rc.name,
                source: SourceKind::OpenSource,
                runtime: "Native Recomp".to_string(),
                size_bytes: 0,
                size_label: rc.version.unwrap_or_else(|| "Native".to_string()),
                playtime_label: if rc.verified {
                    "Verified ROM".to_string()
                } else {
                    "Needs ROM".to_string()
                },
                genre_meta: "Recomp".to_string(),
                synopsis: String::new(),
                install_dir: None,
                steam_appid: None,
                epic_app_name: None,
                executable_path: rc.binary_path.map(PathBuf::from),
                flatpak_id: None,
                exec_cmd: None,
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

/// Optional Steam Web API config stored locally (`0600`) for owned-game syncing.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SteamWebSyncConfig {
    pub api_key: String,
    pub steam_id64: String,
}

#[must_use]
pub fn steam_sync_config_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium/steam_sync.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config/atrium/steam_sync.json")
}

#[must_use]
pub fn load_steam_sync_config() -> SteamWebSyncConfig {
    fs::read_to_string(steam_sync_config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_steam_sync_config(cfg: &SteamWebSyncConfig) -> Result<(), String> {
    let path = steam_sync_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir steam config: {e}"))?;
    }
    let body = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, body).map_err(|e| format!("write steam config: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Fetches owned Steam titles via `IPlayerService/GetOwnedGames/v1` and merges into `atrium.db`.
pub async fn sync_steam_owned_games(api_key: &str, steam_id64: &str) -> Result<usize, String> {
    let key = api_key.trim();
    let sid = steam_id64.trim();
    if key.is_empty() || sid.is_empty() {
        return Err("Enter both Steam Web API key and 64-bit Steam ID".to_string());
    }
    let client = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={sid}&include_appinfo=true&include_played_free_games=true"
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Steam Web API failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Steam Web API returned HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Parse Steam response failed: {e}"))?;
    let games = val["response"]["games"]
        .as_array()
        .ok_or_else(|| "Steam profile game list is private or empty".to_string())?;
    let (db, _) = atrium_db::AtriumDb::open_default().map_err(|e| e.to_string())?;
    let mut synced = 0usize;
    for g in games {
        let Some(appid) = g["appid"].as_u64() else {
            continue;
        };
        let Some(title) = g["name"].as_str() else {
            continue;
        };
        let playtime_mins = g["playtime_forever"].as_i64().unwrap_or(0);
        let _ = db.upsert_game(&atrium_db::GameRecord {
            id: format!("steam:{appid}"),
            source: "steam".to_string(),
            external_id: appid.to_string(),
            title: title.to_string(),
            install_path: None,
            executable: None,
            prefix_path: None,
            playtime_secs: playtime_mins.saturating_mul(60),
            last_played: None,
            is_favorite: false,
            proton_version: None,
            umu_game_id: None,
        });
        synced += 1;
    }
    Ok(synced)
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
                epic_app_name: None,
                executable_path: exec_cmd.as_ref().and_then(|c| c.first()).map(PathBuf::from),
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
            epic_app_name: None,
            executable_path: None,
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
