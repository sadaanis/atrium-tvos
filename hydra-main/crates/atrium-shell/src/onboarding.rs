//! Modular First-Boot Onboarding Wizard matching Spec §4.3 defaults.
//!
//! Includes a one-button **"Use Recommended Defaults"** fast path. Every toggle is
//! mirrored in *Settings -> Extensions & Features* and persisted via `org.atrium.System`.

use atrium_ipc::FeatureFlags;
use serde::{Deserialize, Serialize};

/// One controller-friendly onboarding feature toggle card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingCard {
    pub id: String,
    pub title: String,
    pub description: String,
    pub default_label: String,
    pub enabled: bool,
}

/// Complete wizard state backed by `atrium_ipc::FeatureFlags`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnboardingWizard {
    pub flags: FeatureFlags,
}

impl OnboardingWizard {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all toggles to Spec §4.3 recommended defaults.
    pub fn apply_recommended_defaults(&mut self) {
        self.flags = FeatureFlags::default();
    }

    /// Toggles a card by canonical ID (`storefronts`, `auto_upscaling`, etc.).
    pub fn toggle(&mut self, id: &str) -> bool {
        match id {
            "storefronts" => {
                self.flags.storefronts = !self.flags.storefronts;
                true
            }
            "auto_upscaling" => {
                self.flags.auto_upscaling = !self.flags.auto_upscaling;
                true
            }
            "aio_media_hub" => {
                self.flags.aio_media_hub = !self.flags.aio_media_hub;
                true
            }
            "couch_ai" => {
                self.flags.couch_ai = !self.flags.couch_ai;
                true
            }
            "holyarrs" => {
                self.flags.holyarrs = !self.flags.holyarrs;
                true
            }
            "guided_eac_v2" => {
                self.flags.guided_eac_v2 = !self.flags.guided_eac_v2;
                true
            }
            "desktop_mode" => {
                self.flags.desktop_mode = !self.flags.desktop_mode;
                true
            }
            "windows_mode" => {
                self.flags.windows_mode = !self.flags.windows_mode;
                true
            }
            _ => false,
        }
    }

    /// Returns all 9 onboarding feature cards matching Spec §4.3 verbatim.
    #[must_use]
    pub fn cards(&self) -> Vec<OnboardingCard> {
        vec![
            OnboardingCard {
                id: "storefronts".into(),
                title: "Storefronts (Steam + Epic Checkout)".into(),
                description: "Warm Steam client & per-user WebKitGTK Epic checkout.".into(),
                default_label: "ON".into(),
                enabled: self.flags.storefronts,
            },
            OnboardingCard {
                id: "auto_upscaling".into(),
                title: "Auto Upscaling & Safe Mode".into(),
                description: "GPU-detected DLSS / FSR 4 / XeSS defaults + anti-cheat guard.".into(),
                default_label: "ON".into(),
                enabled: self.flags.auto_upscaling,
            },
            OnboardingCard {
                id: "aio_media_hub".into(),
                title: "AIO Media Hub (Jellyfin + Moonfin + Legal IPTV)".into(),
                description: "VA-API/QSV/NVENC transcoding & cached Free-TV/iptv-org playlists."
                    .into(),
                default_label: "ON".into(),
                enabled: self.flags.aio_media_hub,
            },
            OnboardingCard {
                id: "couch_ai".into(),
                title: "Couch AI (Hermes + Ternary Bonsai 2)".into(),
                description: "4B/2B ternary local assistant with auto-VRAM unload on game launch."
                    .into(),
                default_label: "ON".into(),
                enabled: self.flags.couch_ai,
            },
            OnboardingCard {
                id: "holyarrs".into(),
                title: "Media Automation (HolyArrs)".into(),
                description: "Opt-in rootless Podman container bound strictly to 127.0.0.1:6262."
                    .into(),
                default_label: "OFF".into(),
                enabled: self.flags.holyarrs,
            },
            OnboardingCard {
                id: "guided_eac_v2".into(),
                title: "Guided EAC Linux v2".into(),
                description: "Hardware pre-check + one-click signed kernel & BootNext setup."
                    .into(),
                default_label: "OFF".into(),
                enabled: self.flags.guided_eac_v2,
            },
            OnboardingCard {
                id: "desktop_mode".into(),
                title: "Desktop Mode (atrium-desktop)".into(),
                description: "1-click Hyprland + Quickshell couch desktop via greetd switch."
                    .into(),
                default_label: "OFF".into(),
                enabled: self.flags.desktop_mode,
            },
            OnboardingCard {
                id: "windows_mode".into(),
                title: "Windows Mode (4K DRM VFIO)".into(),
                description: "Guided Win11 KVM + VFIO + matching Atrium .exe streaming shell."
                    .into(),
                default_label: "OFF".into(),
                enabled: self.flags.windows_mode,
            },
            OnboardingCard {
                id: "atrium_bridge".into(),
                title: "Atrium Bridge (ESP32)".into(),
                description: "Silent until an ESP32 is plugged in; prompts espflash module picker."
                    .into(),
                default_label: "Auto".into(),
                enabled: true,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_defaults_match_spec_table_and_toggle_cleanly() {
        let mut w = OnboardingWizard::new();
        let cards = w.cards();
        assert_eq!(cards.len(), 9);
        assert!(w.flags.storefronts);
        assert!(w.flags.auto_upscaling);
        assert!(w.flags.aio_media_hub);
        assert!(w.flags.couch_ai);
        assert!(!w.flags.holyarrs);
        assert!(!w.flags.guided_eac_v2);
        assert!(!w.flags.desktop_mode);
        assert!(!w.flags.windows_mode);

        assert!(w.toggle("holyarrs"));
        assert!(w.flags.holyarrs);
        w.apply_recommended_defaults();
        assert!(!w.flags.holyarrs);
        assert!(!w.toggle("unknown_id"));
    }
}
