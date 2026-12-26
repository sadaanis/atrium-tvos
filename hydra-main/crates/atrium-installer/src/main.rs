//! Controller-navigable `gpui-ce` live ISO installer for Atrium TVOS (Screens 11–13).
//!
//! Matched to References `14fe915d` (Step 1), `6e354ebc` (Step 2), and `834727dc` (Step 3).
//! Executes real sub-1-minute offline `unsquashfs` bare-metal installation when running
//! inside the booted Atrium TVOS live ISO (`is_live_iso_environment()`). On non-live hosts,
//! runs safely in preview/dry-run mode with zero disk writes.

mod assets;
mod provision;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use atrium_shell::input::{
    self, ActiveInputDevice, GamepadAction, GamepadInputEvent, InputState, UiAction,
};
use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, FontFeatures, FontWeight, ImageSource,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, ObjectFit,
    ParentElement, Pixels, Point, Render, SharedString, Styled, StyledImage, Window, WindowBounds,
    WindowOptions, div, img, linear_color_stop, linear_gradient, px, relative, rgb, rgba, size,
    svg,
};
use provision::{FormFactor, HardwareProbe, InstallEvent, InstallMode, PartitionPlan};

const FONT_FAMILY: &str = "Inter";
const BG_BASE: u32 = 0x0b0e13;
const TEXT_PRIMARY: u32 = 0xf4f6f9;
const SURFACE_CARD: u32 = 0x191f28ad;
const SURFACE_CHROME: u32 = 0x10141ac2;
const SURFACE_ELEVATED: u32 = 0xffffff21;
const BORDER_CARD: u32 = 0xffffff1f;
const BORDER_SHEEN: u32 = 0xffffff2e;
const TEXT_SECONDARY: u32 = 0xf4f6f9a3;
const TEXT_MUTED: u32 = 0xf4f6f970;
const SLIDER_TRACK: u32 = 0xffffff29;
const SLIDER_FILL: u32 = 0xffffffd9;
const BAR_LIGHT: u32 = 0xf4f6f9b8;
const BAR_DARK: u32 = 0xffffff1a;

fn tabular_nums() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

fn read_clock() -> String {
    std::process::Command::new("date")
        .arg("+%-H:%M")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "--:--".to_string())
}

#[derive(Debug, Parser)]
#[command(
    name = "atrium-installer",
    version,
    about = "Atrium TVOS Sub-Minute Live ISO Installer"
)]
struct Cli {
    /// Print the hardware probe and provisioning plan JSON without opening a window.
    #[arg(long)]
    dry_run: bool,

    /// Automatically execute fast offline install (ONLY runs inside booted live ISO).
    #[arg(long)]
    auto_install: bool,

    /// Target disk path override (defaults to largest detected non-removable drive).
    #[arg(long)]
    disk: Option<String>,

    /// Initial wizard step (`1`, `2`, or `3`).
    #[arg(long, default_value_t = 1)]
    step: u8,

    /// Open technical plan modal or provisioning log drawer immediately.
    #[arg(long)]
    show_log: bool,

    /// Initial prompt glyph device override (`kb`, `ps`, `xbox`, `nintendo`).
    #[arg(long)]
    input_device: Option<String>,

    /// Window width override (default 1280).
    #[arg(long, default_value_t = 1280.0)]
    width: f32,

    /// Window height override (default 720).
    #[arg(long, default_value_t = 720.0)]
    height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Probe,
    Disk,
    Provision,
}

struct InstallerView {
    step: Step,
    mode: InstallMode,
    probe: HardwareProbe,
    plan: PartitionPlan,
    disk_model: String,
    commands: Vec<String>,
    live_logs: Vec<String>,
    show_plan_modal: bool,
    show_log_drawer: bool,
    live_mode: bool,
    install_started: bool,
    install_done: bool,
    install_failed: Option<String>,
    milestone: usize,
    progress_pct: u32,
    elapsed_secs: u64,
    status_subtitle: String,
    clock_label: String,
    input: InputState,
    last_mouse_pos: Option<Point<Pixels>>,
    last_mouse_move: Instant,
    rx: Option<Receiver<InstallEvent>>,
    gamepad_rx: Receiver<GamepadInputEvent>,
    focus_handle: FocusHandle,
}

