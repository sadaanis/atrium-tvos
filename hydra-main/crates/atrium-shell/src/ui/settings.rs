//! PlayStation-grade two-column console Settings wired live to `atrium-tvd`.

use std::time::Instant;

use atrium_shell::audio_haptics::UiCue;
use atrium_shell::eac_wizard::{self, EacWizardStep};
use atrium_shell::router::{SettingsCategory, ShellRoute};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgb, rgba,
};

use super::theme::{
    self, ACCENT_CYAN, BG_VOID, STATUS_OK, STATUS_WARN, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
    WhenExt,
};
use crate::AtriumShellView;

pub const UPSCALER_OPTIONS: &[&str] = &["Auto", "DLSS", "FSR 4", "XeSS", "ANR"];
pub const FPS_OPTIONS: &[&str] = &["30 Hz", "40 Hz", "60 Hz", "90 Hz", "120 Hz"];
pub const POWER_OPTIONS: &[(&str, &str)] = &[
    ("powersave", "Silent"),
    ("balanced", "Balanced"),
    ("performance", "Performance"),
];

impl AtriumShellView {
    pub(crate) fn render_settings(
        &self,
        cat: SettingsCategory,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sidebar_items: Vec<_> = SettingsCategory::ALL
            .into_iter()
            .map(|c| {
                let active = c == cat;
                div()
                    .w_full()
                    .px(px(16.0))
                    .py(px(13.0))
                    .rounded(px(14.0))
                    .bg(if active {
                        theme::white_alpha(0x1f)
                    } else {
                        rgba(0x00000000)
                    })
                    .when(active, |d| {
                        d.border_1().border_color(theme::white_alpha(0x28))
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.router
                                .navigate(ShellRoute::Settings(c), Instant::now());
                            this.last_cue = Some(UiCue::FocusTick);
                            cx.notify();
                        }),
                    )
                    .child(theme::icon_svg(
                        c.icon_name(),
                        18.0,
                        if active { TEXT_PRIMARY } else { TEXT_MUTED },
                    ))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }))
                            .child(c.label()),
                    )
            })
            .collect();

        let panel_body = match cat {
            SettingsCategory::DisplayAndUpscaling => {
                self.render_display_settings(cx).into_any_element()
            }
            SettingsCategory::AudioAndControllers => {
                self.render_audio_settings(cx).into_any_element()
            }
            SettingsCategory::LibraryAndSources => {
                self.render_library_settings().into_any_element()
            }
            SettingsCategory::EacLinuxV2 => self.render_eac_settings().into_any_element(),
            SettingsCategory::ExtensionsAndModes => {
                self.render_extensions_settings(cx).into_any_element()
            }
            SettingsCategory::ProfilesAndPin => {
                self.render_profiles_settings(cx).into_any_element()
            }
        };

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG_VOID))
            .child(theme::cover_img("backdrops/hero-glass.webp"))
            .child(theme::page_scrim())
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(self.render_top_bar(cx))
                    .child(
                        div()
                            .flex_1()
                            .px(px(56.0))
                            .pt(px(12.0))
                            .pb(px(30.0))
                            .flex()
                            .flex_row()
                            .gap(px(28.0))
                            // Left frosted category sidebar
                            .child(
                                div()
                                    .w(px(296.0))
                                    .p(px(16.0))
                                    .rounded(px(22.0))
                                    .bg(theme::glass_fill(0xbd))
                                    .border_1()
                                    .border_color(theme::white_alpha(0x16))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .px(px(14.0))
                                            .pt(px(6.0))
                                            .pb(px(12.0))
                                            .text_size(px(24.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Settings"),
                                    )
                                    .children(sidebar_items),
                            )
                            // Right content panel
                            .child(
                                div()
                                    .flex_1()
                                    .p(px(32.0))
                                    .rounded(px(22.0))
                                    .bg(theme::glass_fill(0xc4))
                                    .border_1()
                                    .border_color(theme::white_alpha(0x16))
                                    .flex()
                                    .flex_col()
                                    .gap(px(20.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .pb(px(12.0))
                                            .border_b_1()
                                            .border_color(theme::white_alpha(0x14))
                                            .child(
                                                div()
                                                    .text_size(px(28.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(cat.label()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(14.0))
                                                    .text_color(rgb(TEXT_SECONDARY))
                                                    .child(cat.subtitle()),
                                            ),
                                    )
                                    .child(panel_body),
                            ),
                    ),
            )
    }

    fn render_display_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let gpu_card = match &self.gpu_info {
            Some(gpu) => div()
                .p(px(18.0))
                .rounded(px(16.0))
                .bg(theme::white_alpha(0x0f))
                .border_1()
                .border_color(theme::white_alpha(0x18))
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .size(px(44.0))
                                .rounded(px(12.0))
                                .bg(rgba(0x38bdf824))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(theme::icon_svg("cpu", 22.0, ACCENT_CYAN)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child(format!(
                                            "{:?} GPU  ·  {}:{}",
                                            gpu.vendor, gpu.vendor_id, gpu.device_id
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(TEXT_SECONDARY))
                                        .child(format!(
                                            "Driver: {}  ·  VA-API / HW Encode ready",
                                            gpu.recommended_driver_pkg
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .when(gpu.supports_dlss, |d| {
                            d.child(theme::meta_badge("DLSS", true))
                        })
                        .when(gpu.supports_fsr4, |d| {
                            d.child(theme::meta_badge("FSR 4", true))
                        })
                        .when(gpu.supports_xess, |d| {
                            d.child(theme::meta_badge("XeSS", true))
                        })
                        .when(gpu.supports_vrs_2x2, |d| {
                            d.child(theme::meta_badge("VRS 2x2", false))
                        }),
                ),
            None => div()
                .p(px(18.0))
                .rounded(px(16.0))
                .bg(theme::white_alpha(0x0f))
                .border_1()
                .border_color(theme::white_alpha(0x16))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .child(theme::icon_svg("cpu", 20.0, TEXT_MUTED))
                .child(
                    div()
                        .text_size(px(14.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child("Start atrium-tvd to inspect live GPU capabilities via D-Bus."),
                ),
        };

        let upscaler_row =
            setting_row(
                "Spatial & Temporal Upscaler",
                "Automatically matches GPU vendor; falls back safely for anti-cheat titles.",
                div().flex().flex_row().gap(px(6.0)).children(
                    UPSCALER_OPTIONS.iter().enumerate().map(|(i, label)| {
                        let active = self.upscaler_idx == i;
                        div()
                            .px(px(13.0))
                            .py(px(7.0))
                            .rounded(px(999.0))
                            .bg(if active {
                                rgb(TEXT_PRIMARY)
                            } else {
                                theme::white_alpha(0x14)
                            })
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if active { BG_VOID } else { TEXT_PRIMARY }))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.upscaler_idx = i;
                                    this.last_cue = Some(UiCue::FocusTick);
                                    this.set_toast(format!("Upscaler set to {label}"));
                                    cx.notify();
                                }),
                            )
                            .child(*label)
                    }),
                ),
            );

        let fps_row = setting_row(
            "Display Refresh Target",
            "Sets Wayland compositor frame-pacer budget and Gamescope cap.",
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .children(FPS_OPTIONS.iter().enumerate().map(|(i, label)| {
                    let active = self.fps_cap_idx == i;
                    div()
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(999.0))
                        .bg(if active {
                            rgb(TEXT_PRIMARY)
                        } else {
                            theme::white_alpha(0x14)
                        })
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if active { BG_VOID } else { TEXT_PRIMARY }))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.fps_cap_idx = i;
                                this.last_cue = Some(UiCue::FocusTick);
                                this.set_toast(format!("Target refresh set to {label}"));
                                cx.notify();
                            }),
                        )
                        .child(*label)
                })),
        );

        let power_row = setting_row(
            "Console Power Profile",
            "Applied live via org.atrium.System.SetPowerProfile.",
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .children(POWER_OPTIONS.iter().map(|(key, label)| {
                    let active = self.power_profile == *key;
                    let key_str = *key;
                    div()
                        .px(px(13.0))
                        .py(px(7.0))
                        .rounded(px(999.0))
                        .bg(if active {
                            rgb(ACCENT_CYAN)
                        } else {
                            theme::white_alpha(0x14)
                        })
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if active { BG_VOID } else { TEXT_PRIMARY }))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.set_power_profile(key_str, cx);
                            }),
                        )
                        .child(*label)
                })),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(gpu_card)
            .child(upscaler_row)
            .child(fps_row)
            .child(power_row)
            .child(clickable_toggle_row(
                "Variable Refresh Rate (VRR)",
                "Matches panel refresh directly to game frame output.",
                self.vrr_enabled,
                cx,
                |this| {
                    this.vrr_enabled = !this.vrr_enabled;
                    let state = if this.vrr_enabled { "on" } else { "off" };
                    this.set_toast(format!("VRR turned {state}"));
                },
            ))
            .child(clickable_toggle_row(
                "Anti-Cheat Safe Mode",
                "Disables DLL injection and upscaler hooks for protected online games.",
                self.anticheat_safe_mode,
                cx,
                |this| {
                    this.anticheat_safe_mode = !this.anticheat_safe_mode;
                    let state = if this.anticheat_safe_mode {
                        "on"
                    } else {
                        "off"
                    };
                    this.set_toast(format!("Anti-Cheat Safe Mode {state}"));
                },
            ))
    }

    fn render_audio_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(setting_row(
                "Master Volume (PipeWire)",
                "Controls living-room HDMI / optical / headset output.",
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(stepper_button("-", cx, |this| {
                        this.volume_pct = this.volume_pct.saturating_sub(5);
                    }))
                    .child(
                        div()
                            .w(px(56.0))
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("{}%", self.volume_pct)),
                    )
                    .child(stepper_button("+", cx, |this| {
                        this.volume_pct = (this.volume_pct + 5).min(100);
                    })),
            ))
            .child(setting_row(
                "Display Brightness",
                "Adjusts DDC/CI TV backlight or internal eDP panel brightness.",
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(stepper_button("-", cx, |this| {
                        this.brightness_pct = this.brightness_pct.saturating_sub(5);
                    }))
                    .child(
                        div()
                            .w(px(56.0))
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("{}%", self.brightness_pct)),
                    )
                    .child(stepper_button("+", cx, |this| {
                        this.brightness_pct = (this.brightness_pct + 5).min(100);
                    })),
            ))
            .child(clickable_toggle_row(
                "Wake-on-Controller (BlueZ)",
                "Keeps paired DualSense / Xbox / Switch controllers armed for console wake.",
                true,
                cx,
                |this| this.set_toast("Wake-on-Controller udev rule active (90-atrium-wakeup)"),
            ))
            .child(clickable_toggle_row(
                "HDMI-CEC & Smart TV Control",
                "Supports Samsung Tizen, LG webOS, Roku ECP, Sony Bravia, and DDC/CI.",
                true,
                cx,
                |this| this.set_toast("atrium-tv-control backend ready"),
            ))
    }

    fn render_library_settings(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(info_row(
                "Shared Game Library",
                "/var/lib/atrium/games  (setgid gamers, Btrfs zstd:1)",
                "Active",
                true,
            ))
            .child(info_row(
                "Hydra Neo Core",
                "Pinned v5.0.4 native GPUI CE Big Picture engine",
                "Zero Electron",
                true,
            ))
            .child(info_row(
                "Steam & Epic Integration",
                "Games launch via Steam/Proton or sandboxed Epic WebKitGTK checkout",
                "Ready",
                true,
            ))
            .child(info_row(
                "Media Slice Isolation",
                "Jellyfin + Legal IPTV restricted inside atrium-media.slice",
                "Protected",
                true,
            ))
    }

    fn render_eac_settings(&self) -> impl IntoElement {
        let diag = self.eac_diag.as_ref();
        let (banner_title, banner_sub, badge, ok, checklist, tpm, iommu, sb) = match diag {
            Some(d) => {
                let step = eac_wizard::evaluate_eac_wizard(d, Some("fortnite"));
                match step {
                    EacWizardStep::Ready => (
                        "System Ready for EAC Linux v2".to_string(),
                        "All firmware checks passed and signed kernel attestation is ready."
                            .to_string(),
                        "READY",
                        true,
                        Vec::new(),
                        d.tpm2_present,
                        d.iommu_active,
                        d.secure_boot_enabled,
                    ),
                    EacWizardStep::NeedsBiosSetup {
                        checklist,
                        reboot_cmd,
                    } => (
                        "Firmware Prerequisites Needed".to_string(),
                        format!(
                            "Complete the steps below in UEFI/BIOS (reboot command: {reboot_cmd})."
                        ),
                        "BIOS SETUP",
                        false,
                        checklist,
                        d.tpm2_present,
                        d.iommu_active,
                        d.secure_boot_enabled,
                    ),
                    EacWizardStep::NeedsProvisioning { command, .. } => (
                        "Signed Kernel Setup Required".to_string(),
                        format!("Hardware is ready. Run '{command}' to enroll CachyOS EAC keys."),
                        "SETUP",
                        false,
                        Vec::new(),
                        d.tpm2_present,
                        d.iommu_active,
                        d.secure_boot_enabled,
                    ),
                    EacWizardStep::PromptBootNext {
                        message, command, ..
                    } => (
                        "EACv2 BootNext Switch Available".to_string(),
                        format!("{message}  ({command})"),
                        "BOOTNEXT",
                        true,
                        Vec::new(),
                        d.tpm2_present,
                        d.iommu_active,
                        d.secure_boot_enabled,
                    ),
                }
            }
            None => (
                "Guided Firmware Pre-Check".to_string(),
                "Start atrium-tvd to evaluate TPM 2.0, IOMMU, and Secure Boot status.".to_string(),
                "PENDING",
                false,
                Vec::new(),
                false,
                false,
                false,
            ),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .p(px(18.0))
                    .rounded(px(16.0))
                    .bg(if ok {
                        rgba(0x34d3991a)
                    } else {
                        rgba(0xfbbf241a)
                    })
                    .border_1()
                    .border_color(if ok {
                        rgba(0x34d39955)
                    } else {
                        rgba(0xfbbf2455)
                    })
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .gap(px(16.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(banner_title),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(banner_sub),
                            ),
                    )
                    .child(div().flex_none().child(theme::meta_badge(badge, ok))),
            )
            .when(!checklist.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(16.0))
                        .rounded(px(14.0))
                        .bg(theme::white_alpha(0x0c))
                        .border_1()
                        .border_color(theme::white_alpha(0x14))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .children(checklist.into_iter().map(|item| {
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(item)
                        })),
                )
            })
            .child(info_row(
                "TPM 2.0 Hardware Module",
                "Required for signed kernel attestation",
                if tpm { "Detected" } else { "Missing" },
                tpm,
            ))
            .child(info_row(
                "IOMMU / VT-d / AMD-Vi",
                "Enables both EACv2 verification and Windows VFIO passthrough",
                if iommu { "Active" } else { "Disabled" },
                iommu,
            ))
            .child(info_row(
                "Secure Boot & BootNext",
                "Automatically boots the signed CachyOS kernel when required",
                if sb { "Enabled" } else { "Disabled" },
                sb,
            ))
    }

    fn render_extensions_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let flags = &self.wizard.flags;
        let items = [
            (
                "storefronts",
                "Storefronts (Steam + Epic)",
                "Warm client & sandboxed checkout",
                flags.storefronts,
            ),
            (
                "auto_upscaling",
                "Auto Upscaling & Safe Mode",
                "GPU-aware DLSS / FSR 4 / XeSS",
                flags.auto_upscaling,
            ),
            (
                "aio_media_hub",
                "AIO Media Hub (Jellyfin + Moonfin)",
                "Hardware transcoding & legal IPTV",
                flags.aio_media_hub,
            ),
            (
                "couch_ai",
                "Couch AI (Hermes + Bonsai 2)",
                "Local assistant, unloads VRAM on game launch",
                flags.couch_ai,
            ),
            (
                "holyarrs",
                "HolyArrs Automation",
                "Rootless Podman bound to 127.0.0.1:6262",
                flags.holyarrs,
            ),
            (
                "desktop_mode",
                "Desktop Mode (Hyprland)",
                "One-shot greetd switch to desktop",
                flags.desktop_mode,
            ),
            (
                "windows_mode",
                "Windows Mode (4K DRM VFIO)",
                "Isolated Win11 VM with Atrium .exe shell",
                flags.windows_mode,
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .children(items.into_iter().map(|(id, title, desc, enabled)| {
                div()
                    .px(px(18.0))
                    .py(px(13.0))
                    .rounded(px(14.0))
                    .bg(theme::white_alpha(0x0c))
                    .border_1()
                    .border_color(theme::white_alpha(0x14))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_feature_flag(id, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(desc),
                            ),
                    )
                    .child(theme::toggle_switch(enabled))
            }))
    }

    fn render_profiles_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(info_row(
                "Active Profile",
                "1:1 isolated Linux home directory & PipeWire session",
                &self.active_profile,
                true,
            ))
            .child(info_row(
                "Controller PIN (PAM)",
                "4-button Argon2id sequence with 5-attempt lockout",
                "libpam_atrium_pin.so",
                true,
            ))
            .child(info_row(
                "OS Login Policy",
                "Steam and Epic are strictly blocked from OS authentication",
                "Enforced",
                true,
            ))
            .child(
                div()
                    .pt(px(8.0))
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(11.0))
                            .rounded(px(999.0))
                            .bg(rgb(TEXT_PRIMARY))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(BG_VOID))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.router.navigate(ShellRoute::Greeter, Instant::now());
                                    cx.notify();
                                }),
                            )
                            .child("Switch Profile"),
                    )
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(11.0))
                            .rounded(px(999.0))
                            .bg(theme::white_alpha(0x16))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.router.navigate(ShellRoute::Onboarding, Instant::now());
                                    cx.notify();
                                }),
                            )
                            .child("Re-run First-Boot Setup"),
                    ),
            )
    }
}

