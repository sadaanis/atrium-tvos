//! Top-level view router (`ShellRoute`) and modal/drawer overlay state (`OverlayMode`)
//! for `AtriumShell`.

use std::time::Instant;

use crate::motion::{MotionPolicy, Spring};

/// Hydra Neo 10-item left navigation rail inside Storefront.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreTab {
    #[default]
    Catalogue,
    Trending,
    ForYou,
    Steam,
    Epic,
    Free,
    Classics,
    Apps,
    DownloadSources,
    Downloads,
}

impl StoreTab {
    pub const ALL: [Self; 10] = [
        Self::Catalogue,
        Self::Trending,
        Self::ForYou,
        Self::Steam,
        Self::Epic,
        Self::Free,
        Self::Classics,
        Self::Apps,
        Self::DownloadSources,
        Self::Downloads,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Catalogue => "Catalogue",
            Self::Trending => "Trending",
            Self::ForYou => "For You",
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Free => "Free",
            Self::Classics => "Classics & Recomps",
            Self::Apps => "Apps (Flathub)",
            Self::DownloadSources => "Download Sources",
            Self::Downloads => "Downloads",
        }
    }

    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Catalogue => "store",
            Self::Trending => "sparkle",
            Self::ForYou => "star",
            Self::Steam => "steam",
            Self::Epic => "epic",
            Self::Free => "check-circle",
            Self::Classics => "gamepad",
            Self::Apps => "library",
            Self::DownloadSources => "hard-drive",
            Self::Downloads => "download",
        }
    }
}

/// Sub-tabs inside `Store -> Classics & Recomps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClassicsSubTab {
    #[default]
    Catalogue,
    Emulators,
    Recomps,
    Roms,
}

impl ClassicsSubTab {
    pub const ALL: [Self; 4] = [Self::Catalogue, Self::Emulators, Self::Recomps, Self::Roms];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Catalogue => "Catalogue",
            Self::Emulators => "Emulators (7)",
            Self::Recomps => "Recomps",
            Self::Roms => "ROM Library",
        }
    }
}

/// Filter pills inside Library Grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Installed,
    Steam,
    Epic,
    Classics,
    Recomps,
    Apps,
    Favorites,
    Collections,
}

impl LibraryFilter {
    pub const ALL: [Self; 9] = [
        Self::All,
        Self::Installed,
        Self::Favorites,
        Self::Steam,
        Self::Epic,
        Self::Classics,
        Self::Recomps,
        Self::Apps,
        Self::Collections,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Installed => "Installed",
            Self::Favorites => "Favorites",
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Classics => "Classics",
            Self::Recomps => "Recomps",
            Self::Apps => "Apps",
            Self::Collections => "Collections",
        }
    }
}

/// Sort order for Library grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    Alphabetical,
    Size,
    Source,
}

impl LibrarySort {
    pub const ALL: [Self; 3] = [Self::Alphabetical, Self::Size, Self::Source];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Alphabetical => "A–Z",
            Self::Size => "Size",
            Self::Source => "Source",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Alphabetical => Self::Size,
            Self::Size => Self::Source,
            Self::Source => Self::Alphabetical,
        }
    }
}

/// Tabs inside Media Hub & Live TV EPG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaTab {
    #[default]
    LiveTv,
    ContinueWatching,
    MoviesAndShows,
    Recordings,
}

impl MediaTab {
    pub const ALL: [Self; 4] = [
        Self::ContinueWatching,
        Self::MoviesAndShows,
        Self::LiveTv,
        Self::Recordings,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ContinueWatching => "Continue Watching",
            Self::MoviesAndShows => "Movies & Shows",
            Self::LiveTv => "Live TV",
            Self::Recordings => "Recordings",
        }
    }
}

/// Categories inside Settings (Screen 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    DisplayAndUpscaling,
    Appearance,
    AudioAndTvControl,
    Controllers,
    Accounts,
    MediaHub,
    AntiCheat,
    CouchAi,
    Downloads,
    Compatibility,
    System,
}

impl SettingsCategory {
    pub const ALL: [Self; 11] = [
        Self::DisplayAndUpscaling,
        Self::Appearance,
        Self::AudioAndTvControl,
        Self::Controllers,
        Self::Accounts,
        Self::MediaHub,
        Self::AntiCheat,
        Self::CouchAi,
        Self::Downloads,
        Self::Compatibility,
        Self::System,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::DisplayAndUpscaling => 0,
            Self::Appearance => 1,
            Self::AudioAndTvControl => 2,
            Self::Controllers => 3,
            Self::Accounts => 4,
            Self::MediaHub => 5,
            Self::AntiCheat => 6,
            Self::CouchAi => 7,
            Self::Downloads => 8,
            Self::Compatibility => 9,
            Self::System => 10,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DisplayAndUpscaling => "Display & Upscaling",
            Self::Appearance => "Appearance",
            Self::AudioAndTvControl => "Audio & TV Control",
            Self::Controllers => "Controllers",
            Self::Accounts => "Accounts",
            Self::MediaHub => "Media Hub",
            Self::AntiCheat => "Anti-Cheat",
            Self::CouchAi => "Couch AI",
            Self::Downloads => "Downloads",
            Self::Compatibility => "Compatibility",
            Self::System => "System",
        }
    }

    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::DisplayAndUpscaling => "monitor",
            Self::Appearance => "palette",
            Self::AudioAndTvControl => "volume",
            Self::Controllers => "gamepad",
            Self::Accounts => "user",
            Self::MediaHub => "tv",
            Self::AntiCheat => "shield",
            Self::CouchAi => "sparkle",
            Self::Downloads => "download",
            Self::Compatibility => "cpu",
            Self::System => "settings",
        }
    }
}