impl InstallerView {
    fn new(
        disk_override: Option<&str>,
        initial_step: u8,
        show_log: bool,
        auto_install: bool,
        initial_device: ActiveInputDevice,
        cx: &mut Context<Self>,
    ) -> Self {
        let probe = provision::probe_host_hardware();
        let (target_disk, disk_gib, disk_model) = if let Some(d) = disk_override {
            let found = probe.target_disks.iter().find(|x| x.path == d);
            (
                d.to_string(),
                found.map_or(512, |x| x.size_gib),
                found.map_or_else(|| "Storage Drive".to_string(), |x| x.model.clone()),
            )
        } else if let Some(first) = probe.target_disks.first() {
            (first.path.clone(), first.size_gib, first.model.clone())
        } else {
            ("/dev/nvme0n1".to_string(), 512, "NVMe SSD".to_string())
        };

        let plan = provision::build_partition_plan(&target_disk, disk_gib, &probe.gpu);
        let commands = provision::render_provisioning_commands(&plan, &probe.cachyos_repo_tier);
        let live_mode = provision::is_live_iso_environment();
        let step = if auto_install && live_mode {
            Step::Provision
        } else {
            match initial_step {
                2 => Step::Disk,
                3 => Step::Provision,
                _ => Step::Probe,
            }
        };

        let mut view = Self {
            step,
            mode: InstallMode::EraseDisk,
            probe,
            plan,
            disk_model,
            commands: commands.clone(),
            live_logs: if live_mode {
                vec!["Ready to extract pre-built Atrium TVOS system image.".into()]
            } else {
                commands
            },
            show_plan_modal: show_log && step == Step::Disk,
            show_log_drawer: show_log || (auto_install && live_mode),
            live_mode,
            install_started: false,
            install_done: false,
            install_failed: None,
            milestone: if live_mode { 0 } else { 2 },
            progress_pct: if live_mode { 0 } else { 68 },
            elapsed_secs: 0,
            status_subtitle: if live_mode {
                "Extracting pre-built Atrium TVOS system image offline…".to_string()
            } else {
                "Dry-run preview — no host disks are modified.".to_string()
            },
            clock_label: read_clock(),
            input: InputState::new(initial_device),
            last_mouse_pos: None,
            last_mouse_move: Instant::now(),
            rx: None,
            gamepad_rx: {
                let (gp_tx, gp_rx) = mpsc::channel::<GamepadInputEvent>();
                input::spawn_gamepad_listener(gp_tx);
                gp_rx
            },
            focus_handle: cx.focus_handle(),
        };

        // Poll gamepad input and 1.5s cursor idle auto-hide off the render path.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let cont = this.update(cx, |view, cx| {
                    let mut changed = false;
                    while let Ok(gp_ev) = view.gamepad_rx.try_recv() {
                        view.input.set_device(gp_ev.device);
                        cx.hide_cursor_until_mouse_moves();
                        if gp_ev
                            .action
                            .resolves_confirm(gp_ev.device, view.input.nintendo_swap_confirm)
                        {
                            if !view.show_plan_modal {
                                view.advance(cx);
                            }
                        } else if gp_ev
                            .action
                            .resolves_back(gp_ev.device, view.input.nintendo_swap_confirm)
                        {
                            view.back();
                        } else {
                            match gp_ev.action {
                                GamepadAction::Search => match view.step {
                                    Step::Disk => view.show_plan_modal = !view.show_plan_modal,
                                    Step::Provision => view.show_log_drawer = !view.show_log_drawer,
                                    Step::Probe => {}
                                },
                                GamepadAction::Up | GamepadAction::Down
                                    if view.step == Step::Disk =>
                                {
                                    view.mode = match view.mode {
                                        InstallMode::EraseDisk => InstallMode::AdvancedPartitioning,
                                        InstallMode::AdvancedPartitioning => InstallMode::EraseDisk,
                                    };
                                }
                                _ => {}
                            }
                        }
                        changed = true;
                    }
                    if view.last_mouse_move.elapsed() >= Duration::from_millis(1500)
                        && cx.is_cursor_visible()
                    {
                        cx.hide_cursor_until_mouse_moves();
                    }
                    if changed {
                        cx.notify();
                    }
                });
                if cont.is_err() {
                    break;
                }
            }
        })
        .detach();

        if auto_install && live_mode {
            view.start_install(cx);
        }
        view
    }

    fn start_install(&mut self, cx: &mut Context<Self>) {
        if self.install_started || !self.live_mode {
            return;
        }
        self.install_started = true;
        self.install_done = false;
        self.install_failed = None;
        self.live_logs.clear();
        self.show_log_drawer = true;
        let (tx, rx) = mpsc::channel::<InstallEvent>();
        self.rx = Some(rx);
        let plan = self.plan.clone();
        std::thread::spawn(move || {
            provision::execute_fast_install(&plan, tx);
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let cont = this.update(cx, |view, cx| {
                    let mut changed = false;
                    let mut finished = false;
                    if let Some(rx) = &view.rx {
                        while let Ok(ev) = rx.try_recv() {
                            changed = true;
                            match ev {
                                InstallEvent::Log(line) => {
                                    view.live_logs.push(line);
                                    if view.live_logs.len() > 200 {
                                        let drain = view.live_logs.len() - 200;
                                        view.live_logs.drain(0..drain);
                                    }
                                }
                                InstallEvent::Progress {
                                    pct,
                                    milestone,
                                    subtitle,
                                    elapsed_secs,
                                } => {
                                    view.progress_pct = pct;
                                    view.milestone = milestone;
                                    view.status_subtitle = subtitle;
                                    view.elapsed_secs = elapsed_secs;
                                }
                                InstallEvent::Done { elapsed_secs } => {
                                    view.progress_pct = 100;
                                    view.milestone = 4;
                                    view.elapsed_secs = elapsed_secs;
                                    view.install_done = true;
                                    view.status_subtitle =
                                        format!("Installed Atrium TVOS in {elapsed_secs}s.");
                                    finished = true;
                                }
                                InstallEvent::Failed(err) => {
                                    view.install_failed = Some(err.clone());
                                    view.status_subtitle = err;
                                    finished = true;
                                }
                            }
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                    !finished
                });
                if !matches!(cont, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn advance(&mut self, cx: &mut Context<Self>) {
        self.show_plan_modal = false;
        match self.step {
            Step::Probe => self.step = Step::Disk,
            Step::Disk => {
                self.step = Step::Provision;
                if self.live_mode {
                    self.start_install(cx);
                }
            }
            Step::Provision => {
                if self.install_done {
                    let _ = std::process::Command::new("systemctl")
                        .arg("reboot")
                        .spawn();
                }
            }
        }
    }

    fn back(&mut self) {
        if self.install_started && !self.install_done && self.install_failed.is_none() {
            return;
        }
        if self.show_plan_modal {
            self.show_plan_modal = false;
            return;
        }
        self.step = match self.step {
            Step::Probe => Step::Probe,
            Step::Disk => Step::Probe,
            Step::Provision => Step::Disk,
        };
    }

    fn launch_shell_preview() {
        let bin = if std::path::Path::new("/usr/bin/atrium-shell").exists() {
            "/usr/bin/atrium-shell"
        } else {
            "atrium-shell"
        };
        let _ = std::process::Command::new(bin).spawn();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.input.set_device(ActiveInputDevice::KeyboardMouse);
        cx.hide_cursor_until_mouse_moves();
        if ev.keystroke.modifiers.control && ev.keystroke.key.as_str() == "k" {
            match self.step {
                Step::Disk => self.show_plan_modal = !self.show_plan_modal,
                Step::Provision => self.show_log_drawer = !self.show_log_drawer,
                Step::Probe => {}
            }
            cx.notify();
            return;
        }
        match ev.keystroke.key.as_str() {
            "t" => Self::launch_shell_preview(),
            "y" => {
                match self.step {
                    Step::Disk => self.show_plan_modal = !self.show_plan_modal,
                    Step::Provision => self.show_log_drawer = !self.show_log_drawer,
                    Step::Probe => {}
                }
                cx.notify();
            }
            "enter" | "right" | "space" => {
                if !self.show_plan_modal {
                    self.advance(cx);
                }
                cx.notify();
            }
            "escape" | "left" | "backspace" => {
                self.back();
                cx.notify();
            }
            "up" | "down" if self.step == Step::Disk => {
                self.mode = match self.mode {
                    InstallMode::EraseDisk => InstallMode::AdvancedPartitioning,
                    InstallMode::AdvancedPartitioning => InstallMode::EraseDisk,
                };
                cx.notify();
            }
            _ => {}
        }
    }

    fn mono_icon(name: &str, size_px: f32, active: bool) -> impl IntoElement {
        svg()
            .path(SharedString::from(format!("icons/{name}.svg")))
            .size(px(size_px))
            .flex_none()
            .text_color(if active {
                rgb(TEXT_PRIMARY)
            } else {
                rgba(TEXT_SECONDARY)
            })
    }

    fn prompt_badge(action: UiAction, label: &str, input: &InputState) -> impl IntoElement {
        let spec = input.glyph_for(action);
        let min_w = if spec.is_wide || spec.is_keycap {
            30.0
        } else {
            24.0
        };
        let radius = if spec.is_keycap { 6.0 } else { 999.0 };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .min_w(px(min_w))
                    .h(px(24.0))
                    .px(px(if spec.is_wide || spec.is_keycap {
                        8.0
                    } else {
                        0.0
                    }))
                    .rounded(px(radius))
                    .border_1()
                    .border_color(rgba(BORDER_SHEEN))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(spec.glyph),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(TEXT_SECONDARY))
                    .child(label.to_string()),
            )
    }

    fn status_tile(label: &str, value: &str, ok: bool) -> impl IntoElement {
        div()
            .flex_1()
            .min_w_0()
            .p(px(22.0))
            .rounded(px(14.0))
            .bg(rgba(SURFACE_CARD))
            .border_1()
            .border_color(rgba(BORDER_CARD))
            .backdrop_blur(px(18.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .letter_spacing(px(0.9))
                            .text_color(rgba(TEXT_MUTED))
                            .child(label.to_string()),
                    )
                    .child(Self::mono_icon(
                        if ok { "check-circle" } else { "alert" },
                        19.0,
                        ok,
                    )),
            )
            .child(
                div()
                    .text_size(px(19.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(value.to_string()),
            )
    }

    fn step_indicator(
        idx: usize,
        label: &'static str,
        active: bool,
        done: bool,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .size(px(26.0))
                    .rounded(px(999.0))
                    .bg(if active {
                        rgb(TEXT_PRIMARY)
                    } else if done {
                        rgba(BAR_LIGHT)
                    } else {
                        rgba(BAR_DARK)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if active || done {
                        rgb(BG_BASE)
                    } else {
                        rgba(TEXT_SECONDARY)
                    })
                    .child(if done {
                        svg()
                            .path(SharedString::from("icons/check.svg"))
                            .size(px(13.0))
                            .text_color(rgb(BG_BASE))
                            .into_any_element()
                    } else {
                        idx.to_string().into_any_element()
                    }),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active {
                        rgb(TEXT_PRIMARY)
                    } else {
                        rgba(TEXT_MUTED)
                    })
                    .child(label),
            )
    }

    fn render_probe_step(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(36.0))
                            .font_weight(FontWeight::BOLD)
                            .letter_spacing(px(-0.6))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Hardware & Firmware Check"),
                    )
                    .child(
                        div()
                            .text_size(px(15.0))
                            .text_color(rgba(TEXT_SECONDARY))
                            .child("Verifying UEFI, security, and graphics compatibility before installation."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(16.0))
                    .child(Self::status_tile(
                        "BOOT MODE",
                        if self.probe.uefi {
                            "UEFI 64-bit"
                        } else {
                            "Legacy BIOS"
                        },
                        self.probe.uefi,
                    ))
                    .child(Self::status_tile(
                        "SECURITY CHIP",
                        if self.probe.tpm2 {
                            "TPM 2.0 Ready"
                        } else {
                            "Not Detected"
                        },
                        self.probe.tpm2,
                    ))
                    .child(Self::status_tile(
                        "VIRTUALIZATION",
                        if self.probe.iommu {
                            "IOMMU Enabled"
                        } else {
                            "Disabled"
                        },
                        self.probe.iommu,
                    ))
                    .child(Self::status_tile(
                        "NETWORK",
                        if self.probe.network_connected {
                            "Connected"
                        } else {
                            "Offline (OK)"
                        },
                        self.probe.network_connected,
                    )),
            )
            .child(
                div()
                    .p(px(24.0))
                    .rounded(px(20.0))
                    .bg(rgba(SURFACE_CARD))
                    .border_1()
                    .border_color(rgba(BORDER_CARD))
                    .backdrop_blur(px(18.0))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(18.0))
                            .child(Self::mono_icon("cpu", 30.0, true))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Detected Hardware Profile"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child(format!(
                                                "{:?} Graphics ({}:{})  •  {}  •  {}  •  CachyOS {}",
                                                self.probe.gpu.vendor,
                                                self.probe.gpu.vendor_id,
                                                self.probe.gpu.device_id,
                                                self.probe.gpu.recommended_driver_pkg,
                                                match self.probe.form_factor {
                                                    FormFactor::Handheld => "Handheld Form Factor",
                                                    FormFactor::DesktopOrHtpc => "Console / HTPC",
                                                },
                                                self.probe.cachyos_repo_tier
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(rgba(BORDER_SHEEN))
                            .bg(rgba(BAR_DARK))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .letter_spacing(px(0.8))
                            .text_color(rgba(TEXT_SECONDARY))
                            .child("AUTO-DETECTED"),
                    ),
            )
    }

    fn render_disk_step(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let erase_selected = self.mode == InstallMode::EraseDisk;
        let root_gb = self
            .plan
            .target_disk_gib
            .saturating_sub(u64::from(self.plan.efi_size_gib));
        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(36.0))
                            .font_weight(FontWeight::BOLD)
                            .letter_spacing(px(-0.6))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Choose Storage & Layout"),
                    )
                    .child(
                        div()
                            .text_size(px(15.0))
                            .text_color(rgba(TEXT_SECONDARY))
                            .child("Automatic Btrfs snapshot layout with systemd-boot."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(px(26.0))
                            .rounded(px(20.0))
                            .bg(rgba(SURFACE_CARD))
                            .border_2()
                            .border_color(if erase_selected {
                                rgb(TEXT_PRIMARY)
                            } else {
                                rgba(BORDER_CARD)
                            })
                            .backdrop_blur(px(18.0))
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.mode = InstallMode::EraseDisk;
                                    cx.notify();
                                }),
                            )
                            .child(Self::mono_icon("nvme", 32.0, erase_selected))
                            .child(
                                div()
                                    .text_size(px(19.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Erase Disk & Install Atrium TVOS"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_features(tabular_nums())
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child(format!(
                                        "Recommended automatic layout on {} ({} GB • {})",
                                        self.plan.target_disk,
                                        self.plan.target_disk_gib,
                                        self.disk_model
                                    )),
                            )
                            .child(
                                div()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(999.0))
                                    .border_1()
                                    .border_color(rgba(BORDER_SHEEN))
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .letter_spacing(px(0.8))
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child("RECOMMENDED"),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(px(26.0))
                            .rounded(px(20.0))
                            .bg(rgba(SURFACE_CARD))
                            .border_2()
                            .border_color(if !erase_selected {
                                rgb(TEXT_PRIMARY)
                            } else {
                                rgba(BORDER_CARD)
                            })
                            .backdrop_blur(px(18.0))
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.mode = InstallMode::AdvancedPartitioning;
                                    cx.notify();
                                }),
                            )
                            .child(Self::mono_icon("pie-chart", 30.0, !erase_selected))
                            .child(
                                div()
                                    .text_size(px(19.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Advanced Partitioning"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child("Keep existing OS, customize mount points, or configure disk encryption."),
                            ),
                    ),
            )
            // PLANNED DISK LAYOUT header + View Technical Plan pill + 2-line segmented bar
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .letter_spacing(px(0.9))
                                    .text_color(rgba(TEXT_MUTED))
                                    .child("PLANNED DISK LAYOUT"),
                            )
                            .child(
                                div()
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(999.0))
                                    .bg(rgba(SURFACE_ELEVATED))
                                    .border_1()
                                    .border_color(rgba(BORDER_CARD))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.show_plan_modal = !this.show_plan_modal;
                                            cx.notify();
                                        }),
                                    )
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("View Technical Plan"),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(62.0))
                            .rounded(px(12.0))
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgba(BORDER_CARD))
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .w(px(180.0))
                                    .h_full()
                                    .bg(rgba(BAR_LIGHT))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_features(tabular_nums())
                                            .text_color(rgb(BG_BASE))
                                            .child(format!(
                                                "EFI Boot  •  {} GB",
                                                self.plan.efi_size_gib
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgba(0x0b0e13b8))
                                            .child("(FAT32  •  /boot)"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h_full()
                                    .bg(rgba(BAR_DARK))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_features(tabular_nums())
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(format!(
                                                "Atrium OS  •  Btrfs with Snapshots  •  {root_gb} GB"
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgba(TEXT_MUTED))
                                            .child(self.plan.subvolumes.join("    ")),
                                    ),
                            ),
                    ),
            )
    }

    fn render_provision_step(&self) -> impl IntoElement {
        let milestones = [
            "Formatting Btrfs subvolumes & mounting",
            "Extracting pre-built Atrium TVOS image",
            "Configuring systemd-boot & initramfs",
            "Creating initial Btrfs recovery snapshot",
        ];
        let progress_frac = self.progress_pct as f32 / 100.0;
        let eta_text = if self.install_done {
            format!("Completed in {}s", self.elapsed_secs)
        } else if self.install_failed.is_some() {
            "Installation paused".to_string()
        } else if self.live_mode {
            format!("Elapsed {}s  •  Offline install", self.elapsed_secs)
        } else {
            "Dry-run preview (sub-60s live)".to_string()
        };

        div()
            .w_full()
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            .gap(px(36.0))
            // Open-canvas left progress column (Ref `834727dc`)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(22.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(36.0))
                                    .font_weight(FontWeight::BOLD)
                                    .letter_spacing(px(-0.6))
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(if self.install_done {
                                        "Installation Complete"
                                    } else {
                                        "Installing Atrium TVOS"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child(self.status_subtitle.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_end()
                                    .child(
                                        div()
                                            .text_size(px(28.0))
                                            .font_weight(FontWeight::BOLD)
                                            .font_features(tabular_nums())
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(format!("{}%", self.progress_pct)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_features(tabular_nums())
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child(eta_text),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded(px(999.0))
                                    .bg(rgba(SLIDER_TRACK))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(progress_frac))
                                            .rounded(px(999.0))
                                            .bg(rgba(SLIDER_FILL)),
                                    ),
                            ),
                    )
                    .child(div().flex().flex_col().gap(px(14.0)).children(
                        milestones.into_iter().enumerate().map(|(i, label)| {
                            let done = i < self.milestone;
                            let active = i == self.milestone && !self.install_done;
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(14.0))
                                .child(if done {
                                    div()
                                        .size(px(20.0))
                                        .rounded(px(999.0))
                                        .bg(rgb(TEXT_PRIMARY))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path(SharedString::from("icons/check.svg"))
                                                .size(px(12.0))
                                                .text_color(rgb(BG_BASE)),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .size(px(20.0))
                                        .rounded(px(999.0))
                                        .border_2()
                                        .border_color(if active {
                                            rgb(TEXT_PRIMARY)
                                        } else {
                                            rgba(BORDER_CARD)
                                        })
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(if active || done {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if done || active {
                                            rgb(TEXT_PRIMARY)
                                        } else {
                                            rgba(TEXT_MUTED)
                                        })
                                        .child(label),
                                )
                        }),
                    )),
            )
            // Detached right PROVISIONING LOG card
            .child(if self.show_log_drawer {
                let start = self.live_logs.len().saturating_sub(12);
                div()
                    .w(px(500.0))
                    .min_h(px(340.0))
                    .p(px(26.0))
                    .rounded(px(20.0))
                    .bg(rgba(SURFACE_CARD))
                    .border_1()
                    .border_color(rgba(BORDER_CARD))
                    .backdrop_blur(px(18.0))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .letter_spacing(px(0.9))
                            .text_color(rgba(TEXT_MUTED))
                            .child("PROVISIONING LOG"),
                    )
                    .children(self.live_logs[start..].iter().enumerate().map(|(i, cmd)| {
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .w(px(24.0))
                                    .flex_none()
                                    .font_features(tabular_nums())
                                    .text_size(px(12.0))
                                    .text_color(rgba(TEXT_MUTED))
                                    .child(format!("{:02}", start + i + 1)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child(cmd.clone()),
                            )
                    }))
                    .into_any_element()
            } else {
                div().into_any_element()
            })
    }
}

