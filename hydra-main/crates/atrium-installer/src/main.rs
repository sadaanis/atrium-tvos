//! Controller-navigable `gpui-ce` live ISO installer for Atrium TVOS.
//!
//! Styled to match `AtriumShell` (Space Grotesk, atmospheric glass backdrop,
//! crisp white focus rings, and zero wireframe box clutter).

mod assets;
mod provision;

use clap::Parser;
use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, FontWeight, ImageSource, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement, Render, SharedString, Styled,
    StyledImage, Window, WindowBounds, WindowOptions, div, img, linear_color_stop, linear_gradient,
    px, rgb, rgba, size, svg,
};
use provision::{FormFactor, HardwareProbe, InstallMode, PartitionPlan};

const BG_VOID: u32 = 0x05060a;
const TEXT_PRIMARY: u32 = 0xf5f7fc;
const TEXT_SECONDARY: u32 = 0xb8c2d9;
const TEXT_MUTED: u32 = 0x7f8ba6;
const ACCENT_CYAN: u32 = 0x38bdf8;
const ACCENT_VIOLET: u32 = 0x8b5cf6;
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

    /// Initial wizard step (`1`, `2`, or `3`).
    #[arg(long, default_value_t = 1)]
    step: u8,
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
    focus_handle: FocusHandle,
}

impl InstallerView {
    fn new(disk: &str, dry_run: bool, initial_step: u8, cx: &mut Context<Self>) -> Self {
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
            dry_run,
            focus_handle: cx.focus_handle(),
        }
    }

    fn advance(&mut self) {
        self.step = match self.step {
            Step::Probe => Step::Disk,
            Step::Disk => Step::Provision,
            Step::Provision => Step::Provision,
        };
    }

    fn back(&mut self) {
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
            "t" => {
                Self::launch_shell_preview();
            }
            "enter" | "right" | "space" => {
                self.advance();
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

    fn status_tile(label: &str, value: &str, ok: bool) -> impl IntoElement {
        div()
            .flex_1()
            .p(px(20.0))
            .rounded(px(18.0))
            .bg(rgba(0x0c101acc))
            .border_1()
            .border_color(rgba(0xffffff18))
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
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_MUTED))
                            .child(label.to_string()),
                    )
                    .child(div().size(px(9.0)).rounded(px(999.0)).bg(rgb(if ok {
                        STATUS_OK
                    } else {
                        STATUS_WARN
                    }))),
            )
            .child(
                div()
                    .text_size(px(20.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(value.to_string()),
            )
    }

    fn step_indicator(
        &self,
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
                    .size(px(28.0))
                    .rounded(px(999.0))
                    .bg(if active {
                        rgb(TEXT_PRIMARY)
                    } else if done {
                        rgba(0x34d39930)
                    } else {
                        rgba(0xffffff16)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(if active {
                        BG_VOID
                    } else if done {
                        STATUS_OK
                    } else {
                        TEXT_SECONDARY
                    }))
                    .child(if done {
                        "✓".to_string()
                    } else {
                        idx.to_string()
                    }),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_MUTED }))
                    .child(label),
            )
    }
}

