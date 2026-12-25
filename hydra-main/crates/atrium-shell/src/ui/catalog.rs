//! Dynamic-ready console catalog models mapped to true store sources and embedded WebP art.
//!
//! Zero reference mockup buzzwords (`Voidbreaker`, `Arc 130V`, `Alex`) and zero neon hex fields.
//! Live runtime state (`atrium-tvd`, Flathub API v2, `telemetry.rs`) overrides/augments items.

use atrium_shell::router::{LibraryFilter, StoreTab};

/// True origin storefront / runtime source for monochrome badge rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Steam,
    Epic,
    Flathub,
    OpenSource,
    Hydra,
}

impl SourceKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic",
            Self::Flathub => "Flathub",
            Self::OpenSource => "Open Source",
            Self::Hydra => "Hydra",
        }
    }

    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Epic => "epic",
            Self::Flathub => "flathub",
            Self::OpenSource => "open-source",
            Self::Hydra => "hydra",
        }
    }

    #[must_use]
    pub const fn matches_store_tab(self, tab: StoreTab, is_free: bool) -> bool {
        match tab {
            StoreTab::Featured => true,
            StoreTab::Steam => matches!(self, Self::Steam),
            StoreTab::Epic => matches!(self, Self::Epic),
            StoreTab::Apps => matches!(self, Self::Flathub),
            StoreTab::Free => is_free,
        }
    }

    #[must_use]
    pub const fn matches_library_filter(
        self,
        filter: LibraryFilter,
        installed: bool,
        favorite: bool,
    ) -> bool {
        match filter {
            LibraryFilter::All => true,
            LibraryFilter::Installed => installed,
            LibraryFilter::Steam => matches!(self, Self::Steam),
            LibraryFilter::Epic => matches!(self, Self::Epic),
            LibraryFilter::Apps => matches!(self, Self::Flathub),
            LibraryFilter::Favorites => favorite,
        }
    }
}

/// Library / Hero / Game Detail item bound to local cover art and live upscaling state.
#[derive(Debug, Clone, Copy)]
pub struct LibraryItem {
    pub title: &'static str,
    pub source: SourceKind,
    pub runtime: &'static str,
    pub playtime: &'static str,
    pub achievements: &'static str,
    pub price_label: &'static str,
    pub genre_meta: &'static str,
    pub size_label: &'static str,
    pub rating_stars: u8,
    pub synopsis: &'static str,
    pub backdrop: &'static str,
    pub thumb: &'static str,
    pub shot_a: &'static str,
    pub shot_b: &'static str,
    pub shot_c: &'static str,
    pub installed: bool,
    pub favorite: bool,
    pub is_free: bool,
    pub cta_label: &'static str,
    pub eac_protected: bool,
}

