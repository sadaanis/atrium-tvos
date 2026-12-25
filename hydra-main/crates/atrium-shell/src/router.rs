//! Top-level "Fake App" view state router (`ShellRoute`) for `AtriumShell`.

use std::time::Instant;

use crate::motion::{MotionPolicy, Spring};

/// Sub-tabs inside the internal "Fake App" Store view (zero process spawn, zero focus handoff).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreTab {
    #[default]
    Games,
    Apps,
    Essentials,
}

/// Categories inside the console-native two-column Settings view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    DisplayAndUpscaling,
    AudioAndControllers,
    LibraryAndSources,
    EacLinuxV2,
    ExtensionsAndModes,
    ProfilesAndPin,
}

impl SettingsCategory {
    pub const ALL: [Self; 6] = [
        Self::DisplayAndUpscaling,
        Self::AudioAndControllers,
        Self::LibraryAndSources,
        Self::EacLinuxV2,
        Self::ExtensionsAndModes,
        Self::ProfilesAndPin,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DisplayAndUpscaling => "Display & Upscaling",
            Self::AudioAndControllers => "Audio & Controllers",
            Self::LibraryAndSources => "Library & Sources",
            Self::EacLinuxV2 => "EAC Linux v2",
            Self::ExtensionsAndModes => "Extensions & Modes",
            Self::ProfilesAndPin => "Profiles & PIN",
        }
    }

    #[must_use]
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::DisplayAndUpscaling => "Resolution, refresh cap, VRR, HDR10, and GPU upscaling",
            Self::AudioAndControllers => "PipeWire output, Wake-on-Controller, and HDMI-CEC / TV",
            Self::LibraryAndSources => "Hydra Neo library folders and shared setgid game storage",
            Self::EacLinuxV2 => "Signed kernel pre-check, BIOS steps, and BootNext switching",
            Self::ExtensionsAndModes => "Modular OS components, Desktop Mode, and Windows VFIO",
            Self::ProfilesAndPin => "Local Linux isolation, Argon2id PIN, and Atrium ID",
        }
    }

    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::DisplayAndUpscaling => "monitor",
            Self::AudioAndControllers => "gamepad",
            Self::LibraryAndSources => "apps",
            Self::EacLinuxV2 => "shield-check",
            Self::ExtensionsAndModes => "sliders",
            Self::ProfilesAndPin => "lock",
        }
    }
}

/// Top-level route inside the single `AtriumShell` `gpui-ce` binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellRoute {
    Greeter,
    Onboarding,
    Home,
    Store(StoreTab),
    Settings(SettingsCategory),
    Overlay,
}

/// Owns the active route, back stack, and single motion state machine per surface.
pub struct ShellRouter {
    route: ShellRoute,
    history: Vec<ShellRoute>,
    pub panel_spring: Spring,
    pub focus_spring: Spring,
    pub policy: MotionPolicy,
}

impl ShellRouter {
    #[must_use]
    pub fn new(initial: ShellRoute, reduced_motion: bool) -> Self {
        let mut panel_spring = Spring::panel_transition();
        let mut focus_spring = Spring::focus_snap();
        let now = Instant::now();
        panel_spring.set_target(1.0, now);
        focus_spring.set_target(0.0, now);
        Self {
            route: initial,
            history: Vec::new(),
            panel_spring,
            focus_spring,
            policy: MotionPolicy { reduced_motion },
        }
    }

    #[must_use]
    pub fn current(&self) -> ShellRoute {
        self.route
    }

    /// Transitions smoothly to `next` using the single `PANEL_TRANSITION` spring.
    pub fn navigate(&mut self, next: ShellRoute, now: Instant) {
        if self.route == next {
            return;
        }
        self.history.push(self.route);
        self.route = next;
        self.panel_spring.set_target(0.0, now);
        self.panel_spring.set_target(1.0, now);
    }

    /// Pops back one route if history exists.
    pub fn back(&mut self, now: Instant) -> bool {
        let Some(prev) = self.history.pop() else {
            return false;
        };
        self.route = prev;
        self.panel_spring.set_target(0.0, now);
        self.panel_spring.set_target(1.0, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_app_store_navigation_and_back_stack() {
        let now = Instant::now();
        let mut router = ShellRouter::new(ShellRoute::Home, false);
        router.navigate(ShellRoute::Store(StoreTab::Apps), now);
        assert_eq!(router.current(), ShellRoute::Store(StoreTab::Apps));
        router.navigate(ShellRoute::Overlay, now);
        assert_eq!(router.current(), ShellRoute::Overlay);
        assert!(router.back(now));
        assert_eq!(router.current(), ShellRoute::Store(StoreTab::Apps));
        assert!(router.back(now));
        assert_eq!(router.current(), ShellRoute::Home);
        assert!(!router.back(now));
    }
}
