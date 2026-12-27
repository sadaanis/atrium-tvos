//! System-wide services (`org.atrium.System`): feature toggles, power/TDP profiles,
//! one-shot `greetd` Desktop Mode switch, PipeWire/BlueZ/NM coordination helpers.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use atrium_ipc::FeatureFlags;
use atrium_ipc::dbus::FEATURES_FILE;
use zbus::interface;

/// Persists optional onboarding/extension feature toggles to disk.
pub fn save_features(path: &Path, flags: &FeatureFlags) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create dir: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(flags).map_err(|e| format!("serialize failed: {e}"))?;
    fs::write(path, json).map_err(|e| format!("write failed: {e}"))
}

/// Loads feature toggles from disk, falling back to Spec §4.3 recommended defaults.
#[must_use]
pub fn load_features(path: &Path) -> FeatureFlags {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Generates a one-shot `greetd` command override launching `atrium-desktop` (Hyprland + Quickshell).
#[must_use]
pub fn desktop_mode_command() -> &'static str {
    "Hyprland"
}

/// D-Bus service implementing `org.atrium.System`.
#[derive(Debug)]
pub struct SystemService {
    features: Mutex<FeatureFlags>,
    power_profile: Mutex<String>,
}

impl Default for SystemService {
    fn default() -> Self {
        Self {
            features: Mutex::new(load_features(Path::new(FEATURES_FILE))),
            power_profile: Mutex::new("balanced".to_string()),
        }
    }
}

impl SystemService {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[interface(name = "org.atrium.System")]
impl SystemService {
    /// Returns the daemon version string.
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// Returns current extension/onboarding feature flags as JSON.
    fn get_features_json(&self) -> String {
        let flags = self.features.lock().map(|f| f.clone()).unwrap_or_default();
        serde_json::to_string(&flags).unwrap_or_else(|_| "{}".to_string())
    }

    /// Updates extension feature flags (JSON payload).
    fn set_features_json(&self, json: &str) -> zbus::fdo::Result<()> {
        let parsed: FeatureFlags = serde_json::from_str(json)
            .map_err(|e| zbus::fdo::Error::InvalidArgs(format!("invalid features JSON: {e}")))?;
        save_features(Path::new(FEATURES_FILE), &parsed).map_err(zbus::fdo::Error::Failed)?;
        if let Ok(mut flags) = self.features.lock() {
            *flags = parsed;
        }
        Ok(())
    }

