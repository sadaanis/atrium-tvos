//! Game launcher engine (`org.atrium.GameLauncher`):
//! - Hardware-aware upscaling (`DLSS`, `FSR 4/3.1` + RDNA 3 workaround, `XeSS/XeFG`, user `ANR` slot).
//! - Forced VRS (`RADV_FORCE_VRS=2x2`, AMD RDNA 2+ only).
//! - Anti-Cheat Safe Mode (hard-blocks DLL injection, forces `proton-cachyos-slr`, spatial scaling).
//! - Guided EAC Linux v2 diagnostic parser (`eac-status`) and `BootNext` pending launch flag.

use std::fs;
use std::path::{Path, PathBuf};

use atrium_ipc::dbus::PENDING_LAUNCH_FILE;
use atrium_ipc::{
    AntiCheatReport, AtriumError, EacCheckItem, EacCheckStatus, EacDiagnostic, GpuInfo, GpuVendor,
    LaunchPlan, RefreshPreset, Sharpness, SpatialScaler, UpscalingMode,
};
use serde::{Deserialize, Serialize};
use zbus::interface;

use crate::hardware::probe_gpu_from_sysfs;

/// Known anti-cheat file markers (lowercase substring match on filenames).
const ANTICHEAT_MARKERS: &[(&str, &str, bool)] = &[
    ("easyanticheat_eos", "Easy Anti-Cheat v2", true),
    ("easyanticheat_x64.dll", "Easy Anti-Cheat", true),
    ("easyanticheat.dll", "Easy Anti-Cheat", true),
    ("start_protected_game.exe", "Easy Anti-Cheat", true),
    ("beservice", "BattlEye", false),
    ("beclient", "BattlEye", false),
    ("vgk.sys", "Riot Vanguard", false),
    ("randgrid.sys", "Ricochet", false),
    ("eaanticheat", "EA Javelin", false),
    ("gamemon.des", "nProtect GameGuard", false),
];

/// Manifest persisted while user-imported ANR + OptiScaler symlinks are mounted in a game directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnrSymlinkManifest {
    pub game_dir: PathBuf,
    pub created_links: Vec<PathBuf>,
}

/// Pending game launch flag consumed after rebooting into `linux-cachyos-eac` via `BootNext`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingEacLaunch {
    pub game_id: String,
    pub game_dir: String,
    pub timestamp_unix: u64,
}

/// Scans a game directory (up to depth 3) for anti-cheat binaries.
#[must_use]
pub fn scan_anticheat(game_dir: &Path) -> AntiCheatReport {
    scan_anticheat_depth(game_dir, 3)
}

fn scan_anticheat_depth(dir: &Path, depth: usize) -> AntiCheatReport {
    if depth == 0 {
        return AntiCheatReport::default();
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return AntiCheatReport::default();
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        for &(marker, product, needs_eac_v2) in ANTICHEAT_MARKERS {
            if name.contains(marker) {
                return AntiCheatReport {
                    detected: true,
                    product: product.to_string(),
                    requires_eac_v2_kernel: needs_eac_v2,
                    safe_mode_enforced: true,
                };
            }
        }
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            let nested = scan_anticheat_depth(&entry.path(), depth - 1);
            if nested.detected {
                return nested;
            }
        }
    }
    AntiCheatReport::default()
}

