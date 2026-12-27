//! Hardware probing (`GPU`, `TPM`, `IOMMU`, `s2idle`), `InputPlumber` routing,
//! and wake-on-controller management (`org.atrium.Hardware`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use atrium_ipc::{GpuInfo, GpuVendor, InputRoutingMode};
use serde::{Deserialize, Serialize};
use zbus::interface;

/// Single button-to-action callout entry in an InputPlumber mapping profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputBindingItem {
    pub button: String,
    pub action: String,
}

/// Complete persisted mapping profile for the controller diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputProfileBindings {
    pub profile: String,
    pub bindings: Vec<InputBindingItem>,
}

fn bindings_config_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".config/atrium/inputplumber_bindings.json")
}

#[must_use]
pub fn default_bindings_for_profile(profile: &str) -> InputProfileBindings {
    let normalized = profile.trim();
    let pairs: [(&str, &str); 9] = match normalized.to_ascii_lowercase().as_str() {
        "tactical shooter" | "tactical" => [
            ("LT", "Aim"),
            ("LB", "Tactical"),
            ("L", "Move"),
            ("RT", "Fire"),
            ("RB", "Ping"),
            ("Y", "Weapon"),
            ("X", "Reload"),
            ("B", "Crouch"),
            ("A", "Jump"),
        ],
        "retro classics" | "retro" => [
            ("LT", "Fast Forward"),
            ("LB", "Save State"),
            ("L", "D-Pad / Move"),
            ("RT", "Rewind"),
            ("RB", "Load State"),
            ("Y", "Action X"),
            ("X", "Action Y"),
            ("B", "Confirm"),
            ("A", "Cancel"),
        ],
        _ => [
            ("LT", "Trigger L"),
            ("LB", "Prev Tab"),
            ("L", "Navigate"),
            ("RT", "Trigger R"),
            ("RB", "Next Tab"),
            ("Y", "Search"),
            ("X", "Options"),
            ("B", "Back"),
            ("A", "Confirm"),
        ],
    };
    let canonical = match normalized.to_ascii_lowercase().as_str() {
        "tactical shooter" | "tactical" => "Tactical Shooter",
        "retro classics" | "retro" => "Retro Classics",
        _ => "Default Console",
    };
    InputProfileBindings {
        profile: canonical.to_string(),
        bindings: pairs
            .into_iter()
            .map(|(b, a)| InputBindingItem {
                button: b.to_string(),
                action: a.to_string(),
            })
            .collect(),
    }
}

fn load_bindings_store(path: &Path) -> BTreeMap<String, InputProfileBindings> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<BTreeMap<String, InputProfileBindings>>(&raw).ok())
        .unwrap_or_default()
}

fn save_bindings_store(
    path: &Path,
    store: &BTreeMap<String, InputProfileBindings>,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir failed: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(store).map_err(|e| format!("serialize failed: {e}"))?;
    fs::write(path, json).map_err(|e| format!("write failed: {e}"))
}

pub fn get_bindings_at(path: &Path, profile: &str) -> InputProfileBindings {
    let default = default_bindings_for_profile(profile);
    let store = load_bindings_store(path);
    store.get(&default.profile).cloned().unwrap_or(default)
}

pub fn set_binding_at(
    path: &Path,
    profile: &str,
    button: &str,
    action: &str,
) -> Result<InputProfileBindings, String> {
    let mut store = load_bindings_store(path);
    let mut current = get_bindings_at(path, profile);
    let btn_up = button.trim().to_ascii_uppercase();
    let act = action.trim();
    if act.is_empty() {
        return Err("action cannot be empty".to_string());
    }
    if let Some(item) = current
        .bindings
        .iter_mut()
        .find(|b| b.button.eq_ignore_ascii_case(&btn_up))
    {
        item.action = act.to_string();
    } else {
        current.bindings.push(InputBindingItem {
            button: btn_up,
            action: act.to_string(),
        });
    }
    store.insert(current.profile.clone(), current.clone());
    save_bindings_store(path, &store)?;
    Ok(current)
}

pub fn reset_bindings_at(path: &Path, profile: &str) -> Result<InputProfileBindings, String> {
    let mut store = load_bindings_store(path);
    let def = default_bindings_for_profile(profile);
    store.remove(&def.profile);
    save_bindings_store(path, &store)?;
    Ok(def)
}

