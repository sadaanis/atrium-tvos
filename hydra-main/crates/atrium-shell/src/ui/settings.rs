//! Screen 5 — Settings (Match Reference 5).
//!
//! 2-column Smoked Liquid-Glass layout:
//! - Header: Home & Store icons | `SETTINGS` left; `[Y] Search Settings` pill + gear right.
//! - Left rail (~22%): 8 stacked floating rounded category pills.
//! - Right pane: `[LB]` sub-tabs `[RB]`, 3 equal-width wireframe preview cards (`Auto`, `FSR 4`,
//!   `XeSS` dynamically reflecting `gpu_info`), and wide `68px` full-row setting bars below.

use std::time::Instant;

use atrium_shell::router::{DisplaySubTab, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_settings(
        &mut self,
        category: SettingsCategory,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some("backdrops/hero-glass.webp"),
                22.0,
                true,
                opaque,
            ))
            // Header
            .child(
                div()
                    .relative()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .flex_none()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(18.0))
                            .child(
                                div()
                                    .p(s.px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Home, Instant::now());
                                            v.focus.reset_to("home:hero");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("home", s.px(22.0), false)),
                            )
                            .child(
                                div()
                                    .p(s.px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(
                                                ShellRoute::Store(StoreTab::Featured),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("store:spotlight");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("store", s.px(22.0), false)),
                            )
                            .child(div().w(s.px(1.0)).h(s.px(22.0)).bg(theme::border_sheen()))
                            .child(s.title_page(div()).child("SETTINGS")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(18.0))
                            .child(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(16.0))
                                    .py(s.px(8.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.open_overlay(
                                                OverlayMode::GlobalSearch,
                                                "search:input",
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(components::controller_badge("Y", s))
                                    .child(
                                        s.caption_meta(div())
                                            .text_color(theme::text_secondary())
                                            .child("Search Settings"),
                                    )
                                    .child(theme::icon_svg("search", s.px(16.0), false)),
                            )
                            .child(theme::icon_svg("settings", s.px(22.0), true)),
                    ),
            )
            // 2-Column Body
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(24.0))
                    .flex()
                    .flex_row()
                    .gap(s.gutter_lg())
                    // Left Category Rail (~22%)
                    .child(
                        div()
                            .w(s.px(264.0))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .children(SettingsCategory::ALL.into_iter().enumerate().map(
                                |(idx, cat)| {
                                    let active = cat == category;
                                    let fid = format!("settings:cat:{idx}");
                                    let focused = active || self.focus.is_focused(&fid);
                                    components::apply_focus_border(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .w_full()
                                            .h(s.px(54.0))
                                            .px(s.px(18.0))
                                            .when(active, |d| d.bg(theme::surface_elevated(opaque)))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.router.navigate(
                                                        ShellRoute::Settings(cat),
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to(format!("settings:cat:{idx}"));
                                                    cx.notify();
                                                }),
                                            )
                                            .child(theme::icon_svg(
                                                cat.icon_name(),
                                                s.px(19.0),
                                                active,
                                            ))
                                            .child(
                                                div()
                                                    .text_size(s.px(15.0))
                                                    .font_weight(if active {
                                                        FontWeight::SEMIBOLD
                                                    } else {
                                                        FontWeight::MEDIUM
                                                    })
                                                    .text_color(if active {
                                                        theme::text_primary()
                                                    } else {
                                                        theme::text_secondary()
                                                    })
                                                    .child(cat.label()),
                                            ),
                                        focused,
                                    )
                                },
                            )),
                    )
                    // Right Content Pane
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap(s.px(18.0))
                            .child(match category {
                                SettingsCategory::DisplayAndUpscaling => self
                                    .render_settings_display(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::AudioAndTvControl => {
                                    self.render_settings_audio(s, opaque, cx).into_any_element()
                                }
                                SettingsCategory::Controllers => self
                                    .render_settings_controllers(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::Accounts => self
                                    .render_settings_accounts(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::MediaHub => {
                                    self.render_settings_media(s, opaque, cx).into_any_element()
                                }
                                SettingsCategory::AntiCheat => self
                                    .render_settings_anticheat(s, opaque, cx)
                                    .into_any_element(),
                                SettingsCategory::CouchAi => {
                                    self.render_settings_ai(s, opaque, cx).into_any_element()
                                }
                                SettingsCategory::System => self
                                    .render_settings_system(s, opaque, cx)
                                    .into_any_element(),
                            }),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ("A", "Select"),
                    ("B", "Back"),
                    ("X", "Reset"),
                    ("Y", "Search"),
                ],
                s,
                opaque,
            ))
    }

    fn render_settings_display(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let gpu_vendor = self
            .gpu_info
            .as_ref()
            .map(|g| format!("{:?}", g.vendor))
            .unwrap_or_else(|| "Auto-Detected".to_string());
        let fps_labels = ["60 Hz", "90 Hz", "120 Hz", "144 Hz"];
        let refresh = fps_labels[self.fps_cap_idx.min(fps_labels.len() - 1)];

        let cards = [
            (
                "Auto",
                "Dynamically balances image quality and performance based on GPU load.",
                "diagrams/wireframe-auto.svg",
            ),
            (
                "FSR 4",
                "Temporal upscaling with crisp motion stability and edge recovery.",
                "diagrams/wireframe-fsr4.svg",
            ),
            (
                "XeSS",
                "Hardware-accelerated super sampling with sharp fine detail.",
                "diagrams/wireframe-xess.svg",
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            // [LB] sub-tabs [RB]
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(10.0))
                    .child(components::controller_badge("LB", s))
                    .children(DisplaySubTab::ALL.into_iter().map(|tab| {
                        let active = tab == self.display_sub_tab;
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .px(s.px(20.0))
                                .py(s.px(8.0))
                                .when(active, |d| d.bg(theme::surface_elevated(opaque)))
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.display_sub_tab = tab;
                                        cx.notify();
                                    }),
                                )
                                .text_size(s.px(14.0))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active {
                                    theme::text_primary()
                                } else {
                                    theme::text_secondary()
                                })
                                .child(tab.label()),
                            active,
                        )
                    }))
                    .child(components::controller_badge("RB", s)),
            )
            // 3 Wireframe Preview Cards
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children(cards.into_iter().enumerate().map(
                        |(idx, (title, desc, diagram))| {
                            let selected = self.upscaler_idx == idx;
                            components::apply_focus_border(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .flex_1()
                                    .min_w_0()
                                    .h(s.px(244.0))
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.upscaler_idx = idx;
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(s.px(144.0))
                                            .overflow_hidden()
                                            .bg(theme::surface_inset())
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(theme::diagram_svg(
                                                diagram,
                                                s.px(190.0),
                                                s.px(108.0),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .p(s.px(16.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(6.0))
                                            .child(s.title_card(div()).child(title))
                                            .child(
                                                div()
                                                    .text_size(s.px(13.0))
                                                    .line_height(s.px(18.0))
                                                    .text_color(theme::text_secondary())
                                                    .child(desc),
                                            ),
                                    ),
                                selected,
                            )
                        },
                    )),
            )
            // Wide 68px Setting Rows
            .child(self.setting_toggle_row(
                "shield",
                "Anti-Cheat Safe Mode",
                Some(&format!("Active GPU profile: {gpu_vendor}")),
                self.anticheat_safe_mode,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.anticheat_safe_mode = !v.anticheat_safe_mode;
                    cx.notify();
                },
            ))
            .child(self.setting_value_row(
                "refresh",
                "Refresh Rate",
                refresh,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.fps_cap_idx = (v.fps_cap_idx + 1) % 4;
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "motion",
                "Reduced Motion",
                None,
                self.router.policy.reduced_motion,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.policy.reduced_motion = !v.router.policy.reduced_motion;
                    v.wizard.flags.reduced_motion = v.router.policy.reduced_motion;
                    cx.notify();
                },
            ))
    }

    fn render_settings_audio(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Audio & TV Control"))
            .child(self.setting_value_row(
                "volume",
                "Master Output Volume",
                &format!("{}%", self.volume_pct),
                s,
                opaque,
                cx,
                |v, cx| {
                    v.volume_pct = (v.volume_pct + 10) % 110;
                    cx.notify();
                },
            ))
            .child(self.setting_value_row(
                "headphones",
                "Active Audio Output",
                self.audio_outputs[self.audio_output_idx % self.audio_outputs.len()],
                s,
                opaque,
                cx,
                |v, cx| {
                    v.audio_output_idx = (v.audio_output_idx + 1) % v.audio_outputs.len();
                    cx.notify();
                },
            ))
            .child(
                self.setting_action_row(
                    "bridge",
                    "Atrium Bridge (ESP32)",
                    self.telemetry
                        .esp32_device
                        .as_ref()
                        .map(|d| format!("Detected: {}", d.board_label))
                        .unwrap_or_else(|| {
                            "Plug in an ESP32 over USB-C to flash firmware".to_string()
                        }),
                    "Open Flasher",
                    s,
                    opaque,
                    cx,
                    |v, cx| {
                        v.open_overlay(OverlayMode::BridgeModal, "bridge:flash", cx);
                    },
                ),
            )
    }

    fn render_settings_controllers(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let controller_name = self
            .telemetry
            .primary_controller_name
            .clone()
            .unwrap_or_else(|| "No Controller Connected".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Controllers & Input Mapping"))
            .child(self.setting_action_row(
                "gamepad",
                &controller_name,
                format!("Connected devices: {}", self.telemetry.controller_count),
                "Edit Mapping",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.open_overlay(OverlayMode::ExpandedSidebar, "sidebar:nav:2", cx);
                },
            ))
            .child(self.setting_value_row(
                "sliders",
                "Active Mapping Profile",
                self.active_input_profile,
                s,
                opaque,
                cx,
                |v, cx| {
                    v.active_input_profile = match v.active_input_profile {
                        "Standard Console" => "Dual-Stick Shooter",
                        "Dual-Stick Shooter" => "Media Remote",
                        _ => "Standard Console",
                    };
                    cx.notify();
                },
            ))
    }

    fn render_settings_accounts(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                s.title_card(div())
                    .child("Console Profiles & Store Accounts"),
            )
            .child(self.setting_action_row(
                "user",
                "Active Console Profile",
                self.active_profile.clone(),
                "Switch Profile",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::Greeter, Instant::now());
                    v.focus.reset_to("greeter:profile:0");
                    cx.notify();
                },
            ))
            .child(self.setting_action_row(
                "steam",
                "Steam Account",
                "Linked inside your session after sign-in".to_string(),
                "Manage",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.set_toast("Steam linking opens inside your active profile");
                    cx.notify();
                },
            ))
            .child(self.setting_action_row(
                "epic",
                "Epic Games Account",
                "Linked inside your session after sign-in".to_string(),
                "Manage",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.set_toast("Epic linking opens inside your active profile");
                    cx.notify();
                },
            ))
    }

    fn render_settings_media(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Media Hub & Live TV"))
            .child(self.setting_toggle_row(
                "tv",
                "All-in-One Media Hub",
                Some("Jellyfin, Moonfin, and Live TV EPG"),
                self.wizard.flags.aio_media_hub,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("aio_media_hub", cx),
            ))
            .child(self.setting_toggle_row(
                "automation",
                "Media Automation Stack",
                Some("Optional local library automation"),
                self.wizard.flags.holyarrs,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("holyarrs", cx),
            ))
            .child(
                self.setting_value_row(
                    "cpu",
                    "Hardware Video Decode",
                    self.hwaccel_label
                        .as_deref()
                        .unwrap_or("Auto (VA-API / QSV / NVDEC)"),
                    s,
                    opaque,
                    cx,
                    |_v, _cx| {},
                ),
            )
    }

    fn render_settings_anticheat(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let readiness = self
            .eac_diag
            .as_ref()
            .map(|d| {
                if d.ready {
                    "Hardware Ready".to_string()
                } else {
                    format!("{} check(s) require attention", d.failed_count)
                }
            })
            .unwrap_or_else(|| "Run check to inspect Secure Boot, TPM 2.0, and IOMMU".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Anti-Cheat Mode (EAC Linux v2)"))
            .child(self.setting_action_row(
                "shield",
                "Guided Anti-Cheat Setup",
                readiness,
                "Open Wizard",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::EacMode, Instant::now());
                    v.focus.reset_to("eac:enable");
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "shield",
                "Auto-Switch on Protected Games",
                None,
                self.wizard.flags.guided_eac_v2,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("guided_eac_v2", cx),
            ))
    }

    fn render_settings_ai(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tier = self
            .couch_ai_tier_label
            .clone()
            .unwrap_or_else(|| "Auto-detected by RAM".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("Couch AI Assistant"))
            .child(self.setting_toggle_row(
                "mic",
                "Enable Local Voice Control",
                Some("Automatically unloads VRAM when a game launches"),
                self.wizard.flags.couch_ai,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("couch_ai", cx),
            ))
            .child(self.setting_value_row(
                "waveform",
                "Selected Model Tier",
                &tier,
                s,
                opaque,
                cx,
                |_v, _cx| {},
            ))
    }

    fn render_settings_system(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.title_card(div()).child("System & Storage"))
            .child(self.setting_action_row(
                "download",
                "Downloads & Shared Storage",
                format!("{} GB free", self.telemetry.storage_free_gb),
                "Open Manager",
                s,
                opaque,
                cx,
                |v, cx| {
                    v.router.navigate(ShellRoute::Downloads, Instant::now());
                    v.focus.reset_to("downloads:pause");
                    cx.notify();
                },
            ))
            .child(self.setting_toggle_row(
                "desktop",
                "Desktop Mode",
                Some("One-click switch to Atrium Desktop"),
                self.wizard.flags.desktop_mode,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("desktop_mode", cx),
            ))
            .child(self.setting_toggle_row(
                "windows",
                "Windows Mode",
                Some("On-demand Windows VM for 4K DRM streaming"),
                self.wizard.flags.windows_mode,
                s,
                opaque,
                cx,
                |v, cx| v.toggle_feature_flag("windows_mode", cx),
            ))
            .child(self.setting_value_row(
                "gauge",
                "Power Profile",
                self.power_profile,
                s,
                opaque,
                cx,
                |v, cx| {
                    let next = match v.power_profile {
                        "quiet" => "balanced",
                        "balanced" => "performance",
                        _ => "quiet",
                    };
                    v.set_power_profile(next, cx);
                },
            ))
    }

    #[allow(clippy::too_many_arguments)]
    fn setting_toggle_row(
        &self,
        icon: &str,
        title: &str,
        subtitle: Option<&str>,
        enabled: bool,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_toggle: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .w_full()
            .min_h(s.px(66.0))
            .px(s.px(22.0))
            .py(s.px(14.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |v, _, _, cx| on_toggle(v, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(14.0))
                    .child(theme::icon_svg(icon, s.px(20.0), false))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(2.0))
                            .child(
                                div()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(title.to_string()),
                            )
                            .when(subtitle.is_some(), |d| {
                                d.child(
                                    s.caption_meta(div())
                                        .child(subtitle.unwrap_or_default().to_string()),
                                )
                            }),
                    ),
            )
            .child(components::monochrome_toggle(enabled, false, s))
    }

    #[allow(clippy::too_many_arguments)]
    fn setting_value_row(
        &self,
        icon: &str,
        title: &str,
        value: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .w_full()
            .h(s.px(66.0))
            .px(s.px(22.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |v, _, _, cx| on_click(v, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(14.0))
                    .child(theme::icon_svg(icon, s.px(20.0), false))
                    .child(
                        div()
                            .text_size(s.px(16.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .child(title.to_string()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(8.0))
                    .child(
                        div()
                            .text_size(s.px(15.0))
                            .font_weight(FontWeight::MEDIUM)
                            .font_features(theme::tabular_nums())
                            .text_color(theme::text_primary())
                            .child(value.to_string()),
                    )
                    .child(theme::icon_svg("chevron-down", s.px(16.0), false)),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn setting_action_row(
        &self,
        icon: &str,
        title: &str,
        subtitle: String,
        action_label: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .w_full()
            .min_h(s.px(68.0))
            .px(s.px(22.0))
            .py(s.px(14.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(14.0))
                    .child(theme::icon_svg(icon, s.px(20.0), false))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(2.0))
                            .child(
                                div()
                                    .text_size(s.px(16.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(title.to_string()),
                            )
                            .child(s.caption_meta(div()).child(subtitle)),
                    ),
            )
            .child(
                components::glass_pill_button(action_label, None, false, s, opaque)
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| on_click(v, cx)),
                    ),
            )
    }
}
