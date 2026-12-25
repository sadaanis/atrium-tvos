//! Core strongly typed DTOs and invariant-enforcing enums for Atrium TVOS.

use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

use crate::error::AtriumError;

/// Explicit 4-plane scene graph layers managed by `atrium-compositor`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type,
)]
#[repr(u8)]
pub enum CompositorPlane {
    /// Active fullscreen game (native Wayland, XWayland, or micro-gamescope), Moonfin, or Steam BPM.
    Content = 0,
    /// `AtriumShell` (`gpui-ce`) Home, Store, Settings, and Greeter.
    Shell = 1,
    /// Tauri/WebKitGTK Epic Checkout, QR dialogs, and system prompts.
    Modal = 2,
    /// Detached Liquid Glass right sidebar and optional TV bottom quick-action pill.
    Overlay = 3,
}

impl CompositorPlane {
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn traps_input_from_content(self) -> bool {
        matches!(self, Self::Modal | Self::Overlay)
    }
}

/// Built-in compositor / micro-gamescope spatial scaling algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum SpatialScaler {
    #[default]
    Off,
    Fsr1,
    Nis,
    Integer,
}

impl SpatialScaler {
    #[must_use]
    pub const fn gamescope_flag(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Fsr1 => Some("fsr"),
            Self::Nis => Some("nis"),
            Self::Integer => Some("integer"),
        }
    }
}

/// Validated sharpness slider in the normalized `0..=100` range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Sharpness(u8);

impl Default for Sharpness {
    fn default() -> Self {
        Self(60)
    }
}

impl Sharpness {
    /// Construct a validated sharpness value in `0..=100`.
    pub fn try_new(value: u8) -> Result<Self, AtriumError> {
        if value > 100 {
            return Err(AtriumError::InvalidSharpness(value));
        }
        Ok(Self(value))
    }

    /// Construct a sharpness value clamped to `0..=100`.
    #[must_use]
    pub const fn clamped(value: u8) -> Self {
        if value > 100 { Self(100) } else { Self(value) }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// Converts normalized `0..=100` (0 = softest, 100 = sharpest) into
    /// Gamescope's inverted `--fsr-sharpness` CLI scale (`20` = softest, `0` = sharpest).
    #[must_use]
    pub fn to_gamescope_fsr_sharpness(self) -> u8 {
        let inverted = 20.0 - (f32::from(self.0) / 100.0) * 20.0;
        inverted.round().clamp(0.0, 20.0) as u8
    }

    /// Returns normalized `0.0..=1.0` shader uniform value.
    #[must_use]
    pub fn as_unit_float(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

/// Supported compositor refresh rate and frame-pacing presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum RefreshPreset {
    Hz30,
    Hz40,
    #[default]
    Hz60,
    Hz90,
    Hz120,
}

impl RefreshPreset {
    #[must_use]
    pub const fn hz(self) -> u32 {
        match self {
            Self::Hz30 => 30,
            Self::Hz40 => 40,
            Self::Hz60 => 60,
            Self::Hz90 => 90,
            Self::Hz120 => 120,
        }
    }

    #[must_use]
    pub const fn frame_budget_us(self) -> u64 {
        match self {
            Self::Hz30 => 33_333,
            Self::Hz40 => 25_000,
            Self::Hz60 => 16_667,
            Self::Hz90 => 11_111,
            Self::Hz120 => 8_333,
        }
    }
}

/// Allowed OS profile types. Steam and Epic are intentionally unrepresentable here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum ProfileKind {
    Local,
    Hydra,
    DecentralizedAtriumId,
    Hybrid,
}

impl ProfileKind {
    /// Parses a profile kind string, explicitly rejecting Steam and Epic.
    pub fn parse_strict(raw: &str) -> Result<Self, AtriumError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" => Ok(Self::Local),
            "hydra" => Ok(Self::Hydra),
            "decentralized" | "atrium_id" | "atrium-id" | "decentralized_atrium_id" => {
                Ok(Self::DecentralizedAtriumId)
            }
            "hybrid" => Ok(Self::Hybrid),
            "steam" | "epic" | "epic_games" | "epicgames" => {
                Err(AtriumError::ForbiddenLoginProvider(raw.to_string()))
            }
            other => Err(AtriumError::System(format!(
                "unknown profile kind '{other}'"
            ))),
        }
    }
}