impl Render for InstallerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.step {
            Step::Probe => self.render_probe_step().into_any_element(),
            Step::Disk => self.render_disk_step(cx).into_any_element(),
            Step::Provision => self.render_provision_step().into_any_element(),
        };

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
                MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    v.last_mouse_move = Instant::now();
                    if v.input.set_device(ActiveInputDevice::KeyboardMouse) {
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(Self::handle_key_down))
            .font_family(FONT_FAMILY)
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG_BASE))
            .child(match assets::cached_image("backdrops/hero-glass.webp") {
                Some(image) => img(ImageSource::Image(image))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .opacity(0.14)
                    .into_any_element(),
                None => div().absolute().inset_0().into_any_element(),
            })
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x0b0e13dc), 0.0),
                linear_color_stop(rgba(0x0b0e13f8), 1.0),
            )))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    // Header
                    .child(
                        div()
                            .w_full()
                            .px(px(48.0))
                            .pt(px(32.0))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(match assets::cached_image("branding/atrium-mark.svg") {
                                        Some(image) => img(ImageSource::Image(image))
                                            .size(px(26.0))
                                            .flex_none()
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element(),
                                        None => div().size(px(26.0)).into_any_element(),
                                    })
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .font_weight(FontWeight::BOLD)
                                            .letter_spacing(px(1.2))
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("ATRIUM TVOS INSTALLER"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(18.0))
                                    .child(Self::step_indicator(
                                        1,
                                        "System Check",
                                        self.step == Step::Probe,
                                        self.step != Step::Probe,
                                    ))
                                    .child(div().w(px(20.0)).h(px(1.0)).bg(rgba(BORDER_CARD)))
                                    .child(Self::step_indicator(
                                        2,
                                        "Storage & Layout",
                                        self.step == Step::Disk,
                                        self.step == Step::Provision,
                                    ))
                                    .child(div().w(px(20.0)).h(px(1.0)).bg(rgba(BORDER_CARD)))
                                    .child(Self::step_indicator(
                                        3,
                                        "Install",
                                        self.step == Step::Provision,
                                        self.install_done,
                                    )),
                            ),
                    )
                    // Main content
                    .child(
                        div()
                            .w_full()
                            .flex_1()
                            .px(px(48.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(body),
                    )
                    // Slim bottom bar
                    .child(
                        div()
                            .w_full()
                            .h(px(58.0))
                            .px(px(48.0))
                            .bg(rgba(SURFACE_CHROME))
                            .border_t_1()
                            .border_color(rgba(BORDER_CARD))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(if self.step == Step::Provision {
                                div().w(px(120.0)).into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .px(px(16.0))
                                            .py(px(7.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(SURFACE_ELEVATED))
                                            .border_1()
                                            .border_color(rgba(BORDER_CARD))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.back();
                                                    cx.notify();
                                                }),
                                            )
                                            .child(Self::prompt_badge(
                                                UiAction::Back,
                                                "Back",
                                                &self.input,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .px(px(14.0))
                                            .py(px(7.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(BAR_DARK))
                                            .border_1()
                                            .border_color(rgba(BORDER_CARD))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|_, _, _, _| {
                                                    Self::launch_shell_preview();
                                                }),
                                            )
                                            .text_size(px(12.0))
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child("Try Atrium Live (T)"),
                                    )
                                    .into_any_element()
                            })
                            .child(div().flex().flex_row().items_center().gap(px(20.0)).child(
                                match self.step {
                                    Step::Probe => Self::prompt_badge(
                                        UiAction::Confirm,
                                        "Continue",
                                        &self.input,
                                    ),
                                    Step::Disk => Self::prompt_badge(
                                        UiAction::Search,
                                        "Inspect Commands",
                                        &self.input,
                                    ),
                                    Step::Provision => Self::prompt_badge(
                                        UiAction::Search,
                                        if self.show_log_drawer {
                                            "Hide Technical Log"
                                        } else {
                                            "Show Technical Log"
                                        },
                                        &self.input,
                                    ),
                                },
                            ))
                            .child(match self.step {
                                Step::Provision if self.install_done => div()
                                    .p(px(3.0))
                                    .rounded(px(999.0))
                                    .border_2()
                                    .border_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.advance(cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .px(px(24.0))
                                            .py(px(8.0))
                                            .rounded(px(999.0))
                                            .bg(rgb(TEXT_PRIMARY))
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(BG_BASE))
                                            .child("Reboot Now"),
                                    )
                                    .into_any_element(),
                                Step::Provision => div()
                                    .w(px(120.0))
                                    .flex()
                                    .justify_end()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(tabular_nums())
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(self.clock_label.clone())
                                    .into_any_element(),
                                _ => div()
                                    .p(px(3.0))
                                    .rounded(px(999.0))
                                    .border_2()
                                    .border_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.advance(cx);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .px(px(24.0))
                                            .py(px(8.0))
                                            .rounded(px(999.0))
                                            .bg(rgb(TEXT_PRIMARY))
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(BG_BASE))
                                            .child(if self.step == Step::Disk && self.live_mode {
                                                "Install Now"
                                            } else {
                                                "Continue"
                                            }),
                                    )
                                    .into_any_element(),
                            }),
                    ),
            );

        if self.show_plan_modal {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x0b0e13eb))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w(px(820.0))
                            .p(px(28.0))
                            .rounded(px(20.0))
                            .bg(rgba(SURFACE_CARD))
                            .border_1()
                            .border_color(rgba(BORDER_SHEEN))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .pb(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Technical Provisioning Plan (Offline Fast Install)"),
                                    )
                                    .child(
                                        div()
                                            .px(px(14.0))
                                            .py(px(6.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(SURFACE_ELEVATED))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.show_plan_modal = false;
                                                    cx.notify();
                                                }),
                                            )
                                            .text_size(px(13.0))
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Close"),
                                    ),
                            )
                            .children(self.commands.iter().enumerate().map(|(i, cmd)| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .w(px(24.0))
                                            .flex_none()
                                            .font_features(tabular_nums())
                                            .text_size(px(11.0))
                                            .text_color(rgba(TEXT_MUTED))
                                            .child(format!("{:02}", i + 1)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child(cmd.clone()),
                                    )
                            })),
                    ),
            );
        }

        root
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if cli.dry_run {
        let probe = provision::probe_host_hardware();
        let disk = cli.disk.as_deref().unwrap_or_else(|| {
            probe
                .target_disks
                .first()
                .map_or("/dev/nvme0n1", |d| d.path.as_str())
        });
        let disk_gib = probe
            .target_disks
            .iter()
            .find(|d| d.path == disk)
            .map_or(512, |d| d.size_gib);
        let plan = provision::build_partition_plan(disk, disk_gib, &probe.gpu);
        let commands = provision::render_provisioning_commands(&plan, &probe.cachyos_repo_tier);
        let summary = serde_json::json!({
            "live_iso": provision::is_live_iso_environment(),
            "probe": probe,
            "plan": plan,
            "commands": commands,
        });
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(());
    }

    if cli.auto_install && !provision::is_live_iso_environment() {
        anyhow::bail!(
            "--auto-install is strictly disabled outside the booted Atrium TVOS live ISO"
        );
    }

    let app = gpui_platform::application().with_assets(assets::InstallerAssets);
    let disk = cli.disk;
    let initial_step = cli.step;
    let show_log = cli.show_log;
    let auto_install = cli.auto_install;
    let initial_device = cli
        .input_device
        .as_deref()
        .and_then(ActiveInputDevice::parse_cli)
        .unwrap_or(ActiveInputDevice::KeyboardMouse);
    let win_w = cli.width;
    let win_h = cli.height;
    app.run(move |cx: &mut App| {
        assets::register_fonts(cx);
        let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
        let _ = cx.open_window(
            WindowOptions {
                titlebar: None,
                app_id: Some("atrium-installer".to_string()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let view = InstallerView::new(
                        disk.as_deref(),
                        initial_step,
                        show_log,
                        auto_install,
                        initial_device,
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
