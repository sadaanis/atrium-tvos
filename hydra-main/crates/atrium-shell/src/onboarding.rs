//! Modular First-Boot Onboarding Wizard matching Spec §4.3 defaults.
//!
//! Consumer-clean copy with zero internal plumbing jargon. Every toggle mirrors
//! Settings and persists via `org.atrium.System`.

use atrium_ipc::FeatureFlags;
use serde::{Deserialize, Serialize};

/// One controller-friendly onboarding feature toggle card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingCard {
    pub id: String,
    pub title: String,
    pub description: String,
    pub icon_name: String,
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

    pub fn apply_recommended_defaults(&mut self) {
        self.flags = FeatureFlags::default();
    }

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

    /// Returns all 9 consumer-clean onboarding cards matching Reference 10.
    #[must_use]
    pub fn cards(&self) -> Vec<OnboardingCard> {
        vec![
            OnboardingCard {
                id: "storefronts".into(),
                title: "Game Storefronts".into(),
                description: "Steam Big Picture, Epic checkout, and Flathub apps.".into(),
                icon_name: "store".into(),
                default_label: "ON".into(),
                enabled: self.flags.storefronts,
            },
            OnboardingCard {
                id: "auto_upscaling".into(),
                title: "Smart Upscaling".into(),
                description: "Hardware-detected FSR 4, XeSS, and DLSS with Safe Mode.".into(),
                icon_name: "cpu".into(),
                default_label: "ON".into(),
                enabled: self.flags.auto_upscaling,
            },
            OnboardingCard {
                id: "aio_media_hub".into(),
                title: "Media Hub".into(),
                description: "Moonfin frontend fused with lightweight HolyArrs AIO *arr backend & legal Live TV.".into(),
                icon_name: "tv".into(),
                default_label: "ON".into(),
                enabled: self.flags.aio_media_hub,
            },
            OnboardingCard {
                id: "couch_ai".into(),
                title: "Couch AI Assistant".into(),
                description: "Local voice control with automatic VRAM unload.".into(),
                icon_name: "mic".into(),
                default_label: "ON".into(),
                enabled: self.flags.couch_ai,
            },
            OnboardingCard {
                id: "holyarrs".into(),
                title: "Media Automation".into(),
                description: "Optional sandboxed library automation with zero API keys.".into(),
                icon_name: "automation".into(),
                default_label: "OFF".into(),
                enabled: self.flags.holyarrs,
            },
            OnboardingCard {
                id: "guided_eac_v2".into(),
                title: "Anti-Cheat Mode".into(),
                description: "Guided EAC Linux v2 setup with automatic boot switching.".into(),
                icon_name: "shield".into(),
                default_label: "OFF".into(),
                enabled: self.flags.guided_eac_v2,
            },
            OnboardingCard {
                id: "desktop_mode".into(),
                title: "Desktop Mode".into(),
                description: "One-click switch to Atrium Desktop without rebooting.".into(),
                icon_name: "desktop".into(),
                default_label: "OFF".into(),
                enabled: self.flags.desktop_mode,
            },
            OnboardingCard {
                id: "windows_mode".into(),
                title: "Windows Mode".into(),
                description: "On-demand Windows VM for 4K DRM streaming apps.".into(),
                icon_name: "windows".into(),
                default_label: "OFF".into(),
                enabled: self.flags.windows_mode,
            },
            OnboardingCard {
                id: "atrium_bridge".into(),
                title: "Atrium Bridge".into(),
                description: "Auto-detect and flash ESP32 HDMI-CEC and IR modules.".into(),
                icon_name: "bridge".into(),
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
