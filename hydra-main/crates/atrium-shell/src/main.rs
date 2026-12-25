//! `atrium-shell` — Unified pure-Rust `gpui-ce` console shell for Atrium TVOS.
//!
//! Single binary hosting `Greeter`, `Onboarding`, PS5-grade full-bleed `Home`,
//! "Fake App" `Store` (`Games` / live `Flathub` API v2 / `Essentials`), two-column
//! `Settings` wired live to `atrium-tvd`, and a floating Layer 3 Liquid Glass `Overlay`.

mod ui;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use atrium_ipc::{EacDiagnostic, FeatureFlags, GpuInfo};
use atrium_shell::{
    assets, audio_haptics, eac_wizard, flathub, greetd, onboarding, router, tvd_client,
};
use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Styled, Window, WindowBounds, WindowOptions, div, px, rgb,
    size,
};
use hydra_bp_nav::FocusDirection;

use audio_haptics::UiCue;
use flathub::FlathubApp;
use router::{SettingsCategory, ShellRoute, ShellRouter, StoreTab};
use ui::catalog::{GAME_TILES, HomeSection, MEDIA_TILES, STORE_GAMES};
use ui::theme::{self, ACCENT_CYAN, TEXT_PRIMARY};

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

    /// Launch straight into Layer 3 floating Overlay over Home.
    #[arg(long)]
    overlay: bool,

    /// Initial route (`home`, `store`, `settings`, `greeter`, `onboarding`, `overlay`).
    #[arg(long, default_value = "home")]
    route: String,

    /// Start on a specific store tab (`games`, `apps`, `essentials`).
    #[arg(long)]
    store_tab: Option<String>,

    /// Start on a specific settings category (`display`, `audio`, `library`, `eac`, `extensions`, `profiles`).
    #[arg(long)]
    settings_tab: Option<String>,

    /// Start on the Media section of Home.
    #[arg(long)]
    media: bool,

    /// Initial focused Home tile index.
    #[arg(long, default_value_t = 0)]
    tile: usize,

    /// Replace spatial slides/zooms with fast opacity crossfades.
    #[arg(long)]
    reduced_motion: bool,

    /// Run non-GUI diagnostics (identity, Flathub shelf, EAC wizard, motion, audio cues) and exit 0.
    #[arg(long)]
    smoke_test: bool,
}

fn parse_route(cli: &Cli) -> (ShellRoute, bool) {
    if cli.greeter {
        return (ShellRoute::Greeter, false);
    }
    if cli.onboarding {
        return (ShellRoute::Onboarding, false);
    }
    if cli.overlay {
        return (ShellRoute::Home, true);
    }
    if let Some(tab) = cli.store_tab.as_deref() {
        let parsed = match tab.trim().to_ascii_lowercase().as_str() {
            "apps" | "flathub" => StoreTab::Apps,
            "essentials" => StoreTab::Essentials,
            _ => StoreTab::Games,
        };
        return (ShellRoute::Store(parsed), false);
    }
    if let Some(cat) = cli.settings_tab.as_deref() {
        let parsed = match cat.trim().to_ascii_lowercase().as_str() {
            "audio" => SettingsCategory::AudioAndControllers,
            "library" => SettingsCategory::LibraryAndSources,
            "eac" | "eacv2" => SettingsCategory::EacLinuxV2,
            "extensions" | "modes" => SettingsCategory::ExtensionsAndModes,
            "profiles" | "pin" => SettingsCategory::ProfilesAndPin,
            _ => SettingsCategory::DisplayAndUpscaling,
        };
        return (ShellRoute::Settings(parsed), false);
    }
    match cli.route.trim().to_ascii_lowercase().as_str() {
        "greeter" => (ShellRoute::Greeter, false),
        "onboarding" => (ShellRoute::Onboarding, false),
        "store" => (ShellRoute::Store(StoreTab::Games), false),
        "settings" => (
            ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
            false,
        ),
        "overlay" => (ShellRoute::Home, true),
        _ => (ShellRoute::Home, false),
    }
}