/// Console authentication method for a Linux user profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum AuthMethod {
    #[default]
    Passwordless,
    ControllerPin,
    Password,
}

/// Isolated user profile summary returned by `org.atrium.UserManager`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub username: String,
    pub display_name: String,
    pub uid: u32,
    pub kind: ProfileKind,
    pub auth_method: AuthMethod,
    pub home_dir: String,
    pub shared_games_dir: String,
    pub prefix_dir: String,
    pub epic_webview_dir: String,
    pub flatpak_data_dir: String,
    pub nostr_pubkey: Option<String>,
    pub iroh_endpoint_id: Option<String>,
}

/// Detected GPU vendor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum GpuVendor {
    Amd,
    Nvidia,
    Intel,
    #[default]
    Unknown,
}

/// Hardware-probed GPU capabilities driving drivers, upscaling, and transcoding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct GpuInfo {
    pub vendor: GpuVendor,
    pub vendor_id: String,
    pub device_id: String,
    pub arch: String,
    pub driver_in_use: String,
    pub supports_dlss: bool,
    pub supports_fsr4: bool,
    pub supports_xess: bool,
    pub supports_vrs_2x2: bool,
    pub needs_rdna3_wmma_workaround: bool,
    pub nvidia_open_supported: bool,
    pub recommended_driver_pkg: String,
    pub recommended_vaapi_driver: String,
    pub recommended_jellyfin_hwaccel: String,
}

/// Hardware-aware upscaling & frame generation selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum UpscalingMode {
    #[default]
    Auto,
    Dlss,
    Fsr4,
    XeSs,
    AnrUserPlugin,
    SpatialFsr1,
    SpatialNis,
    Integer,
    Off,
}

/// Anti-Cheat detection summary produced before launching a game.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub struct AntiCheatReport {
    pub detected: bool,
    pub product: String,
    pub requires_eac_v2_kernel: bool,
    pub safe_mode_enforced: bool,
}

/// Computed launch configuration produced by `org.atrium.GameLauncher`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LaunchPlan {
    pub game_id: String,
    pub proton_variant: String,
    pub effective_upscaling: UpscalingMode,
    pub env_vars: Vec<(String, String)>,
    pub use_gamescope: bool,
    pub gamescope_args: Vec<String>,
    pub spatial_scaler: SpatialScaler,
    pub sharpness: Sharpness,
    pub refresh_preset: RefreshPreset,
    pub enable_vrs_2x2: bool,
    pub anti_cheat: AntiCheatReport,
    pub anr_symlinks_applied: bool,
    pub requires_eac_reboot: bool,
}

/// Status of an individual `eac-status` check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum EacCheckStatus {
    Ok,
    Warn,
    Fail,
}

/// One parsed line from `/usr/bin/eac-status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct EacCheckItem {
    pub status: EacCheckStatus,
    pub message: String,
    pub hint: String,
}

/// Complete diagnostic report for guided EAC Linux v2 onboarding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct EacDiagnostic {
    pub ready: bool,
    pub secure_boot_enabled: bool,
    pub setup_mode_disabled: bool,
    pub tpm2_present: bool,
    pub iommu_active: bool,
    pub luks_or_bitlocker_warning: bool,
    pub running_eac_kernel: bool,
    pub failed_count: u32,
    pub warning_count: u32,
    pub checks: Vec<EacCheckItem>,
}

/// `InputPlumber` routing modes coordinated with the 4-plane compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum InputRoutingMode {
    Game,
    #[default]
    Shell,
    OverlayTrap,
    MouseCaptcha,
    SteamBigPicture,
}

/// Systemd slice throttling state for `atrium-media.slice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub struct MediaSliceState {
    pub throttled: bool,
    pub cpu_quota_percent: u32,
    pub io_weight: u32,
}

/// Recommended Ternary Bonsai 2 model tier for Couch AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum AiTier {
    Bonsai4bPq2Mtp,
    Bonsai2bPq2,
    Bonsai2bPtq1,
}

