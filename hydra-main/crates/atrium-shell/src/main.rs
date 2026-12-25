//! `atrium-shell` — Unified pure-Rust `gpui-ce` console shell for Atrium TVOS.
//!
//! Single binary hosting `Greeter`, `Home`, "Fake App" `Store` (`Games` / `Apps` via Flathub API v2 /
//! `Atrium Essentials`), two-column `Settings` (including `Library & Sources` and `EAC Linux v2`),
//! and Layer 3 detached Liquid Glass `Overlay` + optional TV bottom quick-action pill.

use std::time::Instant;

use atrium_ipc::{EacDiagnostic, GpuInfo};
use atrium_shell::{audio_haptics, eac_wizard, flathub, greetd, onboarding, router, tvd_client};
use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, Styled, Window, WindowBounds, WindowOptions, div, px, rgb,
    size,
};
use hydra_bp_nav::FocusDirection;

use audio_haptics::UiCue;
use flathub::FlathubApp;
use router::{SettingsCategory, ShellRoute, ShellRouter, StoreTab};

const BG_OBSIDIAN: u32 = 0x07080d;
const BG_PANEL: u32 = 0x0c0f19;
const BG_GLASS: u32 = 0x101420;
const ACCENT_CYAN: u32 = 0x00e5ff;
const ACCENT_VIOLET: u32 = 0x7c3aed;
const TEXT_PRIMARY: u32 = 0xf4f7ff;
const TEXT_SECONDARY: u32 = 0x9ca8c7;
const STATUS_OK: u32 = 0x34d399;
const STATUS_WARN: u32 = 0xfbbf24;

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

    /// Launch straight into Layer 3 Overlay mode.
    #[arg(long)]
    overlay: bool,

    /// Initial route (`home`, `store`, `settings`, `greeter`, `onboarding`, `overlay`).
    #[arg(long, default_value = "home")]
    route: String,

    /// Replace spatial slides/zooms with fast opacity crossfades.
    #[arg(long)]
    reduced_motion: bool,

    /// Run non-GUI diagnostics (identity, Flathub shelf, EAC wizard, motion, audio cues) and exit 0.
    #[arg(long)]
    smoke_test: bool,
}

fn parse_route(cli: &Cli) -> ShellRoute {
    if cli.greeter {
        return ShellRoute::Greeter;
    }
    if cli.onboarding {
        return ShellRoute::Onboarding;
    }
    if cli.overlay {
        return ShellRoute::Overlay;
    }
    match cli.route.trim().to_ascii_lowercase().as_str() {
        "greeter" => ShellRoute::Greeter,
        "onboarding" => ShellRoute::Onboarding,
        "store" => ShellRoute::Store(StoreTab::Games),
        "settings" => ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
        "overlay" => ShellRoute::Overlay,
        _ => ShellRoute::Home,
    }
}

struct AtriumShellView {
    router: ShellRouter,
    focus_handle: FocusHandle,
    tv_shelf: Vec<FlathubApp>,
    wizard: onboarding::OnboardingWizard,
    gpu_info: Option<GpuInfo>,
    eac_diag: Option<EacDiagnostic>,
    pin_entry: Vec<&'static str>,
    last_cue: Option<UiCue>,
    focused_tile: usize,
}

impl AtriumShellView {
    fn new(initial: ShellRoute, reduced_motion: bool, cx: &mut Context<Self>) -> Self {
        let tv_shelf = flathub::filter_tv_controller_ready(&flathub::builtin_tv_shelf_seed());
        let focus_handle = cx.focus_handle();
        Self {
            router: ShellRouter::new(initial, reduced_motion),
            focus_handle,
            tv_shelf,
            wizard: onboarding::OnboardingWizard::new(),
            gpu_info: None,
            eac_diag: None,
            pin_entry: Vec::new(),
            last_cue: None,
            focused_tile: 0,
        }
    }