/// Computes the exact Proton variant, environment variables, upscaler, VRS flag, and Safe Mode guards.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn build_launch_plan(
    game_id: &str,
    gpu: &GpuInfo,
    requested_upscaling: UpscalingMode,
    requested_vrs: bool,
    sharpness: Sharpness,
    refresh: RefreshPreset,
    anti_cheat: AntiCheatReport,
    running_eac_kernel: bool,
    output_res: (u32, u32),
) -> LaunchPlan {
    let mut env = Vec::new();
    let mut use_gamescope = false;
    let mut gamescope_args = Vec::new();
    let mut spatial_scaler = SpatialScaler::Off;

    // Strict AMD RDNA 2+ gating for forced half-rate shading (VRS 2x2).
    let enable_vrs_2x2 = requested_vrs && gpu.vendor == GpuVendor::Amd && gpu.supports_vrs_2x2;
    if enable_vrs_2x2 {
        env.push(("RADV_FORCE_VRS".into(), "2x2".into()));
    }

    if anti_cheat.safe_mode_enforced {
        // Hard-block all DLL injection (OptiScaler, ANR, dlssg-to-xefg, lsfg-vk).
        env.push(("PROTON_USE_OPTISCALER".into(), "0".into()));
        env.push(("ATRIUM_SAFE_MODE".into(), "1".into()));

        // Only allow compositor/Gamescope spatial scaling when requested (conservative 85% scale).
        spatial_scaler = match requested_upscaling {
            UpscalingMode::SpatialNis => SpatialScaler::Nis,
            UpscalingMode::Integer => SpatialScaler::Integer,
            UpscalingMode::Off => SpatialScaler::Off,
            _ => SpatialScaler::Fsr1,
        };

        if let Some(flag) = spatial_scaler.gamescope_flag() {
            use_gamescope = true;
            let (out_w, out_h) = output_res;
            let render_w = ((f32::from(out_w as u16)) * 0.85).round() as u32;
            let render_h = ((f32::from(out_h as u16)) * 0.85).round() as u32;
            gamescope_args = vec![
                "-W".into(),
                out_w.to_string(),
                "-H".into(),
                out_h.to_string(),
                "-w".into(),
                render_w.to_string(),
                "-h".into(),
                render_h.to_string(),
                "-r".into(),
                refresh.hz().to_string(),
                "-F".into(),
                flag.into(),
                "--fsr-sharpness".into(),
                sharpness.to_gamescope_fsr_sharpness().to_string(),
            ];
        }

        return LaunchPlan {
            game_id: game_id.to_string(),
            proton_variant: "proton-cachyos-slr".into(),
            effective_upscaling: match spatial_scaler {
                SpatialScaler::Fsr1 => UpscalingMode::SpatialFsr1,
                SpatialScaler::Nis => UpscalingMode::SpatialNis,
                SpatialScaler::Integer => UpscalingMode::Integer,
                SpatialScaler::Off => UpscalingMode::Off,
            },
            env_vars: env,
            use_gamescope,
            gamescope_args,
            spatial_scaler,
            sharpness,
            refresh_preset: refresh,
            enable_vrs_2x2,
            requires_eac_reboot: anti_cheat.requires_eac_v2_kernel && !running_eac_kernel,
            anti_cheat,
            anr_symlinks_applied: false,
        };
    }

    let effective_upscaling = match requested_upscaling {
        UpscalingMode::Auto => {
            if gpu.supports_dlss {
                UpscalingMode::Dlss
            } else if gpu.supports_fsr4 {
                UpscalingMode::Fsr4
            } else if gpu.supports_xess {
                UpscalingMode::XeSs
            } else {
                UpscalingMode::SpatialFsr1
            }
        }
        other => other,
    };

    match effective_upscaling {
        UpscalingMode::Dlss => {
            env.push(("PROTON_DLSS_UPGRADE".into(), "1".into()));
            env.push((
                "DXVK_NVAPI_DRS_SETTINGS".into(),
                "ngx_dlss_sr_override=on".into(),
            ));
        }
        UpscalingMode::Fsr4 => {
            env.push(("PROTON_FSR4_UPGRADE".into(), "1".into()));
            if gpu.needs_rdna3_wmma_workaround {
                env.push(("DXIL_SPIRV_CONFIG".into(), "wmma_rdna3_workaround".into()));
            }
        }
        UpscalingMode::XeSs => {
            env.push(("PROTON_USE_OPTISCALER".into(), "1".into()));
            env.push(("ATRIUM_OPTISCALER_DX12".into(), "xess".into()));
            env.push(("ATRIUM_OPTISCALER_FG".into(), "dlssg-to-xefg".into()));
        }
        UpscalingMode::AnrUserPlugin => {
            // Disables built-in OptiScaler hook so user-imported ANR + OptiScaler pack runs cleanly.
            env.push(("PROTON_USE_OPTISCALER".into(), "0".into()));
            env.push(("ATRIUM_ANR_PLUGIN".into(), "1".into()));
        }
        UpscalingMode::SpatialFsr1 => {
            spatial_scaler = SpatialScaler::Fsr1;
        }
        UpscalingMode::SpatialNis => {
            spatial_scaler = SpatialScaler::Nis;
        }
        UpscalingMode::Integer => {
            spatial_scaler = SpatialScaler::Integer;
        }
        UpscalingMode::Off | UpscalingMode::Auto => {}
    }

    LaunchPlan {
        game_id: game_id.to_string(),
        proton_variant: "proton-cachyos".into(),
        effective_upscaling,
        env_vars: env,
        use_gamescope,
        gamescope_args,
        spatial_scaler,
        sharpness,
        refresh_preset: refresh,
        enable_vrs_2x2,
        anti_cheat,
        anr_symlinks_applied: effective_upscaling == UpscalingMode::AnrUserPlugin,
        requires_eac_reboot: false,
    }
}