impl AiTier {
    #[must_use]
    pub const fn model_filename(self) -> &'static str {
        match self {
            Self::Bonsai4bPq2Mtp => "Ternary-Bonsai-2-4B-PQ2_0-MTP-Q8_0.gguf",
            Self::Bonsai2bPq2 => "Ternary-Bonsai-2-2B-PQ2_0.gguf",
            Self::Bonsai2bPtq1 => "Ternary-Bonsai-2-2B-PTQ1_0.gguf",
        }
    }

    #[must_use]
    pub const fn mmproj_filename(self) -> &'static str {
        "mmproj-Q8_0.gguf"
    }

    /// Consumer-clean spaced display label for Settings and Couch AI overlay.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Bonsai4bPq2Mtp => "Ternary Bonsai 2 4B (PQ2_0 MTP)",
            Self::Bonsai2bPq2 => "Ternary Bonsai 2 2B (PQ2_0)",
            Self::Bonsai2bPtq1 => "Ternary Bonsai 2 2B (PTQ1_0)",
        }
    }
}

/// Optional Atrium TVOS feature toggles mirrored in Onboarding & Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FeatureFlags {
    pub storefronts: bool,
    pub auto_upscaling: bool,
    pub aio_media_hub: bool,
    pub couch_ai: bool,
    pub holyarrs: bool,
    pub guided_eac_v2: bool,
    pub desktop_mode: bool,
    pub windows_mode: bool,
    pub reduced_motion: bool,
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            storefronts: true,
            auto_upscaling: true,
            aio_media_hub: true,
            couch_ai: true,
            holyarrs: false,
            guided_eac_v2: false,
            desktop_mode: false,
            windows_mode: false,
            reduced_motion: false,
        }
    }
}

/// Validates a Linux profile username for `UserManager`.
pub fn validate_username(name: &str) -> Result<(), AtriumError> {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return Err(AtriumError::InvalidUsername(name.to_string()));
    }
    if !bytes[0].is_ascii_lowercase() {
        return Err(AtriumError::InvalidUsername(name.to_string()));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
    {
        return Err(AtriumError::InvalidUsername(name.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_kind_rejects_steam_and_epic() {
        assert_eq!(ProfileKind::parse_strict("local"), Ok(ProfileKind::Local));
        assert_eq!(ProfileKind::parse_strict("Hydra"), Ok(ProfileKind::Hydra));
        assert_eq!(
            ProfileKind::parse_strict("atrium-id"),
            Ok(ProfileKind::DecentralizedAtriumId)
        );
        assert_eq!(ProfileKind::parse_strict("hybrid"), Ok(ProfileKind::Hybrid));
        assert!(matches!(
            ProfileKind::parse_strict("steam"),
            Err(AtriumError::ForbiddenLoginProvider(_))
        ));
        assert!(matches!(
            ProfileKind::parse_strict("Epic"),
            Err(AtriumError::ForbiddenLoginProvider(_))
        ));
    }

    #[test]
    fn sharpness_inversion_matches_gamescope_scale() {
        let low = Sharpness::try_new(0);
        assert_eq!(low.map(Sharpness::to_gamescope_fsr_sharpness), Ok(20));

        let mid = Sharpness::try_new(50);
        assert_eq!(mid.map(Sharpness::to_gamescope_fsr_sharpness), Ok(10));

        let high = Sharpness::try_new(100);
        assert_eq!(high.map(Sharpness::to_gamescope_fsr_sharpness), Ok(0));

        assert_eq!(
            Sharpness::try_new(101),
            Err(AtriumError::InvalidSharpness(101))
        );
        assert_eq!(Sharpness::clamped(200).get(), 100);
    }

    #[test]
    fn validate_username_enforces_posix_rules() {
        assert!(validate_username("player1").is_ok());
        assert!(validate_username("couch_tv-2").is_ok());
        assert!(validate_username("").is_err());
        assert!(validate_username("Player").is_err());
        assert!(validate_username("1player").is_err());
        assert!(validate_username("a/b").is_err());
    }

    #[test]
    fn plane_trapping_rules() {
        assert!(!CompositorPlane::Content.traps_input_from_content());
        assert!(!CompositorPlane::Shell.traps_input_from_content());
        assert!(CompositorPlane::Modal.traps_input_from_content());
        assert!(CompositorPlane::Overlay.traps_input_from_content());
    }
}
