//! Shared UI catalog types (ZERO fake demo games or hardcoded oil-painting lists!).
//!
//! Real installed games & apps come from `atrium_shell::library_scanner`.
//! Real Store titles come from `atrium_shell::store_api` (Flathub API v2, Steam, Epic).

pub use atrium_shell::library_scanner::SourceKind;

/// Quick-launch 2x2 tile entries on Home Screen (wired to real launchers in `launcher.rs`).
#[derive(Debug, Clone, Copy)]
pub struct QuickAppTile {
    pub id: &'static str,
    pub label: &'static str,
    pub icon_name: &'static str,
}

pub const QUICK_APP_TILES: &[QuickAppTile] = &[
    QuickAppTile {
        id: "jellyfin",
        label: "Jellyfin",
        icon_name: "jellyfin",
    },
    QuickAppTile {
        id: "moonfin",
        label: "Moonfin",
        icon_name: "moonfin",
    },
    QuickAppTile {
        id: "steam",
        label: "Steam",
        icon_name: "steam",
    },
    QuickAppTile {
        id: "epic",
        label: "Epic Games",
        icon_name: "epic",
    },
];

/// Active download / queue item model for Screen 17 (populated by real install tasks).
#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: String,
    pub title: String,
    pub source: SourceKind,
    pub cover_key: Option<String>,
    pub size_label: String,
    pub status_label: String,
    pub progress: f32,
    pub speed_eta: String,
    pub active: bool,
    pub paused: bool,
    pub is_runtime: bool,
    pub protocol_badge: Option<String>,
    pub peers: u32,
    pub extract_pct: Option<u8>,
    pub detected_exes: Vec<String>,
    pub is_daemon_job: bool,
    pub error: Option<String>,
}

/// Live TV EPG program entry for Screen 18b (populated from synced playlist or empty state).
#[derive(Debug, Clone)]
pub struct EpgProgram {
    pub channel: String,
    pub category: String,
    pub title: String,
    pub start_label: String,
    pub end_label: String,
}
