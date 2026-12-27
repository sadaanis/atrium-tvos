//! Async D-Bus client connecting `AtriumShell` to `atrium-tvd` (`org.atrium.Tvd`).
//!
//! Tries the system bus first, then the session bus (non-root dev mode),
//! and gracefully falls back to clean offline defaults if `atrium-tvd` is not running.

use atrium_ipc::dbus::{
    BUS_TVD, IFACE_COMPAT, IFACE_DOWNLOADS, IFACE_EMULATORS, IFACE_GAME_LAUNCHER, IFACE_HARDWARE,
    IFACE_MEDIA, IFACE_SYSTEM, IFACE_USER_MANAGER, PATH_COMPAT, PATH_DOWNLOADS, PATH_EMULATORS,
    PATH_GAME_LAUNCHER, PATH_HARDWARE, PATH_MEDIA, PATH_SYSTEM, PATH_USER_MANAGER,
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

/// Host Linux gaming tool availability returned by `org.atrium.Compat.ProbeCompatToolsJson`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct HostCompatTools {
    pub legendary: bool,
    pub legendary_path: Option<String>,
    pub umu_run: bool,
    pub umu_run_path: Option<String>,
    pub winetricks: bool,
    pub gamemoderun: bool,
    pub mangohud: bool,
    pub gamescope: bool,
}

/// Isolated Legendary / Epic auth state returned by `GetEpicStatusJson`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EpicAuthStatus {
    pub legendary_installed: bool,
    pub legendary_path: Option<String>,
    pub config_dir: String,
    pub authenticated: bool,
    pub display_name: Option<String>,
    pub account_id: Option<String>,
    pub login_url: String,
}

/// Epic owned/installed game row returned by `SyncEpicLibraryJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EpicGameInfo {
    pub app_name: String,
    pub title: String,
    pub installed: bool,
    pub install_path: Option<String>,
    pub install_size: u64,
    pub version: Option<String>,
    pub update_available: bool,
    pub executable: Option<String>,
    pub cover_url: Option<String>,
}

/// Installed local Proton tool returned by `ListInstalledProtonsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InstalledProton {
    pub name: String,
    pub path: String,
    pub is_default: bool,
    pub removable: bool,
}

/// GitHub Proton release entry returned by `FetchProtonReleasesJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProtonRelease {
    pub repo: String,
    pub family: String,
    pub tag: String,
    pub published_date: String,
    pub download_url: String,
    pub sha512_url: Option<String>,
    pub size_bytes: u64,
    pub installed: bool,
}

/// Candidate mount root returned by `ListScanRootsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ScanRoot {
    pub label: String,
    pub path: String,
}

/// Discovered game row returned by `ScanDriveJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DiscoveredGame {
    pub id: String,
    pub source: String,
    pub external_id: String,
    pub title: String,
    pub install_path: String,
    pub executable: Option<String>,
}

/// Live background progress row returned by `ListCompatJobsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CompatJobStatus {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub progress: f32,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub detail: String,
    pub error: Option<String>,
}

/// First-class emulator status returned by `org.atrium.Emulators.ListEmulatorsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmulatorStatus {
    pub id: String,
    pub name: String,
    pub systems_label: String,
    pub description: String,
    pub installed: bool,
    pub install_source: String,
    pub target: Option<String>,
    pub flatpak_id: Option<String>,
    pub input_profile: String,
}

/// Physical disc inside a grouped ROM entry.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DiscEntry {
    pub index: u32,
    pub label: String,
    pub path: String,
}

/// Candidate match returned by `RematchRomSearchJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RomMatchCandidate {
    pub title: String,
    pub platform: String,
    pub box_art_url: String,
    pub launchbox_id: Option<String>,
}

/// PS2 `.ps2` memory card metadata returned by `ListPs2MemcardsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Ps2MemcardInfo {
    pub name: String,
    pub path: String,
    pub size_mb: u32,
    pub formatted: bool,
    pub modified_unix: u64,
}

/// PS4 `.pkg` header inspection result returned by `InspectPs4PkgJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Ps4PkgInfo {
    pub path: String,
    pub content_id: String,
    pub title_id: String,
    pub is_update: bool,
    pub size_bytes: u64,
}

/// Native PC recompilation port status returned by `ListRecompsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecompStatus {
    pub slug: String,
    pub name: String,
    pub source_console: String,
    pub github_repo: String,
    pub required_extensions: Vec<String>,
    pub description: String,
    pub installed: bool,
    pub version: Option<String>,
    pub binary_path: Option<String>,
    pub rom_asset_path: Option<String>,
    pub verified: bool,
}

