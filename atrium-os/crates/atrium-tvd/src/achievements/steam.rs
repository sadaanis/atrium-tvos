//! Steam achievement reader: local `localconfig.vdf` / appcache scan + Steam Web API sync
//! using credentials saved at `~/.config/atrium/steam_sync.json`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use atrium_db::AchievementRecord;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct SteamSyncCreds {
    #[serde(default)]
    steam_id: String,
    #[serde(default)]
    api_key: String,
}

#[derive(Debug, Deserialize)]
struct PlayerAchResp {
    playerstats: Option<PlayerStats>,
}

#[derive(Debug, Deserialize)]
struct PlayerStats {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    achievements: Vec<PlayerAch>,
}

#[derive(Debug, Deserialize)]
struct PlayerAch {
    apiname: String,
    achieved: u8,
    #[serde(default)]
    unlocktime: i64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SchemaResp {
    game: Option<SchemaGame>,
}

#[derive(Debug, Deserialize)]
struct SchemaGame {
    #[serde(rename = "availableGameStats")]
    available_game_stats: Option<SchemaStats>,
}

#[derive(Debug, Deserialize)]
struct SchemaStats {
    #[serde(default)]
    achievements: Vec<SchemaAch>,
}

#[derive(Debug, Deserialize)]
struct SchemaAch {
    name: String,
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    icon: Option<String>,
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn load_creds() -> Option<SteamSyncCreds> {
    let path = home_dir().join(".config/atrium/steam_sync.json");
    let raw = fs::read_to_string(path).ok()?;
    let creds: SteamSyncCreds = serde_json::from_str(&raw).ok()?;
    if creds.steam_id.trim().is_empty() || creds.api_key.trim().is_empty() {
        return None;
    }
    Some(creds)
}

/// Discovers installed Steam app IDs from `appmanifest_*.acf` files.
#[must_use]
pub fn discover_installed_steam_appids() -> Vec<u32> {
    let mut appids = Vec::new();
    let home = home_dir();
    let roots = [
        home.join(".local/share/Steam/steamapps"),
        home.join(".steam/steam/steamapps"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps"),
    ];
    for dir in roots {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let raw = name
                .trim_start_matches("appmanifest_")
                .trim_end_matches(".acf");
            if let Ok(id) = raw.parse::<u32>()
                && id != 228980
                && !appids.contains(&id)
            {
                appids.push(id);
            }
        }
    }
    appids.sort_unstable();
    appids
}

/// Syncs Steam achievements via Steam Web API when configured, never fabricating counts.
pub async fn sync_steam_achievements() -> Vec<AchievementRecord> {
    let mut out = Vec::new();
    let Some(creds) = load_creds() else {
        return out;
    };
    let appids = discover_installed_steam_appids();
    if appids.is_empty() {
        return out;
    }
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => return out,
    };

    for appid in appids.into_iter().take(25) {
        let url = format!(
            "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?appid={appid}&key={}&steamid={}&l=english",
            creds.api_key.trim(),
            creds.steam_id.trim()
        );
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(parsed) = resp.json::<PlayerAchResp>().await else {
            continue;
        };
        let Some(stats) = parsed.playerstats.filter(|s| s.success) else {
            continue;
        };
        if stats.achievements.is_empty() {
            continue;
        }

        // Fetch schema for display names/icons when available.
        let mut schema_map: HashMap<String, SchemaAch> = HashMap::new();
        let schema_url = format!(
            "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?appid={appid}&key={}&l=english",
            creds.api_key.trim()
        );
        if let Ok(sresp) = client.get(&schema_url).send().await
            && sresp.status().is_success()
            && let Ok(sp) = sresp.json::<SchemaResp>().await
            && let Some(list) = sp
                .game
                .and_then(|g| g.available_game_stats)
                .map(|a| a.achievements)
        {
            for item in list {
                schema_map.insert(item.name.clone(), item);
            }
        }

        let game_key = format!("steam:{appid}");
        for ach in stats.achievements {
            let meta = schema_map.get(&ach.apiname);
            let title = meta
                .map(|m| m.display_name.clone())
                .filter(|s| !s.is_empty())
                .or(ach.name)
                .unwrap_or_else(|| ach.apiname.clone());
            let description = meta
                .map(|m| m.description.clone())
                .filter(|s| !s.is_empty())
                .or(ach.description)
                .unwrap_or_default();
            let icon_url = meta.and_then(|m| m.icon.clone());
            let unlocked = ach.achieved != 0;
            let unlocked_at = (unlocked && ach.unlocktime > 0).then_some(ach.unlocktime);
            out.push(AchievementRecord {
                game_key: game_key.clone(),
                platform: "steam".to_string(),
                achievement_id: ach.apiname,
                title,
                description,
                unlocked,
                unlocked_at,
                icon_url,
            });
        }
    }
    out
}