/// Probes the primary GPU from a sysfs DRM root (e.g. `/sys/class/drm`).
/// Separated cleanly from real I/O so unit tests can pass mock sysfs layouts.
#[must_use]
pub fn probe_gpu_from_sysfs(drm_root: &Path) -> GpuInfo {
    let entries = match fs::read_dir(drm_root) {
        Ok(e) => e,
        Err(_) => return unknown_gpu(),
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("card") || name_str.contains('-') {
            continue;
        }
        let dev = entry.path().join("device");
        let vendor_id = read_trimmed(&dev.join("vendor")).to_ascii_lowercase();
        if vendor_id.is_empty() {
            continue;
        }
        let device_id = read_trimmed(&dev.join("device")).to_ascii_lowercase();
        let driver = fs::read_link(dev.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_default();

        return classify_gpu(&vendor_id, &device_id, &driver);
    }

    unknown_gpu()
}

/// Classifies PCI vendor/device IDs into driver, upscaling, VRS, and transcode recommendations.
#[must_use]
pub fn classify_gpu(vendor_id: &str, device_id: &str, driver_in_use: &str) -> GpuInfo {
    let vendor_hex = vendor_id.trim().to_ascii_lowercase();
    let dev_hex = device_id
        .trim()
        .to_ascii_lowercase()
        .trim_start_matches("0x")
        .to_string();
    let dev_num = u16::from_str_radix(&dev_hex, 16).unwrap_or(0);

    match vendor_hex.as_str() {
        "0x10de" => {
            // Turing (RTX 20xx: >= 0x1e00), Ampere (0x2200+), Ada (0x2600+), Blackwell (0x2b00+)
            let nvidia_open_supported = dev_num >= 0x1e00;
            let supports_dlss = nvidia_open_supported;
            GpuInfo {
                vendor: GpuVendor::Nvidia,
                vendor_id: vendor_hex,
                device_id: format!("0x{dev_hex}"),
                arch: if dev_num >= 0x2b00 {
                    "Blackwell".into()
                } else if dev_num >= 0x2600 {
                    "Ada Lovelace".into()
                } else if dev_num >= 0x2200 {
                    "Ampere".into()
                } else if dev_num >= 0x1e00 {
                    "Turing".into()
                } else {
                    "Pre-Turing".into()
                },
                driver_in_use: driver_in_use.to_string(),
                supports_dlss,
                supports_fsr4: false,
                supports_xess: true,
                supports_vrs_2x2: false,
                needs_rdna3_wmma_workaround: false,
                nvidia_open_supported,
                recommended_driver_pkg: if nvidia_open_supported {
                    "nvidia-open".into()
                } else {
                    "nvidia-580xx".into()
                },
                recommended_vaapi_driver: "nvidia".into(),
                recommended_jellyfin_hwaccel: "nvenc".into(),
            }
        }
        "0x1002" => {
            // RDNA 4 (Navi 4x: 0x7550+), RDNA 3 (Navi 3x / Phoenix / Hawk: 0x7440..=0x74ff, 0x15bf, 0x15c8),
            // RDNA 2 (Navi 2x / Van Gogh Steam Deck: 0x73a0..=0x743f, 0x1435, 0x163f).
            let is_rdna4 = (0x7550..=0x75ff).contains(&dev_num);
            let is_rdna3 = (0x7440..=0x74ff).contains(&dev_num)
                || matches!(dev_num, 0x15bf | 0x15c8 | 0x15e7 | 0x1900);
            let is_rdna2 =
                (0x73a0..=0x743f).contains(&dev_num) || matches!(dev_num, 0x1435 | 0x163f);
            let is_rdna2_plus = is_rdna4 || is_rdna3 || is_rdna2;
            GpuInfo {
                vendor: GpuVendor::Amd,
                vendor_id: vendor_hex,
                device_id: format!("0x{dev_hex}"),
                arch: if is_rdna4 {
                    "RDNA 4".into()
                } else if is_rdna3 {
                    "RDNA 3".into()
                } else if is_rdna2 {
                    "RDNA 2".into()
                } else {
                    "GCN / RDNA 1".into()
                },
                driver_in_use: driver_in_use.to_string(),
                supports_dlss: false,
                supports_fsr4: is_rdna2_plus,
                supports_xess: true,
                supports_vrs_2x2: is_rdna2_plus,
                needs_rdna3_wmma_workaround: is_rdna3,
                nvidia_open_supported: false,
                recommended_driver_pkg: "vulkan-radeon".into(),
                recommended_vaapi_driver: "radeonsi".into(),
                recommended_jellyfin_hwaccel: "vaapi".into(),
            }
        }
        "0x8086" => GpuInfo {
            vendor: GpuVendor::Intel,
            vendor_id: vendor_hex,
            device_id: format!("0x{dev_hex}"),
            arch: if matches!(dev_num, 0x64a0 | 0x6420 | 0x64b0) {
                "Xe2 Battlemage / Arc 130V-140V".into()
            } else {
                "Intel Graphics".into()
            },
            driver_in_use: driver_in_use.to_string(),
            supports_dlss: false,
            supports_fsr4: false,
            supports_xess: true,
            supports_vrs_2x2: false,
            needs_rdna3_wmma_workaround: false,
            nvidia_open_supported: false,
            recommended_driver_pkg: "vulkan-intel".into(),
            recommended_vaapi_driver: "iHD".into(),
            recommended_jellyfin_hwaccel: "qsv".into(),
        },
        _ => unknown_gpu(),
    }
}

fn unknown_gpu() -> GpuInfo {
    GpuInfo {
        vendor: GpuVendor::Unknown,
        vendor_id: String::new(),
        device_id: String::new(),
        arch: "Unknown".into(),
        driver_in_use: String::new(),
        supports_dlss: false,
        supports_fsr4: false,
        supports_xess: false,
        supports_vrs_2x2: false,
        needs_rdna3_wmma_workaround: false,
        nvidia_open_supported: false,
        recommended_driver_pkg: "mesa".into(),
        recommended_vaapi_driver: String::new(),
        recommended_jellyfin_hwaccel: "none".into(),
    }
}

/// Checks if `s2idle` is supported by reading `/sys/power/mem_sleep`.
#[must_use]
pub fn supports_s2idle(mem_sleep_path: &Path) -> bool {
    read_trimmed(mem_sleep_path).contains("s2idle")
}

/// Returns the `InputPlumber` target profile name for a routing mode.
#[must_use]
pub const fn inputplumber_profile_for_mode(mode: InputRoutingMode) -> &'static str {
    match mode {
        InputRoutingMode::Game => "gamepad-default",
        InputRoutingMode::Shell => "atrium-shell",
        InputRoutingMode::OverlayTrap => "atrium-overlay-trap",
        InputRoutingMode::MouseCaptcha => "mouse-stick-captcha",
        InputRoutingMode::SteamBigPicture => "steam-big-picture",
    }
}

