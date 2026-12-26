//! Async D-Bus client connecting `AtriumShell` to `atrium-tvd` (`org.atrium.Tvd`).
//!
//! Tries the system bus first, then the session bus (non-root dev mode),
//! and gracefully falls back to clean offline defaults if `atrium-tvd` is not running.

use atrium_ipc::dbus::{
    BUS_TVD, IFACE_DOWNLOADS, IFACE_GAME_LAUNCHER, IFACE_HARDWARE, IFACE_MEDIA, IFACE_SYSTEM,
    IFACE_USER_MANAGER, PATH_DOWNLOADS, PATH_GAME_LAUNCHER, PATH_HARDWARE, PATH_MEDIA, PATH_SYSTEM,
    PATH_USER_MANAGER,
};
use atrium_ipc::{AiTier, EacDiagnostic, FeatureFlags, GpuInfo, LaunchPlan, UserProfile};
use serde::{Deserialize, Serialize};
use zbus::Connection;

/// Live download status record mirrored from `org.atrium.Downloads`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TvdDownloadStatus {
    pub id: String,
    pub game_key: String,
    pub title: String,
    pub protocol: String,
    pub status: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub peers: u32,
    pub eta_secs: u64,
    pub extract_pct: Option<u8>,
    pub detected_exes: Vec<String>,
    pub target_dir: String,
    pub error: Option<String>,
}

/// File entry returned by `InspectTorrentFilesJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TorrentFileEntry {
    pub index: usize,
    pub path: String,
    pub size_bytes: u64,
}

/// Masked Debrid provider credential status returned by `GetDebridConfigJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DebridProviderState {
    pub provider: String,
    pub display_name: String,
    pub configured: bool,
    pub enabled: bool,
    pub masked_token: String,
}

/// Result returned by `TestDebridConnectionJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DebridTestOutcome {
    pub ok: bool,
    pub username: Option<String>,
    pub premium: bool,
    pub message: String,
}

/// Lightweight async wrapper around `org.atrium.Tvd`.
#[derive(Clone)]
pub struct TvdClient {
    conn: Connection,
}

impl TvdClient {
    /// Connects to `atrium-tvd` on system bus (or session bus in dev mode).
    pub async fn connect() -> Option<Self> {
        if let Ok(conn) = Connection::system().await
            && conn
                .call_method(
                    Some(BUS_TVD),
                    PATH_SYSTEM,
                    Some(IFACE_SYSTEM),
                    "Version",
                    &(),
                )
                .await
                .is_ok()
        {
            return Some(Self { conn });
        }
        let conn = Connection::session().await.ok()?;
        Some(Self { conn })
    }

