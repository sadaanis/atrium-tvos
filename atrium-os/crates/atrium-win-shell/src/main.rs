//! `atrium-win-shell` — Minimal Atrium Liquid Glass shell replacing `explorer.exe`
//! inside the Windows 11 KVM/VFIO guest for 4K PlayReady/HDCP streaming.

use clap::Parser;
use serde::{Deserialize, Serialize};

/// Windows registry key value overwritten inside the guest to replace `explorer.exe`.
pub const WINLOGON_SHELL_KEY: &str =
    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\Shell";

/// One-click command executed inside Windows Mode to return cleanly to Atrium TVOS.
pub const RETURN_TO_ATRIUM_CMD: &str = "shutdown /s /t 0";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamingTile {
    pub id: String,
    pub title: String,
    pub url: String,
    pub drm: String,
}

/// Curated 4K PlayReady/HDCP streaming tiles displayed by `atrium-win-shell`.
#[must_use]
pub fn default_streaming_tiles() -> Vec<StreamingTile> {
    vec![
        StreamingTile {
            id: "netflix".into(),
            title: "Netflix 4K".into(),
            url: "https://www.netflix.com/".into(),
            drm: "PlayReady 4K / HDCP 2.2".into(),
        },
        StreamingTile {
            id: "disney".into(),
            title: "Disney+ 4K".into(),
            url: "https://www.disneyplus.com/".into(),
            drm: "PlayReady 4K / HDCP 2.2".into(),
        },
        StreamingTile {
            id: "prime".into(),
            title: "Prime Video 4K".into(),
            url: "https://www.primevideo.com/".into(),
            drm: "PlayReady 4K / HDCP 2.2".into(),
        },
        StreamingTile {
            id: "appletv".into(),
            title: "Apple TV+ 4K".into(),
            url: "https://tv.apple.com/".into(),
            drm: "PlayReady 4K / HDCP 2.2".into(),
        },
    ]
}

#[derive(Debug, Parser)]
#[command(
    name = "atrium-win-shell",
    version,
    about = "Atrium TVOS lightweight Windows Mode 4K DRM shell"
)]
struct Cli {
    /// Emit JSON manifest of configured streaming tiles, Winlogon key, and exit command.
    #[arg(long)]
    dry_run: bool,
}

fn main() {
    let cli = Cli::parse();
    let payload = serde_json::json!({
        "winlogon_shell_key": WINLOGON_SHELL_KEY,
        "return_to_atrium_cmd": RETURN_TO_ATRIUM_CMD,
        "tiles": default_streaming_tiles(),
    });
    if cli.dry_run
        && let Ok(text) = serde_json::to_string_pretty(&payload)
    {
        println!("{text}");
        return;
    }
    if let Ok(text) = serde_json::to_string(&payload) {
        println!("{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defines_4k_drm_tiles_and_clean_return_command() {
        let tiles = default_streaming_tiles();
        assert_eq!(tiles.len(), 4);
        assert!(tiles.iter().all(|t| t.url.starts_with("https://")));
        assert_eq!(RETURN_TO_ATRIUM_CMD, "shutdown /s /t 0");
        assert!(WINLOGON_SHELL_KEY.ends_with("Winlogon\\Shell"));
    }
}