/// Symlinks user-imported ANR files into `game_dir` and returns a manifest for clean removal.
#[cfg(unix)]
pub fn mount_anr_symlinks(
    plugin_dir: &Path,
    game_dir: &Path,
) -> Result<AnrSymlinkManifest, AtriumError> {
    let entries = fs::read_dir(plugin_dir).map_err(|e| {
        AtriumError::NotFound(format!("ANR plugin dir {}: {e}", plugin_dir.display()))
    })?;
    let mut created_links = Vec::new();
    for entry in entries.flatten() {
        let src = entry.path();
        let dst = game_dir.join(entry.file_name());
        if dst.exists() || dst.symlink_metadata().is_ok() {
            continue;
        }
        std::os::unix::fs::symlink(&src, &dst).map_err(|e| {
            AtriumError::System(format!("failed to symlink {}: {e}", dst.display()))
        })?;
        created_links.push(dst);
    }
    Ok(AnrSymlinkManifest {
        game_dir: game_dir.to_path_buf(),
        created_links,
    })
}

/// Atomically removes only the symlinks previously recorded in `manifest`.
pub fn unmount_anr_symlinks(manifest: &AnrSymlinkManifest) {
    for link in &manifest.created_links {
        if link
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            let _ = fs::remove_file(link);
        }
    }
}

/// Parses raw stdout from `/usr/bin/eac-status` into a structured `EacDiagnostic`.
#[must_use]
pub fn parse_eac_status(output: &str, running_eac_kernel: bool, has_luks: bool) -> EacDiagnostic {
    let mut checks: Vec<EacCheckItem> = Vec::new();
    let mut failed_count = 0u32;
    let mut warning_count = 0u32;
    let mut secure_boot_enabled = false;
    let mut setup_mode_disabled = false;
    let mut tpm2_present = false;
    let mut iommu_active = false;

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if let Some(msg) = line.strip_prefix("[ OK ]") {
            let clean = msg.trim().to_string();
            let lower = clean.to_ascii_lowercase();
            if lower.contains("secure boot is enabled") {
                secure_boot_enabled = true;
            }
            if lower.contains("setup mode is disabled") {
                setup_mode_disabled = true;
            }
            if lower.contains("tpm 2.0") {
                tpm2_present = true;
            }
            if lower.contains("iommu") {
                iommu_active = true;
            }
            checks.push(EacCheckItem {
                status: EacCheckStatus::Ok,
                message: clean,
                hint: String::new(),
            });
        } else if let Some(msg) = line.strip_prefix("[FAIL]") {
            failed_count = failed_count.saturating_add(1);
            checks.push(EacCheckItem {
                status: EacCheckStatus::Fail,
                message: msg.trim().to_string(),
                hint: String::new(),
            });
        } else if let Some(msg) = line.strip_prefix("[WARN]") {
            warning_count = warning_count.saturating_add(1);
            checks.push(EacCheckItem {
                status: EacCheckStatus::Warn,
                message: msg.trim().to_string(),
                hint: String::new(),
            });
        } else if !line.is_empty()
            && raw_line.starts_with("       ")
            && let Some(last) = checks.last_mut()
        {
            last.hint = line.to_string();
        }
    }

    EacDiagnostic {
        ready: failed_count == 0,
        secure_boot_enabled,
        setup_mode_disabled,
        tpm2_present,
        iommu_active,
        luks_or_bitlocker_warning: has_luks,
        running_eac_kernel,
        failed_count,
        warning_count,
        checks,
    }
}

/// Persists a pending game launch flag consumed on next boot into `linux-cachyos-eac`.
pub fn write_pending_eac_launch(
    path: &Path,
    pending: &PendingEacLaunch,
) -> Result<(), AtriumError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AtriumError::System(format!("failed to create state dir: {e}")))?;
    }
    let data = serde_json::to_vec_pretty(pending)
        .map_err(|e| AtriumError::System(format!("failed to encode pending launch: {e}")))?;
    fs::write(path, data)
        .map_err(|e| AtriumError::System(format!("failed to write pending launch: {e}")))
}

/// Reads and clears the pending EAC launch flag if present.
pub fn take_pending_eac_launch(path: &Path) -> Option<PendingEacLaunch> {
    let raw = fs::read_to_string(path).ok()?;
    let parsed = serde_json::from_str(&raw).ok()?;
    let _ = fs::remove_file(path);
    Some(parsed)
}