impl Render for InstallerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.step {
            Step::Probe => div()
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
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Hardware & Firmware Check"),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Atrium automatically matches GPU drivers, CachyOS microarchitecture repos, and boot security."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(16.0))
                        .child(Self::status_tile(
                            "BOOT MODE",
                            if self.probe.uefi { "UEFI Ready" } else { "Legacy BIOS" },
                            self.probe.uefi,
                        ))
                        .child(Self::status_tile(
                            "SECURITY CHIP",
                            if self.probe.tpm2 { "TPM 2.0 Found" } else { "Absent" },
                            self.probe.tpm2,
                        ))
                        .child(Self::status_tile(
                            "VIRTUALIZATION",
                            if self.probe.iommu { "IOMMU Active" } else { "Disabled" },
                            self.probe.iommu,
                        ))
                        .child(Self::status_tile(
                            "NETWORK",
                            if self.probe.network_connected { "Online" } else { "Offline" },
                            self.probe.network_connected,
                        )),
                )
                .child(
                    div()
                        .p(px(24.0))
                        .rounded(px(20.0))
                        .bg(rgba(0x0c101acc))
                        .border_1()
                        .border_color(rgba(0xffffff18))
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
                                        .size(px(52.0))
                                        .rounded(px(14.0))
                                        .bg(rgba(0x38bdf824))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path(SharedString::from("icons/cpu.svg"))
                                                .size(px(24.0))
                                                .text_color(rgb(ACCENT_CYAN)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .text_size(px(20.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .child(format!(
                                                    "{:?} Graphics  ·  {}:{}",
                                                    self.probe.gpu.vendor,
                                                    self.probe.gpu.vendor_id,
                                                    self.probe.gpu.device_id
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .text_color(rgb(TEXT_SECONDARY))
                                                .child(format!(
                                                    "Driver: {}  ·  Form Factor: {}  ·  Repo Tier: {}",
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
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(999.0))
                                .bg(rgba(0x34d39922))
                                .text_size(px(12.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(STATUS_OK))
                                .child("AUTO-DETECTED"),
                        ),
                ),
            Step::Disk => {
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
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Choose Disk & Layout"),
                            )
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Btrfs with zstd compression, snapshots, and systemd-boot EFI entry."),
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
                                    .bg(rgba(if erase_selected { 0x0c101ae0 } else { 0x0c101aa0 }))
                                    .border_2()
                                    .border_color(if erase_selected {
                                        rgb(TEXT_PRIMARY)
                                    } else {
                                        rgba(0xffffff18)
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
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
                                            .text_size(px(20.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Erase Disk & Install Atrium TVOS"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(format!(
                                                "Recommended automatic layout on {}",
                                                self.plan.target_disk
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(26.0))
                                    .rounded(px(20.0))
                                    .bg(rgba(if !erase_selected { 0x0c101ae0 } else { 0x0c101aa0 }))
                                    .border_2()
                                    .border_color(if !erase_selected {
                                        rgb(TEXT_PRIMARY)
                                    } else {
                                        rgba(0xffffff18)
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.mode = InstallMode::AdvancedPartitioning;
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(20.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Advanced Partitioning"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child("Custom mount points, dual-boot preservation, or encryption."),
                                    ),
                            ),
                    )
                    // Visual horizontal partition bar
                    .child(
                        div()
                            .p(px(22.0))
                            .rounded(px(20.0))
                            .bg(rgba(0x0c101acc))
                            .border_1()
                            .border_color(rgba(0xffffff18))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("PLANNED LAYOUT  ·  {}", self.plan.target_disk)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(44.0))
                                    .rounded(px(12.0))
                                    .overflow_hidden()
                                    .flex()
                                    .flex_row()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .w(px(160.0))
                                            .h_full()
                                            .bg(rgb(ACCENT_CYAN))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(BG_VOID))
                                            .child(format!(
                                                "/boot  {} GiB {}",
                                                self.plan.efi_size_gib, self.plan.efi_filesystem
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .h_full()
                                            .bg(rgb(ACCENT_VIOLET))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(format!(
                                                "{}  ({})  ·  {}",
                                                self.plan.root_filesystem,
                                                self.plan.mount_options,
                                                self.plan.subvolumes.join("  ")
                                            )),
                                    ),
                            ),
                    )
            }
            Step::Provision => div()
                .flex()
                .flex_col()
                .gap(px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(36.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(if self.dry_run {
                                    "Review Provisioning Plan"
                                } else {
                                    "Ready to Install Atrium TVOS"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Dry-run preview mode — no host disk changes will be written."),
                        ),
                )
                .child(
                    div()
                        .p(px(22.0))
                        .rounded(px(20.0))
                        .bg(rgba(0x0c101ad8))
                        .border_1()
                        .border_color(rgba(0xffffff18))
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .children(self.commands.iter().take(10).enumerate().map(|(i, cmd)| {
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .w(px(24.0))
                                        .text_size(px(13.0))
                                        .text_color(rgb(TEXT_MUTED))
                                        .child(format!("{:02}", i + 1)),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(TEXT_SECONDARY))
                                        .child(cmd.clone()),
                                )
                        })),
                ),
        };

        div()
            .relative()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .font_family("Space Grotesk")
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG_VOID))
            .child(match assets::cached_image("backdrops/hero-glass.webp") {
                Some(image) => img(ImageSource::Image(image))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => div().absolute().inset_0().into_any_element(),
            })
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x05060acc), 0.0),
                linear_color_stop(rgba(0x05060aee), 1.0),
            )))
            .child(
                div()
                    .relative()
                    .size_full()
                    .px(px(64.0))
                    .py(px(42.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    // Top brand + step progress
                    .child(
                        div()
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
                                            .size(px(32.0))
                                            .flex_none()
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element(),
                                        None => div().size(px(32.0)).into_any_element(),
                                    })
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("ATRIUM TVOS INSTALLER"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(24.0))
                                    .child(self.step_indicator(
                                        1,
                                        "Probe",
                                        self.step == Step::Probe,
                                        self.step != Step::Probe,
                                    ))
                                    .child(self.step_indicator(
                                        2,
                                        "Disk & Btrfs",
                                        self.step == Step::Disk,
                                        self.step == Step::Provision,
                                    ))
                                    .child(self.step_indicator(
                                        3,
                                        "Install",
                                        self.step == Step::Provision,
                                        false,
                                    )),
                            ),
                    )
                    // Main step content
                    .child(body)
                    // Bottom actions
                    .child(
                        div()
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
                                            .px(px(24.0))
                                            .py(px(12.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0xffffff14))
                                            .border_1()
                                            .border_color(rgba(0xffffff1f))
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.back();
                                                    cx.notify();
                                                }),
                                            )
                                            .child("Back"),
                                    )
                                    .child(
                                        div()
                                            .px(px(20.0))
                                            .py(px(12.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0x38bdf822))
                                            .border_1()
                                            .border_color(rgba(0x38bdf855))
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(ACCENT_CYAN))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|_, _, _, _| {
                                                    Self::launch_shell_preview();
                                                }),
                                            )
                                            .child("Try Atrium Live (T)"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("← → or Enter to navigate  ·  Btrfs + systemd-boot"),
                            )
                            .child(
                                div()
                                    .px(px(30.0))
                                    .py(px(13.0))
                                    .rounded(px(999.0))
                                    .bg(rgb(TEXT_PRIMARY))
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(BG_VOID))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.advance();
                                            cx.notify();
                                        }),
                                    )
                                    .child(match self.step {
                                        Step::Provision => "Install Atrium TVOS",
                                        _ => "Continue",
                                    }),
                            ),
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

    let app = gpui_platform::application().with_assets(assets::InstallerAssets);
    let disk = cli.disk;
    let initial_step = cli.step;
    app.run(move |cx: &mut App| {
        assets::register_fonts(cx);
        let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                titlebar: None,
                app_id: Some("atrium-installer".to_string()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let view = InstallerView::new(&disk, true, initial_step, cx);
                    view.focus_handle.focus(window, cx);
                    view
                })
            },
        );
    });
    Ok(())
}
