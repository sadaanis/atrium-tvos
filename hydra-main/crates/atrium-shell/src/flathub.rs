//! Flathub API v2 client & curated "TV & Controller Ready" shelf filter.

use serde::{Deserialize, Serialize};

pub const FLATHUB_API_V2_BASE: &str = "https://flathub.org/api/v2";

/// Curated TV & controller-ready app IDs pinned at the head of the Apps tab.
pub const TV_READY_ALLOWLIST: &[&str] = &[
    "tv.kodi.Kodi",
    "com.stremio.Stremio",
    "io.moonfin.Moonfin",
    "org.libretro.RetroArch",
    "dev.vencord.Vesktop",
    "com.spotify.Client",
];

/// Normalized Flathub API v2 app summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlathubApp {
    pub app_id: String,
    pub name: String,
    pub summary: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub brand_color_hex: String,
    #[serde(default)]
    pub supports_gamepad: bool,
    #[serde(default)]
    pub supports_tv_remote: bool,
}

impl FlathubApp {
    #[must_use]
    pub fn is_tv_controller_ready(&self) -> bool {
        self.supports_gamepad
            || self.supports_tv_remote
            || TV_READY_ALLOWLIST.contains(&self.app_id.as_str())
    }
}

/// Filters and ranks apps for the "TV & Controller Ready" shelf (verified first).
#[must_use]
pub fn filter_tv_controller_ready(apps: &[FlathubApp]) -> Vec<FlathubApp> {
    let mut ready: Vec<FlathubApp> = apps
        .iter()
        .filter(|a| a.is_tv_controller_ready())
        .cloned()
        .collect();
    ready.sort_by_key(|a| (!a.verified, a.name.to_ascii_lowercase()));
    ready
}

/// Fetches a single AppStream metadata record live from Flathub API v2 (4s timeout).
pub async fn fetch_appstream(client: &reqwest::Client, app_id: &str) -> Result<FlathubApp, String> {
    let url = format!("{FLATHUB_API_V2_BASE}/appstream/{app_id}");
    let resp = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .map_err(|e| format!("Flathub request failed for {app_id}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Flathub returned {} for {app_id}", resp.status()));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| format!("Flathub read failed for {app_id}: {e}"))?;
    parse_appstream_json(&body)
}

/// Fetches the curated TV & Controller Ready shelf live, falling back gracefully to offline seeds.
pub async fn fetch_tv_shelf_live() -> Vec<FlathubApp> {
    let client = match reqwest::Client::builder().build() {
        Ok(c) => c,
        Err(_) => return filter_tv_controller_ready(&builtin_tv_shelf_seed()),
    };
    let mut resolved = Vec::new();
    for app_id in TV_READY_ALLOWLIST {
        if let Ok(app) = fetch_appstream(&client, app_id).await {
            resolved.push(app);
        }
    }
    if resolved.is_empty() {
        filter_tv_controller_ready(&builtin_tv_shelf_seed())
    } else {
        filter_tv_controller_ready(&resolved)
    }
}

/// Parses raw Flathub API v2 AppStream JSON into a normalized `FlathubApp`.
pub fn parse_appstream_json(raw: &str) -> Result<FlathubApp, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("invalid Flathub JSON: {e}"))?;
    let app_id = val["id"].as_str().unwrap_or_default().to_string();
    let name = val["name"].as_str().unwrap_or(&app_id).to_string();
    let summary = val["summary"].as_str().unwrap_or_default().to_string();
    let icon_url = val["icon"].as_str().unwrap_or_default().to_string();
    let verified = val["metadata"]["flathub::verification::verified"]
        .as_bool()
        .unwrap_or(false);
    let brand_color_hex = val["branding"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|b| b["value"].as_str())
        .unwrap_or("#F4F6F9")
        .to_string();

    let controls: Vec<&str> = val["supports"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();

    Ok(FlathubApp {
        app_id,
        name,
        summary,
        icon_url,
        verified,
        brand_color_hex,
        supports_gamepad: controls.contains(&"gamepad"),
        supports_tv_remote: controls.contains(&"tv-remote"),
    })
}

/// Default offline placeholder shelf shown immediately with shimmer before network resolves.
#[must_use]
pub fn builtin_tv_shelf_seed() -> Vec<FlathubApp> {
    vec![
        FlathubApp {
            app_id: "tv.kodi.Kodi".into(),
            name: "Kodi".into(),
            summary: "10-foot living-room media center".into(),
            icon_url: String::new(),
            verified: true,
            brand_color_hex: "#17B2E7".into(),
            supports_gamepad: true,
            supports_tv_remote: true,
        },
        FlathubApp {
            app_id: "com.stremio.Stremio".into(),
            name: "Stremio".into(),
            summary: "Modern media aggregator".into(),
            icon_url: String::new(),
            verified: true,
            brand_color_hex: "#7B5BF5".into(),
            supports_gamepad: true,
            supports_tv_remote: true,
        },
        FlathubApp {
            app_id: "io.moonfin.Moonfin".into(),
            name: "Moonfin".into(),
            summary: "Fused HolyArrs AIO Media Hub, Watch Parties & Live TV".into(),
            icon_url: String::new(),
            verified: true,
            brand_color_hex: "#F4F6F9".into(),
            supports_gamepad: true,
            supports_tv_remote: true,
        },
        FlathubApp {
            app_id: "org.libretro.RetroArch".into(),
            name: "RetroArch".into(),
            summary: "Controller-first emulation frontend".into(),
            icon_url: String::new(),
            verified: true,
            brand_color_hex: "#9CA8C7".into(),
            supports_gamepad: true,
            supports_tv_remote: false,
        },
        FlathubApp {
            app_id: "dev.vencord.Vesktop".into(),
            name: "Vesktop".into(),
            summary: "Optimized Discord client".into(),
            icon_url: String::new(),
            verified: false,
            brand_color_hex: "#5865F2".into(),
            supports_gamepad: false,
            supports_tv_remote: false,
        },
        FlathubApp {
            app_id: "com.spotify.Client".into(),
            name: "Spotify".into(),
            summary: "Music streaming".into(),
            icon_url: String::new(),
            verified: true,
            brand_color_hex: "#1DB954".into(),
            supports_gamepad: false,
            supports_tv_remote: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flathub_appstream_and_filters_tv_ready() {
        let json = r##"{
            "id": "org.libretro.RetroArch",
            "name": "RetroArch",
            "summary": "Emulator frontend",
            "icon": "https://dl.flathub.org/icon.png",
            "metadata": { "flathub::verification::verified": true },
            "branding": [{ "value": "#7C3AED" }],
            "supports": ["gamepad", "tv-remote"]
        }"##;
        let parsed = parse_appstream_json(json);
        assert!(parsed.is_ok());
        if let Ok(app) = parsed {
            assert!(app.verified);
            assert!(app.supports_gamepad);
            assert!(app.supports_tv_remote);
            assert_eq!(app.brand_color_hex, "#7C3AED");
            assert!(app.is_tv_controller_ready());
        }

        let shelf = filter_tv_controller_ready(&builtin_tv_shelf_seed());
        assert_eq!(shelf.len(), 6);
        assert!(shelf[0].verified);
    }
}