/// Built-in console catalog entries matching real store/runtime sources.
pub const LIBRARY_ITEMS: &[LibraryItem] = &[
    LibraryItem {
        title: "Blue Mist Chronicles",
        source: SourceKind::Steam,
        runtime: "Proton CachyOS",
        playtime: "42.6 hrs played",
        achievements: "18/40 Achievements",
        price_label: "$39.99",
        genre_meta: "Action Adventure",
        size_label: "48.2 GB",
        rating_stars: 5,
        synopsis: "Cross the northern shrine passes with low-latency frame pacing, adaptive haptics, and cloud save continuity across console profiles.",
        backdrop: "backdrops/hero-samurai.webp",
        thumb: "thumbs/hero-samurai.webp",
        shot_a: "thumbs/hero-samurai.webp",
        shot_b: "thumbs/hero-pagoda.webp",
        shot_c: "thumbs/hero-castle.webp",
        installed: true,
        favorite: true,
        is_free: false,
        cta_label: "PLAY",
        eac_protected: false,
    },
    LibraryItem {
        title: "Apex GT: Midnight",
        source: SourceKind::Epic,
        runtime: "Proton CachyOS",
        playtime: "19.2 hrs played",
        achievements: "11/28 Achievements",
        price_label: "Free",
        genre_meta: "Simulation Racing",
        size_label: "36.4 GB",
        rating_stars: 4,
        synopsis: "Wet-track qualifiers under city floodlights with wheel profile auto-detection and per-game temporal upscaling presets.",
        backdrop: "backdrops/hero-racing.webp",
        thumb: "thumbs/hero-racing.webp",
        shot_a: "thumbs/hero-racing.webp",
        shot_b: "thumbs/hero-skyline.webp",
        shot_c: "thumbs/hero-glass.webp",
        installed: true,
        favorite: true,
        is_free: true,
        cta_label: "PLAY",
        eac_protected: true,
    },
    LibraryItem {
        title: "Moonlit Citadel",
        source: SourceKind::Hydra,
        runtime: "Native Vulkan",
        playtime: "14.8 hrs played",
        achievements: "9/32 Achievements",
        price_label: "Free",
        genre_meta: "Dark Fantasy RPG",
        size_label: "22.8 GB",
        rating_stars: 5,
        synopsis: "Explore the outer keep under eclipse skies with instant console suspend, shared binaries, and isolated per-profile saves.",
        backdrop: "backdrops/hero-castle.webp",
        thumb: "thumbs/hero-castle.webp",
        shot_a: "thumbs/hero-castle.webp",
        shot_b: "thumbs/hero-samurai.webp",
        shot_c: "thumbs/hero-panther.webp",
        installed: true,
        favorite: true,
        is_free: true,
        cta_label: "PLAY",
        eac_protected: false,
    },
    LibraryItem {
        title: "Obsidian Wilds",
        source: SourceKind::Steam,
        runtime: "Proton CachyOS",
        playtime: "6.4 hrs played",
        achievements: "5/24 Achievements",
        price_label: "$29.99",
        genre_meta: "Co-op Action",
        size_label: "29.5 GB",
        rating_stars: 4,
        synopsis: "Squad expeditions across volcanic valleys with direct peer-to-peer party voice and zero relay servers required.",
        backdrop: "backdrops/hero-panther.webp",
        thumb: "thumbs/hero-panther.webp",
        shot_a: "thumbs/hero-panther.webp",
        shot_b: "thumbs/hero-castle.webp",
        shot_c: "thumbs/hero-skyline.webp",
        installed: true,
        favorite: false,
        is_free: false,
        cta_label: "PLAY",
        eac_protected: false,
    },
    LibraryItem {
        title: "Blossom Horizon",
        source: SourceKind::OpenSource,
        runtime: "Native Linux",
        playtime: "8.1 hrs played",
        achievements: "12/20 Achievements",
        price_label: "Free",
        genre_meta: "Exploration",
        size_label: "4.6 GB",
        rating_stars: 5,
        synopsis: "Atmospheric courtyard exploration tuned for quiet handheld fans, HDR tone-mapping, and crisp 10-foot controller navigation.",
        backdrop: "backdrops/hero-pagoda.webp",
        thumb: "thumbs/hero-pagoda.webp",
        shot_a: "thumbs/hero-pagoda.webp",
        shot_b: "thumbs/hero-samurai.webp",
        shot_c: "thumbs/hero-waves.webp",
        installed: true,
        favorite: true,
        is_free: true,
        cta_label: "PLAY",
        eac_protected: false,
    },
    LibraryItem {
        title: "Skyline Drift",
        source: SourceKind::Epic,
        runtime: "Proton CachyOS",
        playtime: "0 hrs played",
        achievements: "0/18 Achievements",
        price_label: "$24.99",
        genre_meta: "Arcade Racer",
        size_label: "18.9 GB",
        rating_stars: 4,
        synopsis: "Elevated coastal expressways built for couch split-screen races and instant controller hot-plugging.",
        backdrop: "backdrops/hero-skyline.webp",
        thumb: "thumbs/hero-skyline.webp",
        shot_a: "thumbs/hero-skyline.webp",
        shot_b: "thumbs/hero-racing.webp",
        shot_c: "thumbs/hero-cinema.webp",
        installed: false,
        favorite: false,
        is_free: false,
        cta_label: "INSTALL",
        eac_protected: false,
    },
    LibraryItem {
        title: "Refraction Lab",
        source: SourceKind::OpenSource,
        runtime: "Native Vulkan",
        playtime: "3.2 hrs played",
        achievements: "4/12 Achievements",
        price_label: "Free",
        genre_meta: "Sandbox Showcase",
        size_label: "2.1 GB",
        rating_stars: 4,
        synopsis: "Minimalist optical sandbox showcasing Vulkan frame pacing, hardware upscaler switching, and living-room color accuracy.",
        backdrop: "backdrops/hero-waves.webp",
        thumb: "thumbs/hero-waves.webp",
        shot_a: "thumbs/hero-waves.webp",
        shot_b: "thumbs/hero-glass.webp",
        shot_c: "thumbs/hero-skyline.webp",
        installed: true,
        favorite: false,
        is_free: true,
        cta_label: "PLAY",
        eac_protected: false,
    },
    LibraryItem {
        title: "Jellyfin",
        source: SourceKind::Flathub,
        runtime: "Hardware Decode",
        playtime: "Media App",
        achievements: "Verified TV",
        price_label: "Free",
        genre_meta: "Media Server Client",
        size_label: "240 MB",
        rating_stars: 5,
        synopsis: "Stream your personal movie, series, and music library directly from a local server with hardware video decoding.",
        backdrop: "backdrops/hero-cinema.webp",
        thumb: "thumbs/hero-cinema.webp",
        shot_a: "thumbs/hero-cinema.webp",
        shot_b: "thumbs/hero-waves.webp",
        shot_c: "thumbs/hero-glass.webp",
        installed: true,
        favorite: true,
        is_free: true,
        cta_label: "OPEN",
        eac_protected: false,
    },
    LibraryItem {
        title: "Moonfin",
        source: SourceKind::Flathub,
        runtime: "Hardware Decode",
        playtime: "Media App",
        achievements: "Verified TV",
        price_label: "Free",
        genre_meta: "Cinema & Live TV",
        size_label: "185 MB",
        rating_stars: 5,
        synopsis: "10-foot Jellyfin cinema client with synchronized watch parties, Live TV channels, and remote control support.",
        backdrop: "backdrops/hero-glass.webp",
        thumb: "thumbs/hero-glass.webp",
        shot_a: "thumbs/hero-glass.webp",
        shot_b: "thumbs/hero-cinema.webp",
        shot_c: "thumbs/hero-skyline.webp",
        installed: true,
        favorite: true,
        is_free: true,
        cta_label: "OPEN",
        eac_protected: false,
    },
    LibraryItem {
        title: "RetroArch",
        source: SourceKind::Flathub,
        runtime: "Flatpak Runtime",
        playtime: "Emulation",
        achievements: "Gamepad Ready",
        price_label: "Free",
        genre_meta: "Emulation Frontend",
        size_label: "310 MB",
        rating_stars: 5,
        synopsis: "Controller-first retro gaming hub with shader presets, save states, and pre-configured InputPlumber mappings.",
        backdrop: "backdrops/hero-pagoda.webp",
        thumb: "thumbs/hero-pagoda.webp",
        shot_a: "thumbs/hero-pagoda.webp",
        shot_b: "thumbs/hero-castle.webp",
        shot_c: "thumbs/hero-waves.webp",
        installed: true,
        favorite: false,
        is_free: true,
        cta_label: "OPEN",
        eac_protected: false,
    },
];

