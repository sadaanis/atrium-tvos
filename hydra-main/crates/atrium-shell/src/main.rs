//! `atrium-shell` — Unified pure-Rust `gpui-ce` console shell for Atrium TVOS V1.
//!
//! Smoked Liquid-Glass design system covering all 18 console screens:
//! Home, Game Detail, Storefront, Library Grid, Settings, Quick Overlay,
//! Expanded Sidebar + InputPlumber Mapping, Party Voice + Hermes Couch AI,
//! Greeter Sign-In, Create Console Profile, First-Boot Onboarding, EAC Linux v2,
//! ESP32 Atrium Bridge modal, Downloads & Shared Storage, Global Search + OSK,
//! and Media Hub + Live TV EPG.

mod ui;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use atrium_ipc::{EacDiagnostic, FeatureFlags, GpuInfo, ProfileKind};
use atrium_shell::{
    assets, audio_haptics, detail_api, download_sources, eac_wizard, flathub, focus, greetd, input,
    launcher, library_scanner, onboarding, profiles, router, store_api, telemetry, theme_manager,
    tvd_client, wallpaper,
};
use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, Render, Styled, Window,
    WindowBounds, WindowOptions, div, px, rgb, size,
};
use hydra_bp_nav::FocusDirection;

use audio_haptics::{UiAudioPlayer, UiCue};
use flathub::FlathubApp;
use focus::FocusCoordinator;
use input::{ActiveInputDevice, GamepadAction, GamepadInputEvent, InputState};
use launcher::{ActiveSteamDownload, InstallDispatch, InstallProgressEvent};
use library_scanner::InstalledItem;
use profiles::ConsoleProfile;
use router::{
    AppearanceSubTab, ClassicsSubTab, CompatibilitySubTab, DisplaySubTab, DownloadsSettingsSubTab,
    LibraryFilter, LibrarySort, MediaTab, OverlayMode, SettingsCategory, ShellRoute, ShellRouter,
    StoreTab,
};
use store_api::StoreEntry;
use telemetry::SystemTelemetry;
use theme_manager::{AppearanceConfig, DiscoveredTheme};
use ui::catalog::{DownloadItem, EpgProgram};
use ui::social_ai::PartyMember;
use ui::theme;
use ui::theme_css::{self, ActiveCssTheme};
use ui::wallpaper::WallpaperRenderer;
use wallpaper::{ProceduralPreset, WallpaperBackendKind, WallpaperController};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetailTarget {
    Installed(usize),
    Store(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CreateProfileStep {
    PickKind,
    Configure(ProfileKind),
}

#[derive(Debug, Parser)]
#[command(
    name = "atrium-shell",
    version,
    about = "Atrium TVOS gpui-ce Console Shell"
)]
struct Cli {
    /// Launch straight into Greeter mode (`greetd`).
    #[arg(long)]
    greeter: bool,

    /// Launch straight into First-Boot Onboarding Wizard.
    #[arg(long)]
    onboarding: bool,

    /// Launch straight into Quick In-Game Overlay over Home.
    #[arg(long)]
    overlay: bool,

    /// Initial route or screen (`home`, `detail`, `store`, `library`, `settings`, `overlay`,
    /// `sidebar`, `social`, `greeter`, `onboarding`, `create_profile`, `eac`, `bridge`,
    /// `downloads`, `search`, `media`).
    #[arg(long, default_value = "home")]
    route: String,

    /// Alias for `--route` covering all shell screens.
    #[arg(long)]
    screen: Option<String>,

    /// Start on a specific store tab (`featured`, `steam`, `epic`, `apps`, `free`, `classics`).
    #[arg(long)]
    store_tab: Option<String>,

    /// Start on a specific Classics sub-tab (`catalogue`, `emulators`, `recomps`, `roms`).
    #[arg(long)]
    classics_tab: Option<String>,

    /// Optional initial modal on Classics Emulators (`memcards`, `ps4pkg`).
    #[arg(long)]
    emulators_modal: Option<String>,

    /// Optional initial tab on Expanded In-Game Sidebar (`perf`, `upscaling`, `controls`, `audio`, `bridge`, `power`).
    #[arg(long)]
    sidebar_tab: Option<String>,

    /// Open straight into the unified Trophies & Souvenirs modal.
    #[arg(long)]
    trophies: bool,

    /// Start on a specific settings category (`display`, `audio`, `controllers`, `accounts`,
    /// `media`, `eac`, `ai`, `system`).
    #[arg(long)]
    settings_tab: Option<String>,

    /// Start on the Media Hub screen.
    #[arg(long)]
    media: bool,

    /// Initial Hero / Game Detail item index.
    #[arg(long, default_value_t = 0)]
    tile: usize,

    /// Optional Steam App ID to open directly on `--screen detail`.
    #[arg(long)]
    detail_appid: Option<u32>,

    /// Optional initial modal on `--screen detail` (`artwork`, `downloads`, `settings`).
    #[arg(long)]
    detail_modal: Option<String>,

    /// Optional initial modal on `--screen library` (`scan`).
    #[arg(long)]
    library_modal: Option<String>,

    /// Optional `hydralauncher://` or `atrium://` URI to import on startup.
    #[arg(long)]
    open_uri: Option<String>,

    /// Window width override (default 1280).
    #[arg(long, default_value_t = 1280.0)]
    width: f32,

    /// Window height override (default 720).
    #[arg(long, default_value_t = 720.0)]
    height: f32,

    /// Replace spatial slides/zooms with fast opacity crossfades.
    #[arg(long)]
    reduced_motion: bool,

    /// Initial prompt glyph device override (`kb`, `ps`, `xbox`, `nintendo`).
    #[arg(long)]
    input_device: Option<String>,

    /// Initial wallpaper backend override (`shader`, `video`, `web`, `anim`, `reactive`).
    #[arg(long)]
    wallpaper: Option<String>,

    /// Initial procedural shader preset override (`orbital`, `ribbon`, `monolith`).
    #[arg(long)]
    shader: Option<String>,

    /// Initial Hydra CSS theme id override (`atrium-default`, `obsidian-frost`, `midnight-slate`).
    #[arg(long)]
    theme: Option<String>,

    /// Run non-GUI diagnostics and exit 0.
    #[arg(long)]
    smoke_test: bool,
}

fn format_speed_eta(speed_bps: u64, eta_secs: u64) -> String {
    let speed = if speed_bps >= 1024 * 1024 {
        format!("{:.1} MB/s", speed_bps as f64 / (1024.0 * 1024.0))
    } else if speed_bps >= 1024 {
        format!("{:.0} KB/s", speed_bps as f64 / 1024.0)
    } else if speed_bps > 0 {
        format!("{speed_bps} B/s")
    } else {
        "0 KB/s".to_string()
    };
    if eta_secs == 0 {
        return speed;
    }
    let eta = if eta_secs >= 3600 {
        format!("{}h {}m", eta_secs / 3600, (eta_secs % 3600) / 60)
    } else if eta_secs >= 60 {
        format!("{}m {}s", eta_secs / 60, eta_secs % 60)
    } else {
        format!("{eta_secs}s")
    };
    format!("{speed} • ETA {eta}")
}

fn parse_route(cli: &Cli) -> (ShellRoute, OverlayMode) {
    if cli.open_uri.is_some() {
        return (
            ShellRoute::Store(StoreTab::DownloadSources),
            OverlayMode::None,
        );
    }
    if cli.greeter {
        return (ShellRoute::Greeter, OverlayMode::None);
    }
    if cli.onboarding {
        return (ShellRoute::Onboarding, OverlayMode::None);
    }
    if cli.overlay {
        return (ShellRoute::Home, OverlayMode::QuickOverlay);
    }
    if cli.media {
        return (ShellRoute::MediaHub(MediaTab::LiveTv), OverlayMode::None);
    }
    if let Some(tab) = cli.store_tab.as_deref() {
        let parsed = match tab.trim().to_ascii_lowercase().as_str() {
            "trending" | "hot" => StoreTab::Trending,
            "foryou" | "for-you" | "weekly" => StoreTab::ForYou,
            "steam" => StoreTab::Steam,
            "epic" => StoreTab::Epic,
            "free" => StoreTab::Free,
            "classics" | "recomps" => StoreTab::Classics,
            "apps" | "flathub" => StoreTab::Apps,
            "sources" | "download_sources" | "download-sources" => StoreTab::DownloadSources,
            "downloads" => StoreTab::Downloads,
            _ => StoreTab::Catalogue,
        };
        return (ShellRoute::Store(parsed), OverlayMode::None);
    }
    if let Some(cat) = cli.settings_tab.as_deref() {
        let parsed = match cat.trim().to_ascii_lowercase().as_str() {
            "appearance" | "themes" | "wallpaper" => SettingsCategory::Appearance,
            "audio" | "tv" => SettingsCategory::AudioAndTvControl,
            "controllers" => SettingsCategory::Controllers,
            "accounts" => SettingsCategory::Accounts,
            "media" => SettingsCategory::MediaHub,
            "eac" | "eacv2" => SettingsCategory::AntiCheat,
            "ai" => SettingsCategory::CouchAi,
            "downloads" | "debrid" => SettingsCategory::Downloads,
            "compatibility" | "compat" | "proton" | "umu" => SettingsCategory::Compatibility,
            "system" => SettingsCategory::System,
            _ => SettingsCategory::DisplayAndUpscaling,
        };
        return (ShellRoute::Settings(parsed), OverlayMode::None);
    }
    let key = cli
        .screen
        .as_deref()
        .unwrap_or(&cli.route)
        .trim()
        .to_ascii_lowercase();
    match key.as_str() {
        "greeter" => (ShellRoute::Greeter, OverlayMode::None),
        "create_profile" | "create-profile" => (ShellRoute::CreateProfile, OverlayMode::None),
        "onboarding" => (ShellRoute::Onboarding, OverlayMode::None),
        "detail" | "game_detail" => (ShellRoute::GameDetail(cli.tile), OverlayMode::None),
        "store" => (ShellRoute::Store(StoreTab::Catalogue), OverlayMode::None),
        "library" => (ShellRoute::Library(LibraryFilter::All), OverlayMode::None),
        "settings" => (
            ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
            OverlayMode::None,
        ),
        "overlay" => (ShellRoute::Home, OverlayMode::QuickOverlay),
        "sidebar" => (ShellRoute::Home, OverlayMode::ExpandedSidebar),
        "social" | "party" | "ai" => (ShellRoute::Home, OverlayMode::PartyVoiceAndAi),
        "bridge" => (ShellRoute::Home, OverlayMode::BridgeModal),
        "search" => (ShellRoute::Home, OverlayMode::GlobalSearch),
        "eac" => (ShellRoute::EacMode, OverlayMode::None),
        "downloads" => (ShellRoute::Downloads, OverlayMode::None),
        "media" => (ShellRoute::MediaHub(MediaTab::LiveTv), OverlayMode::None),
        _ => (ShellRoute::Home, OverlayMode::None),
    }
}

fn initial_focus_for(route: ShellRoute, overlay: OverlayMode) -> &'static str {
    match overlay {
        OverlayMode::QuickOverlay => "overlay:dock:1",
        OverlayMode::ExpandedSidebar => "sidebar:nav:2",
        OverlayMode::PartyVoiceAndAi => "ai:input",
        OverlayMode::BridgeModal => "bridge:flash",
        OverlayMode::GlobalSearch => "search:input",
        OverlayMode::None => match route {
            ShellRoute::Greeter => "greeter:profile:0",
            ShellRoute::CreateProfile => "create:0",
            ShellRoute::Onboarding => "onboarding:0",
            ShellRoute::Home | ShellRoute::Overlay => "home:hero",
            ShellRoute::GameDetail(_) => "detail:play",
            ShellRoute::Store(_) => "store:spotlight",
            ShellRoute::Library(_) => "library:item:0",
            ShellRoute::Settings(_) => "settings:cat:0",
            ShellRoute::EacMode => "eac:enable",
            ShellRoute::Downloads => "downloads:pause",
            ShellRoute::MediaHub(_) => "media:0",
        },
    }
}

fn detect_opaque_glass_fallback() -> bool {
    std::env::var("ATRIUM_OPAQUE_GLASS").is_ok_and(|v| v == "1")
}

struct TvdSnapshot {
    connected: bool,
    gpu: Option<GpuInfo>,
    eac: Option<EacDiagnostic>,
    features: FeatureFlags,
    hwaccel: Option<String>,
    ai_tier: Option<String>,
}

struct CustomArtworkHydration {
    game_key: String,
    cover_key: Option<String>,
    hero_key: Option<String>,
    _logo_key: Option<String>,
    _icon_key: Option<String>,
}

enum ShellEvent {
    TvdHydrated(Box<TvdSnapshot>),
    DbReady(atrium_db::DbOpenReport),
    ProfilesLoaded(Vec<ConsoleProfile>),
    FlathubLoaded(Vec<FlathubApp>),
    LibraryScanned(Vec<InstalledItem>),
    LibraryArtReady(Vec<(String, Option<String>, Option<String>)>),
    SteamDownloadsPolled(Vec<ActiveSteamDownload>),
    StorePageLoaded(store_api::StorePageResult),
    StoreArtReady(Vec<(String, String)>),
    StoreHeroReady(String, String),
    DetailMetadataReady {
        id: String,
        short_description: Option<String>,
        screenshot_keys: Vec<String>,
        hero_key: Option<String>,
        cover_key: Option<String>,
    },
    SteamAchievementsSynced(Vec<(u32, Option<(u32, u32)>)>),
    RichDetailReady(Box<detail_api::RichGameDetail>),
    FullScreenshotReady(String, usize, String),
    CustomArtworkLoaded(Vec<CustomArtworkHydration>),
    ArtworkCandidatesReady(u64, Vec<detail_api::ArtworkCandidate>),
    ArtworkOverrideApplied(Result<(String, detail_api::ArtworkSlot, String), String>),
    ArtworkOverrideCleared(String, detail_api::ArtworkSlot),
    InstallProgress(InstallProgressEvent),
    DownloadSourcesLoaded(Vec<atrium_db::DownloadSourceRecord>),
    DownloadOptionsLoaded(String, Vec<download_sources::MatchedDownloadOption>),
    TvdDownloadsPolled(Vec<tvd_client::TvdDownloadStatus>),
    TorrentFilesInspected(Result<Vec<tvd_client::TorrentFileEntry>, String>),
    DebridConfigLoaded(Vec<tvd_client::DebridProviderState>),
    DebridTestCompleted(String, tvd_client::DebridTestOutcome),
    CompatHydrated {
        tools: tvd_client::HostCompatTools,
        epic: tvd_client::EpicAuthStatus,
        protons: Vec<tvd_client::InstalledProton>,
        scan_roots: Vec<tvd_client::ScanRoot>,
    },
    CompatJobsPolled(Vec<tvd_client::CompatJobStatus>),
    ProtonReleasesLoaded(Result<Vec<tvd_client::ProtonRelease>, String>),
    InstalledProtonsLoaded(Vec<tvd_client::InstalledProton>),
    EpicStatusLoaded(tvd_client::EpicAuthStatus),
    GameSettingsLoaded(atrium_db::GameSettingsRecord),
    DriveScanCompleted(Result<Vec<tvd_client::DiscoveredGame>, String>),
    EmulatorsHydrated {
        emulators: Vec<tvd_client::EmulatorStatus>,
        rom_root: String,
        roms: Vec<atrium_db::RomEntryRecord>,
        memcards: Vec<tvd_client::Ps2MemcardInfo>,
        recomps: Vec<tvd_client::RecompStatus>,
    },
    EmulatorJobsPolled(Vec<tvd_client::EmulatorJobStatus>),
    RomsUpdated(Vec<atrium_db::RomEntryRecord>),
    Ps2MemcardsUpdated(Vec<tvd_client::Ps2MemcardInfo>),
    Ps4PkgInspected(Result<String, String>),
    RecompsUpdated(Vec<tvd_client::RecompStatus>),
    RomRematchResults(Vec<tvd_client::RomMatchCandidate>),
    AchievementsHydrated {
        summaries: Vec<tvd_client::GameAchievementSummary>,
        rows: Vec<atrium_db::AchievementRecord>,
        souvenirs: Vec<atrium_db::SouvenirRecord>,
        retro: tvd_client::RetroConfigStatus,
        scx: tvd_client::ScxStatus,
        bindings: tvd_client::InputProfileBindings,
    },
    DetailAchievementsLoaded {
        achievements: Vec<atrium_db::AchievementRecord>,
        save_stats: tvd_client::SaveStatsReport,
        souvenirs: Vec<atrium_db::SouvenirRecord>,
    },
    AchievementUnlockedSignal(tvd_client::UnlockEventPayload),
    RetroConfigUpdated(tvd_client::RetroConfigStatus),
    ScxStatusUpdated(tvd_client::ScxStatus),
    InputBindingsUpdated(tvd_client::InputProfileBindings),
    Navigate(ShellRoute, &'static str),
    HolyarrsStatusUpdated(tvd_client::HolyarrsStatus),
    CollectionsLoaded(
        Vec<atrium_db::CollectionRecord>,
        std::collections::HashMap<String, std::collections::HashSet<String>>,
    ),
    GamepadInput(GamepadInputEvent),
    ActiveClientChanged(bool, Option<String>),
    ThemesLoaded(Vec<DiscoveredTheme>),
    ThemeImported(Result<DiscoveredTheme, String>),
    Telemetry(Box<SystemTelemetry>),
    Toast(String),
}

pub(crate) struct AtriumShellView {
    pub(crate) router: ShellRouter,
    pub(crate) focus: FocusCoordinator,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) viewport_h: f32,
    pub(crate) window_active: bool,
    pub(crate) opaque_glass: bool,
    pub(crate) telemetry: SystemTelemetry,
    pub(crate) hero_index: usize,
    pub(crate) focus_generation: u64,
    pub(crate) backdrop_generation: u64,
    pub(crate) prev_backdrop_key: Option<String>,
    pub(crate) detail_prev_backdrop_key: Option<String>,
    pub(crate) detail_backdrop_gen: u64,
    pub(crate) detail_loading: bool,
    pub(crate) detail_rich: Option<detail_api::RichGameDetail>,
    pub(crate) detail_scroll: gpui::ScrollHandle,
    pub(crate) detail_synopsis_expanded: bool,
    pub(crate) detail_lightbox_idx: Option<usize>,
    pub(crate) detail_download_options_open: bool,
    pub(crate) detail_matched_options: Vec<download_sources::MatchedDownloadOption>,
    pub(crate) torrent_picker_option: Option<download_sources::MatchedDownloadOption>,
    pub(crate) torrent_picker_files: Vec<tvd_client::TorrentFileEntry>,
    pub(crate) torrent_picker_selected: std::collections::HashSet<usize>,
    pub(crate) torrent_picker_loading: bool,
    pub(crate) torrent_picker_error: Option<String>,
    pub(crate) download_sources: Vec<atrium_db::DownloadSourceRecord>,
    pub(crate) source_url_input: String,
    pub(crate) source_url_focused: bool,
    pub(crate) downloads_sub_tab: DownloadsSettingsSubTab,
    pub(crate) debrid_providers: Vec<tvd_client::DebridProviderState>,
    pub(crate) debrid_active_provider: String,
    pub(crate) debrid_token_input: String,
    pub(crate) debrid_token_focused: bool,
    pub(crate) debrid_test_results:
        std::collections::HashMap<String, tvd_client::DebridTestOutcome>,
    pub(crate) stop_seeding_on_complete: bool,
    pub(crate) auto_extract_archives: bool,
    // Phase 7 — Native Epic (Legendary), Proton Manager, Per-Game Settings & Drive Scanner
    pub(crate) compat_sub_tab: CompatibilitySubTab,
    pub(crate) compat_tools: tvd_client::HostCompatTools,
    pub(crate) epic_status: tvd_client::EpicAuthStatus,
    pub(crate) epic_auth_modal_open: bool,
    pub(crate) epic_auth_code_input: String,
    pub(crate) epic_auth_code_focused: bool,
    pub(crate) steam_sync_modal_open: bool,
    pub(crate) steam_sync_id_input: String,
    pub(crate) steam_sync_id_focused: bool,
    pub(crate) steam_sync_key_input: String,
    pub(crate) steam_sync_key_focused: bool,
    pub(crate) installed_protons: Vec<tvd_client::InstalledProton>,
    pub(crate) proton_releases: Vec<tvd_client::ProtonRelease>,
    pub(crate) proton_releases_loading: bool,
    pub(crate) tvd_downloads_cache: Vec<tvd_client::TvdDownloadStatus>,
    pub(crate) compat_jobs_cache: Vec<tvd_client::CompatJobStatus>,
    pub(crate) detail_game_settings_modal_open: bool,
    pub(crate) detail_game_settings: atrium_db::GameSettingsRecord,
    pub(crate) game_settings_args_focused: bool,
    pub(crate) scan_drives_modal_open: bool,
    pub(crate) scan_roots: Vec<tvd_client::ScanRoot>,
    pub(crate) scan_drive_path_input: String,
    pub(crate) scan_drive_path_focused: bool,
    pub(crate) scan_drive_loading: bool,
    pub(crate) scan_discovered: Vec<tvd_client::DiscoveredGame>,
    pub(crate) scan_selected_ids: std::collections::HashSet<String>,
    // Phase 8 — Hydra Classics (7 Emulators, ROMs, PS2 Memcards, shadPS4 .pkg, Recomps)
    pub(crate) classics_sub_tab: ClassicsSubTab,
    pub(crate) emulators: Vec<tvd_client::EmulatorStatus>,
    pub(crate) emulator_jobs_cache: Vec<tvd_client::EmulatorJobStatus>,
    pub(crate) rom_root_input: String,
    pub(crate) rom_root_focused: bool,
    pub(crate) scanned_roms: Vec<atrium_db::RomEntryRecord>,
    pub(crate) ps2_memcards: Vec<tvd_client::Ps2MemcardInfo>,
    pub(crate) ps2_memcards_modal_open: bool,
    pub(crate) ps2_mc_name_input: String,
    pub(crate) ps2_mc_name_focused: bool,
    pub(crate) ps2_mc_target_rom_id: Option<String>,
    pub(crate) ps4_pkg_modal_open: bool,
    pub(crate) ps4_base_pkg_input: String,
    pub(crate) ps4_base_pkg_focused: bool,
    pub(crate) ps4_update_pkg_input: String,
    pub(crate) ps4_update_pkg_focused: bool,
    pub(crate) ps4_pkg_status_text: Option<String>,
    pub(crate) recomps: Vec<tvd_client::RecompStatus>,
    pub(crate) recomp_rom_modal_open: bool,
    pub(crate) recomp_rom_target_slug: String,
    pub(crate) recomp_rom_path_input: String,
    pub(crate) recomp_rom_path_focused: bool,
    pub(crate) rom_rematch_modal_open: bool,
    pub(crate) rom_rematch_target_id: String,
    pub(crate) rom_rematch_target_sys: String,
    pub(crate) rom_rematch_query: String,
    pub(crate) rom_rematch_focused: bool,
    pub(crate) rom_rematch_candidates: Vec<tvd_client::RomMatchCandidate>,
    pub(crate) detail_artwork_modal_open: bool,
    pub(crate) artwork_slot: detail_api::ArtworkSlot,
    pub(crate) artwork_search_query: String,
    pub(crate) artwork_search_focused: bool,
    pub(crate) artwork_local_path: String,
    pub(crate) artwork_local_focused: bool,
    pub(crate) artwork_sgdb_key_input: String,
    pub(crate) artwork_sgdb_key_focused: bool,
    pub(crate) artwork_candidates: Vec<detail_api::ArtworkCandidate>,
    pub(crate) artwork_loading: bool,
    pub(crate) artwork_req_gen: u64,
    pub(crate) detail_user_rating: u8,
    pub(crate) detail_user_review_text: String,
    pub(crate) detail_review_focused: bool,
    pub(crate) pending_prefetch: Option<(detail_api::DetailFetchRequest, Instant)>,
    pub(crate) prefetched_keys: std::collections::HashSet<String>,
    pub(crate) input: InputState,
    pub(crate) last_mouse_pos: Option<Point<Pixels>>,
    pub(crate) last_mouse_move: Instant,
    pub(crate) trophies_modal_open: bool,
    // Phase 9 — Unified Achievements, Souvenirs, Save Stats, scx, InputPlumber
    pub(crate) achievement_summaries: Vec<tvd_client::GameAchievementSummary>,
    pub(crate) all_achievements: Vec<atrium_db::AchievementRecord>,
    pub(crate) trophies_platform_filter: String,
    pub(crate) souvenirs: Vec<atrium_db::SouvenirRecord>,
    pub(crate) detail_achievements: Vec<atrium_db::AchievementRecord>,
    pub(crate) detail_save_stats: Option<tvd_client::SaveStatsReport>,
    pub(crate) detail_souvenirs: Vec<atrium_db::SouvenirRecord>,
    pub(crate) retro_config: tvd_client::RetroConfigStatus,
    pub(crate) retro_auth_modal_open: bool,
    pub(crate) retro_user_input: String,
    pub(crate) retro_user_focused: bool,
    pub(crate) retro_key_input: String,
    pub(crate) retro_key_focused: bool,
    pub(crate) unlock_toast: Option<(tvd_client::UnlockEventPayload, Instant)>,
    pub(crate) scx_status: tvd_client::ScxStatus,
    pub(crate) inputplumber_bindings: tvd_client::InputProfileBindings,
    pub(crate) cpu_history: Vec<u8>,
    pub(crate) gpu_history: Vec<u8>,
    pub(crate) holyarrs_status: tvd_client::HolyarrsStatus,
    pub(crate) library_sort: LibrarySort,
    pub(crate) collections: Vec<atrium_db::CollectionRecord>,
    pub(crate) active_collection_id: Option<String>,
    pub(crate) collection_memberships:
        std::collections::HashMap<String, std::collections::HashSet<String>>,
    pub(crate) new_collection_input: String,
    pub(crate) new_collection_focused: bool,
    pub(crate) library_context_item: Option<usize>,
    pub(crate) detail_target: DetailTarget,
    pub(crate) library_items: Vec<InstalledItem>,
    pub(crate) store_catalog: Vec<StoreEntry>,
    pub(crate) store_loading: bool,
    pub(crate) store_page_loading: bool,
    pub(crate) store_filters: store_api::StoreQueryFilters,
    pub(crate) store_page: usize,
    pub(crate) store_total_count: u64,
    pub(crate) store_has_more: bool,
    pub(crate) store_query_gen: u64,
    pub(crate) store_scroll: gpui::ScrollHandle,
    pub(crate) store_search_focused: bool,
    pub(crate) store_focus: usize,
    pub(crate) library_focus: usize,
    pub(crate) display_sub_tab: DisplaySubTab,
    pub(crate) display_mode_idx: usize,
    pub(crate) vrr_enabled: bool,
    pub(crate) ui_scale_pct: u16,
    pub(crate) hdr_enabled: bool,
    pub(crate) hdr_peak_nits: u16,
    pub(crate) sdr_brightness_nits: u16,
    pub(crate) vrs_enabled: bool,
    pub(crate) spatial_scaler_idx: usize,
    pub(crate) overlay_dock_idx: usize,
    pub(crate) sidebar_nav_idx: usize,
    pub(crate) active_input_profile: &'static str,
    pub(crate) tdp_watts: u8,
    pub(crate) tv_shelf: Vec<FlathubApp>,
    pub(crate) flathub_live: bool,
    pub(crate) wizard: onboarding::OnboardingWizard,
    pub(crate) tvd_connected: bool,
    pub(crate) gpu_info: Option<GpuInfo>,
    pub(crate) eac_diag: Option<EacDiagnostic>,
    pub(crate) hwaccel_label: Option<String>,
    pub(crate) couch_ai_tier_label: Option<String>,
    pub(crate) db_report: Option<atrium_db::DbOpenReport>,
    pub(crate) wallpaper: WallpaperController,
    pub(crate) wallpaper_view: WallpaperRenderer,
    pub(crate) appearance_sub_tab: AppearanceSubTab,
    pub(crate) discovered_themes: Vec<DiscoveredTheme>,
    pub(crate) active_theme: ActiveCssTheme,
    pub(crate) theme_import_modal_open: bool,
    pub(crate) theme_import_input: String,
    pub(crate) tvd_active_client: Option<String>,
    pub(crate) profiles: Vec<ConsoleProfile>,
    pub(crate) active_profile: String,
    pub(crate) selected_profile_idx: usize,
    pub(crate) create_profile_step: CreateProfileStep,
    pub(crate) new_profile_name: String,
    pub(crate) new_profile_pin_enabled: bool,
    pub(crate) new_profile_error: Option<String>,
    pub(crate) pending_iroh_id: Option<String>,
    pub(crate) pin_entry: Vec<&'static str>,
    pub(crate) party_members: Vec<PartyMember>,
    pub(crate) mic_muted: bool,
    pub(crate) ai_transcript: String,
    pub(crate) ai_summary: String,
    pub(crate) bridge_fw_idx: usize,
    pub(crate) bridge_flashing: bool,
    pub(crate) bridge_progress: f32,
    pub(crate) downloads: Vec<DownloadItem>,
    pub(crate) epg_programs: Vec<EpgProgram>,
    pub(crate) search_query: String,
    pub(crate) search_filter_idx: usize,
    pub(crate) osk_row: usize,
    pub(crate) osk_col: usize,
    pub(crate) upscaler_idx: usize,
    pub(crate) fps_cap_idx: usize,
    pub(crate) anticheat_safe_mode: bool,
    pub(crate) power_profile: &'static str,
    pub(crate) volume_pct: u8,
    pub(crate) party_volume_pct: u8,
    pub(crate) mic_volume_pct: u8,
    pub(crate) audio_output_idx: usize,
    pub(crate) ui_sounds_enabled: bool,
    ui_audio: UiAudioPlayer,
    pub(crate) toast: Option<(String, Instant)>,
    pub(crate) last_cue: Option<UiCue>,
    event_tx: mpsc::Sender<ShellEvent>,
}