struct TvdSnapshot {
    connected: bool,
    gpu: Option<GpuInfo>,
    eac: Option<EacDiagnostic>,
    features: FeatureFlags,
}

enum ShellEvent {
    TvdHydrated(Box<TvdSnapshot>),
    FlathubLoaded(Vec<FlathubApp>),
    Toast(String),
}

fn read_local_clock() -> String {
    std::process::Command::new("date")
        .arg("+%H:%M")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "12:00".to_string())
}

pub(crate) struct AtriumShellView {
    pub(crate) router: ShellRouter,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) home_section: HomeSection,
    pub(crate) focused_tile: usize,
    pub(crate) store_focus: usize,
    pub(crate) overlay_open: bool,
    pub(crate) tv_shelf: Vec<FlathubApp>,
    pub(crate) flathub_live: bool,
    pub(crate) wizard: onboarding::OnboardingWizard,
    pub(crate) tvd_connected: bool,
    pub(crate) gpu_info: Option<GpuInfo>,
    pub(crate) eac_diag: Option<EacDiagnostic>,
    pub(crate) active_profile: String,
    pub(crate) selected_profile_idx: usize,
    pub(crate) pin_entry: Vec<&'static str>,
    pub(crate) upscaler_idx: usize,
    pub(crate) fps_cap_idx: usize,
    pub(crate) vrr_enabled: bool,
    pub(crate) anticheat_safe_mode: bool,
    pub(crate) power_profile: &'static str,
    pub(crate) volume_pct: u8,
    pub(crate) brightness_pct: u8,
    pub(crate) clock_label: String,
    pub(crate) toast: Option<(String, Instant)>,
    pub(crate) last_cue: Option<UiCue>,
    event_tx: mpsc::Sender<ShellEvent>,
}