fn setting_row(title: &str, subtitle: &str, control: impl IntoElement) -> impl IntoElement {
    div()
        .w_full()
        .px(px(18.0))
        .py(px(14.0))
        .rounded(px(14.0))
        .bg(theme::white_alpha(0x0c))
        .border_1()
        .border_color(theme::white_alpha(0x14))
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .gap(px(16.0))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(subtitle.to_string()),
                ),
        )
        .child(div().flex_none().child(control))
}

fn info_row(title: &str, subtitle: &str, badge: &str, ok: bool) -> impl IntoElement {
    setting_row(
        title,
        subtitle,
        div()
            .px(px(12.0))
            .py(px(5.0))
            .rounded(px(999.0))
            .bg(if ok {
                rgba(0x34d39922)
            } else {
                rgba(0xfbbf2422)
            })
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if ok { STATUS_OK } else { STATUS_WARN }))
            .child(badge.to_string()),
    )
}

fn clickable_toggle_row(
    title: &str,
    subtitle: &str,
    enabled: bool,
    cx: &mut Context<AtriumShellView>,
    on_toggle: impl Fn(&mut AtriumShellView) + 'static,
) -> impl IntoElement {
    div()
        .px(px(18.0))
        .py(px(14.0))
        .rounded(px(14.0))
        .bg(theme::white_alpha(0x0c))
        .border_1()
        .border_color(theme::white_alpha(0x14))
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                on_toggle(this);
                this.last_cue = Some(UiCue::FocusTick);
                cx.notify();
            }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(subtitle.to_string()),
                ),
        )
        .child(theme::toggle_switch(enabled))
}

fn stepper_button(
    label: &'static str,
    cx: &mut Context<AtriumShellView>,
    on_step: impl Fn(&mut AtriumShellView) + 'static,
) -> impl IntoElement {
    div()
        .size(px(34.0))
        .rounded(px(999.0))
        .bg(theme::white_alpha(0x18))
        .border_1()
        .border_color(theme::white_alpha(0x22))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(18.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(TEXT_PRIMARY))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                on_step(this);
                this.last_cue = Some(UiCue::FocusTick);
                cx.notify();
            }),
        )
        .child(label)
}