struct ShellLaunchConfig {
    initial: ShellRoute,
    initial_overlay: OverlayMode,
    initial_tile: usize,
    initial_h: f32,
    reduced_motion: bool,
    initial_device: ActiveInputDevice,
    initial_wallpaper: Option<WallpaperBackendKind>,
    initial_shader: Option<ProceduralPreset>,
    initial_theme: Option<String>,
    initial_appearance_tab: AppearanceSubTab,
    initial_detail_appid: Option<u32>,
    initial_detail_modal: Option<String>,
    initial_library_modal: Option<String>,
    initial_open_uri: Option<String>,
    initial_classics_tab: ClassicsSubTab,
    initial_emulators_modal: Option<String>,
    initial_sidebar_tab: usize,
    initial_trophies_open: bool,
}

impl AtriumShellView {
    fn new(config: ShellLaunchConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ShellLaunchConfig {
            initial,
            initial_overlay,
            initial_tile,
            initial_h,
            reduced_motion,
            initial_device,
            initial_wallpaper,
            initial_shader,
            initial_theme,
            initial_appearance_tab,
            initial_detail_appid,
            initial_detail_modal,
            initial_library_modal,
            initial_open_uri,
            initial_classics_tab,
            initial_emulators_modal,
            initial_sidebar_tab,
            initial_trophies_open,
        } = config;
        let active_user = std::env::var("USER").unwrap_or_else(|_| "Player".to_string());
        let initial_telemetry = SystemTelemetry {
            active_user: active_user.clone(),
            clock_label: "—:—".to_string(),
            ..Default::default()
        };
        let window_active = window.is_window_active();
        cx.observe_window_activation(window, |view, window, cx| {
            view.window_active = window.is_window_active();
            if view.window_active {
                cx.notify();
            }
        })
        .detach();
        let tv_shelf = flathub::filter_tv_controller_ready(&flathub::builtin_tv_shelf_seed());
        let focus_handle = cx.focus_handle();
        let (event_tx, event_rx) = mpsc::channel::<ShellEvent>();
        let ui_audio = UiAudioPlayer::new();
        input::spawn_gamepad_listener({
            let tx_pad = event_tx.clone();
            let (raw_tx, raw_rx) = mpsc::channel::<GamepadInputEvent>();
            std::thread::spawn(move || {
                while let Ok(ev) = raw_rx.recv() {
                    if tx_pad.send(ShellEvent::GamepadInput(ev)).is_err() {
                        break;
                    }
                }
            });
            raw_tx
        });

        // Open crash-safe local SQLite store (WAL + FULL sync), load profiles & custom artwork off the UI thread.
        let tx_db = event_tx.clone();
        let user_for_profiles = active_user.clone();
        std::thread::spawn(move || {
            if let Ok((db, report)) = atrium_db::AtriumDb::open_default() {
                let _ = tx_db.send(ShellEvent::DbReady(report));
                if let Ok(rows) = db.list_all_custom_artwork()
                    && !rows.is_empty()
                {
                    let mut hydrated = Vec::with_capacity(rows.len());
                    for rec in rows {
                        let gkey = rec.game_key.clone();
                        let load_slot = |p: Option<String>, slot: detail_api::ArtworkSlot| {
                            let path_str = p?;
                            let path = std::path::Path::new(&path_str);
                            if !path.is_file() {
                                return None;
                            }
                            let k = detail_api::custom_art_cache_key(&gkey, slot);
                            atrium_shell::artwork::load_local_image(&k, path)
                        };
                        hydrated.push(CustomArtworkHydration {
                            game_key: rec.game_key,
                            cover_key: load_slot(rec.cover_path, detail_api::ArtworkSlot::Cover),
                            hero_key: load_slot(rec.hero_path, detail_api::ArtworkSlot::Hero),
                            _logo_key: load_slot(rec.logo_path, detail_api::ArtworkSlot::Logo),
                            _icon_key: load_slot(rec.icon_path, detail_api::ArtworkSlot::Icon),
                        });
                    }
                    let _ = tx_db.send(ShellEvent::CustomArtworkLoaded(hydrated));
                }
                let cols = db.list_collections().unwrap_or_default();
                let mut memberships: std::collections::HashMap<
                    String,
                    std::collections::HashSet<String>,
                > = std::collections::HashMap::new();
                if let Ok(pairs) = db.list_collection_memberships() {
                    for (cid, gid) in pairs {
                        memberships.entry(cid).or_default().insert(gid);
                    }
                }
                let _ = tx_db.send(ShellEvent::CollectionsLoaded(cols, memberships));
            }
            let loaded = profiles::load_profiles(&user_for_profiles);
            let _ = tx_db.send(ShellEvent::ProfilesLoaded(loaded));
            let sources = download_sources::list_sources();
            let _ = tx_db.send(ShellEvent::DownloadSourcesLoaded(sources));
        });

        if let Some(uri) = initial_open_uri {
            let tx_uri = event_tx.clone();
            std::thread::spawn(move || {
                let _ = rustls::crypto::ring::default_provider().install_default();
                let urls = download_sources::parse_install_source_uri(&uri);
                if urls.is_empty() {
                    let _ = tx_uri.send(ShellEvent::Toast(
                        "No valid download source URLs found in URI".to_string(),
                    ));
                    return;
                }
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                rt.block_on(async move {
                    let mut ok_count = 0usize;
                    let mut last_msg = String::new();
                    for u in &urls {
                        match download_sources::add_and_sync_source(u).await {
                            Ok(msg) => {
                                ok_count += 1;
                                last_msg = msg;
                            }
                            Err(e) => {
                                last_msg = e;
                            }
                        }
                    }
                    let sources = download_sources::list_sources();
                    let _ = tx_uri.send(ShellEvent::DownloadSourcesLoaded(sources));
                    if ok_count > 1 {
                        let _ = tx_uri.send(ShellEvent::Toast(format!(
                            "Imported {ok_count} download source(s)"
                        )));
                    } else if !last_msg.is_empty() {
                        let _ = tx_uri.send(ShellEvent::Toast(last_msg));
                    }
                });
            });
        }

        let tx_lib = event_tx.clone();
        std::thread::spawn(move || {
            let scanned = library_scanner::scan_installed_library();
            let missing_check = scanned.clone();
            // Persist discovered games into atrium.db cleanly off the UI thread.
            if let Ok((db, _)) = atrium_db::AtriumDb::open_default() {
                for item in &scanned {
                    let external_id = item
                        .steam_appid
                        .map(|a| a.to_string())
                        .or_else(|| item.flatpak_id.clone())
                        .unwrap_or_else(|| item.id.clone());
                    let _ = db.upsert_game(&atrium_db::GameRecord {
                        id: item.id.clone(),
                        source: item.source.label().to_ascii_lowercase(),
                        external_id,
                        title: item.title.clone(),
                        install_path: item.install_dir.as_ref().map(|p| p.display().to_string()),
                        executable: item.exec_cmd.as_ref().and_then(|c| c.first().cloned()),
                        prefix_path: None,
                        playtime_secs: 0,
                        last_played: None,
                        is_favorite: item.favorite,
                        proton_version: None,
                        umu_game_id: None,
                    });
                }
            }
            let _ = tx_lib.send(ShellEvent::LibraryScanned(scanned));
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let art_updates =
                    rt.block_on(library_scanner::prefetch_missing_steam_art(&missing_check));
                if !art_updates.is_empty() {
                    let _ = tx_lib.send(ShellEvent::LibraryArtReady(art_updates));
                }
            }
        });