/// Live background progress row returned by `ListEmulatorJobsJson`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmulatorJobStatus {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub progress: f32,
    pub detail: String,
    pub error: Option<String>,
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

    pub async fn probe_compat_tools(&self) -> HostCompatTools {
        self.call_compat_json("ProbeCompatToolsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn get_epic_status(&self) -> EpicAuthStatus {
        self.call_compat_json("GetEpicStatusJson")
            .await
            .unwrap_or_default()
    }

    pub async fn install_legendary(&self) -> Result<String, String> {
        self.call_compat_str("InstallLegendary", &()).await
    }

    pub async fn epic_auth_with_code(&self, code: &str) -> Result<EpicAuthStatus, String> {
        let raw = self.call_compat_str("EpicAuthWithCode", &(code,)).await?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn epic_sign_out(&self) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_COMPAT,
                Some(IFACE_COMPAT),
                "EpicSignOut",
                &(),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("EpicSignOut failed: {e}"))
    }

    pub async fn sync_epic_library(&self) -> Result<Vec<EpicGameInfo>, String> {
        let raw = self.call_compat_str("SyncEpicLibraryJson", &()).await?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn install_epic_game(
        &self,
        app_name: &str,
        title: &str,
        install_dir: &str,
    ) -> Result<String, String> {
        self.call_compat_str("InstallEpicGame", &(app_name, title, install_dir))
            .await
    }

    pub async fn verify_epic_game(&self, app_name: &str, title: &str) -> Result<String, String> {
        self.call_compat_str("VerifyEpicGame", &(app_name, title))
            .await
    }

    pub async fn launch_epic_game(&self, app_name: &str, title: &str) -> Result<String, String> {
        self.call_compat_str("LaunchEpicGame", &(app_name, title))
            .await
    }

    pub async fn launch_with_umu(&self, payload_json: &str) -> Result<String, String> {
        self.call_compat_str("LaunchWithUmu", &(payload_json,))
            .await
    }

    pub async fn run_winetricks(&self, game_key: &str, verb: &str) -> Result<String, String> {
        self.call_compat_str("RunWinetricks", &(game_key, verb))
            .await
    }

    pub async fn list_installed_protons(&self) -> Vec<InstalledProton> {
        self.call_compat_json("ListInstalledProtonsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn set_default_proton(&self, name: &str) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_COMPAT,
                Some(IFACE_COMPAT),
                "SetDefaultProton",
                &(name,),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("SetDefaultProton failed: {e}"))
    }

    pub async fn fetch_proton_releases(&self) -> Result<Vec<ProtonRelease>, String> {
        let raw = self.call_compat_str("FetchProtonReleasesJson", &()).await?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn install_proton_release(
        &self,
        tag: &str,
        download_url: &str,
        sha512_url: &str,
    ) -> Result<String, String> {
        self.call_compat_str("InstallProtonRelease", &(tag, download_url, sha512_url))
            .await
    }

    pub async fn remove_proton_version(&self, name: &str) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_COMPAT,
                Some(IFACE_COMPAT),
                "RemoveProtonVersion",
                &(name,),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("RemoveProtonVersion failed: {e}"))
    }

    pub async fn list_scan_roots(&self) -> Vec<ScanRoot> {
        self.call_compat_json("ListScanRootsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn scan_drive(&self, path: &str) -> Result<Vec<DiscoveredGame>, String> {
        let raw = self.call_compat_str("ScanDriveJson", &(path,)).await?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn import_discovered_games(&self, games: &[DiscoveredGame]) -> Result<u32, String> {
        let payload = serde_json::to_string(games).map_err(|e| e.to_string())?;
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_COMPAT,
                Some(IFACE_COMPAT),
                "ImportDiscoveredGamesJson",
                &(payload,),
            )
            .await
            .map_err(|e| format!("ImportDiscoveredGamesJson failed: {e}"))?;
        reply
            .body()
            .deserialize::<u32>()
            .map_err(|e| format!("decode error: {e}"))
    }

    pub async fn list_compat_jobs(&self) -> Vec<CompatJobStatus> {
        self.call_compat_json("ListCompatJobsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn cancel_compat_job(&self, id: &str) -> bool {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_COMPAT,
                Some(IFACE_COMPAT),
                "CancelCompatJob",
                &(id,),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    }

    async fn call_compat_str<B: serde::Serialize + zbus::zvariant::DynamicType>(
        &self,
        method: &str,
        body: &B,
    ) -> Result<String, String> {
        let reply = self
            .conn
            .call_method(Some(BUS_TVD), PATH_COMPAT, Some(IFACE_COMPAT), method, body)
            .await
            .map_err(|e| format!("{method} failed: {e}"))?;
        reply
            .body()
            .deserialize::<String>()
            .map_err(|e| format!("decode error: {e}"))
    }

    async fn call_compat_json<T: serde::de::DeserializeOwned>(&self, method: &str) -> Option<T> {
        let raw = self.call_compat_str(method, &()).await.ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub async fn list_emulators(&self) -> Vec<EmulatorStatus> {
        self.call_emu_json("ListEmulatorsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn install_emulator(&self, id: &str) -> Result<String, String> {
        self.call_emu_str("InstallEmulator", &(id,)).await
    }

    pub async fn get_rom_root(&self) -> String {
        self.call_emu_str("GetRomRoot", &())
            .await
            .unwrap_or_default()
    }

    pub async fn set_rom_root(&self, path: &str) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                "SetRomRoot",
                &(path,),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("SetRomRoot failed: {e}"))
    }

    pub async fn scan_roms(&self, path: &str) -> Result<Vec<atrium_db::RomEntryRecord>, String> {
        let _ = self.call_emu_str("ScanRomsJson", &(path,)).await?;
        Ok(self.list_roms().await)
    }

    pub async fn list_roms(&self) -> Vec<atrium_db::RomEntryRecord> {
        self.call_emu_json("ListRomsJson").await.unwrap_or_default()
    }

    pub async fn rematch_rom_search(&self, query: &str, system: &str) -> Vec<RomMatchCandidate> {
        let Ok(raw) = self
            .call_emu_str("RematchRomSearchJson", &(query, system))
            .await
        else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub async fn apply_rom_match(
        &self,
        rom_id: &str,
        matched_title: &str,
        box_art_url: &str,
        launchbox_id: &str,
    ) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                "ApplyRomMatch",
                &(rom_id, matched_title, box_art_url, launchbox_id),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("ApplyRomMatch failed: {e}"))
    }

    pub async fn set_rom_active_disc(&self, rom_id: &str, disc_idx: u32) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                "SetRomActiveDisc",
                &(rom_id, disc_idx),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("SetRomActiveDisc failed: {e}"))
    }

    pub async fn assign_ps2_memcard(&self, rom_id: &str, memcard_name: &str) -> Result<(), String> {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                "AssignPs2Memcard",
                &(rom_id, memcard_name),
            )
            .await
            .map(|_| ())
            .map_err(|e| format!("AssignPs2Memcard failed: {e}"))
    }

    pub async fn launch_rom(&self, rom_id: &str) -> Result<String, String> {
        self.call_emu_str("LaunchRom", &(rom_id,)).await
    }

    pub async fn list_ps2_memcards(&self) -> Vec<Ps2MemcardInfo> {
        self.call_emu_json("ListPs2MemcardsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn create_ps2_memcard(
        &self,
        name: &str,
        size_mb: u32,
    ) -> Result<Ps2MemcardInfo, String> {
        let raw = self
            .call_emu_str("CreatePs2Memcard", &(name, size_mb))
            .await?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn backup_ps2_memcard(&self, path: &str) -> Result<String, String> {
        self.call_emu_str("BackupPs2Memcard", &(path,)).await
    }

    pub async fn inspect_ps4_pkg(&self, path: &str) -> Result<Ps4PkgInfo, String> {
        let raw = self.call_emu_str("InspectPs4PkgJson", &(path,)).await?;
        serde_json::from_str(&raw).map_err(|e| format!("parse error: {e}"))
    }

    pub async fn install_ps4_pkg(
        &self,
        base_path: &str,
        update_path: &str,
    ) -> Result<String, String> {
        self.call_emu_str("InstallPs4Pkg", &(base_path, update_path))
            .await
    }

    pub async fn list_recomps(&self) -> Vec<RecompStatus> {
        self.call_emu_json("ListRecompsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn install_recomp(&self, slug: &str) -> Result<String, String> {
        self.call_emu_str("InstallRecomp", &(slug,)).await
    }

    pub async fn verify_recomp_asset(
        &self,
        slug: &str,
        asset_path: &str,
    ) -> Result<String, String> {
        self.call_emu_str("VerifyRecompAsset", &(slug, asset_path))
            .await
    }

    pub async fn launch_recomp(&self, slug: &str) -> Result<String, String> {
        self.call_emu_str("LaunchRecomp", &(slug,)).await
    }

    pub async fn list_emulator_jobs(&self) -> Vec<EmulatorJobStatus> {
        self.call_emu_json("ListEmulatorJobsJson")
            .await
            .unwrap_or_default()
    }

    pub async fn cancel_emulator_job(&self, id: &str) -> bool {
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                "CancelEmulatorJob",
                &(id,),
            )
            .await
            .ok()
            .and_then(|r| r.body().deserialize::<bool>().ok())
            .unwrap_or(false)
    }

    async fn call_emu_str<B: serde::Serialize + zbus::zvariant::DynamicType>(
        &self,
        method: &str,
        body: &B,
    ) -> Result<String, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                method,
                body,
            )
            .await
            .map_err(|e| format!("{method} failed: {e}"))?;
        reply
            .body()
            .deserialize::<String>()
            .map_err(|e| format!("decode error: {e}"))
    }

    async fn call_emu_json<T: serde::de::DeserializeOwned>(&self, method: &str) -> Option<T> {
        let raw = self.call_emu_str(method, &()).await.ok()?;
        serde_json::from_str(&raw).ok()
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