/// Sub-tabs inside `Settings -> Compatibility`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompatibilitySubTab {
    #[default]
    ProtonVersions,
    EpicAndUmu,
}

impl CompatibilitySubTab {
    pub const ALL: [Self; 2] = [Self::ProtonVersions, Self::EpicAndUmu];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ProtonVersions => "Proton Versions",
            Self::EpicAndUmu => "Epic & UMU",
        }
    }
}

/// Sub-tabs inside `Settings -> Downloads`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadsSettingsSubTab {
    #[default]
    Debrid,
    SeedingAndStorage,
}

impl DownloadsSettingsSubTab {
    pub const ALL: [Self; 2] = [Self::Debrid, Self::SeedingAndStorage];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Debrid => "Debrid",
            Self::SeedingAndStorage => "Seeding & Storage",
        }
    }
}

/// Sub-tabs inside `Settings -> Appearance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppearanceSubTab {
    #[default]
    Themes,
    Wallpaper,
}

impl AppearanceSubTab {
    pub const ALL: [Self; 2] = [Self::Themes, Self::Wallpaper];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Themes => "Themes",
            Self::Wallpaper => "Wallpaper",
        }
    }
}

/// Sub-tabs inside Display & Upscaling settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplaySubTab {
    #[default]
    Upscaler,
    Resolution,
    Hdr,
    HalfRateShading,
}

impl DisplaySubTab {
    pub const ALL: [Self; 4] = [
        Self::Upscaler,
        Self::Resolution,
        Self::Hdr,
        Self::HalfRateShading,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Upscaler => "Upscaler",
            Self::Resolution => "Resolution",
            Self::Hdr => "HDR",
            Self::HalfRateShading => "Half-Rate Shading",
        }
    }
}

/// Top-level modal/drawer overlay rendered above the active route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayMode {
    #[default]
    None,
    QuickOverlay,
    ExpandedSidebar,
    PartyVoiceAndAi,
    BridgeModal,
    GlobalSearch,
}

/// Top-level route inside the single `AtriumShell` binary (Screens 1–18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellRoute {
    Greeter,
    CreateProfile,
    Onboarding,
    Home,
    GameDetail(usize),
    Store(StoreTab),
    Library(LibraryFilter),
    Settings(SettingsCategory),
    EacMode,
    Downloads,
    MediaHub(MediaTab),
    Overlay,
}

/// Owns the active route, back stack, overlay mode, and interruptible motion springs.
pub struct ShellRouter {
    route: ShellRoute,
    history: Vec<ShellRoute>,
    pub overlay: OverlayMode,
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
            overlay: OverlayMode::None,
            panel_spring,
            focus_spring,
            policy: MotionPolicy { reduced_motion },
        }
    }

    #[must_use]
    pub fn current(&self) -> ShellRoute {
        self.route
    }

    pub fn navigate(&mut self, next: ShellRoute, now: Instant) {
        if self.route == next {
            return;
        }
        self.history.push(self.route);
        self.route = next;
        self.panel_spring.set_target(0.0, now);
        self.panel_spring.set_target(1.0, now);
    }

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
    fn route_navigation_and_back_stack() {
        let now = Instant::now();
        let mut router = ShellRouter::new(ShellRoute::Home, false);
        router.navigate(ShellRoute::Store(StoreTab::Apps), now);
        assert_eq!(router.current(), ShellRoute::Store(StoreTab::Apps));
        router.navigate(ShellRoute::Library(LibraryFilter::Steam), now);
        assert_eq!(router.current(), ShellRoute::Library(LibraryFilter::Steam));
        router.navigate(ShellRoute::EacMode, now);
        assert_eq!(router.current(), ShellRoute::EacMode);
        assert!(router.back(now));
        assert_eq!(router.current(), ShellRoute::Library(LibraryFilter::Steam));
        assert!(router.back(now));
        assert_eq!(router.current(), ShellRoute::Store(StoreTab::Apps));
        assert!(router.back(now));
        assert_eq!(router.current(), ShellRoute::Home);
        assert!(!router.back(now));
    }
}
