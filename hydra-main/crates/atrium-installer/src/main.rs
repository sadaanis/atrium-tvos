//! Controller-navigable `gpui-ce` live ISO installer for Atrium TVOS.
//!
//! Design system compliance (`docs/DESIGN_SYSTEM.md`):
//! - Atrium Liquid Glass palette (obsidian `#07080D`, cyan `#00E5FF` -> violet `#7C3AED`).
//! - Zero `width`/`height` animation in hot loops.
//! - Keyboard / gamepad / remote-ready 3-step flow: Probe -> Disk -> Provisioning.

mod provision;

use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Window, WindowBounds, WindowOptions, div, px, rgb, size,
};
use provision::{HardwareProbe, InstallMode, PartitionPlan};

const BG_OBSIDIAN: u32 = 0x07080d;
const BG_PANEL: u32 = 0x0c0f19;
const ACCENT_CYAN: u32 = 0x00e5ff;
const ACCENT_VIOLET: u32 = 0x7c3aed;
const TEXT_PRIMARY: u32 = 0xf4f7ff;
const TEXT_SECONDARY: u32 = 0x9ca8c7;
const STATUS_OK: u32 = 0x34d399;
const STATUS_WARN: u32 = 0xfbbf24;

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
    dry_run: bool,
}

impl InstallerView {
    fn new(disk: &str, dry_run: bool) -> Self {
        let probe = provision::probe_host_hardware();
        let plan = provision::build_partition_plan(disk, &probe.gpu);
        let commands = provision::render_provisioning_commands(&plan, &probe.cachyos_repo_tier);
        Self {
            step: Step::Probe,
            mode: InstallMode::EraseDisk,
            probe,
            plan,
            commands,
            dry_run,
        }
    }

    fn badge(label: &str, ok: bool) -> impl IntoElement {
        div()
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(999.0))
            .bg(rgb(BG_OBSIDIAN))
            .border_1()
            .border_color(rgb(if ok { STATUS_OK } else { STATUS_WARN }))
            .text_color(rgb(if ok { STATUS_OK } else { STATUS_WARN }))
            .text_size(px(14.0))
            .child(label.to_string())
    }
}

impl Render for InstallerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.step {
            Step::Probe => div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .text_size(px(28.0))
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("1. Hardware & Network Auto-Probe"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(12.0))
                        .child(Self::badge(
                            if self.probe.uefi {
                                "UEFI: Ready"
                            } else {
                                "UEFI: Missing"
                            },
                            self.probe.uefi,
                        ))
                        .child(Self::badge(
                            if self.probe.tpm2 {
                                "TPM 2.0: Found"
                            } else {
                                "TPM 2.0: Absent"
                            },
                            self.probe.tpm2,
                        ))
                        .child(Self::badge(
                            if self.probe.iommu {
                                "IOMMU: Active"
                            } else {
                                "IOMMU: Off"
                            },
                            self.probe.iommu,
                        ))
                        .child(Self::badge(
                            if self.probe.network_connected {
                                "Network: Online"
                            } else {
                                "Network: Offline"
                            },
                            self.probe.network_connected,
                        )),
                )
                .child(
                    div()
                        .p(px(20.0))
                        .rounded(px(16.0))
                        .bg(rgb(BG_PANEL))
                        .border_1()
                        .border_color(rgb(ACCENT_CYAN))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .text_size(px(16.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(format!("Form Factor: {:?}", self.probe.form_factor))
                        .child(format!(
                            "Primary GPU: {:?} ({})",
                            self.probe.gpu.vendor, self.probe.gpu.recommended_driver_pkg
                        ))
                        .child(format!(
                            "CachyOS Repo Tier: {}",
                            self.probe.cachyos_repo_tier
                        )),
                ),
            Step::Disk => div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .text_size(px(28.0))
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("2. Disk Selection (Btrfs + systemd-boot)"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(16.0))
                        .child(
                            div()
                                .flex_1()
                                .p(px(20.0))
                                .rounded(px(16.0))
                                .bg(rgb(BG_PANEL))
                                .border_1()
                                .border_color(rgb(if self.mode == InstallMode::EraseDisk {
                                    ACCENT_CYAN
                                } else {
                                    0x232a3e
                                }))
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.mode = InstallMode::EraseDisk;
                                        cx.notify();
                                    }),
                                )
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Erase Disk & Install Atrium TVOS"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .p(px(20.0))
                                .rounded(px(16.0))
                                .bg(rgb(BG_PANEL))
                                .border_1()
                                .border_color(rgb(
                                    if self.mode == InstallMode::AdvancedPartitioning {
                                        ACCENT_VIOLET
                                    } else {
                                        0x232a3e
                                    },
                                ))
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.mode = InstallMode::AdvancedPartitioning;
                                        cx.notify();
                                    }),
                                )
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Advanced Partitioning"),
                        ),
                )
                .child(
                    div()
                        .p(px(20.0))
                        .rounded(px(16.0))
                        .bg(rgb(BG_PANEL))
                        .text_size(px(16.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(format!(
                            "Target: {} · /boot {} GiB {} · Root {} ({}) · Subvolumes: {}",
                            self.plan.target_disk,
                            self.plan.efi_size_gib,
                            self.plan.efi_filesystem,
                            self.plan.root_filesystem,
                            self.plan.mount_options,
                            self.plan.subvolumes.join(", ")
                        )),
                ),
            Step::Provision => div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(28.0))
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(if self.dry_run {
                            "3. Provisioning Plan (Dry Run)"
                        } else {
                            "3. Ready to Provision Atrium TVOS"
                        }),
                )
                .child(
                    div()
                        .p(px(16.0))
                        .rounded(px(16.0))
                        .bg(rgb(BG_PANEL))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .text_size(px(14.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .children(
                            self.commands
                                .iter()
                                .take(12)
                                .cloned()
                                .map(|cmd| div().child(cmd)),
                        ),
                ),
        };

        div()
            .size_full()
            .bg(rgb(BG_OBSIDIAN))
            .p(px(48.0))
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(28.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(36.0))
                                    .text_color(rgb(ACCENT_CYAN))
                                    .child("ATRIUM TVOS 1.0 INSTALLER"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Liquid Glass · Btrfs · systemd-boot"),
                            ),
                    )
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(12.0))
                            .rounded(px(12.0))
                            .bg(rgb(BG_PANEL))
                            .text_color(rgb(TEXT_SECONDARY))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.step = match this.step {
                                        Step::Probe => Step::Probe,
                                        Step::Disk => Step::Probe,
                                        Step::Provision => Step::Disk,
                                    };
                                    cx.notify();
                                }),
                            )
                            .child("Back"),
                    )
                    .child(
                        div()
                            .px(px(24.0))
                            .py(px(12.0))
                            .rounded(px(12.0))
                            .bg(rgb(ACCENT_VIOLET))
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.step = match this.step {
                                        Step::Probe => Step::Disk,
                                        Step::Disk => Step::Provision,
                                        Step::Provision => Step::Provision,
                                    };
                                    cx.notify();
                                }),
                            )
                            .child(match self.step {
                                Step::Provision => "Confirm Install",
                                _ => "Continue",
                            }),
                    ),
            )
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

    let app = gpui_platform::application();
    let disk = cli.disk;
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| cx.new(|_| InstallerView::new(&disk, true)),
        );
    });
    Ok(())
}