        let ram_gib = initial_telemetry.ram_total_gib.unwrap_or(16.0).round() as u32;
        let initial_store_tab = match initial {
            ShellRoute::Store(t)
                if !matches!(t, StoreTab::DownloadSources | StoreTab::Downloads) =>
            {
                t
            }
            _ => StoreTab::Catalogue,
        };
        let tx_tvd = event_tx.clone();
        std::thread::spawn(move || {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                // Skip initial Store page fetch when opening `--detail-appid` directly so
                // StorePageLoaded(page=0) does not overwrite the seeded Detail entry.
                let tx_store = tx_tvd.clone();
                let skip_store_fetch = initial_detail_appid.is_some();
                let store_task = tokio::spawn(async move {
                    if skip_store_fetch {
                        return;
                    }
                    let page_res = store_api::fetch_store_page(
                        initial_store_tab,
                        store_api::StoreQueryFilters::default(),
                        0,
                        0,
                    )
                    .await;
                    let items_clone = page_res.items.clone();
                    let _ = tx_store.send(ShellEvent::StorePageLoaded(page_res));
                    let tx_art = tx_store.clone();
                    let tx_hero = tx_store.clone();
                    store_api::prefetch_store_page_artwork(
                        &items_clone,
                        move |id, key| {
                            let _ = tx_art.send(ShellEvent::StoreArtReady(vec![(id, key)]));
                        },
                        move |id, hkey| {
                            let _ = tx_hero.send(ShellEvent::StoreHeroReady(id, hkey));
                        },
                    )
                    .await;
                });

                let mut dl_poller = None;
                if let Some(client) = tvd_client::TvdClient::connect().await {
                    // Subscribe to live D-Bus signals immediately before slower hydration calls.
                    let tx_ach = tx_tvd.clone();
                    let client_ach = client.clone();
                    tokio::spawn(async move {
                        client_ach
                            .subscribe_achievement_unlocks(move |payload| {
                                let _ = tx_ach.send(ShellEvent::AchievementUnlockedSignal(payload));
                            })
                            .await;
                    });
                    let tx_sig = tx_tvd.clone();
                    let client_sub = client.clone();
                    tokio::spawn(async move {
                        client_sub
                            .subscribe_active_client_changes(move |active, cname| {
                                let _ = tx_sig.send(ShellEvent::ActiveClientChanged(active, cname));
                            })
                            .await;
                    });
                    let gpu = client.probe_gpu().await;
                    let eac = client.eac_status().await;
                    let features = client.get_features().await;
                    let hwaccel = client.recommended_media_hwaccel().await;
                    let has_dgpu = gpu
                        .as_ref()
                        .is_some_and(|g| !format!("{:?}", g.vendor).contains("Unknown"));
                    let ai_tier = client.couch_ai_tier_label(ram_gib, has_dgpu).await;
                    let active_client = client.active_client().await;
                    let connected = gpu.is_some() || eac.is_some();
                    let _ = tx_tvd.send(ShellEvent::TvdHydrated(Box::new(TvdSnapshot {
                        connected,
                        gpu,
                        eac,
                        features,
                        hwaccel,
                        ai_tier,
                    })));
                    let holyarrs = client.get_holyarrs_status().await;
                    let _ = tx_tvd.send(ShellEvent::HolyarrsStatusUpdated(holyarrs));
                    if let Some((active, cname)) = active_client {
                        let _ = tx_tvd.send(ShellEvent::ActiveClientChanged(active, cname));
                    }
                    let debrid = client.get_debrid_config().await;
                    let _ = tx_tvd.send(ShellEvent::DebridConfigLoaded(debrid));
                    let tools = client.probe_compat_tools().await;
                    let epic = client.get_epic_status().await;
                    let protons = client.list_installed_protons().await;
                    let scan_roots = client.list_scan_roots().await;
                    let _ = tx_tvd.send(ShellEvent::CompatHydrated {
                        tools,
                        epic,
                        protons,
                        scan_roots,
                    });
                    let emulators = client.list_emulators().await;
                    let rom_root = client.get_rom_root().await;
                    let roms = client.list_roms().await;
                    let memcards = client.list_ps2_memcards().await;
                    let recomps = client.list_recomps().await;
                    let _ = tx_tvd.send(ShellEvent::EmulatorsHydrated {
                        emulators,
                        rom_root,
                        roms,
                        memcards,
                        recomps,
                    });
                    let ach_summaries = client.list_achievement_summaries().await;
                    let ach_rows = client.list_all_achievements("all").await;
                    let souv_rows = client.list_souvenirs("").await;
                    let retro = client.get_retro_config().await;
                    let scx = client.get_scx_status().await;
                    let bindings = client.get_inputplumber_bindings("Tactical Shooter").await;
                    let _ = tx_tvd.send(ShellEvent::AchievementsHydrated {
                        summaries: ach_summaries,
                        rows: ach_rows,
                        souvenirs: souv_rows,
                        retro,
                        scx,
                        bindings,
                    });
                    // Poll daemon downloads, compat jobs & emulator jobs cleanly off the UI thread (~every 2s).
                    let tx_dl = tx_tvd.clone();
                    let client_dl = client.clone();
                    dl_poller = Some(tokio::spawn(async move {
                        loop {
                            let rows = client_dl.list_downloads().await;
                            let cjobs = client_dl.list_compat_jobs().await;
                            let ejobs = client_dl.list_emulator_jobs().await;
                            if tx_dl.send(ShellEvent::TvdDownloadsPolled(rows)).is_err()
                                || tx_dl.send(ShellEvent::CompatJobsPolled(cjobs)).is_err()
                                || tx_dl.send(ShellEvent::EmulatorJobsPolled(ejobs)).is_err()
                            {
                                break;
                            }
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                    }));
                }
                let live = flathub::fetch_tv_shelf_live().await;
                if !live.is_empty() {
                    let _ = tx_tvd.send(ShellEvent::FlathubLoaded(live));
                }
                let _ = store_task.await;
                // Keep the local Tokio runtime alive so D-Bus signal subscribers and the
                // 2s daemon poller run for the entire lifetime of AtriumShell.
                if let Some(h) = dl_poller {
                    let _ = h.await;
                }
            });
        });

        let tx_tel = event_tx.clone();
        std::thread::spawn(move || {
            loop {
                let snap = telemetry::sample_telemetry();
                let steam_dls = launcher::scan_active_steam_downloads();
                let _ = tx_tel.send(ShellEvent::SteamDownloadsPolled(steam_dls));
                if tx_tel.send(ShellEvent::Telemetry(Box::new(snap))).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });

        let tx_themes = event_tx.clone();
        std::thread::spawn(move || {
            let discovered = theme_manager::discover_themes(&theme_manager::themes_dir());
            let _ = tx_themes.send(ShellEvent::ThemesLoaded(discovered));
        });

        let saved_appearance =
            theme_manager::load_appearance_config(&theme_manager::appearance_config_path());
        let wp_backend = initial_wallpaper.unwrap_or(saved_appearance.wallpaper_kind);
        let wp_preset = initial_shader.unwrap_or(saved_appearance.shader_preset);
        let mut wallpaper = WallpaperController::new(
            wp_backend,
            wp_preset,
            theme_manager::themes_dir(),
            reduced_motion,
        );
        wallpaper.video_path = saved_appearance.video_path.map(std::path::PathBuf::from);
        wallpaper.animated_image_path = saved_appearance
            .animated_image_path
            .map(std::path::PathBuf::from);
        wallpaper.ensure_running();
        let mut wallpaper_view = WallpaperRenderer::new();
        if let Some(first_frame) = wallpaper.take_pending_frame() {
            wallpaper_view.upload_frame(first_frame);
        }

        let builtin_themes = theme_manager::builtin_themes();
        let want_theme_id = initial_theme.unwrap_or(saved_appearance.active_theme_id);
        let active_theme = builtin_themes
            .iter()
            .find(|t| t.id == want_theme_id)
            .map(|t| ActiveCssTheme::from_discovered(t, reduced_motion))
            .unwrap_or_else(|| ActiveCssTheme::from_discovered(&builtin_themes[0], reduced_motion));
        theme_css::set_active_css_theme(active_theme.clone());

        cx.spawn(async move |this, cx| {
            let mut active_poll = window_active;
            loop {
                let wait_ms = if active_poll { 42 } else { 400 };
                cx.background_executor()
                    .timer(Duration::from_millis(wait_ms))
                    .await;
                let update = this.update(cx, |view, cx| {
                    active_poll = view.window_active;
                    let mut changed = false;
                    while let Ok(ev) = event_rx.try_recv() {
                        match ev {
                            ShellEvent::TvdHydrated(snap) => {
                                view.tvd_connected = snap.connected;
                                view.gpu_info = snap.gpu;
                                view.eac_diag = snap.eac;
                                view.wizard.flags = snap.features;
                                view.hwaccel_label = snap.hwaccel;
                                view.couch_ai_tier_label = snap.ai_tier;
                                changed = true;
                            }
                            ShellEvent::DbReady(report) => {
                                if report.recovered_from_corruption {
                                    view.set_toast(
                                        "Recovered local database after unclean shutdown",
                                    );
                                }
                                view.db_report = Some(report);
                                changed = true;
                            }
                            ShellEvent::ProfilesLoaded(loaded) => {
                                if !loaded.is_empty() {
                                    view.profiles = loaded;
                                    changed = true;
                                }
                            }
                            ShellEvent::FlathubLoaded(apps) => {
                                view.tv_shelf = apps;
                                view.flathub_live = true;
                                changed = true;
                            }
                            ShellEvent::LibraryScanned(items) => {
                                view.library_items = items;
                                let hero_len = view.home_hero_items().len();
                                if hero_len == 0 || view.hero_index >= hero_len {
                                    view.hero_index = 0;
                                }
                                if let ShellRoute::GameDetail(_) = view.router.current()
                                    && let DetailTarget::Installed(idx) = view.detail_target
                                    && let Some(item) = view.library_items.get(idx).cloned()
                                    && item.screenshots.is_empty()
                                {
                                    view.detail_prev_backdrop_key =
                                        item.hero_key.clone().or_else(|| item.cover_key.clone());
                                    view.spawn_detail_metadata_fetch(
                                        item.id,
                                        item.steam_appid,
                                        None,
                                        None,
                                        None,
                                    );
                                }
                                changed = true;
                            }
                            ShellEvent::LibraryArtReady(updates) => {
                                for (id, cover_opt, hero_opt) in updates {
                                    if let Some(it) =
                                        view.library_items.iter_mut().find(|x| x.id == id)
                                    {
                                        if let Some(c) = cover_opt {
                                            it.cover_key = Some(c);
                                        }
                                        if let Some(h) = hero_opt {
                                            it.hero_key = Some(h);
                                        }
                                    }
                                }
                                changed = true;
                            }
                            ShellEvent::SteamDownloadsPolled(steam_dls) => {
                                // Keep only genuine active Steam downloads synced from appmanifest_*.acf.
                                view.downloads.retain(|d| {
                                    d.source != atrium_shell::library_scanner::SourceKind::Steam
                                });
                                for dl in steam_dls {
                                    let mb_done = dl.downloaded_bytes / (1024 * 1024);
                                    let mb_total = dl.total_bytes / (1024 * 1024);
                                    let cover_key = view
                                        .library_items
                                        .iter()
                                        .find(|i| i.steam_appid == Some(dl.appid))
                                        .and_then(|i| i.cover_key.clone());
                                    view.downloads.push(DownloadItem {
                                        id: dl.id,
                                        title: dl.title,
                                        source: atrium_shell::library_scanner::SourceKind::Steam,
                                        cover_key,
                                        size_label: format!("{mb_done} / {mb_total} MB"),
                                        status_label: "Downloading via Steam".into(),
                                        progress: dl.progress,
                                        speed_eta: format!("{:.0}%", dl.progress * 100.0),
                                        active: true,
                                        paused: false,
                                        is_runtime: dl.is_runtime,
                                        protocol_badge: None,
                                        peers: 0,
                                        extract_pct: None,
                                        detected_exes: Vec::new(),
                                        is_daemon_job: false,
                                        error: None,
                                    });
                                }
                                changed = true;
                            }
                            ShellEvent::StorePageLoaded(res) => {
                                if res.query_gen == view.store_query_gen {
                                    if res.page == 0 {
                                        let mut fresh = Vec::new();
                                        store_api::dedup_store_entries(&mut fresh, res.items);
                                        view.store_catalog = fresh;
                                    } else {
                                        store_api::dedup_store_entries(
                                            &mut view.store_catalog,
                                            res.items,
                                        );
                                    }
                                    view.store_page = res.page;
                                    view.store_total_count =
                                        res.total_count.max(view.store_catalog.len() as u64);
                                    view.store_has_more = res.has_more;
                                    view.store_loading = false;
                                    view.store_page_loading = false;
                                    changed = true;
                                }
                            }
                            ShellEvent::StoreArtReady(pairs) => {
                                for (id, key) in pairs {
                                    if let Some(entry) =
                                        view.store_catalog.iter_mut().find(|e| e.id == id)
                                    {
                                        entry.cover_key = Some(key);
                                    }
                                }
                                changed = true;
                            }
                            ShellEvent::StoreHeroReady(id, hkey) => {
                                if let Some(entry) =
                                    view.store_catalog.iter_mut().find(|e| e.id == id)
                                {
                                    entry.hero_key = Some(hkey);
                                    changed = true;
                                }
                            }
                            ShellEvent::DetailMetadataReady {
                                id,
                                short_description,
                                screenshot_keys,
                                hero_key,
                                cover_key,
                            } => {
                                view.detail_loading = false;
                                let mut updated_hero = false;
                                if let Some(entry) =
                                    view.store_catalog.iter_mut().find(|e| e.id == id)
                                {
                                    if let Some(d) = &short_description {
                                        entry.description = d.clone();
                                    }
                                    if !screenshot_keys.is_empty() {
                                        entry.screenshots = screenshot_keys.clone();
                                    }
                                    if let Some(h) = &hero_key {
                                        if entry.hero_key.as_deref() != Some(h.as_str()) {
                                            updated_hero = true;
                                        }
                                        entry.hero_key = Some(h.clone());
                                    }
                                    if let Some(c) = &cover_key {
                                        entry.cover_key = Some(c.clone());
                                    }
                                }
                                if let Some(item) =
                                    view.library_items.iter_mut().find(|i| i.id == id)
                                {
                                    if let Some(d) = &short_description {
                                        item.synopsis = d.clone();
                                    }
                                    if !screenshot_keys.is_empty() {
                                        item.screenshots = screenshot_keys;
                                    }
                                    if let Some(h) = &hero_key {
                                        if item.hero_key.as_deref() != Some(h.as_str()) {
                                            updated_hero = true;
                                        }
                                        item.hero_key = Some(h.clone());
                                    }
                                    if let Some(c) = &cover_key {
                                        item.cover_key = Some(c.clone());
                                    }
                                }
                                if updated_hero {
                                    view.detail_backdrop_gen =
                                        view.detail_backdrop_gen.wrapping_add(1);
                                }
                                changed = true;
                            }
                            ShellEvent::SteamAchievementsSynced(results) => {
                                let mut found = 0usize;
                                for (appid, stats) in results {
                                    if stats.is_some() {
                                        found += 1;
                                    }
                                    if let Some(item) = view
                                        .library_items
                                        .iter_mut()
                                        .find(|i| i.steam_appid == Some(appid))
                                    {
                                        item.steam_achievements = stats;
                                    }
                                }
                                if found == 0 {
                                    view.set_toast(
                                        "No verified local Steam achievement counts found yet",
                                    );
                                } else {
                                    view.set_toast(format!(
                                        "Synced achievements for {found} Steam title(s)"
                                    ));
                                }
                                changed = true;
                            }
                            ShellEvent::RichDetailReady(rich) => {
                                let rich = *rich;
                                let mut hero_changed = false;
                                let matches_active = view
                                    .active_detail_game_key()
                                    .is_some_and(|k| k == rich.game_key);
                                if let Some(entry) = view
                                    .store_catalog
                                    .iter_mut()
                                    .find(|e| e.id == rich.game_key)
                                {
                                    if !rich.title.trim().is_empty()
                                        && entry.title.starts_with("Steam App ")
                                    {
                                        entry.title = rich.title.clone();
                                    }
                                    if !rich.short_description.is_empty() {
                                        entry.description = rich.short_description.clone();
                                    }
                                    if !rich.protondb_tier.is_none() {
                                        entry.protondb_tier = rich.protondb_tier.clone();
                                    }
                                    if let Some(h) = &rich.hero_key {
                                        if entry.hero_key.as_deref() != Some(h.as_str()) {
                                            hero_changed = true;
                                        }
                                        entry.hero_key = Some(h.clone());
                                    }
                                    if let Some(c) = &rich.cover_key {
                                        entry.cover_key = Some(c.clone());
                                    }
                                }
                                if let Some(item) = view
                                    .library_items
                                    .iter_mut()
                                    .find(|i| i.id == rich.game_key)
                                {
                                    if !rich.short_description.is_empty() {
                                        item.synopsis = rich.short_description.clone();
                                    }
                                    if let Some(h) = &rich.hero_key {
                                        if item.hero_key.as_deref() != Some(h.as_str()) {
                                            hero_changed = true;
                                        }
                                        item.hero_key = Some(h.clone());
                                    }
                                    if let Some(c) = &rich.cover_key {
                                        item.cover_key = Some(c.clone());
                                    }
                                }
                                if matches_active {
                                    view.detail_loading = false;
                                    let prev_h = view
                                        .detail_rich
                                        .as_ref()
                                        .and_then(|d| d.hero_key.as_deref());
                                    if prev_h != rich.hero_key.as_deref() || hero_changed {
                                        view.detail_backdrop_gen =
                                            view.detail_backdrop_gen.wrapping_add(1);
                                    }
                                    if view.artwork_search_query.trim().is_empty()
                                        && !rich.title.trim().is_empty()
                                    {
                                        view.artwork_search_query = rich.title.clone();
                                    }
                                    view.detail_rich = Some(rich.clone());
                                    if view.detail_download_options_open
                                        && !rich.title.trim().is_empty()
                                    {
                                        view.spawn_download_options_query(rich.title);
                                    }
                                    changed = true;
                                }
                            }
                            ShellEvent::FullScreenshotReady(game_key, idx, full_key) => {
                                if let Some(d) = &mut view.detail_rich
                                    && d.game_key == game_key
                                    && let Some(s) = d.screenshots.get_mut(idx)
                                {
                                    s.full_key = Some(full_key);
                                    changed = true;
                                }
                            }
                            ShellEvent::CustomArtworkLoaded(rows) => {
                                for row in rows {
                                    if let Some(it) =
                                        view.library_items.iter_mut().find(|i| i.id == row.game_key)
                                    {
                                        if let Some(c) = row.cover_key.clone() {
                                            it.cover_key = Some(c);
                                        }
                                        if let Some(h) = row.hero_key.clone() {
                                            it.hero_key = Some(h);
                                        }
                                    }
                                    if let Some(en) =
                                        view.store_catalog.iter_mut().find(|e| e.id == row.game_key)
                                    {
                                        if let Some(c) = row.cover_key {
                                            en.cover_key = Some(c);
                                        }
                                        if let Some(h) = row.hero_key {
                                            en.hero_key = Some(h);
                                        }
                                    }
                                }
                                changed = true;
                            }
                            ShellEvent::ArtworkCandidatesReady(req_gen, cands) => {
                                if req_gen == view.artwork_req_gen {
                                    view.artwork_candidates = cands;
                                    view.artwork_loading = false;
                                    changed = true;
                                }
                            }
                            ShellEvent::ArtworkOverrideApplied(res) => match res {
                                Ok((gkey, slot, cache_key)) => {
                                    if let Some(d) = &mut view.detail_rich
                                        && d.game_key == gkey
                                    {
                                        match slot {
                                            detail_api::ArtworkSlot::Cover => {
                                                d.cover_key = Some(cache_key.clone());
                                                d.has_custom_cover = true;
                                            }
                                            detail_api::ArtworkSlot::Hero => {
                                                d.hero_key = Some(cache_key.clone());
                                                d.has_custom_hero = true;
                                                view.detail_backdrop_gen =
                                                    view.detail_backdrop_gen.wrapping_add(1);
                                            }
                                            detail_api::ArtworkSlot::Logo => {
                                                d.logo_key = Some(cache_key.clone());
                                                d.has_custom_logo = true;
                                            }
                                            detail_api::ArtworkSlot::Icon => {
                                                d.icon_key = Some(cache_key.clone());
                                                d.has_custom_icon = true;
                                            }
                                        }
                                    }
                                    if let Some(it) =
                                        view.library_items.iter_mut().find(|i| i.id == gkey)
                                    {
                                        match slot {
                                            detail_api::ArtworkSlot::Cover => {
                                                it.cover_key = Some(cache_key.clone());
                                            }
                                            detail_api::ArtworkSlot::Hero => {
                                                it.hero_key = Some(cache_key.clone());
                                            }
                                            _ => {}
                                        }
                                    }
                                    if let Some(en) =
                                        view.store_catalog.iter_mut().find(|e| e.id == gkey)
                                    {
                                        match slot {
                                            detail_api::ArtworkSlot::Cover => {
                                                en.cover_key = Some(cache_key.clone());
                                            }
                                            detail_api::ArtworkSlot::Hero => {
                                                en.hero_key = Some(cache_key.clone());
                                            }
                                            _ => {}
                                        }
                                    }
                                    view.set_toast(format!("Updated custom {}", slot.label()));
                                    changed = true;
                                }
                                Err(err) => {
                                    view.set_toast(err);
                                    changed = true;
                                }
                            },
                            ShellEvent::ArtworkOverrideCleared(gkey, slot) => {
                                if let Some(d) = &mut view.detail_rich
                                    && d.game_key == gkey
                                {
                                    match slot {
                                        detail_api::ArtworkSlot::Cover => {
                                            d.cover_key = None;
                                            d.has_custom_cover = false;
                                        }
                                        detail_api::ArtworkSlot::Hero => {
                                            d.hero_key = None;
                                            d.has_custom_hero = false;
                                            view.detail_backdrop_gen =
                                                view.detail_backdrop_gen.wrapping_add(1);
                                        }
                                        detail_api::ArtworkSlot::Logo => {
                                            d.logo_key = None;
                                            d.has_custom_logo = false;
                                        }
                                        detail_api::ArtworkSlot::Icon => {
                                            d.icon_key = None;
                                            d.has_custom_icon = false;
                                        }
                                    }
                                }
                                view.set_toast(format!("Reset custom {}", slot.label()));
                                changed = true;
                            }
                            ShellEvent::InstallProgress(ev) => {
                                view.apply_install_event(ev);
                                changed = true;
                            }
                            ShellEvent::DownloadSourcesLoaded(list) => {
                                view.download_sources = list;
                                changed = true;
                            }
                            ShellEvent::DownloadOptionsLoaded(title, opts) => {
                                let count = opts.len();
                                view.detail_matched_options = opts;
                                if let Some(d) = &mut view.detail_rich
                                    && (d.title.eq_ignore_ascii_case(&title)
                                        || view.detail_download_options_open)
                                {
                                    d.download_options_count = count;
                                }
                                changed = true;
                            }
                            ShellEvent::TvdDownloadsPolled(rows) => {
                                view.tvd_downloads_cache = rows;
                                view.rebuild_daemon_downloads();
                                changed = true;
                            }
                            ShellEvent::CompatJobsPolled(rows) => {
                                view.compat_jobs_cache = rows;
                                view.rebuild_daemon_downloads();
                                changed = true;
                            }
                            ShellEvent::CompatHydrated {
                                tools,
                                epic,
                                protons,
                                scan_roots,
                            } => {
                                view.compat_tools = tools;
                                view.epic_status = epic;
                                view.installed_protons = protons;
                                if view.scan_drive_path_input.is_empty()
                                    && let Some(first) = scan_roots.first()
                                {
                                    view.scan_drive_path_input = first.path.clone();
                                }
                                view.scan_roots = scan_roots;
                                changed = true;
                            }
                            ShellEvent::ProtonReleasesLoaded(res) => {
                                view.proton_releases_loading = false;
                                match res {
                                    Ok(list) => view.proton_releases = list,
                                    Err(err) => view.set_toast(err),
                                }
                                changed = true;
                            }
                            ShellEvent::InstalledProtonsLoaded(list) => {
                                view.installed_protons = list;
                                changed = true;
                            }
                            ShellEvent::EpicStatusLoaded(status) => {
                                view.epic_status = status;
                                changed = true;
                            }
                            ShellEvent::GameSettingsLoaded(rec) => {
                                view.detail_game_settings = rec;
                                changed = true;
                            }
                            ShellEvent::DriveScanCompleted(res) => {
                                view.scan_drive_loading = false;
                                match res {
                                    Ok(list) => {
                                        view.scan_selected_ids =
                                            list.iter().map(|g| g.id.clone()).collect();
                                        let n = list.len();
                                        view.scan_discovered = list;
                                        view.set_toast(format!("Found {n} game(s)"));
                                    }
                                    Err(err) => view.set_toast(err),
                                }
                                changed = true;
                            }
                            ShellEvent::EmulatorsHydrated {
                                emulators,
                                rom_root,
                                roms,
                                memcards,
                                recomps,
                            } => {
                                view.emulators = emulators;
                                if view.rom_root_input.is_empty() && !rom_root.is_empty() {
                                    view.rom_root_input = rom_root;
                                }
                                view.scanned_roms = roms;
                                view.ps2_memcards = memcards;
                                view.recomps = recomps;
                                changed = true;
                            }
                            ShellEvent::EmulatorJobsPolled(rows) => {
                                view.emulator_jobs_cache = rows;
                                view.rebuild_daemon_downloads();
                                changed = true;
                            }
                            ShellEvent::RomsUpdated(roms) => {
                                view.scanned_roms = roms;
                                changed = true;
                            }
                            ShellEvent::Ps2MemcardsUpdated(cards) => {
                                view.ps2_memcards = cards;
                                changed = true;
                            }
                            ShellEvent::Ps4PkgInspected(res) => {
                                match res {
                                    Ok(msg) => view.ps4_pkg_status_text = Some(msg),
                                    Err(err) => {
                                        view.ps4_pkg_status_text = Some(err.clone());
                                        view.set_toast(err);
                                    }
                                }
                                changed = true;
                            }
                            ShellEvent::RecompsUpdated(list) => {
                                view.recomps = list;
                                changed = true;
                            }
                            ShellEvent::RomRematchResults(cands) => {
                                view.rom_rematch_candidates = cands;
                                changed = true;
                            }
                            ShellEvent::TorrentFilesInspected(res) => {
                                view.torrent_picker_loading = false;
                                match res {
                                    Ok(files) => {
                                        view.torrent_picker_selected =
                                            files.iter().map(|f| f.index).collect();
                                        view.torrent_picker_files = files;
                                        view.torrent_picker_error = None;
                                    }
                                    Err(err) => {
                                        view.torrent_picker_files.clear();
                                        view.torrent_picker_selected.clear();
                                        view.torrent_picker_error = Some(err);
                                    }
                                }
                                changed = true;
                            }
                            ShellEvent::DebridConfigLoaded(list) => {
                                view.debrid_providers = list;
                                changed = true;
                            }
                            ShellEvent::DebridTestCompleted(provider, outcome) => {
                                view.set_toast(outcome.message.clone());
                                view.debrid_test_results.insert(provider, outcome);
                                changed = true;
                            }
                            ShellEvent::Navigate(route, focus_id) => {
                                view.router.navigate(route, Instant::now());
                                view.focus.reset_to(focus_id);
                                changed = true;
                            }
                            ShellEvent::HolyarrsStatusUpdated(status) => {
                                view.holyarrs_status = status;
                                changed = true;
                            }
                            ShellEvent::CollectionsLoaded(cols, memberships) => {
                                view.collections = cols;
                                view.collection_memberships = memberships;
                                changed = true;
                            }
                            ShellEvent::GamepadInput(gp_ev) => {
                                view.handle_gamepad_event(gp_ev, cx);
                                changed = true;
                            }
                            ShellEvent::ActiveClientChanged(active, cname) => {
                                view.tvd_active_client = if active { cname } else { None };
                                view.wallpaper.set_suspended(
                                    view.tvd_active_client.is_some() || !view.window_active,
                                );
                                changed = true;
                            }
                            ShellEvent::ThemesLoaded(list) => {
                                let cur_id = view.active_theme.id.clone();
                                if let Some(found) = list.iter().find(|t| t.id == cur_id) {
                                    let compiled = ActiveCssTheme::from_discovered(
                                        found,
                                        view.router.policy.reduced_motion,
                                    );
                                    theme_css::register_theme_fonts(&compiled.font_files, cx);
                                    theme_css::set_active_css_theme(compiled.clone());
                                    view.wallpaper.web_html_path = compiled.html_path.clone();
                                    view.active_theme = compiled;
                                }
                                view.discovered_themes = list;
                                changed = true;
                            }
                            ShellEvent::ThemeImported(res) => match res {
                                Ok(imported) => {
                                    let name = imported.name.clone();
                                    let id = imported.id.clone();
                                    if !view.discovered_themes.iter().any(|t| t.id == id) {
                                        view.discovered_themes.push(imported);
                                    }
                                    view.apply_theme_by_id(&id, cx);
                                    view.set_toast(format!("Imported theme: {name}"));
                                    changed = true;
                                }
                                Err(err) => {
                                    view.set_toast(err);
                                    changed = true;
                                }
                            },
                            ShellEvent::Telemetry(snap) => {
                                if let Some(cpu) = snap.cpu_pct {
                                    view.cpu_history.push(cpu);
                                    if view.cpu_history.len() > 32 {
                                        view.cpu_history.remove(0);
                                    }
                                }
                                if let Some(gpu) = snap.gpu_pct {
                                    view.gpu_history.push(gpu);
                                    if view.gpu_history.len() > 32 {
                                        view.gpu_history.remove(0);
                                    }
                                }
                                view.telemetry = *snap;
                                changed = true;
                            }
                            ShellEvent::AchievementsHydrated {
                                summaries,
                                rows,
                                souvenirs,
                                retro,
                                scx,
                                bindings,
                            } => {
                                view.achievement_summaries = summaries;
                                view.all_achievements = rows;
                                view.souvenirs = souvenirs;
                                view.retro_config = retro;
                                view.scx_status = scx;
                                view.inputplumber_bindings = bindings;
                                changed = true;
                            }
                            ShellEvent::DetailAchievementsLoaded {
                                achievements,
                                save_stats,
                                souvenirs,
                            } => {
                                view.detail_achievements = achievements;
                                view.detail_save_stats = Some(save_stats);
                                view.detail_souvenirs = souvenirs;
                                changed = true;
                            }
                            ShellEvent::AchievementUnlockedSignal(payload) => {
                                let custom_snd = view.active_theme.achievement_sound.clone();
                                if view.ui_sounds_enabled {
                                    if custom_snd.is_some() {
                                        std::thread::spawn(move || {
                                            let _ = theme_manager::play_achievement_sound(
                                                custom_snd.as_deref(),
                                            );
                                        });
                                    } else {
                                        view.play_cue(UiCue::AchievementUnlock);
                                    }
                                }
                                view.unlock_toast = Some((payload, Instant::now()));
                                view.refresh_achievements_async();
                                changed = true;
                            }
                            ShellEvent::RetroConfigUpdated(cfg) => {
                                view.retro_config = cfg;
                                changed = true;
                            }
                            ShellEvent::ScxStatusUpdated(scx) => {
                                view.scx_status = scx;
                                changed = true;
                            }
                            ShellEvent::InputBindingsUpdated(b) => {
                                view.inputplumber_bindings = b;
                                changed = true;
                            }
                            ShellEvent::Toast(msg) => {
                                view.set_toast(msg);
                                changed = true;
                            }
                        }
                    }
                    if let Some((_, ts)) = &view.toast
                        && ts.elapsed() > Duration::from_secs(3)
                    {
                        view.toast = None;
                        changed = true;
                    }
                    if let Some((_, ts)) = &view.unlock_toast
                        && ts.elapsed() > Duration::from_secs(5)
                    {
                        view.unlock_toast = None;
                        changed = true;
                    }
                    // Hover/focus prefetch (> 180ms debounce) into atrium.db + memory cache.
                    if let Some((_, started)) = &view.pending_prefetch
                        && started.elapsed() >= Duration::from_millis(180)
                        && let Some((req, _)) = view.pending_prefetch.take()
                        && view.prefetched_keys.insert(req.game_key.clone())
                    {
                        let tx_pre = view.event_tx.clone();
                        std::thread::spawn(move || {
                            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()
                            {
                                let rich = rt.block_on(detail_api::fetch_rich_game_detail(req));
                                let _ = tx_pre.send(ShellEvent::RichDetailReady(Box::new(rich)));
                            }
                        });
                    }
                    let should_suspend = view.tvd_active_client.is_some() || !view.window_active;
                    view.wallpaper.set_suspended(should_suspend);
                    view.wallpaper
                        .set_reduced_motion(view.router.policy.reduced_motion);
                    if !should_suspend && let Some(frame) = view.wallpaper.take_pending_frame() {
                        view.wallpaper_view.upload_frame(frame);
                        changed = true;
                    }
                    if view.window_active
                        && view.last_mouse_move.elapsed() >= Duration::from_millis(1500)
                        && cx.is_cursor_visible()
                    {
                        cx.hide_cursor_until_mouse_moves();
                    }
                    if changed {
                        cx.notify();
                    }
                });
                if update.is_err() {
                    break;
                }
            }
        })
        .detach();

        let mut router = ShellRouter::new(initial, reduced_motion);
        router.overlay = initial_overlay;
        let mut focus = FocusCoordinator::new(initial_focus_for(initial, initial_overlay));
        if initial_overlay == OverlayMode::ExpandedSidebar {
            focus.reset_to(format!("sidebar:nav:{initial_sidebar_tab}"));
        }

        // Optional direct `--detail-appid <id>` launch for instant Game Detail preview/testing.
        let mut initial_store_catalog: Vec<StoreEntry> = Vec::new();
        let mut initial_detail_target = DetailTarget::Installed(initial_tile);
        let mut initial_detail_loading = false;
        let mut initial_artwork_open = false;
        let mut initial_downloads_open = false;
        let mut initial_game_settings_open = false;
        let initial_scan_open = initial_library_modal.as_deref() == Some("scan");
        let initial_memcards_open = initial_emulators_modal.as_deref() == Some("memcards");
        let initial_ps4_pkg_open = initial_emulators_modal.as_deref() == Some("ps4pkg");
        if let Some(appid) = initial_detail_appid {
            let game_key = format!("steam:{appid}");
            let entry = StoreEntry {
                id: game_key.clone(),
                title: format!("Steam App {appid}"),
                source: atrium_shell::library_scanner::SourceKind::Steam,
                steam_appid: Some(appid),
                cover_url: Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                )),
                hero_url: Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                )),
                poster_url: Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                )),
                ..Default::default()
            };
            initial_store_catalog.push(entry);
            initial_detail_target = DetailTarget::Store(0);
            initial_detail_loading = true;
            let tx_det = event_tx.clone();
            let req = detail_api::DetailFetchRequest {
                game_key: game_key.clone(),
                title: String::new(),
                shop: "steam".to_string(),
                object_id: appid.to_string(),
                steam_appid: Some(appid),
                hero_url: Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
                )),
                banner_url: Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/header.jpg"
                )),
                cover_url: Some(format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900_2x.jpg"
                )),
                fallback_description: String::new(),
            };
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    let rich = rt.block_on(detail_api::fetch_rich_game_detail(req));
                    let _ = tx_det.send(ShellEvent::RichDetailReady(Box::new(rich)));
                }
            });
            match initial_detail_modal.as_deref() {
                Some("artwork") => {
                    initial_artwork_open = true;
                    let tx_art = event_tx.clone();
                    std::thread::spawn(move || {
                        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                        {
                            let cands = rt.block_on(detail_api::search_artwork_candidates(
                                "",
                                Some(appid),
                                "steam",
                                &appid.to_string(),
                                detail_api::ArtworkSlot::Cover,
                            ));
                            let _ = tx_art.send(ShellEvent::ArtworkCandidatesReady(0, cands));
                        }
                    });
                }
                Some("downloads") => {
                    initial_downloads_open = true;
                }
                Some("settings") => {
                    initial_game_settings_open = true;
                }
                _ => {}
            }
        }

        // Immediate in-memory seed; real disk profiles arrive asynchronously via ProfilesLoaded.
        let profiles_loaded = vec![ConsoleProfile {
            username: active_user.clone(),
            display_name: active_user.clone(),
            kind: ProfileKind::Local,
            has_pin: false,
            pin_tokens: Vec::new(),
            hydra_handle: None,
            iroh_endpoint_id: None,
        }];

        Self {
            router,
            focus,
            focus_handle,
            viewport_h: initial_h,
            window_active,
            opaque_glass: detect_opaque_glass_fallback(),
            telemetry: initial_telemetry,
            hero_index: initial_tile,
            focus_generation: 0,
            backdrop_generation: 0,
            prev_backdrop_key: None,
            detail_prev_backdrop_key: None,
            detail_backdrop_gen: 0,
            detail_loading: initial_detail_loading,
            detail_rich: None,
            detail_scroll: gpui::ScrollHandle::new(),
            detail_synopsis_expanded: false,
            detail_lightbox_idx: None,
            detail_download_options_open: initial_downloads_open,
            detail_matched_options: Vec::new(),
            torrent_picker_option: None,
            torrent_picker_files: Vec::new(),
            torrent_picker_selected: std::collections::HashSet::new(),
            torrent_picker_loading: false,
            torrent_picker_error: None,
            download_sources: Vec::new(),
            source_url_input: String::new(),
            source_url_focused: false,
            downloads_sub_tab: DownloadsSettingsSubTab::Debrid,
            debrid_providers: Vec::new(),
            debrid_active_provider: "torbox".to_string(),
            debrid_token_input: String::new(),
            debrid_token_focused: false,
            debrid_test_results: std::collections::HashMap::new(),
            stop_seeding_on_complete: true,
            auto_extract_archives: true,
            compat_sub_tab: CompatibilitySubTab::ProtonVersions,
            compat_tools: tvd_client::HostCompatTools::default(),
            epic_status: tvd_client::EpicAuthStatus::default(),
            epic_auth_modal_open: false,
            epic_auth_code_input: String::new(),
            epic_auth_code_focused: false,
            steam_sync_modal_open: false,
            steam_sync_id_input: String::new(),
            steam_sync_id_focused: false,
            steam_sync_key_input: String::new(),
            steam_sync_key_focused: false,
            installed_protons: Vec::new(),
            proton_releases: Vec::new(),
            proton_releases_loading: false,
            tvd_downloads_cache: Vec::new(),
            compat_jobs_cache: Vec::new(),
            detail_game_settings_modal_open: initial_game_settings_open,
            detail_game_settings: atrium_db::GameSettingsRecord::default(),
            game_settings_args_focused: false,
            scan_drives_modal_open: initial_scan_open,
            scan_roots: Vec::new(),
            scan_drive_path_input: String::new(),
            scan_drive_path_focused: false,
            scan_drive_loading: false,
            scan_discovered: Vec::new(),
            scan_selected_ids: std::collections::HashSet::new(),
            classics_sub_tab: initial_classics_tab,
            emulators: Vec::new(),
            emulator_jobs_cache: Vec::new(),
            rom_root_input: String::new(),
            rom_root_focused: false,
            scanned_roms: Vec::new(),
            ps2_memcards: Vec::new(),
            ps2_memcards_modal_open: initial_memcards_open,
            ps2_mc_name_input: String::new(),
            ps2_mc_name_focused: false,
            ps2_mc_target_rom_id: None,
            ps4_pkg_modal_open: initial_ps4_pkg_open,
            ps4_base_pkg_input: String::new(),
            ps4_base_pkg_focused: false,
            ps4_update_pkg_input: String::new(),
            ps4_update_pkg_focused: false,
            ps4_pkg_status_text: None,
            recomps: Vec::new(),
            recomp_rom_modal_open: false,
            recomp_rom_target_slug: String::new(),
            recomp_rom_path_input: String::new(),
            recomp_rom_path_focused: false,
            rom_rematch_modal_open: false,
            rom_rematch_target_id: String::new(),
            rom_rematch_target_sys: String::new(),
            rom_rematch_query: String::new(),
            rom_rematch_focused: false,
            rom_rematch_candidates: Vec::new(),
            detail_artwork_modal_open: initial_artwork_open,
            artwork_slot: detail_api::ArtworkSlot::Cover,
            artwork_search_query: String::new(),
            artwork_search_focused: false,
            artwork_local_path: String::new(),
            artwork_local_focused: false,
            artwork_sgdb_key_input: String::new(),
            artwork_sgdb_key_focused: false,
            artwork_candidates: Vec::new(),
            artwork_loading: initial_artwork_open,
            artwork_req_gen: 0,
            detail_user_rating: 5,
            detail_user_review_text: String::new(),
            detail_review_focused: false,
            pending_prefetch: None,
            prefetched_keys: std::collections::HashSet::new(),
            input: InputState::new(initial_device),
            last_mouse_pos: None,
            last_mouse_move: Instant::now(),
            trophies_modal_open: initial_trophies_open,
            achievement_summaries: Vec::new(),
            all_achievements: Vec::new(),
            trophies_platform_filter: "all".to_string(),
            souvenirs: Vec::new(),
            detail_achievements: Vec::new(),
            detail_save_stats: None,
            detail_souvenirs: Vec::new(),
            retro_config: tvd_client::RetroConfigStatus::default(),
            retro_auth_modal_open: false,
            retro_user_input: String::new(),
            retro_user_focused: false,
            retro_key_input: String::new(),
            retro_key_focused: false,
            unlock_toast: None,
            scx_status: tvd_client::ScxStatus::default(),
            inputplumber_bindings: tvd_client::InputProfileBindings::default(),
            cpu_history: Vec::new(),
            gpu_history: Vec::new(),
            holyarrs_status: tvd_client::HolyarrsStatus::default(),
            library_sort: LibrarySort::Alphabetical,
            collections: Vec::new(),
            active_collection_id: None,
            collection_memberships: std::collections::HashMap::new(),
            new_collection_input: String::new(),
            new_collection_focused: false,
            library_context_item: None,
            detail_target: initial_detail_target,
            library_items: Vec::new(),
            store_catalog: initial_store_catalog,
            store_loading: true,
            store_page_loading: true,
            store_filters: store_api::StoreQueryFilters::default(),
            store_page: 0,
            store_total_count: 0,
            store_has_more: false,
            store_query_gen: 0,
            store_scroll: gpui::ScrollHandle::new(),
            store_search_focused: false,
            store_focus: 0,
            library_focus: 0,
            display_sub_tab: DisplaySubTab::Upscaler,
            display_mode_idx: 0,
            vrr_enabled: false,
            ui_scale_pct: 100,
            hdr_enabled: false,
            hdr_peak_nits: 600,
            sdr_brightness_nits: 200,
            vrs_enabled: false,
            spatial_scaler_idx: 0,
            overlay_dock_idx: 1,
            sidebar_nav_idx: initial_sidebar_tab,
            active_input_profile: "Tactical Shooter",
            tdp_watts: 25,
            tv_shelf,
            flathub_live: false,
            wizard: onboarding::OnboardingWizard::new(),
            tvd_connected: false,
            gpu_info: None,
            eac_diag: None,
            hwaccel_label: None,
            couch_ai_tier_label: None,
            db_report: None,
            wallpaper,
            wallpaper_view,
            appearance_sub_tab: initial_appearance_tab,
            discovered_themes: builtin_themes,
            active_theme,
            theme_import_modal_open: false,
            theme_import_input: String::new(),
            tvd_active_client: None,
            profiles: profiles_loaded,
            active_profile: active_user,
            selected_profile_idx: 0,
            create_profile_step: CreateProfileStep::PickKind,
            new_profile_name: String::new(),
            new_profile_pin_enabled: false,
            new_profile_error: None,
            pending_iroh_id: None,
            pin_entry: Vec::new(),
            party_members: Vec::new(),
            mic_muted: false,
            ai_transcript: String::new(),
            ai_summary: String::new(),
            bridge_fw_idx: 0,
            bridge_flashing: false,
            bridge_progress: 0.0,
            downloads: Vec::new(),
            epg_programs: Vec::new(),
            search_query: String::new(),
            search_filter_idx: 0,
            osk_row: 1,
            osk_col: 0,
            upscaler_idx: 0,
            fps_cap_idx: 0,
            anticheat_safe_mode: true,
            power_profile: "balanced",
            volume_pct: 70,
            party_volume_pct: 80,
            mic_volume_pct: 65,
            audio_output_idx: 0,
            ui_sounds_enabled: true,
            ui_audio,
            toast: None,
            last_cue: None,
            event_tx,
        }
    }

    pub(crate) fn play_cue(&mut self, cue: UiCue) {
        self.last_cue = Some(cue);
        if self.ui_sounds_enabled {
            self.ui_audio.play(cue);
        }
    }

    fn spawn_detail_metadata_fetch(
        &mut self,
        id: String,
        steam_appid: Option<u32>,
        hero_url: Option<String>,
        banner_url: Option<String>,
        cover_url: Option<String>,
    ) {
        self.detail_loading = true;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let meta = rt.block_on(store_api::fetch_game_detail_metadata(
                    &id,
                    steam_appid,
                    hero_url.as_deref(),
                    banner_url.as_deref(),
                    cover_url.as_deref(),
                ));
                let _ = tx.send(ShellEvent::DetailMetadataReady {
                    id,
                    short_description: meta.short_description,
                    screenshot_keys: meta.screenshot_keys,
                    hero_key: meta.hero_key,
                    cover_key: meta.cover_key,
                });
            }
        });
    }

    pub(crate) fn fetch_store_tab_page(
        &mut self,
        tab: StoreTab,
        page: usize,
        reset: bool,
        cx: &mut Context<Self>,
    ) {
        if matches!(tab, StoreTab::DownloadSources | StoreTab::Downloads) {
            self.store_loading = false;
            self.store_page_loading = false;
            cx.notify();
            return;
        }
        if reset {
            self.store_query_gen = self.store_query_gen.wrapping_add(1);
            self.store_page = 0;
            self.store_total_count = 0;
            self.store_has_more = false;
            self.store_loading = true;
            self.store_page_loading = true;
            self.store_catalog.clear();
            self.store_focus = 0;
            self.store_scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        } else {
            if self.store_page_loading || !self.store_has_more {
                return;
            }
            self.store_page_loading = true;
        }
        let req_gen = self.store_query_gen;
        let filters = self.store_filters.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let res = store_api::fetch_store_page(tab, filters, page, req_gen).await;
                let items_clone = res.items.clone();
                let _ = tx.send(ShellEvent::StorePageLoaded(res));
                let tx_art = tx.clone();
                let tx_hero = tx.clone();
                store_api::prefetch_store_page_artwork(
                    &items_clone,
                    move |id, key| {
                        let _ = tx_art.send(ShellEvent::StoreArtReady(vec![(id, key)]));
                    },
                    move |id, hkey| {
                        let _ = tx_hero.send(ShellEvent::StoreHeroReady(id, hkey));
                    },
                )
                .await;
            });
        });
        cx.notify();
    }

    pub(crate) fn active_detail_game_key(&self) -> Option<String> {
        match self.detail_target {
            DetailTarget::Installed(idx) => self.library_items.get(idx).map(|i| i.id.clone()),
            DetailTarget::Store(idx) => self.store_catalog.get(idx).map(|e| e.id.clone()),
        }
    }

    pub(crate) fn detail_request_for_installed(
        item: &InstalledItem,
    ) -> detail_api::DetailFetchRequest {
        let (shop, object_id) = if let Some(appid) = item.steam_appid {
            ("steam".to_string(), appid.to_string())
        } else if let Some(fp) = &item.flatpak_id {
            ("flathub".to_string(), fp.clone())
        } else {
            (item.source.label().to_ascii_lowercase(), item.id.clone())
        };
        detail_api::DetailFetchRequest {
            game_key: item.id.clone(),
            title: item.title.clone(),
            shop,
            object_id,
            steam_appid: item.steam_appid,
            hero_url: None,
            banner_url: None,
            cover_url: None,
            fallback_description: item.synopsis.clone(),
        }
    }

    pub(crate) fn detail_request_for_store(entry: &StoreEntry) -> detail_api::DetailFetchRequest {
        let (shop, object_id) = if let Some(appid) = entry.steam_appid {
            ("steam".to_string(), appid.to_string())
        } else if let Some(slug) = &entry.epic_slug {
            ("epic".to_string(), slug.clone())
        } else if let Some(fp) = &entry.flatpak_id {
            ("flathub".to_string(), fp.clone())
        } else {
            (
                entry.source.label().to_ascii_lowercase(),
                entry
                    .id
                    .split(':')
                    .next_back()
                    .unwrap_or(&entry.id)
                    .to_string(),
            )
        };
        detail_api::DetailFetchRequest {
            game_key: entry.id.clone(),
            title: entry.title.clone(),
            shop,
            object_id,
            steam_appid: entry.steam_appid,
            hero_url: entry.hero_url.clone(),
            banner_url: entry.banner_url.clone(),
            cover_url: entry.cover_url.clone(),
            fallback_description: entry.description.clone(),
        }
    }

    pub(crate) fn schedule_detail_prefetch(&mut self, req: detail_api::DetailFetchRequest) {
        if self.prefetched_keys.contains(&req.game_key)
            || detail_api::get_cached_rich_detail(&req.game_key).is_some()
        {
            return;
        }
        if self
            .pending_prefetch
            .as_ref()
            .is_some_and(|(cur, _)| cur.game_key == req.game_key)
        {
            return;
        }
        self.pending_prefetch = Some((req, Instant::now()));
    }

    fn spawn_rich_detail_fetch(&mut self, req: detail_api::DetailFetchRequest) {
        self.detail_loading = true;
        self.prefetched_keys.insert(req.game_key.clone());
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let rich = rt.block_on(detail_api::fetch_rich_game_detail(req));
                let _ = tx.send(ShellEvent::RichDetailReady(Box::new(rich)));
            }
        });
    }

    pub(crate) fn open_detail_lightbox(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.detail_lightbox_idx = Some(idx);
        self.focus.push_modal("detail:lightbox");
        if let Some(d) = &self.detail_rich
            && let Some(ss) = d.screenshots.get(idx)
            && ss.full_key.is_none()
        {
            let gkey = d.game_key.clone();
            let url = ss.full_url.clone();
            let tx = self.event_tx.clone();
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    && let Some(key) =
                        rt.block_on(detail_api::fetch_full_screenshot(&gkey, idx, &url))
                {
                    let _ = tx.send(ShellEvent::FullScreenshotReady(gkey, idx, key));
                }
            });
        }
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_detail_lightbox(&mut self, cx: &mut Context<Self>) {
        self.detail_lightbox_idx = None;
        self.focus.pop_modal();
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn open_artwork_modal(&mut self, cx: &mut Context<Self>) {
        self.detail_artwork_modal_open = true;
        self.artwork_search_focused = false;
        self.artwork_local_focused = false;
        self.artwork_sgdb_key_focused = false;
        if let Some(d) = &self.detail_rich {
            self.artwork_search_query = d.title.clone();
        }
        self.focus.push_modal("artwork:slot:0");
        self.fetch_artwork_candidates_for_active(cx);
        self.play_cue(UiCue::ConfirmChime);
    }

    pub(crate) fn close_artwork_modal(&mut self, cx: &mut Context<Self>) {
        self.detail_artwork_modal_open = false;
        self.artwork_search_focused = false;
        self.artwork_local_focused = false;
        self.artwork_sgdb_key_focused = false;
        self.focus.pop_modal();
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn fetch_artwork_candidates_for_active(&mut self, cx: &mut Context<Self>) {
        let Some((title, appid, shop, object_id)) = self
            .detail_rich
            .as_ref()
            .map(|d| {
                (
                    d.title.clone(),
                    d.steam_appid,
                    d.shop.clone(),
                    d.object_id.clone(),
                )
            })
            .or_else(|| match self.detail_target {
                DetailTarget::Installed(idx) => self.library_items.get(idx).map(|i| {
                    let req = Self::detail_request_for_installed(i);
                    (req.title, req.steam_appid, req.shop, req.object_id)
                }),
                DetailTarget::Store(idx) => self.store_catalog.get(idx).map(|e| {
                    let req = Self::detail_request_for_store(e);
                    (req.title, req.steam_appid, req.shop, req.object_id)
                }),
            })
        else {
            return;
        };
        let query = if self.artwork_search_query.trim().is_empty() {
            title
        } else {
            self.artwork_search_query.trim().to_string()
        };
        self.artwork_req_gen = self.artwork_req_gen.wrapping_add(1);
        let req_gen = self.artwork_req_gen;
        let slot = self.artwork_slot;
        self.artwork_loading = true;
        self.artwork_candidates.clear();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let cands = rt.block_on(detail_api::search_artwork_candidates(
                    &query, appid, &shop, &object_id, slot,
                ));
                let _ = tx.send(ShellEvent::ArtworkCandidatesReady(req_gen, cands));
            }
        });
        cx.notify();
    }

    pub(crate) fn apply_artwork_candidate_url(&mut self, url: String, cx: &mut Context<Self>) {
        let Some(gkey) = self.active_detail_game_key() else {
            return;
        };
        let slot = self.artwork_slot;
        self.set_toast(format!("Applying custom {}…", slot.label()));
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let res = rt
                    .block_on(detail_api::apply_remote_artwork_override(&gkey, slot, &url))
                    .map(|(_, ckey)| (gkey, slot, ckey));
                let _ = tx.send(ShellEvent::ArtworkOverrideApplied(res));
            }
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn apply_artwork_local_path(&mut self, cx: &mut Context<Self>) {
        let Some(gkey) = self.active_detail_game_key() else {
            return;
        };
        let raw = self.artwork_local_path.trim().to_string();
        if raw.is_empty() {
            self.set_toast("Enter a local image path (.png, .jpg, .webp, .svg)");
            cx.notify();
            return;
        }
        let slot = self.artwork_slot;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let path = std::path::Path::new(&raw);
            let res = detail_api::apply_local_artwork_override(&gkey, slot, path)
                .map(|(_, ckey)| (gkey, slot, ckey));
            let _ = tx.send(ShellEvent::ArtworkOverrideApplied(res));
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn reset_artwork_slot(&mut self, cx: &mut Context<Self>) {
        let Some(gkey) = self.active_detail_game_key() else {
            return;
        };
        let slot = self.artwork_slot;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if detail_api::clear_artwork_override(&gkey, slot).is_ok() {
                let _ = tx.send(ShellEvent::ArtworkOverrideCleared(gkey, slot));
            }
        });
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn submit_user_review(&mut self, cx: &mut Context<Self>) {
        let Some(gkey) = self.active_detail_game_key() else {
            return;
        };
        let rating = self.detail_user_rating.clamp(1, 5);
        let text = self.detail_user_review_text.clone();
        self.detail_review_focused = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let msg = match detail_api::save_user_review(&gkey, rating, &text) {
                Ok(()) => format!("Saved your {rating}/5 rating"),
                Err(e) => e,
            };
            let _ = tx.send(ShellEvent::Toast(msg));
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn active_detail_title(&self) -> Option<String> {
        if let Some(d) = &self.detail_rich
            && !d.title.trim().is_empty()
        {
            return Some(d.title.clone());
        }
        match self.detail_target {
            DetailTarget::Installed(idx) => self.library_items.get(idx).map(|i| i.title.clone()),
            DetailTarget::Store(idx) => self.store_catalog.get(idx).map(|e| e.title.clone()),
        }
    }

    pub(crate) fn has_active_debrid(&self) -> bool {
        self.debrid_providers
            .iter()
            .any(|p| p.configured && p.enabled)
    }

    pub(crate) fn spawn_download_options_query(&self, title: String) {
        if title.trim().is_empty() || title.starts_with("Steam App ") {
            return;
        }
        let has_debrid = self.has_active_debrid();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let opts = download_sources::query_download_options(&title, has_debrid);
            let _ = tx.send(ShellEvent::DownloadOptionsLoaded(title, opts));
        });
    }

    pub(crate) fn open_download_options_modal(&mut self, cx: &mut Context<Self>) {
        self.detail_download_options_open = true;
        self.torrent_picker_option = None;
        self.torrent_picker_files.clear();
        self.torrent_picker_selected.clear();
        self.torrent_picker_loading = false;
        self.torrent_picker_error = None;
        if let Some(title) = self.active_detail_title() {
            self.spawn_download_options_query(title);
        }
        self.focus.push_modal("downloads:manage_sources");
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_download_options_modal(&mut self, cx: &mut Context<Self>) {
        self.detail_download_options_open = false;
        self.torrent_picker_option = None;
        self.torrent_picker_files.clear();
        self.torrent_picker_selected.clear();
        self.torrent_picker_loading = false;
        self.torrent_picker_error = None;
        self.focus.pop_modal();
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn submit_download_source_input(&mut self, cx: &mut Context<Self>) {
        let raw = self.source_url_input.trim().to_string();
        if raw.is_empty() {
            self.set_toast("Paste a Hydra JSON URL or hydralauncher:// link first");
            cx.notify();
            return;
        }
        self.source_url_focused = false;
        self.source_url_input.clear();
        let urls = if raw.to_ascii_lowercase().starts_with("hydralauncher://")
            || raw.to_ascii_lowercase().starts_with("atrium://")
        {
            download_sources::parse_install_source_uri(&raw)
        } else {
            vec![raw]
        };
        if urls.is_empty() {
            self.set_toast("Invalid source URL");
            cx.notify();
            return;
        }
        self.set_toast("Syncing download source…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let mut last_msg = String::new();
                for u in &urls {
                    match download_sources::add_and_sync_source(u).await {
                        Ok(msg) => last_msg = msg,
                        Err(e) => last_msg = e,
                    }
                }
                let _ = tx.send(ShellEvent::DownloadSourcesLoaded(
                    download_sources::list_sources(),
                ));
                if !last_msg.is_empty() {
                    let _ = tx.send(ShellEvent::Toast(last_msg));
                }
            });
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn sync_download_source(&mut self, id: String, url: String, cx: &mut Context<Self>) {
        self.set_toast("Refreshing source…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let msg = match download_sources::sync_source(&id, &url).await {
                    Ok(ok) => ok,
                    Err(err) => err,
                };
                let _ = tx.send(ShellEvent::DownloadSourcesLoaded(
                    download_sources::list_sources(),
                ));
                let _ = tx.send(ShellEvent::Toast(msg));
            });
        });
        cx.notify();
    }

    pub(crate) fn sync_all_download_sources(&mut self, cx: &mut Context<Self>) {
        self.set_toast("Syncing all enabled download sources…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let count = download_sources::sync_all_sources().await;
                let _ = tx.send(ShellEvent::DownloadSourcesLoaded(
                    download_sources::list_sources(),
                ));
                let _ = tx.send(ShellEvent::Toast(format!(
                    "Synced {count} download source(s)"
                )));
            });
        });
        cx.notify();
    }

    pub(crate) fn toggle_download_source(
        &mut self,
        id: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = download_sources::toggle_source(&id, enabled);
            let _ = tx.send(ShellEvent::DownloadSourcesLoaded(
                download_sources::list_sources(),
            ));
        });
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn remove_download_source(&mut self, id: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = download_sources::remove_source(&id);
            let _ = tx.send(ShellEvent::DownloadSourcesLoaded(
                download_sources::list_sources(),
            ));
            let _ = tx.send(ShellEvent::Toast("Removed download source".to_string()));
        });
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn remove_all_download_sources(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = download_sources::remove_all_sources();
            let _ = tx.send(ShellEvent::DownloadSourcesLoaded(
                download_sources::list_sources(),
            ));
            let _ = tx.send(ShellEvent::Toast(
                "Removed all custom download sources".to_string(),
            ));
        });
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn register_uri_handler(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let msg = match download_sources::install_user_uri_handler() {
                Ok(p) => format!("Registered hydralauncher:// handler ({})", p.display()),
                Err(e) => format!("Could not register URI handler: {e}"),
            };
            let _ = tx.send(ShellEvent::Toast(msg));
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn save_active_debrid_token(&mut self, cx: &mut Context<Self>) {
        let provider = self.debrid_active_provider.clone();
        let token = self.debrid_token_input.trim().to_string();
        if token.is_empty() {
            self.set_toast("Paste a non-empty API token first");
            cx.notify();
            return;
        }
        self.debrid_token_focused = false;
        self.debrid_token_input.clear();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Some(client) = tvd_client::TvdClient::connect().await else {
                    let _ = tx.send(ShellEvent::Toast(
                        "atrium-tvd daemon is not connected".to_string(),
                    ));
                    return;
                };
                match client.save_debrid_token(&provider, &token, true).await {
                    Ok(()) => {
                        let list = client.get_debrid_config().await;
                        let _ = tx.send(ShellEvent::DebridConfigLoaded(list));
                        let _ = tx.send(ShellEvent::Toast(format!("Saved {provider} API token")));
                    }
                    Err(e) => {
                        let _ = tx.send(ShellEvent::Toast(e));
                    }
                }
            });
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn toggle_debrid_provider(
        &mut self,
        provider: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Some(client) = tvd_client::TvdClient::connect().await else {
                    return;
                };
                let _ = client.save_debrid_token(&provider, "", enabled).await;
                let list = client.get_debrid_config().await;
                let _ = tx.send(ShellEvent::DebridConfigLoaded(list));
            });
        });
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn test_active_debrid(&mut self, provider: String, cx: &mut Context<Self>) {
        self.set_toast(format!("Testing {provider} connection…"));
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Some(client) = tvd_client::TvdClient::connect().await else {
                    let _ = tx.send(ShellEvent::DebridTestCompleted(
                        provider,
                        tvd_client::DebridTestOutcome {
                            ok: false,
                            username: None,
                            premium: false,
                            message: "atrium-tvd daemon is offline".to_string(),
                        },
                    ));
                    return;
                };
                let outcome = match client.test_debrid_connection(&provider).await {
                    Ok(o) => o,
                    Err(e) => tvd_client::DebridTestOutcome {
                        ok: false,
                        username: None,
                        premium: false,
                        message: e,
                    },
                };
                let _ = tx.send(ShellEvent::DebridTestCompleted(provider, outcome));
            });
        });
        cx.notify();
    }

    pub(crate) fn toggle_seeding_policy(&mut self, cx: &mut Context<Self>) {
        self.stop_seeding_on_complete = !self.stop_seeding_on_complete;
        let stop = self.stop_seeding_on_complete;
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let _ = client.set_seeding_policy(stop, 0.0).await;
                    }
                });
            }
        });
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn inspect_torrent_option(
        &mut self,
        option: download_sources::MatchedDownloadOption,
        cx: &mut Context<Self>,
    ) {
        let uri = option.uris.first().cloned().unwrap_or_default();
        self.torrent_picker_option = Some(option);
        self.torrent_picker_files.clear();
        self.torrent_picker_selected.clear();
        self.torrent_picker_loading = true;
        self.torrent_picker_error = None;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Some(client) = tvd_client::TvdClient::connect().await else {
                    let _ = tx.send(ShellEvent::TorrentFilesInspected(Err(
                        "atrium-tvd daemon is offline".to_string(),
                    )));
                    return;
                };
                let res = client.inspect_torrent_files(&uri).await;
                let _ = tx.send(ShellEvent::TorrentFilesInspected(res));
            });
        });
        cx.notify();
    }

    pub(crate) fn toggle_torrent_file_selection(&mut self, idx: usize, cx: &mut Context<Self>) {
        if !self.torrent_picker_selected.remove(&idx) {
            self.torrent_picker_selected.insert(idx);
        }
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn confirm_torrent_picker_download(&mut self, cx: &mut Context<Self>) {
        let Some(opt) = self.torrent_picker_option.take() else {
            return;
        };
        let selected: Vec<usize> = self.torrent_picker_selected.iter().copied().collect();
        let only_files = if !selected.is_empty() && selected.len() < self.torrent_picker_files.len()
        {
            Some(selected)
        } else {
            None
        };
        self.torrent_picker_files.clear();
        self.torrent_picker_selected.clear();
        self.enqueue_matched_download(opt, only_files, cx);
    }

    pub(crate) fn enqueue_matched_download(
        &mut self,
        option: download_sources::MatchedDownloadOption,
        only_files: Option<Vec<usize>>,
        cx: &mut Context<Self>,
    ) {
        let game_key = self
            .active_detail_game_key()
            .unwrap_or_else(|| option.release_title.clone());
        let title = option.release_title.clone();
        let payload = serde_json::json!({
            "game_key": game_key,
            "title": title,
            "uris": option.uris,
            "protocol": option.hoster_badge.to_ascii_lowercase(),
            "only_files": only_files,
            "auto_extract": self.auto_extract_archives,
        })
        .to_string();
        self.close_download_options_modal(cx);
        self.router.navigate(ShellRoute::Downloads, Instant::now());
        self.focus.reset_to("downloads:pause");
        self.set_toast(format!("Queued {title}"));
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Some(client) = tvd_client::TvdClient::connect().await else {
                    let _ = tx.send(ShellEvent::Toast(
                        "atrium-tvd daemon is not connected".to_string(),
                    ));
                    return;
                };
                match client.enqueue_download(&payload).await {
                    Ok(_) => {
                        let rows = client.list_downloads().await;
                        let _ = tx.send(ShellEvent::TvdDownloadsPolled(rows));
                    }
                    Err(e) => {
                        let _ = tx.send(ShellEvent::Toast(e));
                    }
                }
            });
        });
        cx.notify();
    }

    pub(crate) fn toggle_download_pause(
        &mut self,
        id: String,
        currently_paused: bool,
        is_daemon_job: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(d) = self.downloads.iter_mut().find(|x| x.id == id) {
            d.paused = !currently_paused;
        }
        if is_daemon_job {
            let tx = self.event_tx.clone();
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(async move {
                        if let Some(client) = tvd_client::TvdClient::connect().await {
                            if currently_paused {
                                client.resume_download(&id).await;
                            } else {
                                client.pause_download(&id).await;
                            }
                            let rows = client.list_downloads().await;
                            let _ = tx.send(ShellEvent::TvdDownloadsPolled(rows));
                        }
                    });
                }
            });
        }
        cx.notify();
    }

    pub(crate) fn cancel_download_job(
        &mut self,
        id: String,
        is_daemon_job: bool,
        cx: &mut Context<Self>,
    ) {
        self.downloads.retain(|x| x.id != id);
        if is_daemon_job {
            let tx = self.event_tx.clone();
            let is_compat = id.starts_with("proton-")
                || id.starts_with("legendary-")
                || id.starts_with("epic-")
                || id.starts_with("verify-");
            let is_emu = id.starts_with("emu-") || id.starts_with("recomp-");
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(async move {
                        if let Some(client) = tvd_client::TvdClient::connect().await {
                            if is_compat {
                                client.cancel_compat_job(&id).await;
                                let cj = client.list_compat_jobs().await;
                                let _ = tx.send(ShellEvent::CompatJobsPolled(cj));
                            } else if is_emu {
                                client.cancel_emulator_job(&id).await;
                                let ej = client.list_emulator_jobs().await;
                                let _ = tx.send(ShellEvent::EmulatorJobsPolled(ej));
                            } else {
                                client.cancel_download(&id, false).await;
                                let rows = client.list_downloads().await;
                                let _ = tx.send(ShellEvent::TvdDownloadsPolled(rows));
                            }
                        }
                    });
                }
            });
        }
        cx.notify();
    }

    fn rebuild_daemon_downloads(&mut self) {
        self.downloads.retain(|d| !d.is_daemon_job);
        let dl_rows = self.tvd_downloads_cache.clone();
        let compat_rows = self.compat_jobs_cache.clone();
        let emu_rows = self.emulator_jobs_cache.clone();
        for r in dl_rows {
            let is_active = matches!(
                r.status.as_str(),
                "downloading" | "extracting" | "resolving"
            );
            let is_paused = r.status == "paused";
            let status_label = match r.status.as_str() {
                "downloading" => "Downloading".to_string(),
                "extracting" => match r.extract_pct {
                    Some(p) => format!("Extracting… {p}%"),
                    None => "Extracting…".to_string(),
                },
                "resolving" => "Resolving mirror…".to_string(),
                "paused" => "Paused".to_string(),
                "completed" => "Ready to play".to_string(),
                "failed" => "Failed".to_string(),
                _ => "Queued".to_string(),
            };
            let progress = if r.bytes_total > 0 {
                (r.bytes_done as f32 / r.bytes_total as f32).clamp(0.0, 1.0)
            } else if r.status == "completed" {
                1.0
            } else {
                0.0
            };
            let mb_done = r.bytes_done as f64 / (1024.0 * 1024.0);
            let mb_total = r.bytes_total as f64 / (1024.0 * 1024.0);
            let size_label = if r.bytes_total >= 1024 * 1024 * 1024 {
                format!("{:.2} / {:.2} GB", mb_done / 1024.0, mb_total / 1024.0)
            } else if r.bytes_total > 0 {
                format!("{mb_done:.0} / {mb_total:.0} MB")
            } else {
                "Pending size".to_string()
            };
            let speed_eta = format_speed_eta(r.speed_bps, r.eta_secs);
            let cover_key = self
                .library_items
                .iter()
                .find(|i| i.id == r.game_key)
                .and_then(|i| i.cover_key.clone());
            self.downloads.push(DownloadItem {
                id: r.id,
                title: r.title,
                source: atrium_shell::library_scanner::SourceKind::Hydra,
                cover_key,
                size_label,
                status_label,
                progress,
                speed_eta,
                active: is_active,
                paused: is_paused,
                is_runtime: false,
                protocol_badge: Some(r.protocol.to_ascii_uppercase()),
                peers: r.peers,
                extract_pct: r.extract_pct,
                detected_exes: r.detected_exes,
                is_daemon_job: true,
                error: r.error,
            });
        }
        for c in compat_rows {
            let is_active = matches!(
                c.status.as_str(),
                "downloading" | "verifying" | "extracting"
            );
            let source = match c.kind.as_str() {
                "epic_install" | "epic_verify" => atrium_shell::library_scanner::SourceKind::Epic,
                _ => atrium_shell::library_scanner::SourceKind::OpenSource,
            };
            let badge = match c.kind.as_str() {
                "proton_install" => "PROTON",
                "legendary_install" => "LEGENDARY",
                "epic_verify" => "VERIFY",
                _ => "EPIC",
            };
            let status_label = match c.status.as_str() {
                "verifying" => "Verifying SHA-512…",
                "extracting" => "Extracting…",
                "completed" => "Installed",
                "failed" => "Failed",
                "cancelled" => "Cancelled",
                _ => "Downloading",
            };
            self.downloads.push(DownloadItem {
                id: c.id,
                title: c.title,
                source,
                cover_key: None,
                size_label: c.detail.clone(),
                status_label: status_label.to_string(),
                progress: c.progress.clamp(0.0, 1.0),
                speed_eta: format!("{:.0}%", c.progress * 100.0),
                active: is_active,
                paused: false,
                is_runtime: c.kind != "epic_install",
                protocol_badge: Some(badge.to_string()),
                peers: 0,
                extract_pct: (c.status == "extracting").then_some((c.progress * 100.0) as u8),
                detected_exes: Vec::new(),
                is_daemon_job: true,
                error: c.error,
            });
        }
        for e in emu_rows {
            let is_active = matches!(
                e.status.as_str(),
                "downloading" | "verifying" | "extracting" | "installing"
            );
            let badge = if e.kind.contains("recomp") {
                "RECOMP"
            } else {
                "EMULATOR"
            };
            let status_label = match e.status.as_str() {
                "verifying" => "Verifying…",
                "extracting" => "Extracting…",
                "installing" => "Installing…",
                "completed" => "Installed",
                "failed" => "Failed",
                "cancelled" => "Cancelled",
                _ => "Downloading",
            };
            self.downloads.push(DownloadItem {
                id: e.id,
                title: e.title,
                source: atrium_shell::library_scanner::SourceKind::OpenSource,
                cover_key: None,
                size_label: e.detail.clone(),
                status_label: status_label.to_string(),
                progress: e.progress.clamp(0.0, 1.0),
                speed_eta: format!("{:.0}%", e.progress * 100.0),
                active: is_active,
                paused: false,
                is_runtime: !e.kind.contains("recomp"),
                protocol_badge: Some(badge.to_string()),
                peers: 0,
                extract_pct: (e.status == "extracting").then_some((e.progress * 100.0) as u8),
                detected_exes: Vec::new(),
                is_daemon_job: true,
                error: e.error,
            });
        }
    }

    // ---------- Phase 8 Actions: Hydra Classics, ROMs, PS2 Memcards, shadPS4 .pkg, Recomps ----------

    pub(crate) fn refresh_emulators_async(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    let emulators = client.list_emulators().await;
                    let rom_root = client.get_rom_root().await;
                    let roms = client.list_roms().await;
                    let memcards = client.list_ps2_memcards().await;
                    let recomps = client.list_recomps().await;
                    let _ = tx.send(ShellEvent::EmulatorsHydrated {
                        emulators,
                        rom_root,
                        roms,
                        memcards,
                        recomps,
                    });
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn install_emulator_async(&mut self, id: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        self.set_toast(format!("Installing {id}…"));
        self.play_cue(UiCue::ConfirmChime);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.install_emulator(&id).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Toast(msg));
                            let emulators = client.list_emulators().await;
                            let rom_root = client.get_rom_root().await;
                            let roms = client.list_roms().await;
                            let memcards = client.list_ps2_memcards().await;
                            let recomps = client.list_recomps().await;
                            let _ = tx.send(ShellEvent::EmulatorsHydrated {
                                emulators,
                                rom_root,
                                roms,
                                memcards,
                                recomps,
                            });
                            let ej = client.list_emulator_jobs().await;
                            let _ = tx.send(ShellEvent::EmulatorJobsPolled(ej));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn scan_roms_async(&mut self, cx: &mut Context<Self>) {
        let root = self.rom_root_input.trim().to_string();
        self.rom_root_focused = false;
        self.set_toast("Scanning ROM directories…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    if !root.is_empty() {
                        let _ = client.set_rom_root(&root).await;
                    }
                    match client.scan_roms(&root).await {
                        Ok(roms) => {
                            let count = roms.len();
                            let _ = tx.send(ShellEvent::RomsUpdated(roms));
                            let _ = tx.send(ShellEvent::Toast(format!("Scanned {count} ROM(s)")));
                            let scanned = library_scanner::scan_installed_library();
                            let _ = tx.send(ShellEvent::LibraryScanned(scanned));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn swap_rom_disc_async(
        &mut self,
        rom_id: String,
        disc_idx: u32,
        cx: &mut Context<Self>,
    ) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.set_rom_active_disc(&rom_id, disc_idx).await {
                            Ok(()) => {
                                let roms = client.list_roms().await;
                                let _ = tx.send(ShellEvent::RomsUpdated(roms));
                                let _ = tx.send(ShellEvent::Toast(format!(
                                    "Switched to Disc {}",
                                    disc_idx + 1
                                )));
                            }
                            Err(err) => {
                                let _ = tx.send(ShellEvent::Toast(err));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn launch_rom_async(&mut self, rom_id: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        self.set_toast("Launching ROM in fullscreen Gamescope…");
        self.play_cue(UiCue::ConfirmChime);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.launch_rom(&rom_id).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Toast(msg));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_ps2_memcards_modal(
        &mut self,
        target_rom_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.ps2_mc_target_rom_id = target_rom_id;
        self.ps2_memcards_modal_open = true;
        self.ps2_mc_name_focused = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let cards = client.list_ps2_memcards().await;
                        let _ = tx.send(ShellEvent::Ps2MemcardsUpdated(cards));
                    }
                });
            }
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn create_ps2_memcard_async(&mut self, size_mb: u32, cx: &mut Context<Self>) {
        let name = self.ps2_mc_name_input.trim().to_string();
        if name.is_empty() {
            self.set_toast("Enter a memory card name first");
            cx.notify();
            return;
        }
        self.ps2_mc_name_focused = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.create_ps2_memcard(&name, size_mb).await {
                        Ok(info) => {
                            let cards = client.list_ps2_memcards().await;
                            let _ = tx.send(ShellEvent::Ps2MemcardsUpdated(cards));
                            let _ = tx.send(ShellEvent::Toast(format!(
                                "Created {} ({} MB)",
                                info.name, info.size_mb
                            )));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        self.ps2_mc_name_input.clear();
        cx.notify();
    }

    pub(crate) fn backup_ps2_memcard_async(&mut self, path: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.backup_ps2_memcard(&path).await {
                            Ok(dest) => {
                                let _ = tx.send(ShellEvent::Toast(format!("Backed up to {dest}")));
                            }
                            Err(err) => {
                                let _ = tx.send(ShellEvent::Toast(err));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn assign_ps2_memcard_async(
        &mut self,
        rom_id: String,
        memcard_name: String,
        cx: &mut Context<Self>,
    ) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.assign_ps2_memcard(&rom_id, &memcard_name).await {
                            Ok(()) => {
                                let roms = client.list_roms().await;
                                let _ = tx.send(ShellEvent::RomsUpdated(roms));
                                let _ =
                                    tx.send(ShellEvent::Toast(format!("Assigned {memcard_name}")));
                            }
                            Err(err) => {
                                let _ = tx.send(ShellEvent::Toast(err));
                            }
                        }
                    }
                });
            }
        });
        self.ps2_memcards_modal_open = false;
        cx.notify();
    }

    pub(crate) fn open_ps4_pkg_modal(&mut self, cx: &mut Context<Self>) {
        self.ps4_pkg_modal_open = true;
        self.ps4_base_pkg_focused = true;
        self.ps4_update_pkg_focused = false;
        self.ps4_pkg_status_text = None;
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn inspect_ps4_pkg_async(&mut self, cx: &mut Context<Self>) {
        let base = self.ps4_base_pkg_input.trim().to_string();
        if base.is_empty() {
            self.ps4_pkg_status_text = Some("Enter a base .pkg path to inspect.".to_string());
            cx.notify();
            return;
        }
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Ps4PkgInspected(Err(
                            "atrium-tvd daemon is offline".to_string(),
                        )));
                        return;
                    };
                    match client.inspect_ps4_pkg(&base).await {
                        Ok(info) => {
                            let kind = if info.is_update { "Update/Patch" } else { "Base" };
                            let mb = info.size_bytes / (1024 * 1024);
                            let _ = tx.send(ShellEvent::Ps4PkgInspected(Ok(format!(
                                "Valid PS4 {kind} PKG  •  Title ID: {}  •  Content ID: {}  •  {} MB",
                                info.title_id, info.content_id, mb
                            ))));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Ps4PkgInspected(Err(err)));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn install_ps4_pkg_async(&mut self, cx: &mut Context<Self>) {
        let base = self.ps4_base_pkg_input.trim().to_string();
        let upd = self.ps4_update_pkg_input.trim().to_string();
        if base.is_empty() {
            self.ps4_pkg_status_text = Some("Enter a base .pkg path first.".to_string());
            cx.notify();
            return;
        }
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Ps4PkgInspected(Err(
                            "atrium-tvd daemon is offline".to_string(),
                        )));
                        return;
                    };
                    match client.install_ps4_pkg(&base, &upd).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Ps4PkgInspected(Ok(msg.clone())));
                            let _ = tx.send(ShellEvent::Toast(msg));
                            let roms = client.list_roms().await;
                            let _ = tx.send(ShellEvent::RomsUpdated(roms));
                            let scanned = library_scanner::scan_installed_library();
                            let _ = tx.send(ShellEvent::LibraryScanned(scanned));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Ps4PkgInspected(Err(err)));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_rom_rematch_modal(
        &mut self,
        rom_id: String,
        system: String,
        initial_query: String,
        cx: &mut Context<Self>,
    ) {
        self.rom_rematch_target_id = rom_id;
        self.rom_rematch_target_sys = system;
        self.rom_rematch_query = initial_query;
        self.rom_rematch_candidates.clear();
        self.rom_rematch_modal_open = true;
        self.rom_rematch_focused = true;
        self.search_rom_rematch_async(cx);
    }

    pub(crate) fn search_rom_rematch_async(&mut self, cx: &mut Context<Self>) {
        let q = self.rom_rematch_query.trim().to_string();
        let sys = self.rom_rematch_target_sys.clone();
        if q.is_empty() {
            cx.notify();
            return;
        }
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let cands = client.rematch_rom_search(&q, &sys).await;
                        let _ = tx.send(ShellEvent::RomRematchResults(cands));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn apply_rom_rematch_async(
        &mut self,
        matched_title: String,
        box_art_url: String,
        launchbox_id: String,
        cx: &mut Context<Self>,
    ) {
        let rom_id = self.rom_rematch_target_id.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client
                            .apply_rom_match(&rom_id, &matched_title, &box_art_url, &launchbox_id)
                            .await
                        {
                            Ok(()) => {
                                let roms = client.list_roms().await;
                                let _ = tx.send(ShellEvent::RomsUpdated(roms));
                                let _ = tx
                                    .send(ShellEvent::Toast(format!("Matched to {matched_title}")));
                            }
                            Err(err) => {
                                let _ = tx.send(ShellEvent::Toast(err));
                            }
                        }
                    }
                });
            }
        });
        self.rom_rematch_modal_open = false;
        self.rom_rematch_focused = false;
        cx.notify();
    }

    pub(crate) fn open_recomp_rom_modal(&mut self, slug: String, cx: &mut Context<Self>) {
        self.recomp_rom_target_slug = slug;
        self.recomp_rom_path_input.clear();
        self.recomp_rom_modal_open = true;
        self.recomp_rom_path_focused = true;
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn verify_recomp_rom_async(&mut self, cx: &mut Context<Self>) {
        let slug = self.recomp_rom_target_slug.clone();
        let path = self.recomp_rom_path_input.trim().to_string();
        if path.is_empty() {
            self.set_toast("Enter the path to your owned ROM or disc dump");
            cx.notify();
            return;
        }
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.verify_recomp_asset(&slug, &path).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Toast(msg));
                            let list = client.list_recomps().await;
                            let _ = tx.send(ShellEvent::RecompsUpdated(list));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        self.recomp_rom_modal_open = false;
        self.recomp_rom_path_focused = false;
        cx.notify();
    }

    pub(crate) fn install_recomp_async(&mut self, slug: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        self.set_toast(format!("Installing {slug}…"));
        self.play_cue(UiCue::ConfirmChime);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.install_recomp(&slug).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Toast(msg));
                            let list = client.list_recomps().await;
                            let _ = tx.send(ShellEvent::RecompsUpdated(list));
                            let scanned = library_scanner::scan_installed_library();
                            let _ = tx.send(ShellEvent::LibraryScanned(scanned));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn launch_recomp_async(&mut self, slug: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        self.set_toast(format!("Launching {slug}…"));
        self.play_cue(UiCue::ConfirmChime);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.launch_recomp(&slug).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Toast(msg));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    // ---------- Phase 7 Actions: Proton Manager, Native Epic, Per-Game Settings, Drive Scanner ----------

    pub(crate) fn fetch_proton_releases_async(&mut self, cx: &mut Context<Self>) {
        self.proton_releases_loading = true;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::ProtonReleasesLoaded(Err(
                            "atrium-tvd daemon is offline".to_string(),
                        )));
                        return;
                    };
                    let res = client.fetch_proton_releases().await;
                    let _ = tx.send(ShellEvent::ProtonReleasesLoaded(res));
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn install_proton_release_async(
        &mut self,
        tag: String,
        download_url: String,
        sha512_url: String,
        cx: &mut Context<Self>,
    ) {
        self.set_toast(format!("Downloading {tag} (SHA-512 verified)…"));
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast("atrium-tvd offline".to_string()));
                        return;
                    };
                    match client
                        .install_proton_release(&tag, &download_url, &sha512_url)
                        .await
                    {
                        Ok(_) => {
                            let cj = client.list_compat_jobs().await;
                            let _ = tx.send(ShellEvent::CompatJobsPolled(cj));
                        }
                        Err(e) => {
                            let _ = tx.send(ShellEvent::Toast(e));
                        }
                    }
                });
            }
        });
        self.router.navigate(ShellRoute::Downloads, Instant::now());
        self.focus.reset_to("downloads:pause");
        cx.notify();
    }

    pub(crate) fn set_default_proton_version(&mut self, name: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.set_default_proton(&name).await {
                            Ok(()) => {
                                let list = client.list_installed_protons().await;
                                let _ = tx.send(ShellEvent::InstalledProtonsLoaded(list));
                                let _ = tx.send(ShellEvent::Toast(format!(
                                    "Default Proton set to {name}"
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn remove_proton_version_by_name(&mut self, name: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.remove_proton_version(&name).await {
                            Ok(()) => {
                                let list = client.list_installed_protons().await;
                                let _ = tx.send(ShellEvent::InstalledProtonsLoaded(list));
                                let _ = tx.send(ShellEvent::Toast(format!("Removed {name}")));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn install_legendary_async(&mut self, cx: &mut Context<Self>) {
        self.set_toast("Installing isolated Legendary CLI…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.install_legendary().await {
                            Ok(_) => {
                                let cj = client.list_compat_jobs().await;
                                let _ = tx.send(ShellEvent::CompatJobsPolled(cj));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_epic_auth_modal(&mut self, cx: &mut Context<Self>) {
        self.epic_auth_modal_open = true;
        self.epic_auth_code_focused = true;
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_epic_auth_modal(&mut self, cx: &mut Context<Self>) {
        self.epic_auth_modal_open = false;
        self.epic_auth_code_focused = false;
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn open_epic_login_browser(&mut self, cx: &mut Context<Self>) {
        let url = if self.epic_status.login_url.is_empty() {
            "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode".to_string()
        } else {
            self.epic_status.login_url.clone()
        };
        std::thread::spawn(move || {
            let _ = std::process::Command::new("xdg-open")
                .arg(&url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        });
        self.set_toast("Opened Epic login page in browser");
        cx.notify();
    }

    pub(crate) fn submit_epic_auth_code(&mut self, cx: &mut Context<Self>) {
        let code = self.epic_auth_code_input.trim().to_string();
        if code.is_empty() {
            self.set_toast("Paste the Epic authorizationCode first");
            cx.notify();
            return;
        }
        self.epic_auth_code_focused = false;
        self.epic_auth_code_input.clear();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.epic_auth_with_code(&code).await {
                            Ok(status) => {
                                let name = status
                                    .display_name
                                    .clone()
                                    .unwrap_or_else(|| "Epic User".to_string());
                                let _ = tx.send(ShellEvent::EpicStatusLoaded(status));
                                let _ = tx.send(ShellEvent::Toast(format!(
                                    "Signed in to Epic as {name}"
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        self.epic_auth_modal_open = false;
        cx.notify();
    }

    pub(crate) fn sign_out_epic(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let _ = client.epic_sign_out().await;
                        let st = client.get_epic_status().await;
                        let _ = tx.send(ShellEvent::EpicStatusLoaded(st));
                        let _ = tx.send(ShellEvent::Toast("Signed out of Epic Games".to_string()));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn sync_epic_library(&mut self, cx: &mut Context<Self>) {
        self.set_toast("Syncing Epic Games library via Legendary…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.sync_epic_library().await {
                            Ok(list) => {
                                let scanned = library_scanner::scan_installed_library();
                                let _ = tx.send(ShellEvent::LibraryScanned(scanned));
                                let _ = tx.send(ShellEvent::Toast(format!(
                                    "Synced {} Epic title(s)",
                                    list.len()
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_steam_sync_modal(&mut self, cx: &mut Context<Self>) {
        let cfg = library_scanner::load_steam_sync_config();
        self.steam_sync_id_input = cfg.steam_id64;
        self.steam_sync_key_input = cfg.api_key;
        self.steam_sync_id_focused = true;
        self.steam_sync_key_focused = false;
        self.steam_sync_modal_open = true;
        cx.notify();
    }

    pub(crate) fn close_steam_sync_modal(&mut self, cx: &mut Context<Self>) {
        self.steam_sync_modal_open = false;
        self.steam_sync_id_focused = false;
        self.steam_sync_key_focused = false;
        cx.notify();
    }

    pub(crate) fn submit_steam_sync(&mut self, cx: &mut Context<Self>) {
        let cfg = library_scanner::SteamWebSyncConfig {
            steam_id64: self.steam_sync_id_input.trim().to_string(),
            api_key: self.steam_sync_key_input.trim().to_string(),
        };
        let _ = library_scanner::save_steam_sync_config(&cfg);
        self.steam_sync_modal_open = false;
        self.set_toast("Syncing owned Steam library…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let _ = rustls::crypto::ring::default_provider().install_default();
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    match library_scanner::sync_steam_owned_games(&cfg.api_key, &cfg.steam_id64)
                        .await
                    {
                        Ok(n) => {
                            let scanned = library_scanner::scan_installed_library();
                            let _ = tx.send(ShellEvent::LibraryScanned(scanned));
                            let _ = tx.send(ShellEvent::Toast(format!(
                                "Synced {n} owned Steam title(s)"
                            )));
                        }
                        Err(e) => {
                            let _ = tx.send(ShellEvent::Toast(e));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_game_settings_modal(&mut self, cx: &mut Context<Self>) {
        let gkey = self.active_detail_game_key().unwrap_or_default();
        self.detail_game_settings = atrium_db::GameSettingsRecord {
            game_key: gkey.clone(),
            ..Default::default()
        };
        self.detail_game_settings_modal_open = true;
        self.game_settings_args_focused = false;
        if !gkey.is_empty() {
            let tx = self.event_tx.clone();
            std::thread::spawn(move || {
                if let Ok((db, _)) = atrium_db::AtriumDb::open_default()
                    && let Ok(Some(rec)) = db.get_game_settings(&gkey)
                {
                    let _ = tx.send(ShellEvent::GameSettingsLoaded(rec));
                }
            });
        }
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_game_settings_modal(&mut self, cx: &mut Context<Self>) {
        self.detail_game_settings_modal_open = false;
        self.game_settings_args_focused = false;
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn cycle_game_proton_version(&mut self, cx: &mut Context<Self>) {
        let mut opts: Vec<Option<String>> = vec![None];
        for p in &self.installed_protons {
            opts.push(Some(p.name.clone()));
        }
        let idx = opts
            .iter()
            .position(|o| *o == self.detail_game_settings.proton_version)
            .unwrap_or(0);
        self.detail_game_settings.proton_version = opts[(idx + 1) % opts.len()].clone();
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn cycle_game_upscaler(&mut self, cx: &mut Context<Self>) {
        const MODES: [&str; 5] = ["auto", "fsr4", "xess", "dlss", "off"];
        let idx = MODES
            .iter()
            .position(|m| *m == self.detail_game_settings.upscaling_mode)
            .unwrap_or(0);
        self.detail_game_settings.upscaling_mode = MODES[(idx + 1) % MODES.len()].to_string();
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn cycle_game_gamescope_mode(&mut self, cx: &mut Context<Self>) {
        const PRESETS: [(u32, u32, u32); 4] = [
            (1280, 800, 60),
            (1920, 1080, 60),
            (2560, 1440, 120),
            (3840, 2160, 120),
        ];
        let cur = (
            self.detail_game_settings.gamescope_w,
            self.detail_game_settings.gamescope_h,
            self.detail_game_settings.gamescope_hz,
        );
        let idx = PRESETS.iter().position(|p| *p == cur).unwrap_or(1);
        let next = PRESETS[(idx + 1) % PRESETS.len()];
        self.detail_game_settings.gamescope_w = next.0;
        self.detail_game_settings.gamescope_h = next.1;
        self.detail_game_settings.gamescope_hz = next.2;
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn save_game_settings_modal(&mut self, cx: &mut Context<Self>) {
        let mut rec = self.detail_game_settings.clone();
        if rec.game_key.is_empty()
            && let Some(k) = self.active_detail_game_key()
        {
            rec.game_key = k;
        }
        self.detail_game_settings_modal_open = false;
        self.game_settings_args_focused = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let msg = match atrium_db::AtriumDb::open_default() {
                Ok((db, _)) => match db.upsert_game_settings(&rec) {
                    Ok(()) => "Saved per-game settings".to_string(),
                    Err(e) => format!("Failed to save settings: {e}"),
                },
                Err(e) => format!("Database error: {e}"),
            };
            let _ = tx.send(ShellEvent::Toast(msg));
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn run_game_winetricks(&mut self, verb: &'static str, cx: &mut Context<Self>) {
        let gkey = self.active_detail_game_key().unwrap_or_default();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.run_winetricks(&gkey, verb).await {
                            Ok(msg) => {
                                let _ = tx.send(ShellEvent::Toast(msg));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_scan_drives_modal(&mut self, cx: &mut Context<Self>) {
        self.scan_drives_modal_open = true;
        self.scan_drive_path_focused = false;
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_scan_drives_modal(&mut self, cx: &mut Context<Self>) {
        self.scan_drives_modal_open = false;
        self.scan_drive_path_focused = false;
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn run_drive_scan(&mut self, path: String, cx: &mut Context<Self>) {
        if path.trim().is_empty() {
            self.set_toast("Select a drive or enter a folder path first");
            cx.notify();
            return;
        }
        self.scan_drive_loading = true;
        self.scan_drive_path_focused = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::DriveScanCompleted(Err(
                            "atrium-tvd daemon is offline".to_string(),
                        )));
                        return;
                    };
                    let res = client.scan_drive(&path).await;
                    let _ = tx.send(ShellEvent::DriveScanCompleted(res));
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn import_selected_discovered_games(&mut self, cx: &mut Context<Self>) {
        let selected: Vec<tvd_client::DiscoveredGame> = self
            .scan_discovered
            .iter()
            .filter(|g| self.scan_selected_ids.contains(&g.id))
            .cloned()
            .collect();
        if selected.is_empty() {
            self.set_toast("Select at least one discovered game first");
            cx.notify();
            return;
        }
        self.scan_drives_modal_open = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.import_discovered_games(&selected).await {
                            Ok(n) => {
                                let scanned = library_scanner::scan_installed_library();
                                let _ = tx.send(ShellEvent::LibraryScanned(scanned));
                                let _ = tx.send(ShellEvent::Toast(format!(
                                    "Added {n} game(s) to Library"
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn add_store_item_to_library(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.store_catalog.get(idx).cloned() else {
            return;
        };
        let title = entry.title.clone();
        if self.library_items.iter().any(|i| i.id == entry.id) {
            self.set_toast(format!("{title} is already in your Library"));
            cx.notify();
            return;
        }
        let external_id = entry
            .steam_appid
            .map(|a| a.to_string())
            .or_else(|| entry.flatpak_id.clone())
            .or_else(|| entry.epic_slug.clone())
            .unwrap_or_else(|| entry.id.clone());
        let src_str = entry.source.label().to_ascii_lowercase();
        let entry_id = entry.id.clone();
        let entry_title = entry.title.clone();
        std::thread::spawn(move || {
            if let Ok((db, _)) = atrium_db::AtriumDb::open_default() {
                let _ = db.upsert_game(&atrium_db::GameRecord {
                    id: entry_id,
                    source: src_str,
                    external_id,
                    title: entry_title,
                    install_path: None,
                    executable: None,
                    prefix_path: None,
                    playtime_secs: 0,
                    last_played: None,
                    is_favorite: false,
                    proton_version: None,
                    umu_game_id: None,
                });
            }
        });
        self.library_items.push(InstalledItem {
            id: entry.id,
            title: entry.title,
            source: entry.source,
            runtime: "Tracked in Library".to_string(),
            size_bytes: 0,
            size_label: "Not installed".to_string(),
            playtime_label: "0m played".to_string(),
            genre_meta: entry.genre_meta,
            synopsis: entry.description,
            install_dir: None,
            steam_appid: entry.steam_appid,
            epic_app_name: entry.epic_slug,
            executable_path: None,
            flatpak_id: entry.flatpak_id,
            exec_cmd: None,
            cover_key: entry.cover_key,
            hero_key: entry.hero_key,
            screenshots: entry.screenshots,
            favorite: false,
            eac_protected: false,
            is_desktop_utility: false,
            steam_achievements: None,
        });
        self.set_toast(format!("Added {title} to Library"));
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn manage_installed_files(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(dir) = self
            .library_items
            .get(idx)
            .and_then(|i| i.install_dir.clone())
        else {
            self.set_toast("No local installation directory recorded");
            cx.notify();
            return;
        };
        let display = dir.display().to_string();
        std::thread::spawn(move || {
            let _ = std::process::Command::new("xdg-open")
                .arg(&dir)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        });
        self.set_toast(format!("Opened {display}"));
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn open_store_page_external(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.store_catalog.get(idx) else {
            return;
        };
        let url = if let Some(appid) = entry.steam_appid {
            format!("https://store.steampowered.com/app/{appid}/")
        } else if let Some(fp) = &entry.flatpak_id {
            format!("https://flathub.org/apps/{fp}")
        } else if let Some(slug) = &entry.epic_slug {
            format!("https://store.epicgames.com/p/{slug}")
        } else {
            self.set_toast("No external store page link available");
            cx.notify();
            return;
        };
        std::thread::spawn(move || {
            let _ = std::process::Command::new("xdg-open")
                .arg(&url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        });
        self.set_toast("Opened store page in browser");
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn open_installed_detail(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.detail_target = DetailTarget::Installed(idx);
        self.detail_synopsis_expanded = false;
        self.detail_lightbox_idx = None;
        self.detail_download_options_open = false;
        self.detail_matched_options.clear();
        self.detail_artwork_modal_open = false;
        self.detail_scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        self.router
            .navigate(ShellRoute::GameDetail(idx), Instant::now());
        self.focus.reset_to("detail:play");
        self.play_cue(UiCue::ConfirmChime);
        if let Some(item) = self.library_items.get(idx).cloned() {
            // Seed backdrop immediately from already-cached hero/cover (zero dark blink!).
            self.detail_prev_backdrop_key =
                item.hero_key.clone().or_else(|| item.cover_key.clone());
            self.detail_backdrop_gen = self.detail_backdrop_gen.wrapping_add(1);
            let inst_path = item
                .install_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            self.fetch_detail_phase9_async(item.id.clone(), inst_path, String::new());
            if let Some(cached) = detail_api::get_cached_rich_detail(&item.id) {
                self.detail_rich = Some(cached);
                self.detail_loading = false;
            } else {
                self.detail_rich = None;
                let req = Self::detail_request_for_installed(&item);
                self.spawn_rich_detail_fetch(req);
            }
        }
        cx.notify();
    }

    pub(crate) fn open_store_detail(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.detail_target = DetailTarget::Store(idx);
        self.detail_synopsis_expanded = false;
        self.detail_lightbox_idx = None;
        self.detail_download_options_open = false;
        self.detail_matched_options.clear();
        self.detail_artwork_modal_open = false;
        self.detail_scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        self.router
            .navigate(ShellRoute::GameDetail(idx), Instant::now());
        self.focus.reset_to("detail:play");
        self.play_cue(UiCue::ConfirmChime);
        if let Some(entry) = self.store_catalog.get(idx).cloned() {
            // Seed backdrop immediately from already-cached Store thumbnail/poster!
            self.detail_prev_backdrop_key = entry
                .hero_key
                .clone()
                .or_else(|| entry.cover_key.clone())
                .or_else(|| entry.poster_key.clone());
            self.detail_backdrop_gen = self.detail_backdrop_gen.wrapping_add(1);
            self.fetch_detail_phase9_async(entry.id.clone(), String::new(), String::new());
            if let Some(cached) = detail_api::get_cached_rich_detail(&entry.id) {
                self.detail_rich = Some(cached);
                self.detail_loading = false;
            } else {
                self.detail_rich = None;
                let req = Self::detail_request_for_store(&entry);
                self.spawn_rich_detail_fetch(req);
            }
        }
        cx.notify();
    }

    pub(crate) fn trigger_sync_steam_achievements(&mut self, cx: &mut Context<Self>) {
        let appids: Vec<u32> = self
            .library_items
            .iter()
            .filter_map(|i| i.steam_appid)
            .collect();
        if appids.is_empty() {
            self.set_toast("No Steam games installed to sync");
            cx.notify();
            return;
        }
        self.set_toast("Checking Steam achievement stats…");
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let results = library_scanner::sync_steam_achievements(&appids);
            let _ = tx.send(ShellEvent::SteamAchievementsSynced(results));
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn bump_focus_gen(&mut self) {
        self.focus_generation = self.focus_generation.wrapping_add(1);
    }

    pub(crate) fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub(crate) fn active_upscaler_label(&self) -> &'static str {
        match self.upscaler_idx {
            1 => "FSR 4",
            2 => "XeSS",
            _ => "Auto",
        }
    }

    pub(crate) fn open_overlay(
        &mut self,
        mode: OverlayMode,
        initial_focus: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.router.overlay = mode;
        self.focus.push_modal(initial_focus);
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn close_overlay(&mut self, cx: &mut Context<Self>) {
        self.router.overlay = OverlayMode::None;
        let _ = self.focus.pop_modal();
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn open_trophies_modal(&mut self, cx: &mut Context<Self>) {
        if !self.trophies_modal_open {
            self.trophies_modal_open = true;
            self.focus.push_modal("modal:trophies:close");
            self.bump_focus_gen();
        }
        self.refresh_achievements_async();
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_trophies_modal(&mut self, cx: &mut Context<Self>) {
        if self.trophies_modal_open {
            self.trophies_modal_open = false;
            let _ = self.focus.pop_modal();
        }
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    // ---------- Phase 9 Actions: Unified Achievements, Souvenirs, Save Stats, scx, CEC, InputPlumber ----------

    fn refresh_achievements_async(&self) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let summaries = client.list_achievement_summaries().await;
                        let rows = client.list_all_achievements("all").await;
                        let souvenirs = client.list_souvenirs("").await;
                        let retro = client.get_retro_config().await;
                        let scx = client.get_scx_status().await;
                        let bindings = client.get_inputplumber_bindings("Tactical Shooter").await;
                        let _ = tx.send(ShellEvent::AchievementsHydrated {
                            summaries,
                            rows,
                            souvenirs,
                            retro,
                            scx,
                            bindings,
                        });
                    }
                });
            }
        });
    }

    fn fetch_detail_phase9_async(
        &mut self,
        game_key: String,
        install_path: String,
        prefix_path: String,
    ) {
        self.detail_achievements.clear();
        self.detail_save_stats = None;
        self.detail_souvenirs.clear();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let achievements = client.list_achievements_for_game(&game_key).await;
                        let save_stats = client
                            .get_save_stats(&game_key, &install_path, &prefix_path)
                            .await;
                        let souvenirs = client.list_souvenirs(&game_key).await;
                        let _ = tx.send(ShellEvent::DetailAchievementsLoaded {
                            achievements,
                            save_stats,
                            souvenirs,
                        });
                    }
                });
            }
        });
    }

    pub(crate) fn sync_all_achievements_async(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        self.set_toast("Syncing achievements across all platforms…");
        self.play_cue(UiCue::ConfirmChime);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.sync_all_achievements().await {
                        Ok(sum) => {
                            let msg = if sum.synced_count == 0 {
                                "Sync complete — link Steam, Epic, or RetroAchievements to import trophies".to_string()
                            } else {
                                format!(
                                    "Synced {} achievements ({} unlocked)",
                                    sum.synced_count, sum.newly_unlocked_count
                                )
                            };
                            let _ = tx.send(ShellEvent::Toast(msg));
                            let summaries = client.list_achievement_summaries().await;
                            let rows = client.list_all_achievements("all").await;
                            let souvenirs = client.list_souvenirs("").await;
                            let retro = client.get_retro_config().await;
                            let scx = client.get_scx_status().await;
                            let bindings =
                                client.get_inputplumber_bindings("Tactical Shooter").await;
                            let _ = tx.send(ShellEvent::AchievementsHydrated {
                                summaries,
                                rows,
                                souvenirs,
                                retro,
                                scx,
                                bindings,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn capture_souvenir_async(&mut self, cx: &mut Context<Self>) {
        let (game_key, title) = match self.detail_target {
            DetailTarget::Installed(idx) => self
                .library_items
                .get(idx)
                .map(|it| (it.id.clone(), it.title.clone()))
                .unwrap_or_else(|| ("atrium:shell".to_string(), "Console Capture".to_string())),
            DetailTarget::Store(idx) => self
                .store_catalog
                .get(idx)
                .map(|e| (e.id.clone(), e.title.clone()))
                .unwrap_or_else(|| ("atrium:shell".to_string(), "Console Capture".to_string())),
        };
        let tx = self.event_tx.clone();
        self.play_cue(UiCue::ConfirmChime);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.capture_souvenir(&game_key, &title).await {
                        Ok(sv) => {
                            let _ =
                                tx.send(ShellEvent::Toast(format!("Souvenir saved: {}", sv.title)));
                            let summaries = client.list_achievement_summaries().await;
                            let rows = client.list_all_achievements("all").await;
                            let souvenirs = client.list_souvenirs("").await;
                            let retro = client.get_retro_config().await;
                            let scx = client.get_scx_status().await;
                            let bindings =
                                client.get_inputplumber_bindings("Tactical Shooter").await;
                            let _ = tx.send(ShellEvent::AchievementsHydrated {
                                summaries,
                                rows,
                                souvenirs,
                                retro,
                                scx,
                                bindings,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn delete_souvenir_async(&mut self, id: i64, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let _ = client.delete_souvenir(id).await;
                        let summaries = client.list_achievement_summaries().await;
                        let rows = client.list_all_achievements("all").await;
                        let souvenirs = client.list_souvenirs("").await;
                        let retro = client.get_retro_config().await;
                        let scx = client.get_scx_status().await;
                        let bindings = client.get_inputplumber_bindings("Tactical Shooter").await;
                        let _ = tx.send(ShellEvent::AchievementsHydrated {
                            summaries,
                            rows,
                            souvenirs,
                            retro,
                            scx,
                            bindings,
                        });
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn open_retro_auth_modal(&mut self, cx: &mut Context<Self>) {
        self.retro_auth_modal_open = true;
        self.retro_user_input = self.retro_config.username.clone();
        self.retro_key_input.clear();
        self.retro_user_focused = true;
        self.retro_key_focused = false;
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_retro_auth_modal(&mut self, cx: &mut Context<Self>) {
        self.retro_auth_modal_open = false;
        self.retro_user_focused = false;
        self.retro_key_focused = false;
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn submit_retro_config_async(&mut self, cx: &mut Context<Self>) {
        let user = self.retro_user_input.trim().to_string();
        let key = self.retro_key_input.trim().to_string();
        self.retro_auth_modal_open = false;
        self.retro_user_focused = false;
        self.retro_key_focused = false;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.set_retro_config(&user, &key).await {
                        Ok(cfg) => {
                            let _ = tx.send(ShellEvent::RetroConfigUpdated(cfg));
                            let _ = tx.send(ShellEvent::Toast(
                                "RetroAchievements account saved".to_string(),
                            ));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn set_scx_profile_async(&mut self, mode: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.set_scx_profile("lavd", &mode).await {
                            Ok(msg) => {
                                let _ = tx.send(ShellEvent::Toast(msg));
                            }
                            Err(err) => {
                                let _ = tx.send(ShellEvent::Toast(err));
                            }
                        }
                        let st = client.get_scx_status().await;
                        let _ = tx.send(ShellEvent::ScxStatusUpdated(st));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn select_inputplumber_profile_async(
        &mut self,
        profile: String,
        cx: &mut Context<Self>,
    ) {
        self.active_input_profile = match profile.as_str() {
            "Default Console" => "Default Console",
            "Retro Classics" => "Retro Classics",
            _ => "Tactical Shooter",
        };
        let p = self.active_input_profile.to_string();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let b = client.get_inputplumber_bindings(&p).await;
                        let _ = tx.send(ShellEvent::InputBindingsUpdated(b));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn cycle_inputplumber_binding_async(
        &mut self,
        button: String,
        cx: &mut Context<Self>,
    ) {
        const ACTIONS: &[&str] = &[
            "Aim",
            "Fire",
            "Jump",
            "Crouch",
            "Reload",
            "Sprint",
            "Interact",
            "Tactical",
            "Ping",
            "Weapon",
            "Save State",
            "Capture Souvenir",
        ];
        let cur = self
            .inputplumber_bindings
            .bindings
            .iter()
            .find(|b| b.button.eq_ignore_ascii_case(&button))
            .map(|b| b.action.as_str())
            .unwrap_or("Jump");
        let idx = ACTIONS.iter().position(|&a| a == cur).unwrap_or(0);
        let next = ACTIONS[(idx + 1) % ACTIONS.len()].to_string();
        let prof = self.active_input_profile.to_string();
        let tx = self.event_tx.clone();
        self.play_cue(UiCue::FocusTick);
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await
                        && let Ok(updated) =
                            client.set_inputplumber_binding(&prof, &button, &next).await
                    {
                        let _ = tx.send(ShellEvent::InputBindingsUpdated(updated));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn reset_inputplumber_profile_async(&mut self, cx: &mut Context<Self>) {
        let prof = self.active_input_profile.to_string();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await
                        && let Ok(reset) = client.reset_inputplumber_profile(&prof).await
                    {
                        let _ = tx.send(ShellEvent::InputBindingsUpdated(reset));
                        let _ = tx.send(ShellEvent::Toast("Reset controller profile".to_string()));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn set_pipewire_channel_async(
        &mut self,
        channel: &'static str,
        pct: u8,
        cx: &mut Context<Self>,
    ) {
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let _ = client.set_pipewire_channel_volume(channel, pct).await;
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn send_cec_command_async(&mut self, action: String, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    let Some(client) = tvd_client::TvdClient::connect().await else {
                        let _ = tx.send(ShellEvent::Toast(
                            "atrium-tvd daemon is offline".to_string(),
                        ));
                        return;
                    };
                    match client.send_cec_command(&action).await {
                        Ok(msg) => {
                            let _ = tx.send(ShellEvent::Toast(msg));
                        }
                        Err(err) => {
                            let _ = tx.send(ShellEvent::Toast(err));
                        }
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn trigger_desktop_mode_async(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await
                        && let Some(sess) = client.desktop_mode_session().await
                    {
                        let _ = tx.send(ShellEvent::Toast(format!("Desktop Mode ready ({sess})")));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn trigger_windows_mode_preflight_async(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await
                        && let Some(raw) = client.windows_mode_preflight_json().await
                    {
                        let ready = serde_json::from_str::<serde_json::Value>(&raw)
                            .ok()
                            .and_then(|v| v["ready"].as_bool())
                            .unwrap_or(false);
                        let msg = if ready {
                            "Windows Mode KVM / VFIO preflight passed"
                        } else {
                            "Windows Mode requires KVM / VFIO IOMMU setup"
                        };
                        let _ = tx.send(ShellEvent::Toast(msg.to_string()));
                    }
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn apply_theme_by_id(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(found) = self.discovered_themes.iter().find(|t| t.id == id).cloned() {
            let compiled =
                ActiveCssTheme::from_discovered(&found, self.router.policy.reduced_motion);
            theme_css::register_theme_fonts(&compiled.font_files, cx);
            theme_css::set_active_css_theme(compiled.clone());
            self.wallpaper.web_html_path = compiled.html_path.clone();
            if self.wallpaper.backend == WallpaperBackendKind::WebDynamicTheme {
                self.wallpaper.ensure_running();
            }
            self.active_theme = compiled;
            self.persist_appearance_async();
            self.set_toast(format!("Applied theme: {}", found.name));
            self.play_cue(UiCue::ConfirmChime);
            cx.notify();
        }
    }

    pub(crate) fn reload_themes_async(&mut self, cx: &mut Context<Self>) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let list = theme_manager::discover_themes(&theme_manager::themes_dir());
            let _ = tx.send(ShellEvent::ThemesLoaded(list));
        });
        self.set_toast("Reloading themes from disk…");
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn open_theme_import_modal(&mut self, cx: &mut Context<Self>) {
        if !self.theme_import_modal_open {
            self.theme_import_modal_open = true;
            self.theme_import_input.clear();
            self.focus.push_modal("modal:theme_import:input");
        }
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn close_theme_import_modal(&mut self, cx: &mut Context<Self>) {
        if self.theme_import_modal_open {
            self.theme_import_modal_open = false;
            let _ = self.focus.pop_modal();
        }
        self.play_cue(UiCue::BackThud);
        cx.notify();
    }

    pub(crate) fn submit_theme_import(&mut self, cx: &mut Context<Self>) {
        let source = self.theme_import_input.trim().to_string();
        self.close_theme_import_modal(cx);
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                let res = rt.block_on(theme_manager::import_theme_from_source(
                    &source,
                    &theme_manager::themes_dir(),
                ));
                let _ = tx.send(ShellEvent::ThemeImported(res));
            }
        });
        self.set_toast("Importing theme…");
        cx.notify();
    }

    pub(crate) fn set_wallpaper_backend(
        &mut self,
        backend: WallpaperBackendKind,
        cx: &mut Context<Self>,
    ) {
        self.wallpaper.set_backend(backend);
        if let Some(frame) = self.wallpaper.take_pending_frame() {
            self.wallpaper_view.upload_frame(frame);
        }
        self.persist_appearance_async();
        self.set_toast(format!("Wallpaper: {}", backend.label()));
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn set_shader_preset(&mut self, preset: ProceduralPreset, cx: &mut Context<Self>) {
        self.wallpaper.set_preset(preset);
        if let Some(frame) = self.wallpaper.take_pending_frame() {
            self.wallpaper_view.upload_frame(frame);
        }
        self.persist_appearance_async();
        self.set_toast(format!("Shader: {}", preset.label()));
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    fn persist_appearance_async(&self) {
        let cfg = AppearanceConfig {
            active_theme_id: self.active_theme.id.clone(),
            wallpaper_kind: self.wallpaper.backend,
            shader_preset: self.wallpaper.preset,
            video_path: self
                .wallpaper
                .video_path
                .as_ref()
                .map(|p| p.display().to_string()),
            animated_image_path: self
                .wallpaper
                .animated_image_path
                .as_ref()
                .map(|p| p.display().to_string()),
            web_theme_id: self
                .wallpaper
                .web_html_path
                .as_ref()
                .and_then(|p| p.parent())
                .and_then(|d| d.file_name())
                .and_then(|n| n.to_str())
                .map(ToString::to_string),
        };
        std::thread::spawn(move || {
            let _ = theme_manager::save_appearance_config(
                &theme_manager::appearance_config_path(),
                &cfg,
            );
        });
    }

    pub(crate) fn activate_quick_app(&mut self, id: &str, cx: &mut Context<Self>) {
        let now = Instant::now();
        match id {
            "moonfin" => {
                self.router
                    .navigate(ShellRoute::MediaHub(MediaTab::ContinueWatching), now);
                self.focus.reset_to("media:0");
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
                return;
            }
            "classics" => {
                self.router
                    .navigate(ShellRoute::Store(StoreTab::Classics), now);
                self.focus.reset_to("store:spotlight");
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
                return;
            }
            "store_apps" => {
                self.router.navigate(ShellRoute::Store(StoreTab::Apps), now);
                self.focus.reset_to("store:spotlight");
                self.fetch_store_tab_page(StoreTab::Apps, 0, true, cx);
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
                return;
            }
            "settings" => {
                self.router.navigate(
                    ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
                    now,
                );
                self.focus.reset_to("settings:cat:0");
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
                return;
            }
            "epic" => {
                self.router.navigate(ShellRoute::Store(StoreTab::Epic), now);
                self.focus.reset_to("store:spotlight");
                self.fetch_store_tab_page(StoreTab::Epic, 0, true, cx);
                self.set_toast("Native Epic Games via Legendary — sign in via Settings → Accounts");
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
                return;
            }
            _ => {}
        }

        if let Some(lib_id) = id.strip_prefix("lib:") {
            if let Some(idx) = self.library_items.iter().position(|it| it.id == lib_id) {
                self.launch_library_item(idx, cx);
            } else {
                self.set_toast("App is no longer installed");
                cx.notify();
            }
            return;
        }

        let id_owned = id.to_string();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || match launcher::launch_quick_app(&id_owned) {
            Ok(msg) => {
                let _ = tx.send(ShellEvent::Toast(msg));
            }
            Err(err) => {
                if id_owned == "steam" {
                    let _ = tx.send(ShellEvent::Navigate(
                        ShellRoute::Store(StoreTab::Apps),
                        "store:spotlight",
                    ));
                }
                let _ = tx.send(ShellEvent::Toast(err));
            }
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn start_holyarrs_async(&mut self, cx: &mut Context<Self>) {
        self.wizard.flags.aio_media_hub = true;
        let tx = self.event_tx.clone();
        self.set_toast("Starting HolyArrs background service (127.0.0.1:6262)…");
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.ensure_holyarrs_running().await {
                            Ok(msg) => {
                                let _ = tx.send(ShellEvent::Toast(msg));
                            }
                            Err(err) => {
                                let _ = tx.send(ShellEvent::Toast(err));
                            }
                        }
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        let status = client.get_holyarrs_status().await;
                        let _ = tx.send(ShellEvent::HolyarrsStatusUpdated(status));
                    } else {
                        let _ = tx.send(ShellEvent::Toast(
                            "Background daemon unavailable — start atrium-tvd first".to_string(),
                        ));
                    }
                });
            }
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn create_collection_async(&mut self, cx: &mut Context<Self>) {
        let name = self.new_collection_input.trim().to_string();
        if name.is_empty() {
            self.new_collection_focused = false;
            cx.notify();
            return;
        }
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let rec = atrium_db::CollectionRecord {
            id: format!("col-{}-{}", slug.trim_matches('-'), now_secs),
            name: name.clone(),
            created_at: now_secs,
        };
        let rec_bg = rec.clone();
        self.collections.push(rec);
        self.collections.sort_by_key(|a| a.name.to_lowercase());
        self.active_collection_id = Some(rec_bg.id.clone());
        self.new_collection_input.clear();
        self.new_collection_focused = false;
        self.set_toast(format!("Created collection \"{name}\""));
        std::thread::spawn(move || {
            if let Ok((db, _)) = atrium_db::AtriumDb::open_default() {
                let _ = db.create_collection(&rec_bg);
            }
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn toggle_game_collection_async(
        &mut self,
        collection_id: String,
        game_id: String,
        cx: &mut Context<Self>,
    ) {
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let entry = self
            .collection_memberships
            .entry(collection_id.clone())
            .or_default();
        let adding = if entry.contains(&game_id) {
            entry.remove(&game_id);
            false
        } else {
            entry.insert(game_id.clone());
            true
        };
        let col_name = self
            .collections
            .iter()
            .find(|c| c.id == collection_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "collection".to_string());
        let item_meta = self
            .library_items
            .iter()
            .find(|it| it.id == game_id)
            .cloned();
        self.set_toast(if adding {
            format!("Added to {col_name}")
        } else {
            format!("Removed from {col_name}")
        });
        std::thread::spawn(move || {
            if let Ok((db, _)) = atrium_db::AtriumDb::open_default() {
                if adding {
                    if let Some(item) = item_meta {
                        let external_id = item
                            .steam_appid
                            .map(|a| a.to_string())
                            .or_else(|| item.flatpak_id.clone())
                            .unwrap_or_else(|| item.id.clone());
                        let _ = db.upsert_game(&atrium_db::GameRecord {
                            id: item.id,
                            source: item.source.label().to_ascii_lowercase(),
                            external_id,
                            title: item.title,
                            install_path: item
                                .install_dir
                                .as_ref()
                                .map(|p| p.display().to_string()),
                            executable: item.exec_cmd.as_ref().and_then(|c| c.first().cloned()),
                            prefix_path: None,
                            playtime_secs: 0,
                            last_played: None,
                            is_favorite: item.favorite,
                            proton_version: None,
                            umu_game_id: None,
                        });
                    }
                    let _ = db.add_to_collection(&collection_id, &game_id, now_secs);
                } else {
                    let _ = db.remove_from_collection(&collection_id, &game_id);
                }
            }
        });
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    pub(crate) fn toggle_library_favorite(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.library_items.get_mut(idx) {
            item.favorite = !item.favorite;
            let fav = item.favorite;
            let title = item.title.clone();
            let item_clone = item.clone();
            self.set_toast(if fav {
                format!("Added {title} to Favorites")
            } else {
                format!("Removed {title} from Favorites")
            });
            std::thread::spawn(move || {
                if let Ok((db, _)) = atrium_db::AtriumDb::open_default() {
                    let external_id = item_clone
                        .steam_appid
                        .map(|a| a.to_string())
                        .or_else(|| item_clone.flatpak_id.clone())
                        .unwrap_or_else(|| item_clone.id.clone());
                    let _ = db.upsert_game(&atrium_db::GameRecord {
                        id: item_clone.id,
                        source: item_clone.source.label().to_ascii_lowercase(),
                        external_id,
                        title: item_clone.title,
                        install_path: item_clone
                            .install_dir
                            .as_ref()
                            .map(|p| p.display().to_string()),
                        executable: item_clone
                            .exec_cmd
                            .as_ref()
                            .and_then(|c| c.first().cloned()),
                        prefix_path: None,
                        playtime_secs: 0,
                        last_played: None,
                        is_favorite: fav,
                        proton_version: None,
                        umu_game_id: None,
                    });
                }
            });
            self.play_cue(UiCue::ConfirmChime);
            cx.notify();
        }
    }

    pub(crate) fn launch_library_item(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(item) = self.library_items.get(idx).cloned() else {
            return;
        };
        let game_id = item.id.clone();
        if let Some(rom_id) = game_id.strip_prefix("rom:") {
            self.launch_rom_async(rom_id.to_string(), cx);
            return;
        }
        if let Some(slug) = game_id.strip_prefix("recomp:") {
            self.launch_recomp_async(slug.to_string(), cx);
            return;
        }
        let game_dir = item
            .install_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let upscaling = self.active_upscaler_label().to_string();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            match launcher::launch_installed_item(&item) {
                Ok(msg) => {
                    let _ = tx.send(ShellEvent::Toast(msg));
                }
                Err(err) => {
                    let _ = tx.send(ShellEvent::Toast(err));
                }
            }
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        let _ = client
                            .plan_launch(&game_id, &game_dir, &upscaling, false, 5)
                            .await;
                    }
                });
            }
        });
        self.set_toast(format!("Launching {}…", self.library_items[idx].title));
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn start_store_install(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.store_catalog.get(idx).cloned() else {
            return;
        };
        let is_flathub = entry.source == atrium_shell::library_scanner::SourceKind::Flathub;
        if is_flathub {
            self.downloads.retain(|d| d.id != entry.id);
            for d in &mut self.downloads {
                d.active = false;
            }
            self.downloads.insert(
                0,
                DownloadItem {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    source: entry.source,
                    cover_key: entry.cover_key.clone(),
                    size_label: entry.price_label.clone(),
                    status_label: "Starting…".to_string(),
                    progress: 0.04,
                    speed_eta: "Connecting to Flathub…".to_string(),
                    active: true,
                    paused: false,
                    is_runtime: false,
                    protocol_badge: None,
                    peers: 0,
                    extract_pct: None,
                    detected_exes: Vec::new(),
                    is_daemon_job: false,
                    error: None,
                },
            );
            self.set_toast(format!("Installing {} from Flathub…", entry.title));
            self.router.navigate(ShellRoute::Downloads, Instant::now());
            self.focus.reset_to("downloads:pause");
        } else {
            self.set_toast(format!("Opening {}…", entry.title));
        }

        let tx_main = self.event_tx.clone();
        std::thread::spawn(move || {
            let (tx_raw, rx_raw) = mpsc::channel::<InstallProgressEvent>();
            match launcher::dispatch_store_install(entry.clone(), tx_raw) {
                InstallDispatch::Streaming => {
                    while let Ok(ev) = rx_raw.recv() {
                        if tx_main.send(ShellEvent::InstallProgress(ev)).is_err() {
                            break;
                        }
                    }
                }
                InstallDispatch::ExternalHandoff(msg) => {
                    // Honest handoff: NEVER push a fake "Complete" row into Downloads!
                    let _ = tx_main.send(ShellEvent::Toast(msg));
                }
                InstallDispatch::Unavailable(err) => {
                    let _ = tx_main.send(ShellEvent::Toast(err));
                }
            }
        });
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    fn apply_install_event(&mut self, ev: InstallProgressEvent) {
        match ev {
            InstallProgressEvent::Started {
                id,
                title,
                source,
                cover_key,
                is_app_icon: _,
            } => {
                if !self.downloads.iter().any(|d| d.id == id) {
                    for d in &mut self.downloads {
                        d.active = false;
                    }
                    self.downloads.insert(
                        0,
                        DownloadItem {
                            id,
                            title,
                            source,
                            cover_key,
                            size_label: source.label().to_string(),
                            status_label: "Preparing…".to_string(),
                            progress: 0.05,
                            speed_eta: "Starting".to_string(),
                            active: true,
                            paused: false,
                            is_runtime: false,
                            protocol_badge: None,
                            peers: 0,
                            extract_pct: None,
                            detected_exes: Vec::new(),
                            is_daemon_job: false,
                            error: None,
                        },
                    );
                }
            }
            InstallProgressEvent::Update {
                id,
                progress,
                status_label,
                speed_eta,
            } => {
                if let Some(d) = self.downloads.iter_mut().find(|x| x.id == id) {
                    d.progress = progress;
                    d.status_label = status_label;
                    d.speed_eta = speed_eta;
                }
            }
            InstallProgressEvent::Finished {
                id,
                title,
                ok,
                message,
            } => {
                if let Some(d) = self.downloads.iter_mut().find(|x| x.id == id) {
                    d.active = false;
                    d.progress = if ok { 1.0 } else { d.progress };
                    d.status_label = if ok {
                        "Complete".into()
                    } else {
                        "Failed".into()
                    };
                    d.speed_eta = message.clone();
                }
                self.set_toast(format!("{title}: {message}"));
                if ok {
                    let tx_lib = self.event_tx.clone();
                    std::thread::spawn(move || {
                        let scanned = library_scanner::scan_installed_library();
                        let _ = tx_lib.send(ShellEvent::LibraryScanned(scanned));
                    });
                }
            }
        }
    }

    pub(crate) fn begin_create_profile(&mut self, kind: ProfileKind, cx: &mut Context<Self>) {
        self.new_profile_name.clear();
        self.new_profile_error = None;
        self.new_profile_pin_enabled = false;
        self.pending_iroh_id = match kind {
            ProfileKind::DecentralizedAtriumId | ProfileKind::Hybrid => {
                Some(greetd::generate_atrium_identity().iroh_endpoint_id_hex)
            }
            ProfileKind::Hydra | ProfileKind::Local => None,
        };
        self.create_profile_step = CreateProfileStep::Configure(kind);
        self.focus.set("create:username");
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn commit_new_profile(&mut self, kind: ProfileKind, cx: &mut Context<Self>) {
        let raw = self.new_profile_name.trim().to_string();
        if let Err(err) = atrium_ipc::validate_username(&raw) {
            self.new_profile_error = Some(format!(
                "Invalid username ({err}). Use 3–20 lowercase letters, digits, or _."
            ));
            cx.notify();
            return;
        }
        let username = raw.to_ascii_lowercase();
        let kind_str = match kind {
            ProfileKind::DecentralizedAtriumId => "atrium_id",
            ProfileKind::Hydra => "hydra",
            ProfileKind::Hybrid => "hybrid",
            ProfileKind::Local => "local",
        };
        let tx = self.event_tx.clone();
        let uname_ipc = username.clone();
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await {
                        match client.validate_profile_request(&uname_ipc, kind_str).await {
                            Ok(profile) => {
                                let _ = tx.send(ShellEvent::Toast(format!(
                                    "Validated {} ({})",
                                    profile.username, profile.home_dir
                                )));
                            }
                            Err(e) => {
                                let _ = tx.send(ShellEvent::Toast(e));
                            }
                        }
                    }
                });
            }
        });
        let entry = ConsoleProfile {
            username: username.clone(),
            display_name: raw,
            kind,
            has_pin: self.new_profile_pin_enabled,
            pin_tokens: Vec::new(),
            hydra_handle: if matches!(kind, ProfileKind::Hydra | ProfileKind::Hybrid) {
                Some(username.clone())
            } else {
                None
            },
            iroh_endpoint_id: self.pending_iroh_id.clone(),
        };
        self.profiles.push(entry.clone());
        let profiles_snapshot = self.profiles.clone();
        std::thread::spawn(move || {
            let _ = profiles::save_profiles(&profiles_snapshot);
        });
        self.active_profile = entry.display_name.clone();
        self.create_profile_step = CreateProfileStep::PickKind;
        self.new_profile_name.clear();
        self.new_profile_error = None;
        self.set_toast(format!(
            "Created {} profile: {}",
            entry.provider_pill(),
            entry.display_name
        ));
        self.router.navigate(ShellRoute::Onboarding, Instant::now());
        self.focus.reset_to("onboarding:0");
        self.play_cue(UiCue::ConfirmChime);
        cx.notify();
    }

    pub(crate) fn toggle_feature_flag(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.wizard.toggle(id) {
            let flags = self.wizard.flags.clone();
            let tx = self.event_tx.clone();
            let label = id.replace('_', " ");
            self.set_toast(format!("Updated {label}"));
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(async move {
                        if let Some(client) = tvd_client::TvdClient::connect().await {
                            let _ = client.set_features(&flags).await;
                            let _ = tx.send(ShellEvent::Toast(format!("Saved {label}")));
                        }
                    });
                }
            });
            self.play_cue(UiCue::FocusTick);
            cx.notify();
        }
    }

    pub(crate) fn set_power_profile(&mut self, profile: &'static str, cx: &mut Context<Self>) {
        self.power_profile = profile;
        let tx = self.event_tx.clone();
        self.set_toast(format!("Power profile: {profile}"));
        std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Some(client) = tvd_client::TvdClient::connect().await
                        && let Ok(applied) = client.set_power_profile(profile).await
                    {
                        let _ = tx.send(ShellEvent::Toast(format!("Applied: {applied}")));
                    }
                });
            }
        });
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    fn handle_direction(&mut self, dir: FocusDirection, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.trophies_modal_open {
            let next = if self.focus.is_focused("modal:trophies:close") {
                "modal:trophies:sync"
            } else {
                "modal:trophies:close"
            };
            self.focus.set(next);
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }
        if self.router.overlay == OverlayMode::GlobalSearch {
            match dir {
                FocusDirection::Left => self.osk_col = self.osk_col.saturating_sub(1),
                FocusDirection::Right => self.osk_col = (self.osk_col + 1).min(9),
                FocusDirection::Up => self.osk_row = self.osk_row.saturating_sub(1),
                FocusDirection::Down => self.osk_row = (self.osk_row + 1).min(3),
            }
            self.focus
                .set(format!("search:osk:{}:{}", self.osk_row, self.osk_col));
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }
        if self.router.overlay == OverlayMode::QuickOverlay {
            match dir {
                FocusDirection::Right => self.overlay_dock_idx = (self.overlay_dock_idx + 1) % 6,
                FocusDirection::Left => {
                    self.overlay_dock_idx = self.overlay_dock_idx.checked_sub(1).unwrap_or(5);
                }
                _ => {}
            }
            self.focus
                .set(format!("overlay:dock:{}", self.overlay_dock_idx));
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }
        if self.router.overlay == OverlayMode::ExpandedSidebar {
            match dir {
                FocusDirection::Down => self.sidebar_nav_idx = (self.sidebar_nav_idx + 1) % 6,
                FocusDirection::Up => {
                    self.sidebar_nav_idx = self.sidebar_nav_idx.checked_sub(1).unwrap_or(5);
                }
                _ => {}
            }
            self.focus
                .set(format!("sidebar:nav:{}", self.sidebar_nav_idx));
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }
        if self.router.overlay == OverlayMode::BridgeModal {
            let order = [
                "bridge:fw:0",
                "bridge:fw:1",
                "bridge:fw:2",
                "bridge:dismiss",
                "bridge:flash",
            ];
            let cur = order
                .iter()
                .position(|id| self.focus.is_focused(id))
                .unwrap_or(4);
            let next = match dir {
                FocusDirection::Right => (cur + 1) % order.len(),
                FocusDirection::Left => cur.checked_sub(1).unwrap_or(order.len() - 1),
                FocusDirection::Down => 4,
                FocusDirection::Up => self.bridge_fw_idx.min(2),
            };
            if next < 3 {
                self.bridge_fw_idx = next;
            }
            self.focus.set(order[next]);
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }
        if self.router.overlay == OverlayMode::PartyVoiceAndAi {
            let order = ["ai:input", "party:mute", "party:leave"];
            let cur = order
                .iter()
                .position(|id| self.focus.is_focused(id))
                .unwrap_or(0);
            let next = match dir {
                FocusDirection::Right | FocusDirection::Down => (cur + 1) % order.len(),
                FocusDirection::Left | FocusDirection::Up => {
                    cur.checked_sub(1).unwrap_or(order.len() - 1)
                }
            };
            self.focus.set(order[next]);
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }

        match self.router.current() {
            ShellRoute::Home => {
                let order = [
                    "home:store",
                    "home:hero",
                    "home:quick:0",
                    "home:quick:1",
                    "home:quick:2",
                    "home:quick:3",
                    "home:util:downloads",
                    "home:util:party",
                    "home:util:trophies",
                    "home:library",
                ];
                let cur = order
                    .iter()
                    .position(|id| self.focus.is_focused(id))
                    .unwrap_or(1);
                let next = match dir {
                    FocusDirection::Right => (cur + 1) % order.len(),
                    FocusDirection::Left => cur.checked_sub(1).unwrap_or(order.len() - 1),
                    FocusDirection::Down => {
                        let pool = self.home_hero_items();
                        if !pool.is_empty() {
                            let prev_slot = self.hero_index % pool.len();
                            self.prev_backdrop_key = pool[prev_slot]
                                .1
                                .hero_key
                                .clone()
                                .or_else(|| pool[prev_slot].1.cover_key.clone());
                            self.hero_index = (self.hero_index + 1) % pool.len();
                            self.backdrop_generation = self.backdrop_generation.wrapping_add(1);
                        }
                        cur
                    }
                    FocusDirection::Up => {
                        let pool = self.home_hero_items();
                        if !pool.is_empty() {
                            let prev_slot = self.hero_index % pool.len();
                            self.prev_backdrop_key = pool[prev_slot]
                                .1
                                .hero_key
                                .clone()
                                .or_else(|| pool[prev_slot].1.cover_key.clone());
                            self.hero_index =
                                self.hero_index.checked_sub(1).unwrap_or(pool.len() - 1);
                            self.backdrop_generation = self.backdrop_generation.wrapping_add(1);
                        }
                        cur
                    }
                };
                self.focus.set(order[next]);
                self.bump_focus_gen();
                let pool = self.home_hero_items();
                if let Some((_, item)) = pool.get(self.hero_index % pool.len().max(1)) {
                    let req = Self::detail_request_for_installed(item);
                    self.schedule_detail_prefetch(req);
                }
            }
            ShellRoute::Settings(cat) => {
                let all = SettingsCategory::ALL;
                let idx = all.iter().position(|c| *c == cat).unwrap_or(0);
                let next_idx = match dir {
                    FocusDirection::Down | FocusDirection::Right => (idx + 1) % all.len(),
                    FocusDirection::Up | FocusDirection::Left => {
                        idx.checked_sub(1).unwrap_or(all.len() - 1)
                    }
                };
                self.router
                    .navigate(ShellRoute::Settings(all[next_idx]), now);
                self.focus.reset_to(format!("settings:cat:{next_idx}"));
            }
            ShellRoute::Greeter => {
                let total = self.profiles.len() + 1;
                match dir {
                    FocusDirection::Right | FocusDirection::Down => {
                        self.selected_profile_idx = (self.selected_profile_idx + 1) % total;
                    }
                    FocusDirection::Left | FocusDirection::Up => {
                        self.selected_profile_idx = self
                            .selected_profile_idx
                            .checked_sub(1)
                            .unwrap_or(total - 1);
                    }
                }
                let fid = if self.selected_profile_idx >= self.profiles.len() {
                    "greeter:add".to_string()
                } else {
                    format!("greeter:profile:{}", self.selected_profile_idx)
                };
                self.focus.set(fid);
                if let Some(en) = self.store_catalog.get(self.store_focus) {
                    let req = Self::detail_request_for_store(en);
                    self.schedule_detail_prefetch(req);
                }
            }
            ShellRoute::CreateProfile
                if self.create_profile_step == CreateProfileStep::PickKind =>
            {
                let order = ["create:0", "create:1", "create:2", "create:3"];
                let cur = order
                    .iter()
                    .position(|id| self.focus.is_focused(id))
                    .unwrap_or(0);
                let next = match dir {
                    FocusDirection::Right => (cur + 1) % 4,
                    FocusDirection::Left => cur.checked_sub(1).unwrap_or(3),
                    FocusDirection::Down | FocusDirection::Up => (cur + 2) % 4,
                };
                self.focus.set(order[next]);
            }
            ShellRoute::GameDetail(_) if self.detail_lightbox_idx.is_some() => {
                if matches!(dir, FocusDirection::Left | FocusDirection::Up) {
                    self.handle_tab_cycle(false, cx);
                    return;
                }
                if matches!(dir, FocusDirection::Right | FocusDirection::Down) {
                    self.handle_tab_cycle(true, cx);
                    return;
                }
            }
            ShellRoute::Library(filter) => match dir {
                FocusDirection::Right => self.library_focus = (self.library_focus + 1) % 10,
                FocusDirection::Left => {
                    self.library_focus = self.library_focus.checked_sub(1).unwrap_or(9);
                }
                FocusDirection::Down => {
                    let all = LibraryFilter::ALL;
                    let i = all.iter().position(|f| *f == filter).unwrap_or(0);
                    self.router
                        .navigate(ShellRoute::Library(all[(i + 1) % all.len()]), now);
                }
                FocusDirection::Up => {
                    let all = LibraryFilter::ALL;
                    let i = all.iter().position(|f| *f == filter).unwrap_or(0);
                    self.router.navigate(
                        ShellRoute::Library(all[i.checked_sub(1).unwrap_or(all.len() - 1)]),
                        now,
                    );
                }
            },
            ShellRoute::Store(tab) => {
                if matches!(tab, StoreTab::DownloadSources | StoreTab::Downloads) {
                    return;
                }
                let total = self.store_catalog.len();
                let grid_count = total.saturating_sub(1);
                match dir {
                    FocusDirection::Right => {
                        if self.store_focus < total.saturating_sub(1) {
                            self.store_focus += 1;
                        }
                    }
                    FocusDirection::Left => {
                        self.store_focus = self.store_focus.saturating_sub(1);
                    }
                    FocusDirection::Down => {
                        if self.store_focus == 0 && grid_count > 0 {
                            self.store_focus = 1;
                        } else if self.store_focus + 3 <= grid_count {
                            self.store_focus += 3;
                        } else if self.store_has_more && !self.store_page_loading {
                            self.fetch_store_tab_page(tab, self.store_page + 1, false, cx);
                        }
                    }
                    FocusDirection::Up => {
                        if self.store_focus <= 3 {
                            self.store_focus = 0;
                        } else {
                            self.store_focus -= 3;
                        }
                    }
                }
                if grid_count > 0
                    && self.store_focus + 3 >= grid_count
                    && self.store_has_more
                    && !self.store_page_loading
                {
                    self.fetch_store_tab_page(tab, self.store_page + 1, false, cx);
                }
                let fid = if self.store_focus == 0 {
                    "store:spotlight".to_string()
                } else {
                    format!("store:card:{}", self.store_focus - 1)
                };
                self.focus.set(fid);
                if let Some(en) = self.store_catalog.get(self.store_focus) {
                    let req = Self::detail_request_for_store(en);
                    self.schedule_detail_prefetch(req);
                }
            }
            _ => {}
        }
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    fn handle_tab_cycle(&mut self, forward: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let step = |idx: usize, len: usize| {
            if len == 0 {
                0
            } else if forward {
                (idx + 1) % len
            } else {
                idx.checked_sub(1).unwrap_or(len - 1)
            }
        };
        if let Some(idx) = self.detail_lightbox_idx
            && let Some(d) = &self.detail_rich
            && !d.screenshots.is_empty()
        {
            let next = step(idx, d.screenshots.len());
            self.detail_lightbox_idx = Some(next);
            if let Some(ss) = d.screenshots.get(next)
                && ss.full_key.is_none()
            {
                let gkey = d.game_key.clone();
                let url = ss.full_url.clone();
                let tx = self.event_tx.clone();
                std::thread::spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        && let Some(key) =
                            rt.block_on(detail_api::fetch_full_screenshot(&gkey, next, &url))
                    {
                        let _ = tx.send(ShellEvent::FullScreenshotReady(gkey, next, key));
                    }
                });
            }
            self.play_cue(UiCue::FocusTick);
            cx.notify();
            return;
        }
        if self.detail_artwork_modal_open {
            let all = detail_api::ArtworkSlot::ALL;
            let i = all
                .iter()
                .position(|t| *t == self.artwork_slot)
                .unwrap_or(0);
            self.artwork_slot = all[step(i, all.len())];
            self.fetch_artwork_candidates_for_active(cx);
            self.play_cue(UiCue::FocusTick);
            return;
        }
        let next = match self.router.current() {
            ShellRoute::Store(tab) => {
                let browse_tabs: Vec<StoreTab> = StoreTab::ALL
                    .into_iter()
                    .filter(|t| *t != StoreTab::Downloads)
                    .collect();
                let i = browse_tabs.iter().position(|t| *t == tab).unwrap_or(0);
                let next_tab = browse_tabs[step(i, browse_tabs.len())];
                self.router.navigate(ShellRoute::Store(next_tab), now);
                self.store_search_focused = false;
                self.focus.reset_to("store:spotlight");
                self.fetch_store_tab_page(next_tab, 0, true, cx);
                self.play_cue(UiCue::FocusTick);
                return;
            }
            ShellRoute::Library(filter) => {
                let all = LibraryFilter::ALL;
                let i = all.iter().position(|f| *f == filter).unwrap_or(0);
                ShellRoute::Library(all[step(i, all.len())])
            }
            ShellRoute::MediaHub(tab) => {
                let all = MediaTab::ALL;
                let i = all.iter().position(|t| *t == tab).unwrap_or(0);
                ShellRoute::MediaHub(all[step(i, all.len())])
            }
            ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling) => {
                let all = DisplaySubTab::ALL;
                let i = all
                    .iter()
                    .position(|t| *t == self.display_sub_tab)
                    .unwrap_or(0);
                self.display_sub_tab = all[step(i, all.len())];
                ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling)
            }
            ShellRoute::Settings(SettingsCategory::Appearance) => {
                let all = AppearanceSubTab::ALL;
                let i = all
                    .iter()
                    .position(|t| *t == self.appearance_sub_tab)
                    .unwrap_or(0);
                self.appearance_sub_tab = all[step(i, all.len())];
                ShellRoute::Settings(SettingsCategory::Appearance)
            }
            ShellRoute::Settings(SettingsCategory::Downloads) => {
                let all = DownloadsSettingsSubTab::ALL;
                let i = all
                    .iter()
                    .position(|t| *t == self.downloads_sub_tab)
                    .unwrap_or(0);
                self.downloads_sub_tab = all[step(i, all.len())];
                ShellRoute::Settings(SettingsCategory::Downloads)
            }
            ShellRoute::Settings(SettingsCategory::Compatibility) => {
                let all = CompatibilitySubTab::ALL;
                let i = all
                    .iter()
                    .position(|t| *t == self.compat_sub_tab)
                    .unwrap_or(0);
                self.compat_sub_tab = all[step(i, all.len())];
                ShellRoute::Settings(SettingsCategory::Compatibility)
            }
            ShellRoute::Home => ShellRoute::Store(StoreTab::Catalogue),
            _ => ShellRoute::Home,
        };
        self.router.navigate(next, now);
        self.play_cue(UiCue::FocusTick);
        cx.notify();
    }

    fn handle_confirm(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.trophies_modal_open {
            if self.focus.is_focused("modal:trophies:sync") {
                self.trigger_sync_steam_achievements(cx);
            } else {
                self.close_trophies_modal(cx);
            }
            return;
        }
        if self.router.overlay != OverlayMode::None {
            self.close_overlay(cx);
            return;
        }
        match self.router.current() {
            ShellRoute::Home => {
                if self.focus.is_focused("home:store") {
                    self.router
                        .navigate(ShellRoute::Store(StoreTab::Catalogue), now);
                    self.focus.reset_to("store:spotlight");
                    self.fetch_store_tab_page(StoreTab::Catalogue, 0, true, cx);
                    self.play_cue(UiCue::ConfirmChime);
                    cx.notify();
                } else if self.focus.is_focused("home:library") {
                    self.router
                        .navigate(ShellRoute::Library(LibraryFilter::All), now);
                    self.focus.reset_to("library:item:0");
                    self.play_cue(UiCue::ConfirmChime);
                    cx.notify();
                } else if let Some(idx_str) =
                    self.focus.active().as_str().strip_prefix("home:quick:")
                    && let Ok(qidx) = idx_str.parse::<usize>()
                    && let Some((id_str, _, _)) = self.dynamic_quick_tiles().get(qidx).cloned()
                {
                    self.activate_quick_app(&id_str, cx);
                } else if self.focus.is_focused("home:util:downloads") {
                    self.router.navigate(ShellRoute::Downloads, now);
                    self.focus.reset_to("downloads:pause");
                    self.play_cue(UiCue::ConfirmChime);
                    cx.notify();
                } else if self.focus.is_focused("home:util:party") {
                    self.open_overlay(OverlayMode::PartyVoiceAndAi, "ai:input", cx);
                } else if self.focus.is_focused("home:util:trophies") {
                    self.open_trophies_modal(cx);
                } else {
                    let pool = self.home_hero_items();
                    if pool.is_empty() {
                        self.router
                            .navigate(ShellRoute::Store(StoreTab::Catalogue), now);
                        self.focus.reset_to("store:spotlight");
                        self.fetch_store_tab_page(StoreTab::Catalogue, 0, true, cx);
                    } else {
                        let (orig_idx, _) = pool[self.hero_index % pool.len()];
                        self.open_installed_detail(orig_idx, cx);
                        return;
                    }
                    self.play_cue(UiCue::ConfirmChime);
                    cx.notify();
                }
            }
            ShellRoute::Greeter => {
                if self.selected_profile_idx >= self.profiles.len() {
                    self.create_profile_step = CreateProfileStep::PickKind;
                    self.router.navigate(ShellRoute::CreateProfile, now);
                    self.focus.reset_to("create:0");
                } else {
                    self.active_profile = self.profiles[self.selected_profile_idx]
                        .display_name
                        .clone();
                    self.router.navigate(ShellRoute::Home, now);
                    self.focus.reset_to("home:hero");
                }
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
            }
            ShellRoute::CreateProfile
                if self.create_profile_step == CreateProfileStep::PickKind =>
            {
                let kind = if self.focus.is_focused("create:1") {
                    ProfileKind::Hydra
                } else if self.focus.is_focused("create:2") {
                    ProfileKind::Hybrid
                } else if self.focus.is_focused("create:3") {
                    ProfileKind::Local
                } else {
                    ProfileKind::DecentralizedAtriumId
                };
                self.begin_create_profile(kind, cx);
            }
            ShellRoute::Store(tab) => {
                if self.focus.is_focused("store:load_more") {
                    self.fetch_store_tab_page(tab, self.store_page + 1, false, cx);
                } else if self.focus.is_focused("store:search") {
                    self.store_search_focused = true;
                    cx.notify();
                } else if let Some(entry) = self.store_catalog.get(self.store_focus) {
                    if entry.is_app_icon {
                        self.start_store_install(self.store_focus, cx);
                    } else {
                        self.open_store_detail(self.store_focus, cx);
                    }
                }
            }
            ShellRoute::Onboarding => {
                self.router.navigate(ShellRoute::Home, now);
                self.focus.reset_to("home:hero");
                self.play_cue(UiCue::ConfirmChime);
                cx.notify();
            }
            _ => {}
        }
    }

    fn handle_back(&mut self, is_backspace: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.detail_lightbox_idx.is_some() {
            self.close_detail_lightbox(cx);
        } else if self.detail_artwork_modal_open {
            self.close_artwork_modal(cx);
        } else if self.detail_game_settings_modal_open {
            self.close_game_settings_modal(cx);
        } else if self.detail_download_options_open {
            self.close_download_options_modal(cx);
        } else if self.ps2_memcards_modal_open {
            self.ps2_memcards_modal_open = false;
            self.ps2_mc_name_focused = false;
            self.play_cue(UiCue::BackThud);
            cx.notify();
        } else if self.ps4_pkg_modal_open {
            self.ps4_pkg_modal_open = false;
            self.ps4_base_pkg_focused = false;
            self.ps4_update_pkg_focused = false;
            self.play_cue(UiCue::BackThud);
            cx.notify();
        } else if self.rom_rematch_modal_open {
            self.rom_rematch_modal_open = false;
            self.rom_rematch_focused = false;
            self.play_cue(UiCue::BackThud);
            cx.notify();
        } else if self.recomp_rom_modal_open {
            self.recomp_rom_modal_open = false;
            self.recomp_rom_path_focused = false;
            self.play_cue(UiCue::BackThud);
            cx.notify();
        } else if self.scan_drives_modal_open {
            self.close_scan_drives_modal(cx);
        } else if self.epic_auth_modal_open {
            self.close_epic_auth_modal(cx);
        } else if self.steam_sync_modal_open {
            self.close_steam_sync_modal(cx);
        } else if self.library_context_item.is_some() {
            self.library_context_item = None;
            self.play_cue(UiCue::BackThud);
            cx.notify();
        } else if self.new_collection_focused {
            self.new_collection_focused = false;
            cx.notify();
        } else if self.retro_auth_modal_open {
            self.close_retro_auth_modal(cx);
        } else if self.trophies_modal_open {
            self.close_trophies_modal(cx);
        } else if self.router.overlay == OverlayMode::GlobalSearch
            && is_backspace
            && !self.search_query.is_empty()
        {
            self.search_query.pop();
            cx.notify();
        } else if self.router.overlay != OverlayMode::None {
            self.close_overlay(cx);
        } else if self.router.back(now) {
            self.focus
                .reset_to(initial_focus_for(self.router.current(), OverlayMode::None));
            self.play_cue(UiCue::BackThud);
            cx.notify();
        }
    }

    fn handle_gamepad_event(&mut self, ev: GamepadInputEvent, cx: &mut Context<Self>) {
        self.input.set_device(ev.device);
        cx.hide_cursor_until_mouse_moves();
        if ev
            .action
            .resolves_confirm(ev.device, self.input.nintendo_swap_confirm)
        {
            self.handle_confirm(cx);
            return;
        }
        if ev
            .action
            .resolves_back(ev.device, self.input.nintendo_swap_confirm)
        {
            self.handle_back(false, cx);
            return;
        }
        match ev.action {
            GamepadAction::Up => self.handle_direction(FocusDirection::Up, cx),
            GamepadAction::Down => self.handle_direction(FocusDirection::Down, cx),
            GamepadAction::Left => self.handle_direction(FocusDirection::Left, cx),
            GamepadAction::Right => self.handle_direction(FocusDirection::Right, cx),
            GamepadAction::PrevTab => self.handle_tab_cycle(false, cx),
            GamepadAction::NextTab => self.handle_tab_cycle(true, cx),
            GamepadAction::Search => {
                if self.router.overlay == OverlayMode::None {
                    self.open_overlay(OverlayMode::GlobalSearch, "search:input", cx);
                }
            }
            GamepadAction::Options => {
                if let ShellRoute::Store(tab) = self.router.current()
                    && self.router.overlay == OverlayMode::None
                    && !matches!(tab, StoreTab::DownloadSources | StoreTab::Downloads)
                {
                    self.store_filters.sort = self.store_filters.sort.next();
                    self.fetch_store_tab_page(tab, 0, true, cx);
                } else if self.router.overlay == OverlayMode::None {
                    self.open_overlay(OverlayMode::ExpandedSidebar, "sidebar:nav:2", cx);
                }
            }
            GamepadAction::Menu | GamepadAction::Guide => {
                if self.router.overlay == OverlayMode::QuickOverlay {
                    self.close_overlay(cx);
                } else {
                    self.open_overlay(OverlayMode::QuickOverlay, "overlay:dock:1", cx);
                }
            }
            GamepadAction::South | GamepadAction::East => {}
        }
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.input.set_device(ActiveInputDevice::KeyboardMouse);
        cx.hide_cursor_until_mouse_moves();
        let key = ev.keystroke.key.as_str();
        if key.eq_ignore_ascii_case("f12") {
            self.capture_souvenir_async(cx);
            return;
        }
        if matches!(
            self.router.current(),
            ShellRoute::Library(LibraryFilter::Collections)
        ) && self.new_collection_focused
        {
            match key {
                "escape" => {
                    self.new_collection_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.create_collection_async(cx);
                    return;
                }
                "backspace" => {
                    self.new_collection_input.pop();
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.new_collection_input.len() < 40 {
                        self.new_collection_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.retro_auth_modal_open && (self.retro_user_focused || self.retro_key_focused) {
            match key {
                "escape" => {
                    self.close_retro_auth_modal(cx);
                    return;
                }
                "enter" => {
                    self.submit_retro_config_async(cx);
                    return;
                }
                "backspace" => {
                    if self.retro_user_focused {
                        self.retro_user_input.pop();
                    } else {
                        self.retro_key_input.pop();
                    }
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.retro_user_focused && self.retro_user_input.len() < 64 {
                        self.retro_user_input.push_str(ch);
                    } else if self.retro_key_focused && self.retro_key_input.len() < 128 {
                        self.retro_key_input.push_str(ch);
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }
        if ev.keystroke.modifiers.control && key == "k" && self.router.overlay == OverlayMode::None
        {
            self.open_overlay(OverlayMode::GlobalSearch, "search:input", cx);
            return;
        }
        // Live physical keyboard typing inside Game Detail Customize Artwork modal
        if self.detail_artwork_modal_open
            && (self.artwork_search_focused
                || self.artwork_local_focused
                || self.artwork_sgdb_key_focused)
        {
            match key {
                "escape" => {
                    self.artwork_search_focused = false;
                    self.artwork_local_focused = false;
                    self.artwork_sgdb_key_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    if self.artwork_search_focused {
                        self.artwork_search_focused = false;
                        self.fetch_artwork_candidates_for_active(cx);
                    } else if self.artwork_local_focused {
                        self.artwork_local_focused = false;
                        self.apply_artwork_local_path(cx);
                    } else if self.artwork_sgdb_key_focused {
                        self.artwork_sgdb_key_focused = false;
                        let key_val = self.artwork_sgdb_key_input.clone();
                        match detail_api::save_sgdb_api_key(&key_val) {
                            Ok(()) => {
                                self.set_toast("Saved SteamGridDB API key");
                                self.fetch_artwork_candidates_for_active(cx);
                            }
                            Err(e) => {
                                self.set_toast(e);
                                cx.notify();
                            }
                        }
                    }
                    return;
                }
                "backspace" => {
                    if self.artwork_search_focused {
                        self.artwork_search_query.pop();
                    } else if self.artwork_local_focused {
                        self.artwork_local_path.pop();
                    } else if self.artwork_sgdb_key_focused {
                        self.artwork_sgdb_key_input.pop();
                    }
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.artwork_search_focused && self.artwork_search_query.len() < 100 {
                        self.artwork_search_query.push(' ');
                    } else if self.artwork_local_focused && self.artwork_local_path.len() < 260 {
                        self.artwork_local_path.push(' ');
                    }
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.artwork_search_focused && self.artwork_search_query.len() < 100 {
                        self.artwork_search_query.push_str(ch);
                    } else if self.artwork_local_focused && self.artwork_local_path.len() < 260 {
                        self.artwork_local_path.push_str(ch);
                    } else if self.artwork_sgdb_key_focused
                        && self.artwork_sgdb_key_input.len() < 128
                    {
                        self.artwork_sgdb_key_input.push_str(ch);
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }
        // Live keyboard typing inside Phase 7 modals (Epic auth, Steam sync, Per-Game args, Drive Scan)
        if self.epic_auth_modal_open && self.epic_auth_code_focused {
            match key {
                "escape" => {
                    self.close_epic_auth_modal(cx);
                    return;
                }
                "enter" => {
                    self.submit_epic_auth_code(cx);
                    return;
                }
                "backspace" => {
                    self.epic_auth_code_input.pop();
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.epic_auth_code_input.len() < 1024 {
                        self.epic_auth_code_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.steam_sync_modal_open && (self.steam_sync_id_focused || self.steam_sync_key_focused)
        {
            match key {
                "escape" => {
                    self.close_steam_sync_modal(cx);
                    return;
                }
                "enter" => {
                    self.submit_steam_sync(cx);
                    return;
                }
                "backspace" => {
                    if self.steam_sync_id_focused {
                        self.steam_sync_id_input.pop();
                    } else {
                        self.steam_sync_key_input.pop();
                    }
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.steam_sync_id_focused && self.steam_sync_id_input.len() < 32 {
                        self.steam_sync_id_input.push_str(ch);
                    } else if self.steam_sync_key_focused && self.steam_sync_key_input.len() < 64 {
                        self.steam_sync_key_input.push_str(ch);
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }
        if self.detail_game_settings_modal_open && self.game_settings_args_focused {
            match key {
                "escape" => {
                    self.game_settings_args_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.save_game_settings_modal(cx);
                    return;
                }
                "backspace" => {
                    self.detail_game_settings.launch_args.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.detail_game_settings.launch_args.len() < 240 {
                        self.detail_game_settings.launch_args.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.detail_game_settings.launch_args.len() < 240 {
                        self.detail_game_settings.launch_args.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.scan_drives_modal_open && self.scan_drive_path_focused {
            match key {
                "escape" => {
                    self.scan_drive_path_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    let p = self.scan_drive_path_input.clone();
                    self.run_drive_scan(p, cx);
                    return;
                }
                "backspace" => {
                    self.scan_drive_path_input.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.scan_drive_path_input.len() < 260 {
                        self.scan_drive_path_input.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.scan_drive_path_input.len() < 260 {
                        self.scan_drive_path_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        // Live physical keyboard typing inside Phase 8 Classics inputs & modals
        if self.ps2_memcards_modal_open && self.ps2_mc_name_focused {
            match key {
                "escape" => {
                    self.ps2_mc_name_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.create_ps2_memcard_async(8, cx);
                    return;
                }
                "backspace" => {
                    self.ps2_mc_name_input.pop();
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.ps2_mc_name_input.len() < 64 {
                        self.ps2_mc_name_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.ps4_pkg_modal_open && (self.ps4_base_pkg_focused || self.ps4_update_pkg_focused) {
            match key {
                "escape" => {
                    self.ps4_base_pkg_focused = false;
                    self.ps4_update_pkg_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.inspect_ps4_pkg_async(cx);
                    return;
                }
                "backspace" => {
                    if self.ps4_base_pkg_focused {
                        self.ps4_base_pkg_input.pop();
                    } else {
                        self.ps4_update_pkg_input.pop();
                    }
                    cx.notify();
                    return;
                }
                "space" => {
                    let target = if self.ps4_base_pkg_focused {
                        &mut self.ps4_base_pkg_input
                    } else {
                        &mut self.ps4_update_pkg_input
                    };
                    if target.len() < 320 {
                        target.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    let target = if self.ps4_base_pkg_focused {
                        &mut self.ps4_base_pkg_input
                    } else {
                        &mut self.ps4_update_pkg_input
                    };
                    if target.len() < 320 {
                        target.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.rom_rematch_modal_open && self.rom_rematch_focused {
            match key {
                "escape" => {
                    self.rom_rematch_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.search_rom_rematch_async(cx);
                    return;
                }
                "backspace" => {
                    self.rom_rematch_query.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.rom_rematch_query.len() < 120 {
                        self.rom_rematch_query.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.rom_rematch_query.len() < 120 {
                        self.rom_rematch_query.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.recomp_rom_modal_open && self.recomp_rom_path_focused {
            match key {
                "escape" => {
                    self.recomp_rom_path_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.verify_recomp_rom_async(cx);
                    return;
                }
                "backspace" => {
                    self.recomp_rom_path_input.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.recomp_rom_path_input.len() < 320 {
                        self.recomp_rom_path_input.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.recomp_rom_path_input.len() < 320 {
                        self.recomp_rom_path_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        if let ShellRoute::Store(StoreTab::Classics) = self.router.current()
            && self.classics_sub_tab == ClassicsSubTab::Roms
            && self.rom_root_focused
            && self.router.overlay == OverlayMode::None
        {
            match key {
                "escape" => {
                    self.rom_root_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.scan_roms_async(cx);
                    return;
                }
                "backspace" => {
                    self.rom_root_input.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.rom_root_input.len() < 260 {
                        self.rom_root_input.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.rom_root_input.len() < 260 {
                        self.rom_root_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        // Live physical keyboard typing inside Store Download Sources URL input
        if let ShellRoute::Store(StoreTab::DownloadSources) = self.router.current()
            && self.source_url_focused
            && self.router.overlay == OverlayMode::None
        {
            match key {
                "escape" => {
                    self.source_url_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.submit_download_source_input(cx);
                    return;
                }
                "backspace" => {
                    self.source_url_input.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.source_url_input.len() < 512 {
                        self.source_url_input.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.source_url_input.len() < 512 {
                        self.source_url_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        // Live physical keyboard typing inside Settings -> Downloads -> Debrid token input
        if self.router.current() == ShellRoute::Settings(SettingsCategory::Downloads)
            && self.debrid_token_focused
            && self.router.overlay == OverlayMode::None
        {
            match key {
                "escape" => {
                    self.debrid_token_focused = false;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.save_active_debrid_token(cx);
                    return;
                }
                "backspace" => {
                    self.debrid_token_input.pop();
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.debrid_token_input.len() < 256 {
                        self.debrid_token_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        // Live physical keyboard typing inside Store inline search input
        if let ShellRoute::Store(tab) = self.router.current()
            && self.store_search_focused
            && self.router.overlay == OverlayMode::None
        {
            match key {
                "escape" => {
                    self.store_search_focused = false;
                    self.focus.reset_to("store:spotlight");
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.store_search_focused = false;
                    self.fetch_store_tab_page(tab, 0, true, cx);
                    return;
                }
                "backspace" => {
                    self.store_filters.query.pop();
                    cx.notify();
                    return;
                }
                "space" => {
                    if self.store_filters.query.len() < 80 {
                        self.store_filters.query.push(' ');
                        cx.notify();
                    }
                    return;
                }
                ch if ch.len() == 1 && !ev.keystroke.modifiers.control => {
                    if self.store_filters.query.len() < 80 {
                        self.store_filters.query.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        // Live physical keyboard typing on Theme Import modal
        if self.theme_import_modal_open {
            match key {
                "escape" => {
                    self.close_theme_import_modal(cx);
                    return;
                }
                "enter" => {
                    self.submit_theme_import(cx);
                    return;
                }
                "backspace" => {
                    self.theme_import_input.pop();
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1 => {
                    if self.theme_import_input.len() < 240 {
                        self.theme_import_input.push_str(ch);
                        cx.notify();
                    }
                    return;
                }
                _ => return,
            }
        }
        // Live physical keyboard typing on Create Profile Step 2 form
        if self.router.current() == ShellRoute::CreateProfile
            && let CreateProfileStep::Configure(kind) = self.create_profile_step
        {
            match key {
                "backspace" => {
                    self.new_profile_name.pop();
                    self.new_profile_error = None;
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.commit_new_profile(kind, cx);
                    return;
                }
                "escape" => {
                    self.create_profile_step = CreateProfileStep::PickKind;
                    self.new_profile_error = None;
                    self.focus.set("create:0");
                    cx.notify();
                    return;
                }
                ch if ch.len() == 1
                    && ch
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') =>
                {
                    if self.new_profile_name.len() < 20 {
                        self.new_profile_name.push_str(&ch.to_ascii_lowercase());
                        self.new_profile_error = None;
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }
        match key {
            "left" => self.handle_direction(FocusDirection::Left, cx),
            "right" => self.handle_direction(FocusDirection::Right, cx),
            "up" => self.handle_direction(FocusDirection::Up, cx),
            "down" => self.handle_direction(FocusDirection::Down, cx),
            "[" | "q" if self.router.overlay == OverlayMode::None => {
                self.handle_tab_cycle(false, cx);
            }
            "tab" | "]" | "e" if self.router.overlay == OverlayMode::None => {
                self.handle_tab_cycle(true, cx);
            }
            "f12" | "m" => {
                if self.router.overlay == OverlayMode::QuickOverlay {
                    self.close_overlay(cx);
                } else {
                    self.open_overlay(OverlayMode::QuickOverlay, "overlay:dock:1", cx);
                }
            }
            "f2" if matches!(self.router.current(), ShellRoute::Store(_))
                && self.router.overlay == OverlayMode::None =>
            {
                if let ShellRoute::Store(tab) = self.router.current()
                    && !matches!(tab, StoreTab::DownloadSources | StoreTab::Downloads)
                {
                    self.store_filters.sort = self.store_filters.sort.next();
                    self.fetch_store_tab_page(tab, 0, true, cx);
                }
            }
            "s" | "f2" if self.router.overlay == OverlayMode::None => {
                self.open_overlay(OverlayMode::ExpandedSidebar, "sidebar:nav:2", cx);
            }
            "p" if self.router.overlay == OverlayMode::None => {
                self.open_overlay(OverlayMode::PartyVoiceAndAi, "ai:input", cx);
            }
            "y" | "/" if self.router.overlay == OverlayMode::None => {
                self.open_overlay(OverlayMode::GlobalSearch, "search:input", cx);
            }
            "escape" | "backspace" => self.handle_back(key == "backspace", cx),
            "enter" | "space" => self.handle_confirm(cx),
            ch if self.router.overlay == OverlayMode::GlobalSearch && ch.len() == 1 => {
                self.search_query.push_str(&ch.to_ascii_uppercase());
                cx.notify();
            }
            _ => {}
        }
    }
}

impl Render for AtriumShellView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_reduce_motion(self.router.policy.reduced_motion);
        let vp = window.viewport_size();
        let vw: f32 = vp.width.into();
        let vh: f32 = vp.height.into();
        if vh > 100.0 && vw > 100.0 {
            self.viewport_h = vh.min(vw * 9.0 / 16.0);
        }
        let s = theme::Scale::from_viewport_height(self.viewport_h);

        let route = self.router.current();
        let base_view = match route {
            ShellRoute::Greeter => self.render_greeter(cx).into_any_element(),
            ShellRoute::CreateProfile => self.render_create_profile(cx).into_any_element(),
            ShellRoute::Onboarding => self.render_onboarding(cx).into_any_element(),
            ShellRoute::Home | ShellRoute::Overlay => self.render_home(cx).into_any_element(),
            ShellRoute::GameDetail(idx) => self.render_game_detail(idx, cx).into_any_element(),
            ShellRoute::Store(tab) => self.render_store(tab, cx).into_any_element(),
            ShellRoute::Library(filter) => self.render_library(filter, cx).into_any_element(),
            ShellRoute::Settings(cat) => self.render_settings(cat, cx).into_any_element(),
            ShellRoute::EacMode => self.render_eac_mode(cx).into_any_element(),
            ShellRoute::Downloads => self.render_downloads(cx).into_any_element(),
            ShellRoute::MediaHub(tab) => self.render_media_hub(tab, cx).into_any_element(),
        };

        let hero_pool = self.home_hero_items();
        let hero_opt = if hero_pool.is_empty() {
            None
        } else {
            Some(hero_pool[self.hero_index % hero_pool.len()].1.clone())
        };
        let react_curr_key = hero_opt
            .as_ref()
            .and_then(|it| it.hero_key.clone().or_else(|| it.cover_key.clone()));
        let react_curr = react_curr_key.as_deref().and_then(|k| {
            atrium_shell::artwork::get_blurred_backdrop(k)
                .or_else(|| atrium_shell::artwork::get_cached(k))
        });
        let react_prev = self
            .prev_backdrop_key
            .as_deref()
            .filter(|k| react_curr_key.as_deref() != Some(*k))
            .and_then(|k| {
                atrium_shell::artwork::get_blurred_backdrop(k)
                    .or_else(|| atrium_shell::artwork::get_cached(k))
            });
        let suspended = self.wallpaper.is_suspended();
        let elapsed = self.wallpaper.elapsed_secs();
        let keyframe_opacity = self.active_theme.keyframe_opacity(
            elapsed,
            self.router.policy.reduced_motion,
            suspended,
        );
        let wallpaper_bg = self
            .wallpaper_view
            .render_layer(ui::wallpaper::WallpaperLayerParams {
                backend: self.wallpaper.backend,
                web_surface_active: self.wallpaper.is_web_surface_active(),
                suspended,
                reduced_motion: self.router.policy.reduced_motion,
                elapsed_secs: elapsed,
                keyframe_opacity,
                opaque_fallback: self.opaque_glass,
                reactive_prev: react_prev,
                reactive_curr: react_curr,
                reactive_fade_gen: self.backdrop_generation,
            });

        let mut root = div()
            .relative()
            .track_focus(&self.focus_handle)
            .on_mouse_move(cx.listener(|v, ev: &MouseMoveEvent, _, cx| {
                let moved = match v.last_mouse_pos {
                    None => {
                        v.last_mouse_pos = Some(ev.position);
                        false
                    }
                    Some(prev) => {
                        let dx = (f32::from(ev.position.x) - f32::from(prev.x)).abs();
                        let dy = (f32::from(ev.position.y) - f32::from(prev.y)).abs();
                        dx.max(dy) > 4.0
                    }
                };
                if moved {
                    v.last_mouse_pos = Some(ev.position);
                    v.last_mouse_move = Instant::now();
                    if v.input.set_device(ActiveInputDevice::KeyboardMouse) {
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    v.last_mouse_move = Instant::now();
                    if v.input.set_device(ActiveInputDevice::KeyboardMouse) {
                        cx.notify();
                    }
                }),
            )
            .on_scroll_wheel(cx.listener(|v, _, _, cx| {
                v.last_mouse_move = Instant::now();
                if v.input.set_device(ActiveInputDevice::KeyboardMouse) {
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::handle_key_down))
            .font_family(theme::FONT_FAMILY)
            .size_full()
            .bg(rgb(theme::BG_BASE))
            .child(wallpaper_bg)
            .child(base_view);

        match self.router.overlay {
            OverlayMode::QuickOverlay => root = root.child(self.render_quick_overlay(cx)),
            OverlayMode::ExpandedSidebar => root = root.child(self.render_expanded_sidebar(cx)),
            OverlayMode::PartyVoiceAndAi => root = root.child(self.render_party_and_ai(cx)),
            OverlayMode::BridgeModal => root = root.child(self.render_bridge_modal(cx)),
            OverlayMode::GlobalSearch => root = root.child(self.render_global_search(cx)),
            OverlayMode::None => {}
        }

        if self.trophies_modal_open {
            root = root.child(self.render_trophies_modal(s, self.opaque_glass, cx));
        }

        if let Some((payload, _)) = &self.unlock_toast {
            root = root.child(self.render_achievement_unlock_toast(payload, s, self.opaque_glass));
        }

        if let Some((msg, _)) = &self.toast {
            root = root.child(
                div()
                    .absolute()
                    .top(s.px(82.0))
                    .right(s.margin_x())
                    .px(s.px(18.0))
                    .py(s.px(10.0))
                    .rounded(s.r_pill())
                    .bg(theme::surface_chrome(self.opaque_glass))
                    .border_1()
                    .border_color(theme::border_sheen())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(8.0))
                    .child(
                        div()
                            .size(s.px(6.0))
                            .rounded(s.r_pill())
                            .bg(theme::text_primary()),
                    )
                    .child(
                        div()
                            .text_size(s.px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .child(msg.clone()),
                    ),
            );
        }

        root
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let (initial, initial_overlay) = parse_route(&cli);

    if cli.smoke_test {
        let identity = greetd::generate_atrium_identity();
        let shelf = flathub::filter_tv_controller_ready(&flathub::builtin_tv_shelf_seed());
        let sample_diag = EacDiagnostic {
            ready: false,
            secure_boot_enabled: true,
            setup_mode_disabled: true,
            tpm2_present: true,
            iommu_active: true,
            luks_or_bitlocker_warning: false,
            running_eac_kernel: false,
            failed_count: 1,
            warning_count: 0,
            checks: vec![],
        };
        let eac_step = eac_wizard::evaluate_eac_wizard(&sample_diag, Some("fortnite"));
        let tick_samples = UiCue::FocusTick.synthesize_pcm(48_000).len();
        let wizard = onboarding::OnboardingWizard::new();
        let tvd_features = tvd_client::parse_features_or_default("{}");
        let tel = telemetry::sample_telemetry();
        let db_summary = match atrium_db::AtriumDb::open_default() {
            Ok((_db, report)) => serde_json::json!({
                "path": report.path.display().to_string(),
                "journal_mode": report.journal_mode,
                "synchronous": report.synchronous,
                "foreign_keys": report.foreign_keys,
                "schema_version": report.schema_version,
                "recovered_from_corruption": report.recovered_from_corruption,
            }),
            Err(err) => serde_json::json!({ "error": err.to_string() }),
        };
        let initial_device = cli
            .input_device
            .as_deref()
            .and_then(ActiveInputDevice::parse_cli)
            .unwrap_or(ActiveInputDevice::KeyboardMouse);
        let summary = serde_json::json!({
            "ok": true,
            "initial_route": format!("{initial:?}"),
            "initial_overlay": format!("{initial_overlay:?}"),
            "reduced_motion": cli.reduced_motion,
            "active_input_device": initial_device.as_key(),
            "nintendo_swap_confirm": false,
            "wallpaper_backend": cli
                .wallpaper
                .as_deref()
                .and_then(WallpaperBackendKind::parse_cli)
                .unwrap_or_default()
                .as_key(),
            "shader_preset": cli
                .shader
                .as_deref()
                .and_then(ProceduralPreset::parse_cli)
                .unwrap_or_default()
                .label(),
            "active_theme_id": cli.theme.as_deref().unwrap_or("atrium-default"),
            "discovered_themes_count": theme_manager::discover_themes(&theme_manager::themes_dir()).len(),
            "video_hwaccel": wallpaper::detect_video_hwaccel_label(),
            "gpui_wgpu_max_backdrop_blur_px": theme::MAX_BACKDROP_BLUR_PX,
            "atrium_db": db_summary,
            "atrium_id_iroh_len": identity.iroh_endpoint_id_hex.len(),
            "tv_ready_shelf_count": shelf.len(),
            "onboarding_card_count": wizard.cards().len(),
            "default_storefronts": tvd_features.storefronts,
            "eac_wizard_sample": eac_step,
            "focus_tick_pcm_samples_48khz": tick_samples,
            "telemetry_temp_c": tel.temp_celsius,
            "telemetry_controllers": tel.controller_count,
            "telemetry_free_gb": tel.storage_free_gb,
        });
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(());
    }

    let app = gpui_platform::application().with_assets(assets::AtriumAssets);
    let reduced = cli.reduced_motion;
    let initial_device = cli
        .input_device
        .as_deref()
        .and_then(ActiveInputDevice::parse_cli)
        .unwrap_or(ActiveInputDevice::KeyboardMouse);
    let initial_wallpaper = cli
        .wallpaper
        .as_deref()
        .and_then(WallpaperBackendKind::parse_cli);
    let initial_shader = cli.shader.as_deref().and_then(ProceduralPreset::parse_cli);
    let initial_theme = cli.theme.clone();
    let initial_appearance_tab = match cli
        .settings_tab
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("wallpaper") => AppearanceSubTab::Wallpaper,
        _ => AppearanceSubTab::Themes,
    };
    let initial_detail_appid = cli.detail_appid;
    let initial_detail_modal = cli.detail_modal.clone();
    let initial_library_modal = cli.library_modal.clone();
    let initial_open_uri = cli.open_uri.clone();
    let initial_classics_tab = match cli
        .classics_tab
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("emulators") => ClassicsSubTab::Emulators,
        Some("recomps") => ClassicsSubTab::Recomps,
        Some("roms") => ClassicsSubTab::Roms,
        _ => ClassicsSubTab::Catalogue,
    };
    let initial_emulators_modal = cli.emulators_modal.clone();
    let initial_sidebar_tab = match cli
        .sidebar_tab
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("perf") | Some("performance") => 0,
        Some("upscaling") => 1,
        Some("controls") => 2,
        Some("audio") => 3,
        Some("bridge") | Some("tv") => 4,
        Some("power") => 5,
        _ => 2,
    };
    let initial_trophies_open = cli.trophies;
    let initial_tile = cli.tile;
    let win_w = cli.width;
    let win_h = cli.height;
    app.run(move |cx: &mut App| {
        assets::register_fonts(cx);
        let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
        let _ = cx.open_window(
            WindowOptions {
                titlebar: None,
                app_id: Some("atrium-shell".to_string()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let view = AtriumShellView::new(
                        ShellLaunchConfig {
                            initial,
                            initial_overlay,
                            initial_tile,
                            initial_h: win_h,
                            reduced_motion: reduced,
                            initial_device,
                            initial_wallpaper,
                            initial_shader,
                            initial_theme,
                            initial_appearance_tab,
                            initial_detail_appid,
                            initial_detail_modal,
                            initial_library_modal,
                            initial_open_uri,
                            initial_classics_tab,
                            initial_emulators_modal,
                            initial_sidebar_tab,
                            initial_trophies_open,
                        },
                        window,
                        cx,
                    );
                    view.focus_handle.focus(window, cx);
                    view
                })
            },
        );
    });
    Ok(())
}