impl AtriumShellView {
    fn new(
        initial: ShellRoute,
        overlay_open: bool,
        media: bool,
        initial_tile: usize,
        reduced_motion: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let tv_shelf = flathub::filter_tv_controller_ready(&flathub::builtin_tv_shelf_seed());
        let focus_handle = cx.focus_handle();
        let (event_tx, event_rx) = mpsc::channel::<ShellEvent>();

        // Hydrate live D-Bus telemetry and Flathub API v2 on a dedicated Tokio thread.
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
                if let Some(client) = tvd_client::TvdClient::connect().await {
                    let gpu = client.probe_gpu().await;
                    let eac = client.eac_status().await;
                    let features = client.get_features().await;
                    let connected = gpu.is_some() || eac.is_some();
                    let _ = tx_tvd.send(ShellEvent::TvdHydrated(Box::new(TvdSnapshot {
                        connected,
                        gpu,
                        eac,
                        features,
                    })));
                }
                let live = flathub::fetch_tv_shelf_live().await;
                if !live.is_empty() {
                    let _ = tx_tvd.send(ShellEvent::FlathubLoaded(live));
                }
            });
        });

        // Poll events & refresh clock cleanly on GPUI's foreground executor.
        cx.spawn(async move |this, cx| {
            let mut ticks: u32 = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                ticks = ticks.wrapping_add(1);
                let update = this.update(cx, |view, cx| {
                    let mut changed = false;
                    while let Ok(ev) = event_rx.try_recv() {
                        match ev {
                            ShellEvent::TvdHydrated(snap) => {
                                view.tvd_connected = snap.connected;
                                view.gpu_info = snap.gpu;
                                view.eac_diag = snap.eac;
                                view.wizard.flags = snap.features;
                                changed = true;
                            }
                            ShellEvent::FlathubLoaded(apps) => {
                                view.tv_shelf = apps;
                                view.flathub_live = true;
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
                    if ticks.is_multiple_of(250) {
                        let now_clock = read_local_clock();
                        if view.clock_label != now_clock {
                            view.clock_label = now_clock;
                            changed = true;
                        }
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

        let home_section = if media {
            HomeSection::Media
        } else {
            HomeSection::Games
        };
        let max_tiles = match home_section {
            HomeSection::Games => GAME_TILES.len(),
            HomeSection::Media => MEDIA_TILES.len(),
        };

        Self {
            router: ShellRouter::new(initial, reduced_motion),
            focus_handle,
            home_section,
            focused_tile: initial_tile.min(max_tiles.saturating_sub(1)),
            store_focus: 0,
            overlay_open,
            tv_shelf,
            flathub_live: false,
            wizard: onboarding::OnboardingWizard::new(),
            tvd_connected: false,
            gpu_info: None,
            eac_diag: None,
            active_profile: "Local Profile".to_string(),
            selected_profile_idx: 0,
            pin_entry: Vec::new(),
            upscaler_idx: 0,
            fps_cap_idx: 2,
            vrr_enabled: true,
            anticheat_safe_mode: true,
            power_profile: "balanced",
            volume_pct: 70,
            brightness_pct: 80,
            clock_label: read_local_clock(),
            toast: None,
            last_cue: None,
            event_tx,
        }
    }

    pub(crate) fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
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
                            let _ =
                                tx.send(ShellEvent::Toast(format!("Saved {label} to atrium-tvd")));
                        }
                    });
                }
            });
            self.last_cue = Some(UiCue::FocusTick);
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
        self.last_cue = Some(UiCue::FocusTick);
        cx.notify();
    }

    fn handle_direction(&mut self, dir: FocusDirection, cx: &mut Context<Self>) {
        let now = Instant::now();
        match self.router.current() {
            ShellRoute::Home => {
                let len = self.active_home_tiles().len();
                if matches!(dir, FocusDirection::Right) {
                    self.focused_tile = (self.focused_tile + 1) % len;
                } else if matches!(dir, FocusDirection::Left) {
                    self.focused_tile = self.focused_tile.checked_sub(1).unwrap_or(len - 1);
                } else if matches!(dir, FocusDirection::Up | FocusDirection::Down) {
                    self.home_section = match self.home_section {
                        HomeSection::Games => HomeSection::Media,
                        HomeSection::Media => HomeSection::Games,
                    };
                    self.focused_tile = 0;
                }
                self.router
                    .focus_spring
                    .set_target(self.focused_tile as f32, now);
            }
            ShellRoute::Store(tab) => {
                if tab == StoreTab::Games {
                    let len = STORE_GAMES.len();
                    match dir {
                        FocusDirection::Right => self.store_focus = (self.store_focus + 1) % len,
                        FocusDirection::Left => {
                            self.store_focus = self.store_focus.checked_sub(1).unwrap_or(len - 1)
                        }
                        FocusDirection::Down => self.store_focus = (self.store_focus + 4) % len,
                        FocusDirection::Up => self.store_focus = self.store_focus.saturating_sub(4),
                    }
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
            }
            ShellRoute::Greeter => match dir {
                FocusDirection::Right | FocusDirection::Down => {
                    self.selected_profile_idx = (self.selected_profile_idx + 1) % 4;
                }
                FocusDirection::Left | FocusDirection::Up => {
                    self.selected_profile_idx =
                        self.selected_profile_idx.checked_sub(1).unwrap_or(3);
                }
            },
            _ => {}
        }
        self.last_cue = Some(UiCue::FocusTick);
        cx.notify();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        match ev.keystroke.key.as_str() {
            "left" => self.handle_direction(FocusDirection::Left, cx),
            "right" => self.handle_direction(FocusDirection::Right, cx),
            "up" => self.handle_direction(FocusDirection::Up, cx),
            "down" => self.handle_direction(FocusDirection::Down, cx),
            "tab" => {
                self.overlay_open = false;
                let next = match self.router.current() {
                    ShellRoute::Home => ShellRoute::Store(StoreTab::Games),
                    ShellRoute::Store(StoreTab::Games) => ShellRoute::Store(StoreTab::Apps),
                    ShellRoute::Store(StoreTab::Apps) => ShellRoute::Store(StoreTab::Essentials),
                    ShellRoute::Store(StoreTab::Essentials) => {
                        ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling)
                    }
                    ShellRoute::Settings(_) => ShellRoute::Home,
                    _ => ShellRoute::Home,
                };
                self.router.navigate(next, now);
                self.last_cue = Some(UiCue::FocusTick);
                cx.notify();
            }
            "f12" | "m" => {
                self.overlay_open = !self.overlay_open;
                self.last_cue = Some(UiCue::FocusTick);
                cx.notify();
            }
            "escape" | "backspace" => {
                if self.overlay_open {
                    self.overlay_open = false;
                    self.last_cue = Some(UiCue::BackThud);
                    cx.notify();
                } else if self.router.back(now) {
                    self.last_cue = Some(UiCue::BackThud);
                    cx.notify();
                }
            }
            "enter" | "space" => {
                if self.overlay_open {
                    self.overlay_open = false;
                    cx.notify();
                    return;
                }
                match self.router.current() {
                    ShellRoute::Home => {
                        let tiles = self.active_home_tiles();
                        let tile = tiles[self.focused_tile.min(tiles.len().saturating_sub(1))];
                        self.last_cue = Some(UiCue::ConfirmChime);
                        self.router.navigate(tile.route, now);
                        cx.notify();
                    }
                    ShellRoute::Greeter | ShellRoute::Onboarding => {
                        self.last_cue = Some(UiCue::ConfirmChime);
                        self.router.navigate(ShellRoute::Home, now);
                        cx.notify();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl Render for AtriumShellView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let route = self.router.current();
        let base_view = match route {
            ShellRoute::Greeter => self.render_greeter(cx).into_any_element(),
            ShellRoute::Onboarding => self.render_onboarding(cx).into_any_element(),
            ShellRoute::Home | ShellRoute::Overlay => self.render_home(cx).into_any_element(),
            ShellRoute::Store(tab) => self.render_store(tab, cx).into_any_element(),
            ShellRoute::Settings(cat) => self.render_settings(cat, cx).into_any_element(),
        };

        let mut root = div()
            .relative()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .font_family(theme::FONT_FAMILY)
            .size_full()
            .bg(rgb(theme::BG_VOID))
            .child(base_view);

        if self.overlay_open {
            root = root.child(self.render_floating_overlay(cx));
        }

        if let Some((msg, _)) = &self.toast {
            root = root.child(
                div()
                    .absolute()
                    .top(px(86.0))
                    .right(px(56.0))
                    .px(px(18.0))
                    .py(px(10.0))
                    .rounded(px(999.0))
                    .bg(theme::glass_fill(0xe8))
                    .border_1()
                    .border_color(theme::white_alpha(0x28))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().size(px(7.0)).rounded(px(999.0)).bg(rgb(ACCENT_CYAN)))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(msg.clone()),
                    ),
            );
        }

        root
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let (initial, overlay_open) = parse_route(&cli);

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
        let summary = serde_json::json!({
            "ok": true,
            "initial_route": format!("{initial:?}"),
            "overlay_open": overlay_open,
            "reduced_motion": cli.reduced_motion,
            "atrium_id_iroh_len": identity.iroh_endpoint_id_hex.len(),
            "tv_ready_shelf_count": shelf.len(),
            "onboarding_card_count": wizard.cards().len(),
            "default_storefronts": tvd_features.storefronts,
            "eac_wizard_sample": eac_step,
            "focus_tick_pcm_samples_48khz": tick_samples,
        });
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(());
    }

    let app = gpui_platform::application().with_assets(assets::AtriumAssets);
    let reduced = cli.reduced_motion;
    let media = cli.media;
    let initial_tile = cli.tile;
    app.run(move |cx: &mut App| {
        assets::register_fonts(cx);
        let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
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
                        initial,
                        overlay_open,
                        media,
                        initial_tile,
                        reduced,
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
