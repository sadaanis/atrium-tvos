//! Controller-navigable `gpui-ce` live ISO installer for Atrium TVOS (Screens 11–13).
//!
//! Styled strictly in the Smoked Liquid-Glass design system matching `atrium-shell`:
//! zero neon colors, equilateral triangle Atrium mark, monochrome icons, `Inter` typography,
//! `Y` Technical Plan modal (Step 2), and `Y` toggleable `PROVISIONING LOG` split drawer (Step 3).

mod assets;
mod provision;

use std::sync::Arc;

use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, FontFeatures, FontWeight, ImageSource,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement, Render,
    SharedString, Styled, StyledImage, Window, WindowBounds, WindowOptions, div, img,
    linear_color_stop, linear_gradient, px, relative, rgb, rgba, size, svg,
};
use provision::{FormFactor, HardwareProbe, InstallMode, PartitionPlan};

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
    about = "Atrium TVOS Live ISO Installer"
)]
struct Cli {
    /// Print the hardware probe and provisioning plan JSON without opening a window.
    #[arg(long)]
    dry_run: bool,

    /// Target disk path for dry-run or initial selection.
    #[arg(long, default_value = "/dev/nvme0n1")]
    disk: String,

    /// Initial wizard step (`1`, `2`, or `3`).
    #[arg(long, default_value_t = 1)]
    step: u8,

    /// Open technical plan modal or provisioning log drawer immediately.
    #[arg(long)]
    show_log: bool,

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
    commands: Vec<String>,
    show_plan_modal: bool,
    show_log_drawer: bool,
    progress_pct: u32,
    clock_label: String,
    focus_handle: FocusHandle,
}

impl InstallerView {
    fn new(disk: &str, initial_step: u8, show_log: bool, cx: &mut Context<Self>) -> Self {
        let probe = provision::probe_host_hardware();
        let plan = provision::build_partition_plan(disk, &probe.gpu);
        let commands = provision::render_provisioning_commands(&plan, &probe.cachyos_repo_tier);
        let step = match initial_step {
            2 => Step::Disk,
            3 => Step::Provision,
            _ => Step::Probe,
        };
        Self {
            step,
            mode: InstallMode::EraseDisk,
            probe,
            plan,
            commands,
            show_plan_modal: show_log && step == Step::Disk,
            show_log_drawer: show_log && step == Step::Provision,
            progress_pct: 64,
            clock_label: read_clock(),
            focus_handle: cx.focus_handle(),
        }
    }

    fn advance(&mut self) {
        self.show_plan_modal = false;
        self.step = match self.step {
            Step::Probe => Step::Disk,
            Step::Disk => Step::Provision,
            Step::Provision => Step::Provision,
        };
    }