    fn handle_direction(&mut self, dir: FocusDirection, cx: &mut Context<Self>) {
        let now = Instant::now();
        match dir {
            FocusDirection::Right | FocusDirection::Down => {
                self.focused_tile = (self.focused_tile + 1) % 5;
            }
            FocusDirection::Left | FocusDirection::Up => {
                self.focused_tile = self.focused_tile.checked_sub(1).unwrap_or(4);
            }
        }
        self.router
            .focus_spring
            .set_target(self.focused_tile as f32, now);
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
            "f12" => {
                let next = if self.router.current() == ShellRoute::Overlay {
                    ShellRoute::Home
                } else {
                    ShellRoute::Overlay
                };
                self.router.navigate(next, now);
                self.last_cue = Some(UiCue::FocusTick);
                cx.notify();
            }
            "escape" | "backspace" => {
                if self.router.back(now) {
                    self.last_cue = Some(UiCue::BackThud);
                    cx.notify();
                }
            }
            "enter" | "space" if self.router.current() == ShellRoute::Home => {
                let target = match self.focused_tile {
                    0 => ShellRoute::Store(StoreTab::Games),
                    1 => ShellRoute::Home,
                    2 | 3 => ShellRoute::Settings(SettingsCategory::ExtensionsAndModes),
                    _ => ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
                };
                self.router.navigate(target, now);
                self.last_cue = Some(UiCue::ConfirmChime);
                cx.notify();
            }
            _ => {}
        }
    }

    fn render_onboarding(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.wizard.cards();
        let mut card_els = Vec::with_capacity(cards.len());
        for card in cards {
            let id = card.id;
            let active = card.enabled;
            card_els.push(
                div()
                    .w(px(360.0))
                    .p(px(16.0))
                    .rounded(px(14.0))
                    .bg(rgb(if active { BG_GLASS } else { BG_PANEL }))
                    .border_1()
                    .border_color(rgb(if active { ACCENT_CYAN } else { 0x232d44 }))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            let _ = this.wizard.toggle(&id);
                            this.last_cue = Some(UiCue::FocusTick);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(card.title),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(if active {
                                        STATUS_OK
                                    } else {
                                        TEXT_SECONDARY
                                    }))
                                    .child(if active { "ON" } else { "OFF" }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(card.description),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(28.0))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("First-Boot Setup — Modular Features"),
                    )
                    .child(
                        div()
                            .px(px(18.0))
                            .py(px(10.0))
                            .rounded(px(999.0))
                            .bg(rgb(ACCENT_VIOLET))
                            .text_color(rgb(TEXT_PRIMARY))
                            .text_size(px(14.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.wizard.apply_recommended_defaults();
                                    this.last_cue = Some(UiCue::ConfirmChime);
                                    this.router.navigate(ShellRoute::Home, Instant::now());
                                    cx.notify();
                                }),
                            )
                            .child("Use Recommended Defaults"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(12.0))
                    .children(card_els),
            )
    }

    fn nav_pill(
        &self,
        label: &str,
        active: bool,
        target: ShellRoute,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .px(px(16.0))
            .py(px(8.0))
            .rounded(px(999.0))
            .bg(rgb(if active { ACCENT_VIOLET } else { BG_PANEL }))
            .border_1()
            .border_color(rgb(if active { ACCENT_CYAN } else { 0x1e2638 }))
            .text_size(px(15.0))
            .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.router.navigate(target, Instant::now());
                    this.last_cue = Some(UiCue::FocusTick);
                    cx.notify();
                }),
            )
            .child(label.to_string())
    }

    fn render_greeter(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let pin_display = if self.pin_entry.is_empty() {
            "Enter 4-button PIN".to_string()
        } else {
            self.pin_entry.join(" · ")
        };
        let buttons = ["UP", "DOWN", "A", "B", "X", "Y"];

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .text_size(px(30.0))
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("Select Console Profile"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(16.0))
                    .child(profile_card(
                        "Local Profile",
                        "100% offline · /home/local",
                        true,
                    ))
                    .child(profile_card("Hydra Account", "Library & list sync", false))
                    .child(profile_card(
                        "Atrium ID",
                        "Decentralized Nostr + iroh",
                        false,
                    ))
                    .child(profile_card("Hybrid Profile", "Hydra + Atrium ID", false)),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(rgb(STATUS_OK))
                    .child("Policy enforced: Steam and Epic are never OS login providers."),
            )
            .child(
                div()
                    .p(px(20.0))
                    .rounded(px(16.0))
                    .bg(rgb(BG_PANEL))
                    .border_1()
                    .border_color(rgb(0x232d44))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .text_color(rgb(ACCENT_CYAN))
                            .child(format!("Controller PIN: {pin_display}")),
                    )
                    .child(div().flex().flex_row().gap(px(10.0)).children(
                        buttons.into_iter().map(|tok| {
                            div()
                                .px(px(16.0))
                                .py(px(10.0))
                                .rounded(px(10.0))
                                .bg(rgb(BG_GLASS))
                                .border_1()
                                .border_color(rgb(0x2c3752))
                                .text_color(rgb(TEXT_PRIMARY))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        if this.pin_entry.len() < 4 {
                                            this.pin_entry.push(tok);
                                            this.last_cue = Some(UiCue::FocusTick);
                                        }
                                        if this.pin_entry.len() == 4 {
                                            this.last_cue = Some(UiCue::ConfirmChime);
                                            this.pin_entry.clear();
                                            this.router.navigate(ShellRoute::Home, Instant::now());
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(tok.to_string())
                        }),
                    )),
            )
    }

    fn render_home(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tiles = [
            (
                "Atrium Store",
                "Games · Flathub · Essentials",
                ShellRoute::Store(StoreTab::Games),
            ),
            (
                "Moonfin Media",
                "Jellyfin · Watch Parties · IPTV",
                ShellRoute::Home,
            ),
            (
                "Desktop Mode",
                "One-shot Hyprland switch",
                ShellRoute::Settings(SettingsCategory::ExtensionsAndModes),
            ),
            (
                "Windows Mode",
                "4K DRM KVM / VFIO",
                ShellRoute::Settings(SettingsCategory::ExtensionsAndModes),
            ),
            (
                "Settings",
                "Upscaling · EACv2 · Audio",
                ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(28.0))
            .child(
                div()
                    .p(px(28.0))
                    .rounded(px(20.0))
                    .bg(rgb(BG_PANEL))
                    .border_1()
                    .border_color(rgb(ACCENT_CYAN))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(rgb(ACCENT_CYAN))
                            .child("ATRIUM LIQUID GLASS · 10-FOOT HOME"),
                    )
                    .child(
                        div()
                            .text_size(px(34.0))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Console-Grade Gaming & Living-Room Media"),
                    )
                    .child(
                        div()
                            .text_size(px(16.0))
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Reactive hero banner · 350 ms backdrop crossfade · Zero Electron overhead"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(14.0))
                    .children(tiles.into_iter().enumerate().map(|(idx, (title, sub, route))| {
                        let focused = self.focused_tile == idx;
                        div()
                            .flex_1()
                            .p(px(18.0))
                            .rounded(px(16.0))
                            .bg(rgb(if focused { BG_GLASS } else { BG_PANEL }))
                            .border_1()
                            .border_color(rgb(if focused { ACCENT_CYAN } else { 0x1e2638 }))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.focused_tile = idx;
                                    this.last_cue = Some(UiCue::ConfirmChime);
                                    this.router.navigate(route, Instant::now());
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(title.to_string()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(sub.to_string()),
                            )
                    })),
            )
    }

    fn render_store(&self, tab: StoreTab, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match tab {
            StoreTab::Games => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child("Unified Games Catalogue: Steam · Epic (Tauri/WebKitGTK checkout) · Hydra Neo v5.0.4 · SteamGridDB art"),
                ),
            StoreTab::Apps => div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .text_color(rgb(ACCENT_CYAN))
                        .child("TV & Controller Ready Shelf (Flathub API v2 · libflatpak --system)"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(12.0))
                        .children(self.tv_shelf.iter().map(|app| {
                            div()
                                .w(px(260.0))
                                .p(px(16.0))
                                .rounded(px(14.0))
                                .bg(rgb(BG_PANEL))
                                .border_1()
                                .border_color(rgb(if app.verified { ACCENT_CYAN } else { 0x232d44 }))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child(app.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(TEXT_SECONDARY))
                                        .child(app.summary.clone()),
                                )
                        })),
                ),
            StoreTab::Essentials => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child("Atrium Essentials (GitHub Releases Repo): atrium-desktop · Windows Mode KVM · ESP32 Bridge Flasher"),
                ),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(self.nav_pill(
                        "Games",
                        tab == StoreTab::Games,
                        ShellRoute::Store(StoreTab::Games),
                        cx,
                    ))
                    .child(self.nav_pill(
                        "Apps (Flathub)",
                        tab == StoreTab::Apps,
                        ShellRoute::Store(StoreTab::Apps),
                        cx,
                    ))
                    .child(self.nav_pill(
                        "Atrium Essentials",
                        tab == StoreTab::Essentials,
                        ShellRoute::Store(StoreTab::Essentials),
                        cx,
                    )),
            )
            .child(content)
    }

    fn render_settings(&self, cat: SettingsCategory, cx: &mut Context<Self>) -> impl IntoElement {
        let categories = [
            ("Display & Upscaling", SettingsCategory::DisplayAndUpscaling),
            ("Audio & Controllers", SettingsCategory::AudioAndControllers),
            ("Library & Sources", SettingsCategory::LibraryAndSources),
            ("EAC Linux v2", SettingsCategory::EacLinuxV2),
            ("Extensions & Modes", SettingsCategory::ExtensionsAndModes),
            ("Profiles & PIN", SettingsCategory::ProfilesAndPin),
        ];

        let right_text = match cat {
            SettingsCategory::DisplayAndUpscaling => match &self.gpu_info {
                Some(gpu) => format!(
                    "Detected GPU: {:?} ({}) · Upscaling: DLSS={} FSR4={} XeSS={} VRS={} · 30/40/60/90/120 Hz",
                    gpu.vendor,
                    gpu.recommended_driver_pkg,
                    gpu.supports_dlss,
                    gpu.supports_fsr4,
                    gpu.supports_xess,
                    gpu.supports_vrs_2x2
                ),
                None => "Auto Upscaling (DLSS / FSR 4 / XeSS / ANR slot) · Anti-Cheat Safe Mode · 30/40/60/90/120 Hz · VRR · HDR10".to_string(),
            },
            SettingsCategory::AudioAndControllers => {
                "PipeWire Output · Wake-on-Controller · BlueZ WakeAllowed · InputPlumber Routing · TV Control".to_string()
            }
            SettingsCategory::LibraryAndSources => {
                "Hydra Neo v5.0.4 native library/source preferences · Shared /var/lib/atrium/games (setgid gamers)".to_string()
            }
            SettingsCategory::EacLinuxV2 => match &self.eac_diag {
                Some(d) => format!(
                    "EACv2 Status: {:?} (ready={}, fails={}, warnings={}, tpm2={}, iommu={})",
                    eac_wizard::evaluate_eac_wizard(d, None),
                    d.ready,
                    d.failed_count,
                    d.warning_count,
                    d.tpm2_present,
                    d.iommu_active
                ),
                None => "Guided eac-status pre-check · 3-step BIOS checklist · Reboot to BIOS · One-click eac-setup · BootNext auto-switch".to_string(),
            },
            SettingsCategory::ExtensionsAndModes => {
                "Storefronts (ON) · Media Hub (ON) · Couch AI (ON) · HolyArrs (OFF) · Desktop Mode (OFF) · Windows Mode (OFF)".to_string()
            }
            SettingsCategory::ProfilesAndPin => {
                "1:1 Linux User Isolation · 4-button Controller PIN (Argon2id PAM) · Decentralized Atrium ID QR backup".to_string()
            }
        };

        let mut cat_pills = Vec::with_capacity(categories.len());
        for (label, c) in categories {
            cat_pills.push(self.nav_pill(label, c == cat, ShellRoute::Settings(c), cx));
        }

        div()
            .flex()
            .flex_row()
            .gap(px(20.0))
            .child(
                div()
                    .w(px(280.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(cat_pills),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(24.0))
                    .rounded(px(16.0))
                    .bg(rgb(BG_PANEL))
                    .border_1()
                    .border_color(rgb(0x232d44))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("{cat:?}")),
                    )
                    .child(
                        div()
                            .text_size(px(16.0))
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(right_text.to_string()),
                    ),
            )
    }

    fn render_overlay(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(20.0))
            .child(
                div().flex().flex_row().justify_end().child(
                    div()
                        .w(px(360.0))
                        .p(px(22.0))
                        .rounded(px(20.0))
                        .bg(rgb(BG_GLASS))
                        .border_1()
                        .border_color(rgb(ACCENT_CYAN))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .text_color(rgb(ACCENT_CYAN))
                                .child("Liquid Glass Quick Sidebar (Layer 3)"),
                        )
                        .child(
                            div()
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Performance & Upscaling"),
                        )
                        .child(
                            div()
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Audio & Display"),
                        )
                        .child(
                            div()
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Controllers / TV Control"),
                        )
                        .child(
                            div()
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Party Voice (iroh 1.0 P2P)"),
                        )
                        .child(div().text_color(rgb(STATUS_WARN)).child("Power & Sleep")),
                ),
            )
            .child(
                div().flex().flex_row().justify_center().child(
                    div()
                        .px(px(24.0))
                        .py(px(12.0))
                        .rounded(px(999.0))
                        .bg(rgb(BG_GLASS))
                        .border_1()
                        .border_color(rgb(ACCENT_VIOLET))
                        .text_color(rgb(TEXT_PRIMARY))
                        .text_size(px(14.0))
                        .child(
                            "Home  ·  App Switcher  ·  Hold-to-Talk Hermes  ·  Screenshot / Record",
                        ),
                ),
            )
    }
}

