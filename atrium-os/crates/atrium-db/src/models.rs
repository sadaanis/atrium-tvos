//! Serializable record types stored inside `atrium.db`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Diagnostic report returned whenever [`crate::AtriumDb`] opens a database file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbOpenReport {
    pub path: PathBuf,
    pub journal_mode: String,
    pub synchronous: i64,
    pub foreign_keys: bool,
    pub schema_version: u32,
    pub recovered_from_corruption: bool,
    pub quarantined_path: Option<PathBuf>,
}

/// Persisted game row in the `games` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRecord {
    pub id: String,
    pub source: String,
    pub external_id: String,
    pub title: String,
    pub install_path: Option<String>,
    pub executable: Option<String>,
    pub prefix_path: Option<String>,
    pub playtime_secs: i64,
    pub last_played: Option<i64>,
    pub is_favorite: bool,
    pub proton_version: Option<String>,
    pub umu_game_id: Option<String>,
}

/// Grouped scanned ROM / Classic console title (`rom_entries`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RomEntryRecord {
    pub id: String,
    pub system: String,
    pub emulator_id: String,
    pub title: String,
    pub matched_title: Option<String>,
    pub region: Option<String>,
    pub discs_json: String,
    pub active_disc_idx: u32,
    pub box_art_url: Option<String>,
    pub ps2_memcard: Option<String>,
    pub launchbox_id: Option<String>,
}

/// Installed native PC recompilation port (`recomp_installs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecompInstallRecord {
    pub slug: String,
    pub name: String,
    pub platform: String,
    pub version: Option<String>,
    pub binary_path: Option<String>,
    pub rom_asset_path: Option<String>,
    pub verified: bool,
    pub installed_at: i64,
}

/// Per-game compatibility, runner, Gamescope, and upscaling settings (`game_settings`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSettingsRecord {
    pub game_key: String,
    pub proton_version: Option<String>,
    pub umu_game_id: Option<String>,
    pub use_gamemode: bool,
    pub use_mangohud: bool,
    pub use_gamescope: bool,
    pub gamescope_w: u32,
    pub gamescope_h: u32,
    pub gamescope_hz: u32,
    pub gamescope_hdr: bool,
    pub upscaling_mode: String,
    pub safe_mode: bool,
    pub launch_args: String,
}

impl Default for GameSettingsRecord {
    fn default() -> Self {
        Self {
            game_key: String::new(),
            proton_version: None,
            umu_game_id: None,
            use_gamemode: true,
            use_mangohud: false,
            use_gamescope: false,
            gamescope_w: 1920,
            gamescope_h: 1080,
            gamescope_hz: 60,
            gamescope_hdr: false,
            upscaling_mode: "auto".to_string(),
            safe_mode: false,
            launch_args: String::new(),
        }
    }
}

/// Cached API/Store metadata row with explicit TTL in `metadata_cache`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataCacheEntry {
    pub game_key: String,
    pub json_blob: String,
    pub protondb_tier: Option<String>,
    pub fetched_at: i64,
    pub ttl_secs: i64,
}

impl MetadataCacheEntry {
    /// Returns `true` if `now_unix` is still inside `[fetched_at, fetched_at + ttl_secs]`.
    #[must_use]
    pub const fn is_fresh(&self, now_unix: i64) -> bool {
        self.ttl_secs > 0
            && now_unix >= self.fetched_at
            && now_unix - self.fetched_at < self.ttl_secs
    }
}

/// Per-game custom artwork override paths (`custom_artwork`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomArtworkRecord {
    pub game_key: String,
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
    pub logo_path: Option<String>,
    pub icon_path: Option<String>,
}

/// Hydra-compatible JSON download source record (`download_sources`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadSourceRecord {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub status: String,
    pub entry_count: i64,
    pub last_synced: Option<i64>,
}

/// Indexed release row belonging to a download source (`download_source_entries`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadSourceEntryRecord {
    pub source_id: String,
    pub normalized_title: String,
    pub raw_title: String,
    pub file_size: Option<String>,
    pub upload_date: Option<String>,
    pub uris_json: String,
}

/// Crash-resumable download queue item (`download_queue`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadQueueRecord {
    pub id: String,
    pub game_key: String,
    pub title: String,
    pub protocol: String,
    pub status: String,
    pub bytes_done: i64,
    pub bytes_total: i64,
    pub target_dir: String,
    pub state_json: String,
}

/// User-defined library collection (`collections`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

/// Unified platform achievement record (`achievements`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchievementRecord {
    pub game_key: String,
    pub platform: String,
    pub achievement_id: String,
    pub title: String,
    pub description: String,
    pub unlocked: bool,
    pub unlocked_at: Option<i64>,
    pub icon_url: Option<String>,
}

/// Aggregated achievement counts per game/platform (`achievements`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameAchievementSummary {
    pub game_key: String,
    pub platform: String,
    pub unlocked_count: u32,
    pub total_count: u32,
    pub last_unlocked_at: Option<i64>,
}

/// Captured achievement screenshot / souvenir record (`souvenirs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SouvenirRecord {
    pub id: Option<i64>,
    pub game_key: String,
    pub achievement_id: Option<String>,
    pub title: String,
    pub image_path: String,
    pub captured_at: i64,
}
