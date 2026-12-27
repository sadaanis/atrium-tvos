//! Screen 7 — Expanded In-Game Sidebar with 6 Distinct Panels (Match Ref 7).
//!
//! Fixes:
//! - Clicking ANY sidebar section (`Performance`, `Upscaling`, `Controls`, `Audio`,
//!   `TV & Bridge`, `Power`) switches the right-hand panel immediately.
//! - `Controls` renders the full `760x360` `diagrams/gamepad-diagram.svg` with actual orthogonal
//!   SVG leader lines, anchor dots, and tightly-positioned callout pills.
//! - Active game title reads from real `self.library_items` (never fake hardcoded games).

use std::process::Command;

use atrium_shell::launcher;
use atrium_shell::router::OverlayMode;
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_expanded_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let game_title = self
            .library_items
            .get(self.hero_index)
            .or_else(|| self.library_items.first())
            .map(|it| it.title.clone())
            .unwrap_or_else(|| "Atrium Console".to_string());

        let nav_items = [
            ("gauge", "Performance"),
            ("monitor", "Upscaling"),
            ("gamepad", "Controls"),
            ("volume", "Audio"),
            ("tv", "TV & Bridge"),
            ("power", "Power"),
        ];
        let fps_val = [60u32, 90, 120, 144][self.fps_cap_idx.min(3)];
        let fps_frac = (self.fps_cap_idx as f32 + 1.0) / 4.0;
        let tdp_frac = ((self.tdp_watts as f32 - 5.0) / 35.0).clamp(0.0, 1.0);
        let battery = self
            .telemetry
            .controller_battery_pct
            .map_or_else(|| "AC".to_string(), |b| format!("{b}%"));
        let pad_short = self
            .telemetry
            .primary_controller_name
            .as_deref()
            .unwrap_or("Controller");

        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .justify_between()
            .bg(theme::scrim_overlay_vignette())
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(32.0))
                    .flex()
                    .flex_row()
                    .gap(s.gutter_lg())
                    // Left detached sidebar (~23%)
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .w(s.px(276.0))
                            .h_full()
                            .p(s.px(22.0))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(22.0))
                                    // Brand header
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .child(theme::atrium_triangle(s.px(26.0)))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        s.micro_label(div())
                                                            .child("IN-GAME OVERLAY"),
                                                    )
                                                    .child(
                                                        s.title_card(div())
                                                            .truncate()
                                                            .child(game_title),
                                                    ),
                                            ),
                                    )
                                    // Vertical nav — single focus ring invariant
                                    .child(div().flex().flex_col().gap(s.px(6.0)).children(
                                        nav_items.into_iter().enumerate().map(
                                            |(idx, (icon, label))| {
                                                let active = self.sidebar_nav_idx == idx;
                                                let fid = format!("sidebar:nav:{idx}");
                                                let focused = self.focus.is_focused(&fid);
                                                components::apply_focus_border(
                                                    components::apply_selected_surface(
                                                        div()
                                                            .w_full()
                                                            .h(s.px(44.0))
                                                            .px(s.px(14.0))
                                                            .rounded(s.r_tag())
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(s.px(12.0))
                                                            .cursor_pointer()
                                                            .on_mouse_down(
                                                                gpui::MouseButton::Left,
                                                                cx.listener(move |v, _, _, cx| {
                                                                    v.sidebar_nav_idx = idx;
                                                                    v.focus.set(format!(
                                                                        "sidebar:nav:{idx}"
                                                                    ));
                                                                    cx.notify();
                                                                }),
                                                            )
                                                            .child(theme::icon_svg(
                                                                icon,
                                                                s.px(18.0),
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
                                                                    .child(label),
                                                            ),
                                                        active && !focused,
                                                        opaque,
                                                    ),
                                                    focused,
                                                )
                                            },
                                        ),
                                    )),
                            )
                            // Bottom sliders + battery footer
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(14.0))
                                    .pt(s.px(14.0))
                                    .border_t_1()
                                    .border_color(theme::border_chrome())
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(6.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.fps_cap_idx = (v.fps_cap_idx + 1) % 4;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .justify_between()
                                                    .child(
                                                        s.caption_meta(div()).child("Frame Limit"),
                                                    )
                                                    .child(
                                                        s.caption_meta(div())
                                                            .font_features(theme::tabular_nums())
                                                            .text_color(theme::text_primary())
                                                            .child(format!("{fps_val} FPS")),
                                                    ),
                                            )
                                            .child(components::monochrome_slider_h(
                                                fps_frac, 230.0, s,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(6.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.tdp_watts = if v.tdp_watts >= 35 {
                                                        10
                                                    } else {
                                                        v.tdp_watts + 5
                                                    };
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .justify_between()
                                                    .child(s.caption_meta(div()).child("TDP Limit"))
                                                    .child(
                                                        s.caption_meta(div())
                                                            .font_features(theme::tabular_nums())
                                                            .text_color(theme::text_primary())
                                                            .child(format!("{} W", self.tdp_watts)),
                                                    ),
                                            )
                                            .child(components::monochrome_slider_h(
                                                tdp_frac, 230.0, s,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .pt(s.px(6.0))
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(s.px(8.0))
                                                    .child(theme::icon_svg(
                                                        "gamepad",
                                                        s.px(16.0),
                                                        false,
                                                    ))
                                                    .child(
                                                        s.caption_meta(div())
                                                            .truncate()
                                                            .child(pad_short.to_string()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(s.px(6.0))
                                                    .child(
                                                        s.caption_meta(div())
                                                            .font_features(theme::tabular_nums())
                                                            .child(battery),
                                                    )
                                                    .child(theme::icon_svg(
                                                        "battery",
                                                        s.px(15.0),
                                                        false,
                                                    )),
                                            ),
                                    ),
                            ),
                    )
                    // Right panel dynamically reflects `self.sidebar_nav_idx`
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(s.px(32.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(22.0))
                            .child(match self.sidebar_nav_idx {
                                0 => self
                                    .render_sidebar_performance(s, opaque, cx)
                                    .into_any_element(),
                                1 => self
                                    .render_sidebar_upscaling(s, opaque, cx)
                                    .into_any_element(),
                                2 => self
                                    .render_sidebar_controls(s, opaque, cx)
                                    .into_any_element(),
                                3 => self.render_sidebar_audio(s, opaque, cx).into_any_element(),
                                4 => self.render_sidebar_bridge(s, opaque, cx).into_any_element(),
                                _ => self.render_sidebar_power(s, opaque, cx).into_any_element(),
                            }),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Select"),
                    ActionPrompt::new(UiAction::Options, "Reset Profile"),
                    ActionPrompt::new(UiAction::Back, "Resume Game"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }

    fn render_sidebar_performance(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let temp = self
            .telemetry
            .temp_celsius
            .map_or_else(|| "—°C".to_string(), |t| format!("{t}°C"));
        let cpu = self
            .telemetry
            .cpu_pct
            .map_or_else(|| "—%".to_string(), |c| format!("{c}%"));
        let gpu = self
            .telemetry
            .gpu_pct
            .map_or_else(|| "—%".to_string(), |g| format!("{g}%"));
        let ram = self
            .telemetry
            .ram_used_gib
            .map_or_else(|| "— GB".to_string(), |r| format!("{r:.1} GB"));
        let fps = [60u32, 90, 120, 144][self.fps_cap_idx.min(3)];
        let scx_profiles = ["auto", "gaming", "powersave", "lowlatency"];
        let active_scx_mode = self.scx_status.mode.as_str();
        let scx_label = if self.scx_status.active_scheduler.is_empty() {
            "CFS / EEVDF".to_string()
        } else {
            self.scx_status.active_scheduler.clone()
        };

        div()
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            .child(panel_header(
                "PERFORMANCE",
                "Live host telemetry, sparklines, power & scx scheduler profiles",
                s,
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .child(perf_tile("CPU LOAD", &cpu, s, opaque))
                    .child(perf_tile("GPU LOAD", &gpu, s, opaque))
                    .child(perf_tile("TEMP", &temp, s, opaque))
                    .child(perf_tile("MEMORY", &ram, s, opaque))
                    .child(perf_tile("FPS CAP", &format!("{fps}"), s, opaque)),
            )
            // Live monochrome CPU/GPU sparkline bars
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .child(sparkline_card(
                        "CPU UTILIZATION HISTORY",
                        &self.cpu_history,
                        &cpu,
                        s,
                        opaque,
                    ))
                    .child(sparkline_card(
                        "GPU UTILIZATION HISTORY",
                        &self.gpu_history,
                        &gpu,
                        s,
                        opaque,
                    )),
            )
            // scx Scheduler Profile selector
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(20.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(2.0))
                                    .child(s.title_card(div()).child("scx Scheduler Profile"))
                                    .child(
                                        s.caption_meta(div()).child(format!("Active: {scx_label}")),
                                    ),
                            )
                            .child(components::badge_pill(
                                if self.scx_status.available {
                                    "scxctl Ready"
                                } else {
                                    "Standard Kernel"
                                },
                                self.scx_status.available,
                                s,
                            )),
                    )
                    .child(div().flex().flex_row().gap(s.px(8.0)).children(
                        scx_profiles.into_iter().map(|mode| {
                            let selected = active_scx_mode.eq_ignore_ascii_case(mode);
                            let mode_owned = mode.to_string();
                            let label = match mode {
                                "lowlatency" => "Low Latency",
                                "powersave" => "Powersave",
                                "gaming" => "Gaming",
                                _ => "Auto",
                            };
                            components::apply_selected_surface(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(16.0))
                                    .py(s.px(7.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.set_scx_profile_async(mode_owned.clone(), cx);
                                        }),
                                    )
                                    .text_size(s.px(13.0))
                                    .font_weight(if selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if selected {
                                        theme::text_primary()
                                    } else {
                                        theme::text_secondary()
                                    })
                                    .child(label),
                                selected,
                                opaque,
                            )
                        }),
                    )),
            )
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(20.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            let next = match v.power_profile {
                                "quiet" => "balanced",
                                "balanced" => "performance",
                                _ => "quiet",
                            };
                            v.set_power_profile(next, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_card(div()).child("Power Profile"))
                            .child(
                                s.caption_meta(div())
                                    .child("Tap to cycle Quiet / Balanced / Performance"),
                            ),
                    )
                    .child(components::badge_pill(
                        &self.power_profile.to_uppercase(),
                        true,
                        s,
                    )),
            )
    }

    fn render_sidebar_upscaling(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut options = vec!["Auto", "FSR 4", "XeSS"];
        if self.gpu_info.as_ref().is_some_and(|g| g.supports_dlss) {
            options.push("DLSS");
        }
        let vrs_supported = self.gpu_info.as_ref().is_some_and(|g| g.supports_vrs_2x2);
        let vrs_note = if vrs_supported {
            "RADV 2×2 Variable Rate Shading for extra GPU headroom."
        } else {
            "Requires AMD RDNA 2+ GPU (RADV driver). Automatically disabled on this GPU."
        };
        div()
            .flex()
            .flex_col()
            .gap(s.px(20.0))
            .child(panel_header(
                "UPSCALING",
                "Per-game temporal & spatial scaling override",
                s,
            ))
            .child(div().flex().flex_row().gap(s.gutter_sm()).children(
                options.into_iter().enumerate().map(|(i, label)| {
                    let selected = self.upscaler_idx == i;
                    components::apply_selected_surface(
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .flex_1()
                            .p(s.px(22.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(6.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.upscaler_idx = i;
                                    cx.notify();
                                }),
                            )
                            .child(s.title_card(div()).child(label))
                            .child(s.caption_meta(div()).child(if selected {
                                "Active"
                            } else {
                                "Click to select"
                            })),
                        selected,
                        opaque,
                    )
                }),
            ))
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(20.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .when(vrs_supported, |d| {
                        d.cursor_pointer().on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.vrs_enabled = !v.vrs_enabled;
                                cx.notify();
                            }),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(3.0))
                            .child(s.title_card(div()).child("Half-Rate Shading (VRS 2×2)"))
                            .child(s.caption_meta(div()).child(vrs_note)),
                    )
                    .child(components::monochrome_toggle(
                        vrs_supported && self.vrs_enabled,
                        false,
                        s,
                    )),
            )
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(20.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.anticheat_safe_mode = !v.anticheat_safe_mode;
                            cx.notify();
                        }),
                    )
                    .child(s.title_card(div()).child("Anti-Cheat Safe Mode"))
                    .child(components::monochrome_toggle(
                        self.anticheat_safe_mode,
                        false,
                        s,
                    )),
            )
    }

    fn render_sidebar_controls(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let profiles = ["Default Console", "Tactical Shooter", "Retro Classics"];
        let active_prof = self.active_input_profile;

        // Exact coordinates aligned to `diagrams/gamepad-outline-lines.svg` viewBox (760x360)
        // Left pills terminate at x=196; right pills start at x=564.
        let left_coords: [(&str, f32); 3] = [("LT", 56.0), ("LB", 110.0), ("L", 200.0)];
        let right_coords: [(&str, f32); 6] = [
            ("RT", 56.0),
            ("RB", 110.0),
            ("Y", 164.0),
            ("X", 214.0),
            ("B", 264.0),
            ("A", 312.0),
        ];

        let binding_for = |btn: &str| -> String {
            self.inputplumber_bindings
                .bindings
                .iter()
                .find(|b| b.button.eq_ignore_ascii_case(btn))
                .map(|b| b.action.clone())
                .unwrap_or_else(|| {
                    match btn {
                        "LT" => "Aim",
                        "LB" => "Tactical",
                        "L" => "Move",
                        "RT" => "Fire",
                        "RB" => "Ping",
                        "Y" => "Weapon",
                        "X" => "Reload",
                        "B" => "Crouch",
                        _ => "Jump",
                    }
                    .to_string()
                })
        };

        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(s.px(16.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(s.px(12.0))
                    .pb(s.px(14.0))
                    .border_b_1()
                    .border_color(theme::border_chrome())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(3.0))
                            .child(s.title_page(div()).child("CONTROLLER MAPPING"))
                            .child(s.caption_meta(div()).child(format!(
                                "InputPlumber Profile  •  {active_prof}  •  Click any callout to rebind"
                            ))),
                    )
                    .child(
                        components::glass_pill_button(
                            "Reset Profile",
                            Some("refresh"),
                            false,
                            s,
                            opaque,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.reset_inputplumber_profile_async(cx);
                            }),
                        ),
                    ),
            )
            // Profile selector pills
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(8.0))
                    .children(profiles.into_iter().map(|pname| {
                        let active = active_prof.eq_ignore_ascii_case(pname);
                        let owned = pname.to_string();
                        components::apply_selected_surface(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .px(s.px(16.0))
                                .py(s.px(6.0))
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.select_inputplumber_profile_async(owned.clone(), cx);
                                    }),
                                )
                                .text_size(s.px(13.0))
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
                                .child(pname),
                            active,
                            opaque,
                        )
                    })),
            )
            // 760x360 live stage: pure SVG outline + orthogonal leader lines underneath + 9 live GPUI callouts
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .w(s.px(760.0))
                            .h(s.px(360.0))
                            .child(theme::diagram_svg(
                                "diagrams/gamepad-outline-lines.svg",
                                s.px(760.0),
                                s.px(360.0),
                            ))
                            .children(left_coords.into_iter().map(|(btn, y)| {
                                let action = binding_for(btn);
                                let b_owned = btn.to_string();
                                div()
                                    .absolute()
                                    .left(s.px(16.0))
                                    .top(s.px(y))
                                    .w(s.px(180.0))
                                    .h(s.px(36.0))
                                    .child(callout_pill(btn, &action, s, opaque, cx, move |v, cx| {
                                        v.cycle_inputplumber_binding_async(b_owned.clone(), cx);
                                    }))
                            }))
                            .children(right_coords.into_iter().map(|(btn, y)| {
                                let action = binding_for(btn);
                                let b_owned = btn.to_string();
                                div()
                                    .absolute()
                                    .left(s.px(564.0))
                                    .top(s.px(y))
                                    .w(s.px(180.0))
                                    .h(s.px(36.0))
                                    .child(callout_pill(btn, &action, s, opaque, cx, move |v, cx| {
                                        v.cycle_inputplumber_binding_async(b_owned.clone(), cx);
                                    }))
                            })),
                    ),
            )
    }

    fn render_sidebar_audio(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sinks = if self.telemetry.audio_sinks.is_empty() {
            vec![]
        } else {
            self.telemetry.audio_sinks.clone()
        };
        div()
            .flex()
            .flex_col()
            .gap(s.px(20.0))
            .child(panel_header("AUDIO", "PipeWire mixer & output devices", s))
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(24.0))
                    .flex()
                    .flex_row()
                    .justify_around()
                    .child(
                        sidebar_v_slider("Game", self.volume_pct, s)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.volume_pct = (v.volume_pct + 10) % 110;
                                    v.set_pipewire_channel_async("game", v.volume_pct, cx);
                                }),
                            ),
                    )
                    .child(
                        sidebar_v_slider("Party", self.party_volume_pct, s)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.party_volume_pct = (v.party_volume_pct + 10) % 110;
                                    v.set_pipewire_channel_async("party", v.party_volume_pct, cx);
                                }),
                            ),
                    )
                    .child(
                        sidebar_v_slider("Mic", self.mic_volume_pct, s)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.mic_volume_pct = (v.mic_volume_pct + 10) % 110;
                                    v.set_pipewire_channel_async("mic", v.mic_volume_pct, cx);
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .child(s.micro_label(div()).child("OUTPUT SINKS"))
                    .when(sinks.is_empty(), |d| {
                        d.child(s.caption_meta(div()).child("Using PipeWire default sink"))
                    })
                    .children(sinks.into_iter().enumerate().map(|(i, sink)| {
                        let active = i == self.audio_output_idx;
                        let sink_id = sink.id.clone();
                        let sink_label = sink.label.clone();
                        components::apply_selected_surface(
                            components::glass_surface(GlassVariant::Card, s, opaque)
                                .w_full()
                                .px(s.px(18.0))
                                .py(s.px(14.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.audio_output_idx = i;
                                        launcher::set_default_audio_sink(&sink_id);
                                        v.set_toast(format!("Switched audio to {sink_label}"));
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    s.body(div())
                                        .text_color(theme::text_primary())
                                        .child(sink.label),
                                )
                                .when(active, |d| {
                                    d.child(components::badge_pill("Active", true, s))
                                }),
                            active,
                            opaque,
                        )
                    })),
            )
    }

    fn render_sidebar_bridge(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let status = self
            .telemetry
            .esp32_device
            .as_ref()
            .map(|d| format!("Connected: {} ({})", d.board_label, d.port_hint))
            .unwrap_or_else(|| "No ESP32 bridge detected on USB-C".to_string());
        div()
            .flex()
            .flex_col()
            .gap(s.px(20.0))
            .child(panel_header(
                "TV & BRIDGE",
                "HDMI-CEC power/volume/input sync & ESP32 hardware bridge",
                s,
            ))
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(22.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(3.0))
                            .child(s.title_card(div()).child("HDMI-CEC Television Control"))
                            .child(
                                s.caption_meta(div())
                                    .child("Sends live CEC frames through /dev/cec0 via cec-ctl."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(s.px(10.0))
                            .children(
                                [
                                    ("power_on", "TV Wake", "power"),
                                    ("standby", "Standby", "moon"),
                                    ("active_source", "HDMI Input", "tv"),
                                    ("vol_down", "Vol -", "volume"),
                                    ("vol_up", "Vol +", "volume"),
                                ]
                                .into_iter()
                                .map(|(act, lbl, ico)| {
                                    let a = act.to_string();
                                    components::glass_pill_button(lbl, Some(ico), false, s, opaque)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.send_cec_command_async(a.clone(), cx);
                                            }),
                                        )
                                }),
                            ),
                    ),
            )
            .child(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .p(s.px(22.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_card(div()).child("Atrium Bridge (ESP32)"))
                            .child(s.caption_meta(div()).child(status)),
                    )
                    .child(
                        components::primary_pill_button("Open Flasher", None, false, false, s)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.open_overlay(OverlayMode::BridgeModal, "bridge:flash", cx);
                                }),
                            ),
                    ),
            )
    }

    fn render_sidebar_power(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(s.px(16.0))
            .child(panel_header("POWER", "Session & console power actions", s))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(12.0))
                    .child(power_action_row(
                        "play",
                        "Resume Game",
                        "Close overlay and return to the active session",
                        s,
                        opaque,
                        cx,
                        |v, cx| v.close_overlay(cx),
                    ))
                    .child(power_action_row(
                        "moon",
                        "Sleep Console",
                        "Suspend via systemd-logind",
                        s,
                        opaque,
                        cx,
                        |v, cx| {
                            std::thread::spawn(|| {
                                let _ = Command::new("systemctl")
                                    .arg("suspend")
                                    .stdin(std::process::Stdio::null())
                                    .stdout(std::process::Stdio::null())
                                    .stderr(std::process::Stdio::null())
                                    .status();
                            });
                            v.set_toast("Entering sleep…");
                            cx.notify();
                        },
                    ))
                    .child(power_action_row(
                        "monitor",
                        "Switch to Desktop Mode",
                        "Open one-shot Hyprland desktop session via atrium-tvd",
                        s,
                        opaque,
                        cx,
                        |v, cx| {
                            v.trigger_desktop_mode_async(cx);
                        },
                    ))
                    .child(power_action_row(
                        "cpu",
                        "Switch to Windows Mode",
                        "Check KVM / VFIO readiness before launching Windows VM",
                        s,
                        opaque,
                        cx,
                        |v, cx| {
                            v.trigger_windows_mode_preflight_async(cx);
                        },
                    ))
                    .child(power_action_row(
                        "refresh",
                        "Reboot",
                        "Restart Atrium TVOS cleanly",
                        s,
                        opaque,
                        cx,
                        |v, cx| {
                            std::thread::spawn(|| {
                                let _ = Command::new("systemctl")
                                    .arg("reboot")
                                    .stdin(std::process::Stdio::null())
                                    .stdout(std::process::Stdio::null())
                                    .stderr(std::process::Stdio::null())
                                    .status();
                            });
                            v.set_toast("Rebooting…");
                            cx.notify();
                        },
                    ))
                    .child(power_action_row(
                        "power",
                        "Shut Down",
                        "Power off the console safely",
                        s,
                        opaque,
                        cx,
                        |v, cx| {
                            std::thread::spawn(|| {
                                let _ = Command::new("systemctl")
                                    .arg("poweroff")
                                    .stdin(std::process::Stdio::null())
                                    .stdout(std::process::Stdio::null())
                                    .stderr(std::process::Stdio::null())
                                    .status();
                            });
                            v.set_toast("Shutting down…");
                            cx.notify();
                        },
                    )),
            )
    }
}