/// D-Bus service implementing `org.atrium.GameLauncher`.
#[derive(Debug, Default)]
pub struct GameLauncherService {
    active_client: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl GameLauncherService {
    #[must_use]
    pub fn new() -> Self {
        Self {
            active_client: std::sync::Arc::new(std::sync::Mutex::new(None)),
        }
    }

    fn set_active_client_state(&self, client_name: &str, active: bool) {
        if let Ok(mut guard) = self.active_client.lock() {
            *guard = if active && !client_name.trim().is_empty() {
                Some(client_name.trim().to_string())
            } else {
                None
            };
        }
    }

    fn active_client_snapshot(&self) -> (bool, Option<String>) {
        self.active_client
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .map_or((false, None), |name| (true, Some(name)))
    }
}

#[interface(name = "org.atrium.GameLauncher")]
impl GameLauncherService {
    /// Builds and returns a JSON-serialized `LaunchPlan` for a game directory.
    fn plan_launch(
        &self,
        game_id: &str,
        game_dir: &str,
        upscaling_mode: &str,
        force_vrs: bool,
        sharpness: u8,
    ) -> zbus::fdo::Result<String> {
        let gpu = probe_gpu_from_sysfs(Path::new("/sys/class/drm"));
        let mode = match upscaling_mode.trim().to_ascii_lowercase().as_str() {
            "dlss" => UpscalingMode::Dlss,
            "fsr4" | "fsr" => UpscalingMode::Fsr4,
            "xess" => UpscalingMode::XeSs,
            "anr" => UpscalingMode::AnrUserPlugin,
            "spatial_fsr1" => UpscalingMode::SpatialFsr1,
            "spatial_nis" => UpscalingMode::SpatialNis,
            "integer" => UpscalingMode::Integer,
            "off" => UpscalingMode::Off,
            _ => UpscalingMode::Auto,
        };
        let ac = scan_anticheat(Path::new(game_dir));
        let running_eac = fs::read_to_string("/proc/sys/kernel/osrelease")
            .is_ok_and(|s| s.to_ascii_lowercase().contains("eac"));
        let plan = build_launch_plan(
            game_id,
            &gpu,
            mode,
            force_vrs,
            Sharpness::clamped(sharpness),
            RefreshPreset::Hz60,
            ac,
            running_eac,
            (1920, 1080),
        );
        serde_json::to_string(&plan)
            .map_err(|e| zbus::fdo::Error::Failed(format!("failed to serialize launch plan: {e}")))
    }

    /// Runs `/usr/bin/eac-status` if available and returns structured `EacDiagnostic` JSON.
    fn eac_status_json(&self) -> String {
        let output = std::process::Command::new("/usr/bin/eac-status")
            .output()
            .ok()
            .map(|o| {
                let mut text = String::from_utf8_lossy(&o.stdout).to_string();
                text.push_str(&String::from_utf8_lossy(&o.stderr));
                text
            })
            .unwrap_or_else(|| "[FAIL] eac-status unavailable or requires root".to_string());
        let running_eac = fs::read_to_string("/proc/sys/kernel/osrelease")
            .is_ok_and(|s| s.to_ascii_lowercase().contains("eac"));
        let diag = parse_eac_status(&output, running_eac, false);
        serde_json::to_string(&diag).unwrap_or_else(|_| "{}".to_string())
    }

    /// Takes any pending EAC launch flag persisted before reboot.
    fn take_pending_eac_launch_json(&self) -> String {
        take_pending_eac_launch(Path::new(PENDING_LAUNCH_FILE))
            .and_then(|p| serde_json::to_string(&p).ok())
            .unwrap_or_default()
    }