fn profile_card(title: &str, subtitle: &str, active: bool) -> impl IntoElement {
    div()
        .flex_1()
        .p(px(18.0))
        .rounded(px(16.0))
        .bg(rgb(BG_PANEL))
        .border_1()
        .border_color(rgb(if active { ACCENT_CYAN } else { 0x232d44 }))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(18.0))
                .text_color(rgb(TEXT_PRIMARY))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(rgb(TEXT_SECONDARY))
                .child(subtitle.to_string()),
        )
}

impl Render for AtriumShellView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let route = self.router.current();
        let body = match route {
            ShellRoute::Greeter => self.render_greeter(cx).into_any_element(),
            ShellRoute::Onboarding => self.render_onboarding(cx).into_any_element(),
            ShellRoute::Home => self.render_home(cx).into_any_element(),
            ShellRoute::Store(tab) => self.render_store(tab, cx).into_any_element(),
            ShellRoute::Settings(cat) => self.render_settings(cat, cx).into_any_element(),
            ShellRoute::Overlay => self.render_overlay().into_any_element(),
        };

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .bg(rgb(BG_OBSIDIAN))
            .p(px(36.0))
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(24.0))
                            .text_color(rgb(ACCENT_CYAN))
                            .child("ATRIUM TVOS"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(10.0))
                            .child(self.nav_pill(
                                "Home",
                                route == ShellRoute::Home,
                                ShellRoute::Home,
                                cx,
                            ))
                            .child(self.nav_pill(
                                "Store",
                                matches!(route, ShellRoute::Store(_)),
                                ShellRoute::Store(StoreTab::Games),
                                cx,
                            ))
                            .child(self.nav_pill(
                                "Settings",
                                matches!(route, ShellRoute::Settings(_)),
                                ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
                                cx,
                            ))
                            .child(self.nav_pill(
                                "Overlay",
                                route == ShellRoute::Overlay,
                                ShellRoute::Overlay,
                                cx,
                            ))
                            .child(self.nav_pill(
                                "Greeter",
                                route == ShellRoute::Greeter,
                                ShellRoute::Greeter,
                                cx,
                            )),
                    ),
            )
            .child(body)
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let initial = parse_route(&cli);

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

    let app = gpui_platform::application();
    let reduced = cli.reduced_motion;
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let view = AtriumShellView::new(initial, reduced, cx);
                    view.focus_handle.focus(window, cx);
                    view
                })
            },
        );
    });
    Ok(())
}