fn read_trimmed(path: &Path) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// D-Bus service implementing `org.atrium.Hardware`.
#[derive(Debug, Default)]
pub struct HardwareService {
    routing_mode: std::sync::Mutex<InputRoutingMode>,
}

impl HardwareService {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[interface(name = "org.atrium.Hardware")]
impl HardwareService {
    /// Returns probed primary GPU metadata as JSON (`GpuInfo`).
    fn probe_gpu_json(&self) -> String {
        let info = probe_gpu_from_sysfs(Path::new("/sys/class/drm"));
        serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string())
    }

    /// Sets active `InputPlumber` routing mode (`game`/`shell`/`overlay`/`captcha`/`steam`).
    fn set_input_routing(&self, mode: &str) -> zbus::fdo::Result<String> {
        let parsed = match mode.trim().to_ascii_lowercase().as_str() {
            "game" => InputRoutingMode::Game,
            "shell" => InputRoutingMode::Shell,
            "overlay" | "overlay_trap" => InputRoutingMode::OverlayTrap,
            "captcha" | "mouse_captcha" => InputRoutingMode::MouseCaptcha,
            "steam" | "steam_big_picture" => InputRoutingMode::SteamBigPicture,
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "unknown routing mode '{other}'"
                )));
            }
        };
        if let Ok(mut current) = self.routing_mode.lock() {
            *current = parsed;
        }
        let profile = inputplumber_profile_for_mode(parsed);
        tracing::info!(?parsed, profile, "updated InputPlumber routing profile");
        Ok(profile.to_string())
    }

    /// Returns whether `s2idle` low-power sleep is supported on this machine.
    fn s2idle_supported(&self) -> bool {
        supports_s2idle(Path::new("/sys/power/mem_sleep"))
    }

    /// Returns persisted InputPlumber button mappings for `profile` as JSON.
    fn get_inputplumber_bindings_json(&self, profile: &str) -> String {
        let data = get_bindings_at(&bindings_config_path(), profile);
        serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string())
    }

    /// Updates a single button binding in `profile` and persists it to disk.
    fn set_inputplumber_binding(
        &self,
        profile: &str,
        button: &str,
        action: &str,
    ) -> zbus::fdo::Result<String> {
        let updated = set_binding_at(&bindings_config_path(), profile, button, action)
            .map_err(zbus::fdo::Error::InvalidArgs)?;
        serde_json::to_string(&updated)
            .map_err(|e| zbus::fdo::Error::Failed(format!("serialize error: {e}")))
    }

    /// Resets `profile` back to its factory InputPlumber button layout.
    fn reset_inputplumber_profile(&self, profile: &str) -> zbus::fdo::Result<String> {
        let reset = reset_bindings_at(&bindings_config_path(), profile)
            .map_err(zbus::fdo::Error::Failed)?;
        serde_json::to_string(&reset)
            .map_err(|e| zbus::fdo::Error::Failed(format!("serialize error: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_classification_matrix() {
        let rtx4090 = classify_gpu("0x10de", "0x2684", "nvidia");
        assert_eq!(rtx4090.vendor, GpuVendor::Nvidia);
        assert!(rtx4090.supports_dlss);
        assert!(!rtx4090.supports_vrs_2x2);
        assert_eq!(rtx4090.recommended_driver_pkg, "nvidia-open");
        assert_eq!(rtx4090.recommended_jellyfin_hwaccel, "nvenc");

        let pascal = classify_gpu("0x10de", "0x1b80", "nvidia");
        assert!(!pascal.nvidia_open_supported);
        assert_eq!(pascal.recommended_driver_pkg, "nvidia-580xx");

        let rdna3 = classify_gpu("0x1002", "0x744c", "amdgpu");
        assert_eq!(rdna3.vendor, GpuVendor::Amd);
        assert!(rdna3.supports_fsr4);
        assert!(rdna3.supports_vrs_2x2);
        assert!(rdna3.needs_rdna3_wmma_workaround);
        assert_eq!(rdna3.recommended_jellyfin_hwaccel, "vaapi");

        let deck = classify_gpu("0x1002", "0x163f", "amdgpu");
        assert!(deck.supports_vrs_2x2);
        assert!(!deck.needs_rdna3_wmma_workaround);

        let arc140v = classify_gpu("0x8086", "0x64a0", "xe");
        assert_eq!(arc140v.vendor, GpuVendor::Intel);
        assert!(arc140v.supports_xess);
        assert!(!arc140v.supports_vrs_2x2);
        assert_eq!(arc140v.recommended_jellyfin_hwaccel, "qsv");
    }

    #[test]
    fn mock_sysfs_gpu_probe() {
        let root = std::env::temp_dir().join(format!("atrium-drm-test-{}", std::process::id()));
        let card0 = root.join("card0/device");
        let _ = fs::remove_dir_all(&root);
        assert!(fs::create_dir_all(&card0).is_ok());
        assert!(fs::write(card0.join("vendor"), "0x8086\n").is_ok());
        assert!(fs::write(card0.join("device"), "0x64a0\n").is_ok());

        let probed = probe_gpu_from_sysfs(&root);
        assert_eq!(probed.vendor, GpuVendor::Intel);
        assert_eq!(probed.recommended_vaapi_driver, "iHD");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn inputplumber_binding_edit_and_reset_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("atrium-bindings-test-{}.json", std::process::id()));
        let _ = fs::remove_file(&path);
        let initial = get_bindings_at(&path, "Tactical Shooter");
        assert_eq!(initial.bindings.len(), 9);
        let edited = set_binding_at(&path, "Tactical Shooter", "A", "Capture Souvenir");
        assert!(edited.is_ok_and(|p| {
            p.bindings
                .iter()
                .any(|b| b.button == "A" && b.action == "Capture Souvenir")
        }));
        let reloaded = get_bindings_at(&path, "Tactical Shooter");
        assert!(
            reloaded
                .bindings
                .iter()
                .any(|b| b.button == "A" && b.action == "Capture Souvenir")
        );
        let reset = reset_bindings_at(&path, "Tactical Shooter");
        assert!(reset.is_ok_and(|p| {
            p.bindings
                .iter()
                .any(|b| b.button == "A" && b.action == "Jump")
        }));
        let _ = fs::remove_file(&path);
    }
}
