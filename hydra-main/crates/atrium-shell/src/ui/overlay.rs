//! Screen 6 — Quick In-Game Overlay (Match Reference 6).
//!
//! Fixes:
//! - Bottom icon dock gets `28px` clearance above screen edge (never clips).
//! - Audio Mixer vertical sliders are crisp `6px` visible tracks with `14px` thumbs, wired
//!   to real PipeWire volume via `launcher::set_system_volume`.
//! - Audio output pill cycles real `self.telemetry.audio_sinks` via `launcher::set_default_audio_sink`.

use std::time::Instant;

use atrium_shell::launcher;
use atrium_shell::router::{OverlayMode, ShellRoute};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_quick_overlay(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let pad_name = self
            .telemetry
            .primary_controller_name
            .clone()
            .unwrap_or_else(|| "No Controller".to_string());
        let pad_status = if self.telemetry.controller_count > 0 {
            format!("{} Connected", self.telemetry.controller_count)
        } else {
            "Press pairing button to connect".to_string()
        };
        let battery_label = self.telemetry.controller_battery_pct.map_or_else(
            || "USB / AC Powered".to_string(),
            |p| format!("{p}% battery"),
        );

        let temp_kpi = self
            .telemetry
            .temp_celsius
            .map_or_else(|| "—°C".to_string(), |t| format!("{t}°C"));
        let cpu_kpi = self
            .telemetry
            .cpu_pct
            .map_or_else(|| "—%".to_string(), |c| format!("{c}%"));
        let ram_kpi = self
            .telemetry
            .ram_used_gib
            .map_or_else(|| "— GB".to_string(), |r| format!("{r:.1} GB"));
        let fps_kpi = ["60", "90", "120", "144"][self.fps_cap_idx.min(3)];
        let upscaler_kpi = self.active_upscaler_label();
        let output_name = self
            .telemetry
            .audio_sinks
            .get(self.audio_output_idx)
            .or_else(|| self.telemetry.audio_sinks.first())
            .map(|k| k.label.clone())
            .unwrap_or_else(|| "System Default".to_string());

        let dock_items = [
            ("home", "Home"),
            ("gauge", "Performance"),
            ("gamepad", "Controls"),
            ("users", "Party"),
            ("sparkle", "AI"),
            ("power", "Power"),
        ];

        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .justify_end()
            .bg(linear_gradient(
                180.0,
                linear_color_stop(theme::transparent(), 0.28),
                linear_color_stop(gpui::rgb(theme::BG_BASE), 0.92),
            ))
            .child(
                div()
                    .w_full()
                    .px(s.margin_x())
                    .pb(s.px(28.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(22.0))
                    // 3 equal-height widget cards
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            // 1. CONTROLLER
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .flex_1()
                                    .h(s.px(206.0))
                                    .p(s.px(22.0))
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(s.micro_label(div()).child("CONTROLLER"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(18.0))
                                            .child(theme::icon_svg("gamepad", s.px(52.0), true))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(4.0))
                                                    .child(s.title_card(div()).child(pad_name))
                                                    .child(s.caption_meta(div()).child(pad_status))
                                                    .child(
                                                        div()
                                                            .pt(s.px(2.0))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(s.px(6.0))
                                                            .child(theme::icon_svg(
                                                                "battery",
                                                                s.px(15.0),
                                                                false,
                                                            ))
                                                            .child(
                                                                s.caption_meta(div())
                                                                    .font_features(
                                                                        theme::tabular_nums(),
                                                                    )
                                                                    .child(battery_label),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    .child(div().h(s.px(4.0))),
                            )
                            // 2. PERFORMANCE
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .flex_1()
                                    .h(s.px(206.0))
                                    .p(s.px(22.0))
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(s.micro_label(div()).child("PERFORMANCE"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_start()
                                            .justify_around()
                                            .child(kpi_block(fps_kpi, "FPS CAP", s))
                                            .child(kpi_block(&temp_kpi, "TEMP", s))
                                            .child(kpi_block(upscaler_kpi, "UPSCALER", s)),
                                    )
                                    .child(
                                        div()
                                            .pt(s.px(12.0))
                                            .border_t_1()
                                            .border_color(theme::border_chrome())
                                            .flex()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .text_size(s.px(14.0))
                                                    .font_features(theme::tabular_nums())
                                                    .text_color(theme::text_secondary())
                                                    .child(format!(
                                                        "CPU {cpu_kpi}  •  RAM {ram_kpi}"
                                                    )),
                                            ),
                                    ),
                            )
                            // 3. AUDIO MIXER
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .flex_1()
                                    .h(s.px(206.0))
                                    .p(s.px(22.0))
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(s.micro_label(div()).child("AUDIO MIXER"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .justify_around()
                                            .items_center()
                                            .child(
                                                slider_col(
                                                    "Game",
                                                    self.volume_pct as f32 / 100.0,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|v, _, _, cx| {
                                                        v.volume_pct = (v.volume_pct + 15) % 105;
                                                        launcher::set_system_volume(v.volume_pct);
                                                        cx.notify();
                                                    }),
                                                ),
                                            )
                                            .child(
                                                slider_col(
                                                    "Party",
                                                    self.party_volume_pct as f32 / 100.0,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|v, _, _, cx| {
                                                        v.party_volume_pct =
                                                            (v.party_volume_pct + 15) % 105;
                                                        cx.notify();
                                                    }),
                                                ),
                                            )
                                            .child(
                                                slider_col(
                                                    "Mic",
                                                    self.mic_volume_pct as f32 / 100.0,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|v, _, _, cx| {
                                                        v.mic_volume_pct =
                                                            (v.mic_volume_pct + 15) % 105;
                                                        cx.notify();
                                                    }),
                                                ),
                                            ),
                                    )
                                    .child(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .w_full()
                                            .py(s.px(6.0))
                                            .px(s.px(14.0))
                                            .flex()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    if !v.telemetry.audio_sinks.is_empty() {
                                                        v.audio_output_idx = (v.audio_output_idx
                                                            + 1)
                                                            % v.telemetry.audio_sinks.len();
                                                        let sink = v.telemetry.audio_sinks
                                                            [v.audio_output_idx]
                                                            .clone();
                                                        launcher::set_default_audio_sink(&sink.id);
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .text_color(theme::text_primary())
                                                    .truncate()
                                                    .child(format!("Output: {output_name}")),
                                            ),
                                    ),
                            ),
                    )
                    // Bottom Dock + Edge Prompts
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            // Left edge prompts
                            .child(
                                div()
                                    .w(s.px(260.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(16.0))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Confirm, "Select"),
                                        &self.input,
                                        s,
                                    ))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Back, "Resume"),
                                        &self.input,
                                        s,
                                    ))
                                    .child(components::action_prompt(
                                        ActionPrompt::new(UiAction::Options, "Options"),
                                        &self.input,
                                        s,
                                    )),
                            )
                            // Centered PS5-style rounded frosted dock
                            .child(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(14.0))
                                    .py(s.px(8.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .children(dock_items.into_iter().enumerate().map(
                                        |(idx, (icon, _label))| {
                                            let active = self.overlay_dock_idx == idx;
                                            let fid = format!("overlay:dock:{idx}");
                                            let focused = self.focus.is_focused(&fid);
                                            components::apply_focus_border(
                                                components::apply_selected_surface(
                                                    div()
                                                        .size(s.px(44.0))
                                                        .rounded(s.r_pill())
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer(),
                                                    active && !focused,
                                                    opaque,
                                                ),
                                                focused,
                                            )
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.overlay_dock_idx = idx;
                                                    match idx {
                                                        0 => {
                                                            v.close_overlay(cx);
                                                            v.router.navigate(
                                                                ShellRoute::Home,
                                                                Instant::now(),
                                                            );
                                                            v.focus.reset_to("home:hero");
                                                        }
                                                        1 => {
                                                            v.sidebar_nav_idx = 0;
                                                            v.open_overlay(
                                                                OverlayMode::ExpandedSidebar,
                                                                "sidebar:nav:0",
                                                                cx,
                                                            );
                                                        }
                                                        2 => {
                                                            v.sidebar_nav_idx = 2;
                                                            v.open_overlay(
                                                                OverlayMode::ExpandedSidebar,
                                                                "sidebar:nav:2",
                                                                cx,
                                                            );
                                                        }
                                                        3 | 4 => {
                                                            v.open_overlay(
                                                                OverlayMode::PartyVoiceAndAi,
                                                                "ai:input",
                                                                cx,
                                                            );
                                                        }
                                                        _ => {
                                                            v.sidebar_nav_idx = 5;
                                                            v.open_overlay(
                                                                OverlayMode::ExpandedSidebar,
                                                                "sidebar:nav:5",
                                                                cx,
                                                            );
                                                        }
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .child(theme::icon_svg(icon, s.px(22.0), active))
                                        },
                                    )),
                            )
                            // Right clock
                            .child(
                                div()
                                    .w(s.px(260.0))
                                    .flex()
                                    .justify_end()
                                    .text_size(s.px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(self.telemetry.clock_label.clone()),
                            ),
                    ),
            )
    }
}

fn kpi_block(value: &str, label: &str, s: Scale) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(s.px(3.0))
        .child(
            div()
                .text_size(s.px(26.0))
                .font_weight(FontWeight::BOLD)
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(value.to_string()),
        )
        .child(s.micro_label(div()).child(label.to_string()))
}

fn slider_col(label: &str, frac: f32, s: Scale) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(s.px(8.0))
        .child(components::monochrome_slider_v(frac, 66.0, s))
        .child(s.caption_meta(div()).child(label.to_string()))
}