    /// Writes a pending EAC launch flag consumed after rebooting into `linux-cachyos-eac`.
    fn queue_pending_eac_launch(
        &self,
        game_id: &str,
        game_dir: &str,
        timestamp_unix: u64,
    ) -> zbus::fdo::Result<()> {
        let pending = PendingEacLaunch {
            game_id: game_id.to_string(),
            game_dir: game_dir.to_string(),
            timestamp_unix,
        };
        write_pending_eac_launch(Path::new(PENDING_LAUNCH_FILE), &pending)
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// Mounts user-imported ANR plugin symlinks and returns a JSON manifest for clean rollback.
    fn mount_anr_plugin(&self, plugin_dir: &str, game_dir: &str) -> zbus::fdo::Result<String> {
        let manifest = mount_anr_symlinks(Path::new(plugin_dir), Path::new(game_dir))
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        serde_json::to_string(&manifest)
            .map_err(|e| zbus::fdo::Error::Failed(format!("serialization error: {e}")))
    }

    /// Removes only the ANR symlinks recorded in a manifest JSON.
    fn unmount_anr_plugin(&self, manifest_json: &str) -> zbus::fdo::Result<()> {
        let manifest: AnrSymlinkManifest = serde_json::from_str(manifest_json)
            .map_err(|e| zbus::fdo::Error::InvalidArgs(format!("invalid manifest JSON: {e}")))?;
        unmount_anr_symlinks(&manifest);
        Ok(())
    }

    /// Returns Steam background warm-up argv (`steam -silent`).
    fn steam_warmup_args(&self) -> Vec<String> {
        crate::steam::steam_warmup_command()
    }

    /// Returns Steam store deep-link argv (`steam steam://store/<appid>`).
    fn steam_store_args(&self, appid: u32) -> Vec<String> {
        crate::steam::steam_store_command(appid)
    }

    /// Returns Steam Big Picture argv (`steam -gamepadui`, avoiding `-steamos3` unless mapped).
    fn steam_big_picture_args(&self, steamos_session_select_mapped: bool) -> Vec<String> {
        crate::steam::steam_big_picture_command(steamos_session_select_mapped)
    }

    /// Updates the currently active fullscreen game, emulator, or media client and emits
    /// `ActiveClientChanged` so `AtriumShell` suspends wallpapers to 0% GPU/CPU overhead.
    async fn set_active_client(
        &self,
        #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>,
        client_name: &str,
        active: bool,
    ) -> zbus::fdo::Result<()> {
        self.set_active_client_state(client_name, active);
        Self::active_client_changed(&emitter, active, client_name)
            .await
            .map_err(|e| zbus::fdo::Error::Failed(format!("signal emit failed: {e}")))
    }

    /// Returns JSON `{"active": bool, "client_name": Option<String>}`.
    fn active_client_json(&self) -> String {
        let (active, client_name) = self.active_client_snapshot();
        serde_json::json!({
            "active": active,
            "client_name": client_name,
        })
        .to_string()
    }

    #[zbus(signal)]
    async fn active_client_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        active: bool,
        client_name: &str,
    ) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::classify_gpu;

    #[test]
    fn upscaling_matrix_covers_nvidia_amd_rdna3_intel() {
        let rtx = classify_gpu("0x10de", "0x2684", "nvidia");
        let plan_nv = build_launch_plan(
            "g1",
            &rtx,
            UpscalingMode::Auto,
            true,
            Sharpness::clamped(60),
            RefreshPreset::Hz60,
            AntiCheatReport::default(),
            false,
            (1920, 1080),
        );
        assert_eq!(plan_nv.effective_upscaling, UpscalingMode::Dlss);
        assert!(!plan_nv.enable_vrs_2x2);
        assert!(
            plan_nv
                .env_vars
                .iter()
                .any(|(k, v)| k == "PROTON_DLSS_UPGRADE" && v == "1")
        );

        let rdna3 = classify_gpu("0x1002", "0x744c", "amdgpu");
        let plan_amd = build_launch_plan(
            "g2",
            &rdna3,
            UpscalingMode::Auto,
            true,
            Sharpness::clamped(70),
            RefreshPreset::Hz60,
            AntiCheatReport::default(),
            false,
            (1920, 1080),
        );
        assert_eq!(plan_amd.effective_upscaling, UpscalingMode::Fsr4);
        assert!(plan_amd.enable_vrs_2x2);
        assert!(
            plan_amd
                .env_vars
                .iter()
                .any(|(k, _)| k == "DXIL_SPIRV_CONFIG")
        );
        assert!(
            plan_amd
                .env_vars
                .iter()
                .any(|(k, v)| k == "RADV_FORCE_VRS" && v == "2x2")
        );

        let arc = classify_gpu("0x8086", "0x64a0", "xe");
        let plan_intel = build_launch_plan(
            "g3",
            &arc,
            UpscalingMode::Auto,
            true,
            Sharpness::clamped(50),
            RefreshPreset::Hz60,
            AntiCheatReport::default(),
            false,
            (1920, 1080),
        );
        assert_eq!(plan_intel.effective_upscaling, UpscalingMode::XeSs);
        assert!(!plan_intel.enable_vrs_2x2);
        assert!(
            plan_intel
                .env_vars
                .iter()
                .any(|(k, v)| k == "PROTON_USE_OPTISCALER" && v == "1")
        );
    }

