//! RetroAchievements API credentials (`0600` at `~/.config/atrium/retroachievements.json`)
//! and live achievement syncing for Classic console games.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use atrium_db::AchievementRecord;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RetroCreds {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetroConfigStatus {
    pub configured: bool,
    pub username: String,
    pub masked_key: String,
}

#[derive(Debug, Deserialize)]
struct UserSummaryResp {
    #[serde(rename = "RecentlyPlayed", default)]
    recently_played: Vec<RecentGame>,
}

#[derive(Debug, Deserialize)]
struct RecentGame {
    #[serde(rename = "GameID", default)]
    game_id: u64,
    #[serde(rename = "Title", default)]
    title: String,
}

#[derive(Debug, Deserialize)]
struct GameProgressResp {
    #[serde(rename = "Title", default)]
    title: String,
    #[serde(rename = "Achievements", default)]
    achievements: HashMap<String, RaAchievement>,
}

#[derive(Debug, Deserialize)]
struct RaAchievement {
    #[serde(rename = "ID", default)]
    id: u64,
    #[serde(rename = "Title", default)]
    title: String,
    #[serde(rename = "Description", default)]
    description: String,
    #[serde(rename = "BadgeName", default)]
    badge_name: String,
    #[serde(rename = "DateEarned", default)]
    date_earned: Option<String>,
    #[serde(rename = "DateEarnedHardcore", default)]
    date_earned_hardcore: Option<String>,
}

fn config_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".config/atrium/retroachievements.json")
}

fn mask_key(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() <= 6 {
        return "••••••".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("••••••••{tail}")
}

#[must_use]
pub fn load_retro_creds() -> Option<RetroCreds> {
    let raw = fs::read_to_string(config_path()).ok()?;
    let creds: RetroCreds = serde_json::from_str(&raw).ok()?;
    if creds.username.trim().is_empty() || creds.api_key.trim().is_empty() {
        return None;
    }
    Some(creds)
}

#[must_use]
pub fn get_retro_config_status() -> RetroConfigStatus {
    match load_retro_creds() {
        Some(c) => RetroConfigStatus {
            configured: true,
            username: c.username,
            masked_key: mask_key(&c.api_key),
        },
        None => RetroConfigStatus {
            configured: false,
            username: String::new(),
            masked_key: String::new(),
        },
    }
}

pub fn save_retro_creds(username: &str, api_key: &str) -> Result<RetroConfigStatus, String> {
    let user = username.trim().to_string();
    let key = api_key.trim().to_string();
    let path = config_path();
    if user.is_empty() && key.is_empty() {
        let _ = fs::remove_file(&path);
        return Ok(get_retro_config_status());
    }
    if user.is_empty() || key.is_empty() {
        return Err("Both RetroAchievements username and Web API key are required".to_string());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create config dir: {e}"))?;
    }
    let payload = serde_json::to_vec_pretty(&RetroCreds {
        username: user.clone(),
        api_key: key.clone(),
    })
    .map_err(|e| format!("serialize error: {e}"))?;
    fs::write(&path, payload).map_err(|e| format!("failed to save credentials: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(RetroConfigStatus {
        configured: true,
        username: user,
        masked_key: mask_key(&key),
    })
}

/// Syncs recently played games and achievement progress from RetroAchievements Web API.
pub async fn sync_retro_achievements() -> Vec<AchievementRecord> {
    let Some(creds) = load_retro_creds() else {
        return Vec::new();
    };
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let summary_url = format!(
        "https://retroachievements.org/API/API_GetUserSummary.php?u={}&y={}&g=8&a=8",
        url::form_urlencoded::byte_serialize(creds.username.as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(creds.api_key.as_bytes()).collect::<String>(),
    );
    let Ok(resp) = client.get(&summary_url).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(summary) = resp.json::<UserSummaryResp>().await else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for game in summary.recently_played.into_iter().take(8) {
        if game.game_id == 0 {
            continue;
        }
        let info_url = format!(
            "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g={}&u={}&y={}",
            game.game_id,
            url::form_urlencoded::byte_serialize(creds.username.as_bytes()).collect::<String>(),
            url::form_urlencoded::byte_serialize(creds.api_key.as_bytes()).collect::<String>(),
        );
        let Ok(gresp) = client.get(&info_url).send().await else {
            continue;
        };
        if !gresp.status().is_success() {
            continue;
        }
        let Ok(prog) = gresp.json::<GameProgressResp>().await else {
            continue;
        };
        let game_label = if prog.title.is_empty() {
            game.title.clone()
        } else {
            prog.title.clone()
        };
        let game_key = format!("retro:{}:{game_label}", game.game_id);
        for ach in prog.achievements.into_values() {
            let earned = ach
                .date_earned_hardcore
                .as_deref()
                .is_some_and(|s| !s.is_empty())
                || ach.date_earned.as_deref().is_some_and(|s| !s.is_empty());
            let icon_url = (!ach.badge_name.is_empty()).then(|| {
                format!(
                    "https://media.retroachievements.org/Badge/{}.png",
                    ach.badge_name
                )
            });
            out.push(AchievementRecord {
                game_key: game_key.clone(),
                platform: "retroachievements".to_string(),
                achievement_id: ach.id.to_string(),
                title: ach.title,
                description: ach.description,
                unlocked: earned,
                unlocked_at: earned.then(atrium_db::now_unix_secs),
                icon_url,
            });
        }
    }
    out
}