fn panel_header(title: &str, subtitle: &str, s: Scale) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(s.px(4.0))
        .pb(s.px(16.0))
        .border_b_1()
        .border_color(theme::border_chrome())
        .child(s.title_page(div()).child(title.to_string()))
        .child(s.caption_meta(div()).child(subtitle.to_string()))
}

fn perf_tile(label: &str, value: &str, s: Scale, opaque: bool) -> impl IntoElement {
    components::glass_surface(GlassVariant::Card, s, opaque)
        .flex_1()
        .p(s.px(18.0))
        .flex()
        .flex_col()
        .gap(s.px(6.0))
        .child(s.micro_label(div()).child(label.to_string()))
        .child(
            div()
                .text_size(s.px(24.0))
                .font_weight(FontWeight::BOLD)
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(value.to_string()),
        )
}

fn sparkline_card(
    title: &str,
    samples: &[u8],
    current_label: &str,
    s: Scale,
    opaque: bool,
) -> impl IntoElement {
    let mut padded = vec![0u8; 24usize.saturating_sub(samples.len())];
    padded.extend(samples.iter().rev().take(24).rev().copied());
    components::glass_surface(GlassVariant::Card, s, opaque)
        .flex_1()
        .min_w_0()
        .p(s.px(18.0))
        .flex()
        .flex_col()
        .gap(s.px(10.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(s.micro_label(div()).child(title.to_string()))
                .child(
                    s.caption_meta(div())
                        .font_features(theme::tabular_nums())
                        .text_color(theme::text_primary())
                        .child(current_label.to_string()),
                ),
        )
        .child(
            div()
                .w_full()
                .h(s.px(56.0))
                .flex()
                .flex_row()
                .items_end()
                .gap(s.px(3.0))
                .children(padded.into_iter().map(|val| {
                    let h = ((val.min(100) as f32 / 100.0) * 52.0).max(3.0);
                    div().flex_1().h(s.px(h)).rounded(s.px(2.0)).bg(if val > 0 {
                        theme::text_primary()
                    } else {
                        theme::border_chrome()
                    })
                })),
        )
}

fn callout_pill(
    button: &str,
    action: &str,
    s: Scale,
    opaque: bool,
    cx: &mut Context<AtriumShellView>,
    on_click: impl Fn(&mut AtriumShellView, &mut Context<AtriumShellView>) + 'static,
) -> impl IntoElement {
    components::glass_surface(GlassVariant::Pill, s, opaque)
        .w_full()
        .h_full()
        .px(s.px(10.0))
        .border_1()
        .border_color(theme::border_card())
        .flex()
        .flex_row()
        .items_center()
        .gap(s.px(8.0))
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |v, _, _, cx| {
                on_click(v, cx);
            }),
        )
        .child(
            div()
                .w(s.px(22.0))
                .h(s.px(22.0))
                .flex_none()
                .rounded(s.r_pill())
                .border_1()
                .border_color(theme::border_sheen())
                .flex()
                .items_center()
                .justify_center()
                .text_size(s.px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_primary())
                .child(button.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(s.px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_primary())
                .child(action.to_string()),
        )
}

fn sidebar_v_slider(label: &str, pct: u8, s: Scale) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(s.px(10.0))
        .child(components::monochrome_slider_v(
            pct as f32 / 100.0,
            110.0,
            s,
        ))
        .child(
            s.caption_meta(div())
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(format!("{label} {pct}%")),
        )
}

fn power_action_row(
    icon: &str,
    title: &str,
    desc: &str,
    s: Scale,
    opaque: bool,
    cx: &mut Context<AtriumShellView>,
    on_click: impl Fn(&mut AtriumShellView, &mut Context<AtriumShellView>) + 'static,
) -> impl IntoElement {
    components::glass_surface(GlassVariant::Card, s, opaque)
        .w_full()
        .px(s.px(20.0))
        .py(s.px(16.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(s.px(16.0))
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |v, _, _, cx| on_click(v, cx)),
        )
        .child(theme::icon_svg(icon, s.px(22.0), true))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(s.px(2.0))
                .child(s.title_card(div()).child(title.to_string()))
                .child(s.caption_meta(div()).child(desc.to_string())),
        )
}