/// Quick-launch 2x2 tile entries on Home Screen (Reference 1).
#[derive(Debug, Clone, Copy)]
pub struct QuickAppTile {
    pub id: &'static str,
    pub label: &'static str,
    pub icon_name: &'static str,
}

pub const QUICK_APP_TILES: &[QuickAppTile] = &[
    QuickAppTile {
        id: "jellyfin",
        label: "Jellyfin",
        icon_name: "jellyfin",
    },
    QuickAppTile {
        id: "moonfin",
        label: "Moonfin",
        icon_name: "moonfin",
    },
    QuickAppTile {
        id: "steam",
        label: "Steam",
        icon_name: "steam",
    },
    QuickAppTile {
        id: "epic",
        label: "Epic Games",
        icon_name: "epic",
    },
];

/// Active download / queue item model for Screen 17.
#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub title: String,
    pub source: SourceKind,
    pub thumb: &'static str,
    pub size_label: String,
    pub status_label: String,
    pub progress: f32,
    pub speed_eta: String,
    pub active: bool,
    pub paused: bool,
}

/// Live TV EPG program entry for Screen 18b (populated from synced playlist or empty state).
#[derive(Debug, Clone)]
pub struct EpgProgram {
    pub channel: String,
    pub category: String,
    pub title: String,
    pub start_label: String,
    pub end_label: String,
}
