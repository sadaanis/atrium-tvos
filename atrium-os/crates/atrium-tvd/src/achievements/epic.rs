//! Epic Games achievement scanner reading isolated `legendary` / EOS local cache files.

use std::fs;
use std::path::{Path, PathBuf};

use atrium_db::AchievementRecord;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct LegendaryAchFile {
    #[serde(default)]
    achievements: Vec<LegendaryAchEntry>,
}

#[derive(Debug, Deserialize)]
struct LegendaryAchEntry {
    #[serde(alias = "achievementId", alias = "id", default)]
    id: String,
    #[serde(alias = "displayName", alias = "title", default)]
    title: String,
    #[serde(alias = "lockedDescription", default)]
    description: String,
    #[serde(default)]
    unlocked: bool,
    #[serde(alias = "unlockTime", default)]
    unlocked_at: Option<i64>,
    #[serde(alias = "iconUrl", default)]
    icon_url: Option<String>,
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn scan_dir(dir: &Path, out: &mut Vec<AchievementRecord>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown");
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<LegendaryAchFile>(&raw) else {
            continue;
        };
        let game_key = format!("epic:{stem}");
        for item in parsed.achievements {
            if item.id.trim().is_empty() {
                continue;
            }
            out.push(AchievementRecord {
                game_key: game_key.clone(),
                platform: "epic".to_string(),
                achievement_id: item.id,
                title: if item.title.is_empty() {
                    stem.to_string()
                } else {
                    item.title
                },
                description: item.description,
                unlocked: item.unlocked,
                unlocked_at: item.unlocked_at,
                icon_url: item.icon_url,
            });
        }
    }
}

/// Scans local `legendary` and EOS achievement cache directories into unified records.
#[must_use]
pub fn sync_epic_achievements() -> Vec<AchievementRecord> {
    let home = home_dir();
    let dirs = [
        home.join(".config/atrium/legendary/achievements"),
        home.join(".config/legendary/achievements"),
        home.join(".config/atrium/legendary/metadata/achievements"),
    ];
    let mut out = Vec::new();
    for dir in dirs {
        if dir.is_dir() {
            scan_dir(&dir, &mut out);
        }
    }
    out
}