    fn back(&mut self) {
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
                    self.advance();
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

    fn prompt_badge(glyph: &str, label: &str) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .min_w(px(24.0))
                    .h(px(24.0))
                    .px(px(if glyph.len() > 1 { 8.0 } else { 0.0 }))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(rgba(BORDER_SHEEN))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(glyph.to_string()),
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
            .p(px(22.0))
            .rounded(px(14.0))
            .bg(rgba(SURFACE_CARD))
            .border_1()
            .border_color(rgba(BORDER_CARD))
            .backdrop_blur(px(18.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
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
                        18.0,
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
                        rgba(SURFACE_ELEVATED)
                    } else {
                        rgba(BAR_DARK)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if active {
                        rgb(BG_BASE)
                    } else if done {
                        rgb(TEXT_PRIMARY)
                    } else {
                        rgba(TEXT_SECONDARY)
                    })
                    .child(if done {
                        Self::mono_icon("check", 13.0, true).into_any_element()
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
                            .child("Atrium detects GPU drivers, optimized packages, and firmware security automatically."),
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
                            "UEFI Ready"
                        } else {
                            "Legacy BIOS"
                        },
                        self.probe.uefi,
                    ))
                    .child(Self::status_tile(
                        "SECURITY CHIP",
                        if self.probe.tpm2 {
                            "TPM 2.0 Found"
                        } else {
                            "Not Detected"
                        },
                        self.probe.tpm2,
                    ))
                    .child(Self::status_tile(
                        "VIRTUALIZATION",
                        if self.probe.iommu {
                            "IOMMU Active"
                        } else {
                            "Disabled"
                        },
                        self.probe.iommu,
                    ))
                    .child(Self::status_tile(
                        "NETWORK",
                        if self.probe.network_connected {
                            "Online"
                        } else {
                            "Offline"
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
                            .gap(px(16.0))
                            .child(
                                div()
                                    .size(px(48.0))
                                    .rounded(px(12.0))
                                    .bg(rgba(SURFACE_ELEVATED))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(Self::mono_icon("cpu", 22.0, true)),
                            )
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
                                            .child(format!(
                                                "{:?} Graphics  •  {}:{}",
                                                self.probe.gpu.vendor,
                                                self.probe.gpu.vendor_id,
                                                self.probe.gpu.device_id
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child(format!(
                                                "Vulkan driver: {}  •  {}  •  Tier: {}",
                                                self.probe.gpu.recommended_driver_pkg,
                                                match self.probe.form_factor {
                                                    FormFactor::Handheld => "Handheld",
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
        div()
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
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.mode = InstallMode::EraseDisk;
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(Self::mono_icon("hard-drive", 22.0, erase_selected))
                                    .child(
                                        div()
                                            .px(px(10.0))
                                            .py(px(4.0))
                                            .rounded(px(8.0))
                                            .border_1()
                                            .border_color(rgba(BORDER_SHEEN))
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .letter_spacing(px(0.8))
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child("RECOMMENDED"),
                                    ),
                            )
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
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child(format!(
                                        "Guided automatic layout on {}",
                                        self.plan.target_disk
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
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
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.mode = InstallMode::AdvancedPartitioning;
                                    cx.notify();
                                }),
                            )
                            .child(Self::mono_icon("hard-drive", 22.0, !erase_selected))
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
                                    .child("Custom mount points, dual-boot preservation, or encryption."),
                            ),
                    ),
            )
            .child(
                div()
                    .p(px(22.0))
                    .rounded(px(20.0))
                    .bg(rgba(SURFACE_CARD))
                    .border_1()
                    .border_color(rgba(BORDER_CARD))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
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
                                    .child(format!(
                                        "PLANNED DISK LAYOUT  •  {}",
                                        self.plan.target_disk
                                    )),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(999.0))
                                    .bg(rgba(SURFACE_ELEVATED))
                                    .border_1()
                                    .border_color(rgba(BORDER_CARD))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.show_plan_modal = !this.show_plan_modal;
                                            cx.notify();
                                        }),
                                    )
                                    .child(Self::mono_icon("log", 14.0, true))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("View Technical Plan"),
                                    ),
                            ),
                    )
                    // Monochrome segmented Btrfs disk bar
                    .child(
                        div()
                            .w_full()
                            .h(px(44.0))
                            .rounded(px(10.0))
                            .overflow_hidden()
                            .flex()
                            .flex_row()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .w(px(180.0))
                                    .h_full()
                                    .bg(rgba(BAR_LIGHT))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.0))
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
                                    .flex_1()
                                    .h_full()
                                    .bg(rgba(BAR_DARK))
                                    .border_1()
                                    .border_color(rgba(BORDER_CARD))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!(
                                        "Atrium OS  •  Btrfs with Snapshots ({})",
                                        self.plan.subvolumes.join("  ")
                                    )),
                            ),
                    ),
            )
    }

    fn render_provision_step(&self) -> impl IntoElement {
        let milestones = [
            ("Partitioning storage & Btrfs subvolumes", true, false),
            ("Installing base system & graphics stack", true, false),
            ("Configuring Atrium Console & boot entry", false, true),
            ("Finalizing recovery snapshots", false, false),
        ];
        let progress_frac = self.progress_pct as f32 / 100.0;

        div()
            .w_full()
            .flex()
            .flex_row()
            .justify_center()
            .items_start()
            .gap(px(28.0))
            .child(
                div()
                    .w(px(if self.show_log_drawer { 600.0 } else { 720.0 }))
                    .p(px(30.0))
                    .rounded(px(20.0))
                    .bg(rgba(SURFACE_CARD))
                    .border_1()
                    .border_color(rgba(BORDER_CARD))
                    .backdrop_blur(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(22.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_end()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(30.0))
                                            .font_weight(FontWeight::BOLD)
                                            .letter_spacing(px(-0.4))
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Installing Atrium TVOS"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child("Dry-run preview — no host disks are modified."),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .child(
                                        div()
                                            .text_size(px(32.0))
                                            .font_weight(FontWeight::BOLD)
                                            .font_features(tabular_nums())
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(format!("{}%", self.progress_pct)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_features(tabular_nums())
                                            .text_color(rgba(TEXT_MUTED))
                                            .child("Dry-run ready"),
                                    ),
                            ),
                    )
                    // Ultra-thin monochrome progress bar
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
                    )
                    // 4 vertical milestone rows
                    .child(div().flex().flex_col().gap(px(12.0)).children(
                        milestones.into_iter().map(|(label, done, active)| {
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(12.0))
                                .child(if done {
                                    Self::mono_icon("check-circle", 18.0, true).into_any_element()
                                } else {
                                    div()
                                        .size(px(16.0))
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
                                        .text_size(px(15.0))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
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
            .child(if self.show_log_drawer {
                div()
                    .w(px(500.0))
                    .p(px(22.0))
                    .rounded(px(20.0))
                    .bg(rgba(SURFACE_CARD))
                    .border_1()
                    .border_color(rgba(BORDER_CARD))
                    .backdrop_blur(px(18.0))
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
                    .children(self.commands.iter().take(10).enumerate().map(|(i, cmd)| {
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .w(px(24.0))
                                    .font_features(tabular_nums())
                                    .text_size(px(12.0))
                                    .text_color(rgba(TEXT_MUTED))
                                    .child(format!("{:02}", i + 1)),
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
                    .opacity(0.18)
                    .into_any_element(),
                None => div().absolute().inset_0().into_any_element(),
            })
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x0b0e13d8), 0.0),
                linear_color_stop(rgba(0x0b0e13f5), 1.0),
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
                                    .gap(px(20.0))
                                    .child(Self::step_indicator(
                                        1,
                                        "System Check",
                                        self.step == Step::Probe,
                                        self.step != Step::Probe,
                                    ))
                                    .child(div().w(px(22.0)).h(px(1.0)).bg(rgba(BORDER_CARD)))
                                    .child(Self::step_indicator(
                                        2,
                                        "Storage & Layout",
                                        self.step == Step::Disk,
                                        self.step == Step::Provision,
                                    ))
                                    .child(div().w(px(22.0)).h(px(1.0)).bg(rgba(BORDER_CARD)))
                                    .child(Self::step_indicator(
                                        3,
                                        "Install",
                                        self.step == Step::Provision,
                                        false,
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
                            .child(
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
                                            .child(Self::prompt_badge("B", "Back")),
                                    )
                                    .child(
                                        div()
                                            .px(px(16.0))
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
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgba(TEXT_SECONDARY))
                                            .child("Try Atrium Live (T)"),
                                    ),
                            )
                            .child(div().flex().flex_row().items_center().gap(px(20.0)).child(
                                match self.step {
                                    Step::Probe => Self::prompt_badge("A", "Continue"),
                                    Step::Disk => Self::prompt_badge("Y", "Inspect Commands"),
                                    Step::Provision => {
                                        Self::prompt_badge("Y", "Show/Hide Technical Log")
                                    }
                                },
                            ))
                            .child(match self.step {
                                Step::Provision => div()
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
                                            this.advance();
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
                                            .child("Continue"),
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
                            .w(px(760.0))
                            .p(px(28.0))
                            .rounded(px(20.0))
                            .bg(rgba(SURFACE_CARD))
                            .border_1()
                            .border_color(rgba(BORDER_SHEEN))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Technical Provisioning Plan"),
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
                            .children(self.commands.iter().take(12).enumerate().map(|(i, cmd)| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .w(px(24.0))
                                            .font_features(tabular_nums())
                                            .text_size(px(12.0))
                                            .text_color(rgba(TEXT_MUTED))
                                            .child(format!("{:02}", i + 1)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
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
        let plan = provision::build_partition_plan(&cli.disk, &probe.gpu);
        let commands = provision::render_provisioning_commands(&plan, &probe.cachyos_repo_tier);
        let summary = serde_json::json!({
            "probe": probe,
            "plan": plan,
            "commands": commands,
        });
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(());
    }

    let app = gpui_platform::application().with_assets(assets::InstallerAssets);
    let disk = cli.disk;
    let initial_step = cli.step;
    let show_log = cli.show_log;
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
                    let view = InstallerView::new(&disk, initial_step, show_log, cx);
                    view.focus_handle.focus(window, cx);
                    view
                })
            },
        );
    });
    Ok(())
}