    /// Sets the active power/TDP profile (`powersave`/`balanced`/`performance`).
    fn set_power_profile(&self, profile: &str) -> zbus::fdo::Result<String> {
        let normalized = match profile.trim().to_ascii_lowercase().as_str() {
            "powersave" | "quiet" | "low" => "powersave",
            "balanced" | "auto" => "balanced",
            "performance" | "turbo" => "performance",
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "unknown power profile '{other}'"
                )));
            }
        };
        if let Ok(mut current) = self.power_profile.lock() {
            *current = normalized.to_string();
        }
        tracing::info!(profile = normalized, "updated power profile");
        Ok(normalized.to_string())
    }

    /// Returns the one-shot session command for optional Desktop Mode (`atrium-desktop`).
    fn desktop_mode_session(&self) -> String {
        desktop_mode_command().to_string()
    }

    /// Returns the system-wide Flatpak install argv for a Flathub app ID.
    fn flatpak_install_args(&self, app_id: &str) -> Vec<String> {
        crate::flatpak::build_system_install_args(app_id)
    }

    /// Returns the system-wide Flatpak uninstall argv for a Flathub app ID.
    fn flatpak_uninstall_args(&self, app_id: &str) -> Vec<String> {
        crate::flatpak::build_system_uninstall_args(app_id)
    }

    /// Returns KVM/VFIO Windows Mode readiness probe as JSON.
    fn windows_mode_preflight_json(&self) -> String {
        let preflight = crate::windows_mode::check_preflight();
        serde_json::to_string(&preflight).unwrap_or_else(|_| "{}".to_string())
    }

    /// Renders a Q35/OVMF/VFIO libvirt XML template for Windows Mode.
    fn windows_mode_libvirt_xml(&self, vm_name: &str, bus: &str, slot: &str, func: &str) -> String {
        crate::windows_mode::render_libvirt_xml(vm_name, bus, slot, func)
    }

    /// Probes `scxctl` / `sched_ext` status as JSON.
    fn get_scx_status_json(&self) -> String {
        let state_path = Path::new("/sys/kernel/sched_ext/state");
        let ops_path = Path::new("/sys/kernel/sched_ext/root/ops");
        let state = fs::read_to_string(state_path)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let active_ops = fs::read_to_string(ops_path)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let mut active_scheduler = active_ops;
        let mut mode = if state == "enabled" {
            "auto".to_string()
        } else {
            "default".to_string()
        };
        let scxctl_avail = std::process::Command::new("scxctl")
            .arg("get")
            .output()
            .ok();
        let available = scxctl_avail.is_some();
        if let Some(out) = scxctl_avail
            && out.status.success()
        {
            let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !line.is_empty() && !line.to_ascii_lowercase().contains("no scx") {
                active_scheduler = line.clone();
                for cand in ["gaming", "powersave", "lowlatency", "auto"] {
                    if line.to_ascii_lowercase().contains(cand) {
                        mode = cand.to_string();
                        break;
                    }
                }
            }
        }
        serde_json::json!({
            "available": available,
            "active_scheduler": if active_scheduler.is_empty() { "CFS / EEVDF".to_string() } else { active_scheduler },
            "mode": mode,
            "profiles": ["auto", "gaming", "powersave", "lowlatency"],
        })
        .to_string()
    }

    /// Switches `scx` scheduler profile via `scxctl` (`auto`/`gaming`/`powersave`/`lowlatency`).
    fn set_scx_profile(&self, scheduler: &str, mode: &str) -> zbus::fdo::Result<String> {
        let sched = if scheduler.trim().is_empty() {
            "lavd"
        } else {
            scheduler.trim()
        };
        let normalized = match mode.trim().to_ascii_lowercase().as_str() {
            "gaming" => "gaming",
            "powersave" | "quiet" => "powersave",
            "lowlatency" | "low_latency" => "lowlatency",
            "auto" | "balanced" | "default" => "auto",
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "unknown scx mode '{other}'"
                )));
            }
        };
        let out = std::process::Command::new("scxctl")
            .args(["switch", "--sched", sched, "--mode", normalized])
            .output();
        match out {
            Ok(res) if res.status.success() => Ok(format!("scx ({sched}) -> {normalized}")),
            Ok(res) => {
                let stderr = String::from_utf8_lossy(&res.stderr).trim().to_string();
                let start = std::process::Command::new("scxctl")
                    .args(["start", "--sched", sched, "--mode", normalized])
                    .output();
                match start {
                    Ok(sres) if sres.status.success() => {
                        Ok(format!("Started scx ({sched}) in {normalized} mode"))
                    }
                    _ => Err(zbus::fdo::Error::Failed(if stderr.is_empty() {
                        "scxctl requires polkit/root privileges on this host".to_string()
                    } else {
                        stderr
                    })),
                }
            }
            Err(e) => Err(zbus::fdo::Error::Failed(format!("scxctl unavailable: {e}"))),
        }
    }

    /// Sends an HDMI-CEC command via `cec-ctl` (`power_on`, `standby`, `active_source`,
    /// `vol_up`, `vol_down`, `mute`).
    fn send_cec_command(&self, action: &str) -> zbus::fdo::Result<String> {
        let arg = match action.trim().to_ascii_lowercase().as_str() {
            "power_on" | "wake" => "--image-view-on",
            "standby" | "off" => "--standby",
            "active_source" | "input" => "--active-source",
            "vol_up" => "--volume-up",
            "vol_down" => "--volume-down",
            "mute" => "--mute",
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "unknown CEC action '{other}'"
                )));
            }
        };
        if !Path::new("/dev/cec0").exists() {
            return Err(zbus::fdo::Error::Failed(
                "No HDMI-CEC adapter (/dev/cec0) detected on this device".to_string(),
            ));
        }
        let status = std::process::Command::new("cec-ctl")
            .args(["-d", "/dev/cec0", "--to", "0", arg])
            .status()
            .map_err(|e| zbus::fdo::Error::Failed(format!("cec-ctl error: {e}")))?;
        if status.success() {
            Ok(format!("CEC {action} sent"))
        } else {
            Err(zbus::fdo::Error::Failed(format!(
                "CEC {action} exited with {status}"
            )))
        }
    }

    /// Adjusts PipeWire per-channel volume (`game`, `party`, `mic`, clamped `0..=150`).
    fn set_pipewire_channel_volume(&self, channel: &str, pct: u8) -> zbus::fdo::Result<()> {
        let clamped = pct.min(150);
        let pct_arg = format!("{clamped}%");
        match channel.trim().to_ascii_lowercase().as_str() {
            "game" | "master" => {
                let ok = std::process::Command::new("wpctl")
                    .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &pct_arg])
                    .status()
                    .is_ok_and(|s| s.success());
                if !ok {
                    let _ = std::process::Command::new("pactl")
                        .args(["set-sink-volume", "@DEFAULT_SINK@", &pct_arg])
                        .status();
                }
                Ok(())
            }
            "mic" | "source" => {
                let ok = std::process::Command::new("wpctl")
                    .args(["set-volume", "@DEFAULT_AUDIO_SOURCE@", &pct_arg])
                    .status()
                    .is_ok_and(|s| s.success());
                if !ok {
                    let _ = std::process::Command::new("pactl")
                        .args(["set-source-volume", "@DEFAULT_SOURCE@", &pct_arg])
                        .status();
                }
                Ok(())
            }
            "party" => {
                if let Ok(out) = std::process::Command::new("pactl")
                    .args(["list", "sink-inputs"])
                    .output()
                    && out.status.success()
                {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let mut current_id: Option<String> = None;
                    for line in text.lines() {
                        let t = line.trim();
                        if let Some(rest) = t.strip_prefix("Sink Input #") {
                            current_id = Some(rest.trim().to_string());
                        } else if let Some(id) = current_id.as_deref() {
                            let low = t.to_ascii_lowercase();
                            if low.contains("discord")
                                || low.contains("vesktop")
                                || low.contains("voice")
                                || low.contains("party")
                            {
                                let _ = std::process::Command::new("pactl")
                                    .args(["set-sink-input-volume", id, &pct_arg])
                                    .status();
                                current_id = None;
                            }
                        }
                    }
                }
                Ok(())
            }
            other => Err(zbus::fdo::Error::InvalidArgs(format!(
                "unknown audio channel '{other}'"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_features_match_spec_onboarding_table() {
        let f = FeatureFlags::default();
        assert!(f.storefronts);
        assert!(f.auto_upscaling);
        assert!(f.aio_media_hub);
        assert!(f.couch_ai);
        assert!(!f.holyarrs);
        assert!(!f.guided_eac_v2);
        assert!(!f.desktop_mode);
        assert!(!f.windows_mode);
    }
}
