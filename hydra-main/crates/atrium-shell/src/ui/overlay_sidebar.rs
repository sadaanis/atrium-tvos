//! Screen 7 — Expanded In-Game Sidebar + Live InputPlumber Controller Mapping (Match Ref 7).
//!
//! Heavily dimmed backdrop; detached left smoked-glass sidebar (~23%) with equilateral triangle
//! Atrium mark, vertical nav, bottom `Frame Limit` + `TDP Limit` sliders, and controller battery
//! footer; right detached `CONTROLLER MAPPING` card showing monochrome vector gamepad diagram
//! with orthogonal leader callout pills bound to the active InputPlumber profile.

use atrium_shell::router::OverlayMode;
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::LIBRARY_ITEMS;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_expanded_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let hero = &LIBRARY_ITEMS[self.hero_index.min(LIBRARY_ITEMS.len().saturating_sub(1))];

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
        let tdp_frac = (self.tdp_watts as f32 - 5.0) / 35.0;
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
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        s.micro_label(div())
                                                            .child("IN-GAME OVERLAY"),
                                                    )
                                                    .child(s.title_card(div()).child(hero.title)),
                                            ),
                                    )
                                    // Vertical nav
                                    .child(div().flex().flex_col().gap(s.px(6.0)).children(
                                        nav_items.into_iter().enumerate().map(
                                            |(idx, (icon, label))| {
                                                let active = self.sidebar_nav_idx == idx;
                                                components::apply_focus_border(
                                                    div()
                                                        .w_full()
                                                        .h(s.px(44.0))
                                                        .px(s.px(14.0))
                                                        .rounded(s.r_tag())
                                                        .when(active, |d| {
                                                            d.bg(theme::surface_elevated(opaque))
                                                        })
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(s.px(12.0))
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            gpui::MouseButton::Left,
                                                            cx.listener(move |v, _, _, cx| {
                                                                v.sidebar_nav_idx = idx;
                                                                if idx == 4 {
                                                                    v.open_overlay(
                                                                        OverlayMode::BridgeModal,
                                                                        "bridge:flash",
                                                                        cx,
                                                                    );
                                                                }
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
                                                    active,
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
                    // Right detached CONTROLLER MAPPING card
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .flex_1()
                            .h_full()
                            .p(s.px(32.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(4.0))
                                    .pb(s.px(18.0))
                                    .border_b_1()
                                    .border_color(theme::border_chrome())
                                    .child(s.title_page(div()).child("CONTROLLER MAPPING"))
                                    .child(s.caption_meta(div()).child(format!(
                                        "InputPlumber Profile  •  {}",
                                        self.active_input_profile
                                    ))),
                            )
                            // Center diagram with left/right frosted callout pills
                            .child(
                                div()
                                    .flex_1()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(20.0))
                                    // Left callouts
                                    .child(
                                        div()
                                            .w(s.px(190.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(28.0))
                                            .child(callout_pill("LT", "Aim", s, opaque))
                                            .child(callout_pill("LB", "Tactical", s, opaque))
                                            .child(callout_pill("L", "Move", s, opaque)),
                                    )
                                    // Center monochrome vector gamepad diagram
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(theme::diagram_svg(
                                                "diagrams/gamepad-diagram.svg",
                                                s.px(440.0),
                                                s.px(260.0),
                                            )),
                                    )
                                    // Right callouts
                                    .child(
                                        div()
                                            .w(s.px(190.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(18.0))
                                            .child(callout_pill("RT", "Fire", s, opaque))
                                            .child(callout_pill("RB", "Ping", s, opaque))
                                            .child(callout_pill("Y", "Weapon", s, opaque))
                                            .child(callout_pill("X", "Reload", s, opaque))
                                            .child(callout_pill("B", "Crouch", s, opaque))
                                            .child(callout_pill("A", "Jump", s, opaque)),
                                    ),
                            ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ("A", "Edit Binding"),
                    ("X", "Reset Profile"),
                    ("B", "Resume Game"),
                ],
                s,
                opaque,
            ))
    }
}

fn callout_pill(glyph: &str, action: &str, s: Scale, opaque: bool) -> impl IntoElement {
    components::glass_surface(GlassVariant::Pill, s, opaque)
        .w_full()
        .px(s.px(14.0))
        .py(s.px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(s.px(10.0))
        .child(components::controller_badge(glyph, s))
        .child(
            div()
                .text_size(s.px(14.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_primary())
                .child(action.to_string()),
        )
}