    pub async fn probe_gpu(&self) -> Option<GpuInfo> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_HARDWARE,
                Some(IFACE_HARDWARE),
                "ProbeGpuJson",
                &(),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub async fn eac_status(&self) -> Option<EacDiagnostic> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_GAME_LAUNCHER,
                Some(IFACE_GAME_LAUNCHER),
                "EacStatusJson",
                &(),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub async fn get_features(&self) -> FeatureFlags {
        let Ok(reply) = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "GetFeaturesJson",
                &(),
            )
            .await
        else {
            return FeatureFlags::default();
        };
        let Ok(raw) = reply.body().deserialize::<String>() else {
            return FeatureFlags::default();
        };
        parse_features_or_default(&raw)
    }

    pub async fn set_features(&self, flags: &FeatureFlags) -> Result<(), String> {
        let json = serde_json::to_string(flags).map_err(|e| format!("encode error: {e}"))?;
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "SetFeaturesJson",
                &(json,),
            )
            .await
            .map_err(|e| format!("SetFeaturesJson failed: {e}"))?;
        Ok(())
    }

    pub async fn set_power_profile(&self, profile: &str) -> Result<String, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "SetPowerProfile",
                &(profile,),
            )
            .await
            .map_err(|e| format!("SetPowerProfile failed: {e}"))?;
        reply
            .body()
            .deserialize::<String>()
            .map_err(|e| format!("decode error: {e}"))
    }

    pub async fn recommended_jellyfin_hwaccel(&self) -> Option<String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_MEDIA,
                Some(IFACE_MEDIA),
                "RecommendedJellyfinHwaccel",
                &(),
            )
            .await
            .ok()?;
        reply.body().deserialize::<String>().ok()
    }

    /// Queries `atrium-tvd` for live `http://127.0.0.1:8096/System/Info/Public` status.
    pub async fn jellyfin_status(&self) -> Option<(bool, Option<String>)> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_MEDIA,
                Some(IFACE_MEDIA),
                "JellyfinStatusJson",
                &(),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
        let reachable = val["reachable"].as_bool().unwrap_or(false);
        let name = val["server_name"].as_str().map(ToString::to_string);
        Some((reachable, name))
    }

    /// Requests `atrium-tvd` to start/enable the local Jellyfin service.
    pub async fn start_jellyfin_service(&self) -> Result<String, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_MEDIA,
                Some(IFACE_MEDIA),
                "StartJellyfinService",
                &(),
            )
            .await
            .map_err(|e| format!("StartJellyfinService failed: {e}"))?;
        reply
            .body()
            .deserialize::<String>()
            .map_err(|e| format!("decode error: {e}"))
    }

    /// Returns a cleanly spaced display label for the recommended Ternary Bonsai 2 tier.
    pub async fn couch_ai_tier_label(&self, ram_gib: u32, has_dgpu: bool) -> Option<String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_MEDIA,
                Some(IFACE_MEDIA),
                "CouchAiConfigJson",
                &(ram_gib, has_dgpu),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
        if let Some(label) = val.get("tier_label").and_then(|v| v.as_str()) {
            return Some(label.to_string());
        }
        let tier: AiTier = serde_json::from_value(val.get("tier")?.clone()).ok()?;
        Some(tier.display_label().to_string())
    }

    pub async fn set_input_routing(&self, mode: &str) -> Option<String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_HARDWARE,
                Some(IFACE_HARDWARE),
                "SetInputRouting",
                &(mode,),
            )
            .await
            .ok()?;
        reply.body().deserialize::<String>().ok()
    }

    /// Validates a new console profile via `org.atrium.UserManager`.
    pub async fn validate_profile_request(
        &self,
        username: &str,
        kind: &str,
    ) -> Result<UserProfile, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_USER_MANAGER,
                Some(IFACE_USER_MANAGER),
                "ValidateProfileRequest",
                &(username, kind),
            )
            .await
            .map_err(|e| format!("UserManager rejected profile: {e}"))?;
        let raw: String = reply
            .body()
            .deserialize()
            .map_err(|e| format!("decode error: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    /// Plans a real game launch via `org.atrium.GameLauncher`.
    pub async fn plan_launch(
        &self,
        game_id: &str,
        game_dir: &str,
        upscaling_mode: &str,
        force_vrs: bool,
        sharpness: u8,
    ) -> Option<LaunchPlan> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_GAME_LAUNCHER,
                Some(IFACE_GAME_LAUNCHER),
                "PlanLaunch",
                &(game_id, game_dir, upscaling_mode, force_vrs, sharpness),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&raw).ok()
    }

    /// Reports whether an external game, emulator, or fullscreen media client is active.
    pub async fn report_active_client(
        &self,
        client_name: &str,
        active: bool,
    ) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_GAME_LAUNCHER,
                Some(IFACE_GAME_LAUNCHER),
                "SetActiveClient",
                &(client_name, active),
            )
            .await
            .map_err(|e| format!("SetActiveClient failed: {e}"))?;
        Ok(())
    }

    /// Queries the current active fullscreen client state from `org.atrium.GameLauncher`.
    pub async fn active_client(&self) -> Option<(bool, Option<String>)> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_GAME_LAUNCHER,
                Some(IFACE_GAME_LAUNCHER),
                "ActiveClientJson",
                &(),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
        let active = val["active"].as_bool().unwrap_or(false);
        let name = val["client_name"].as_str().map(ToString::to_string);
        Some((active, name))
    }

    /// Subscribes to `ActiveClientChanged` signals so `AtriumShell` suspends wallpapers to 0% GPU.
    pub async fn subscribe_active_client_changes(
        &self,
        on_change: impl Fn(bool, Option<String>) + Send + 'static,
    ) {
        let Ok(proxy) =
            zbus::Proxy::new(&self.conn, BUS_TVD, PATH_GAME_LAUNCHER, IFACE_GAME_LAUNCHER).await
        else {
            return;
        };
        let Ok(mut stream) = proxy.receive_signal("ActiveClientChanged").await else {
            return;
        };
        use futures_util::StreamExt;
        while let Some(msg) = stream.next().await {
            if let Ok((active, name)) = msg.body().deserialize::<(bool, String)>() {
                let opt_name = if active && !name.is_empty() {
                    Some(name)
                } else {
                    None
                };
                on_change(active, opt_name);
            }
        }
    }

    /// Enqueues a multi-protocol download (Torrent / HTTP / Hoster / Debrid) inside `atrium-tvd`.
    pub async fn enqueue_download(&self, payload_json: &str) -> Result<String, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "EnqueueDownload",
                &(payload_json,),
            )
            .await
            .map_err(|e| format!("EnqueueDownload failed: {e}"))?;
        reply
            .body()
            .deserialize::<String>()
            .map_err(|e| format!("decode error: {e}"))
    }

    /// Lists all active, paused, extracting, and finished daemon downloads.
    pub async fn list_downloads(&self) -> Vec<TvdDownloadStatus> {
        let Ok(reply) = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "ListDownloadsJson",
                &(),
            )
            .await
        else {
            return Vec::new();
        };
        let Ok(raw) = reply.body().deserialize::<String>() else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub async fn pause_download(&self, id: &str) -> bool {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "PauseDownload",
                &(id,),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    }

    pub async fn resume_download(&self, id: &str) -> bool {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "ResumeDownload",
                &(id,),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    }

    pub async fn cancel_download(&self, id: &str, delete_files: bool) -> bool {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "CancelDownload",
                &(id, delete_files),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    }

    pub async fn inspect_torrent_files(
        &self,
        magnet_or_url: &str,
    ) -> Result<Vec<TorrentFileEntry>, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "InspectTorrentFilesJson",
                &(magnet_or_url,),
            )
            .await
            .map_err(|e| format!("InspectTorrentFilesJson failed: {e}"))?;
        let raw: String = reply
            .body()
            .deserialize()
            .map_err(|e| format!("decode error: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn set_seeding_policy(&self, stop_on_complete: bool, max_ratio: f64) -> bool {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "SetSeedingPolicy",
                &(stop_on_complete, max_ratio),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    }

    pub async fn get_debrid_config(&self) -> Vec<DebridProviderState> {
        let Ok(reply) = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "GetDebridConfigJson",
                &(),
            )
            .await
        else {
            return Vec::new();
        };
        let Ok(raw) = reply.body().deserialize::<String>() else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub async fn save_debrid_token(
        &self,
        provider: &str,
        token: &str,
        enabled: bool,
    ) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "SaveDebridToken",
                &(provider, token, enabled),
            )
            .await
            .map_err(|e| format!("SaveDebridToken failed: {e}"))?;
        Ok(())
    }

    pub async fn test_debrid_connection(
        &self,
        provider: &str,
    ) -> Result<DebridTestOutcome, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_DOWNLOADS,
                Some(IFACE_DOWNLOADS),
                "TestDebridConnectionJson",
                &(provider,),
            )
            .await
            .map_err(|e| format!("TestDebridConnectionJson failed: {e}"))?;
        let raw: String = reply
            .body()
            .deserialize()
            .map_err(|e| format!("decode error: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }
}

/// Parses feature flags JSON, falling back to Spec §4.3 recommended defaults on error.
#[must_use]
pub fn parse_features_or_default(raw: &str) -> FeatureFlags {
    serde_json::from_str(raw).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_features_or_falls_back_to_spec_defaults() {
        let fallback = parse_features_or_default("not-json");
        assert!(fallback.storefronts);
        assert!(!fallback.holyarrs);

        let custom = parse_features_or_default(
            r#"{"storefronts":true,"auto_upscaling":true,"aio_media_hub":true,"couch_ai":false,"holyarrs":true,"guided_eac_v2":false,"desktop_mode":false,"windows_mode":false,"reduced_motion":true}"#,
        );
        assert!(!custom.couch_ai);
        assert!(custom.holyarrs);
        assert!(custom.reduced_motion);
    }
}