    #[test]
    fn anticheat_safe_mode_blocks_injection_and_requests_eac_reboot() {
        let rtx = classify_gpu("0x10de", "0x2684", "nvidia");
        let ac = AntiCheatReport {
            detected: true,
            product: "Easy Anti-Cheat v2".into(),
            requires_eac_v2_kernel: true,
            safe_mode_enforced: true,
        };
        let plan = build_launch_plan(
            "fortnite",
            &rtx,
            UpscalingMode::AnrUserPlugin,
            false,
            Sharpness::clamped(75),
            RefreshPreset::Hz60,
            ac,
            false,
            (1920, 1080),
        );
        assert_eq!(plan.proton_variant, "proton-cachyos-slr");
        assert!(!plan.anr_symlinks_applied);
        assert!(plan.requires_eac_reboot);
        assert!(plan.use_gamescope);
        assert!(
            plan.env_vars
                .iter()
                .any(|(k, v)| k == "PROTON_USE_OPTISCALER" && v == "0")
        );
        assert!(
            plan.gamescope_args
                .windows(2)
                .any(|w| w == ["--fsr-sharpness", "5"])
        );
    }

    #[test]
    fn anr_symlink_lifecycle_cleans_up_only_created_links() {
        let base = std::env::temp_dir().join(format!("atrium-anr-test-{}", std::process::id()));
        let plugin = base.join("plugin");
        let game = base.join("game");
        let _ = fs::remove_dir_all(&base);
        assert!(fs::create_dir_all(&plugin).is_ok());
        assert!(fs::create_dir_all(&game).is_ok());
        assert!(fs::write(plugin.join("anr.dll"), b"stub").is_ok());
        assert!(fs::write(game.join("game.exe"), b"exe").is_ok());

        let manifest = mount_anr_symlinks(&plugin, &game);
        assert!(manifest.is_ok());
        assert!(game.join("anr.dll").symlink_metadata().is_ok());
        if let Ok(m) = manifest {
            unmount_anr_symlinks(&m);
        }
        assert!(game.join("anr.dll").symlink_metadata().is_err());
        assert!(game.join("game.exe").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn parses_real_eac_status_output_and_pending_flag() {
        let sample = "\
[ OK ] Secure Boot is enabled
[FAIL] Firmware is in Setup Mode
       Enter UEFI/BIOS and clear/enroll keys.
[ OK ] TPM 2.0 found
[ OK ] IOMMU enabled
[WARN] Custom db key missing
";
        let diag = parse_eac_status(sample, false, true);
        assert!(!diag.ready);
        assert!(diag.secure_boot_enabled);
        assert!(!diag.setup_mode_disabled);
        assert!(diag.tpm2_present);
        assert!(diag.iommu_active);
        assert!(diag.luks_or_bitlocker_warning);
        assert_eq!(diag.failed_count, 1);
        assert_eq!(diag.warning_count, 1);
        assert!(diag.checks[1].hint.contains("UEFI/BIOS"));

        let flag_path =
            std::env::temp_dir().join(format!("atrium-eac-flag-{}.json", std::process::id()));
        let pending = PendingEacLaunch {
            game_id: "steam:12345".into(),
            game_dir: "/var/lib/atrium/games/test".into(),
            timestamp_unix: 123456,
        };
        assert!(write_pending_eac_launch(&flag_path, &pending).is_ok());
        assert_eq!(take_pending_eac_launch(&flag_path), Some(pending));
        assert!(!flag_path.exists());
    }

    #[test]
    fn active_client_state_defaults_inactive_and_toggles_cleanly() {
        let svc = GameLauncherService::new();
        let initial: serde_json::Value =
            serde_json::from_str(&svc.active_client_json()).unwrap_or_default();
        assert_eq!(initial["active"], false);
        assert!(initial["client_name"].is_null());

        svc.set_active_client_state("Operation: Harsh Doorstop", true);
        let active: serde_json::Value =
            serde_json::from_str(&svc.active_client_json()).unwrap_or_default();
        assert_eq!(active["active"], true);
        assert_eq!(active["client_name"], "Operation: Harsh Doorstop");

        svc.set_active_client_state("", false);
        let cleared: serde_json::Value =
            serde_json::from_str(&svc.active_client_json()).unwrap_or_default();
        assert_eq!(cleared["active"], false);
        assert!(cleared["client_name"].is_null());
    }
}
