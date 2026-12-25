//! Screen 18a — Global Search & Console OSK (matched to Reference `b2900e57`).
//!
//! Top header `▲ ATRIUM TVOS` left + centered search input pill; centered filter pills;
//! 4 instant-match result cards (16:9 cover or centered monochrome icon); docked full-width
//! bottom QWERTY OSK (`Q..P`, `A..L`, `Shift Z..M Backspace`, `123 Space Search`).

use std::time::Instant;

use atrium_shell::router::{SettingsCategory, ShellRoute};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::LIBRARY_ITEMS;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

const OSK_ROWS: &[&[&str]] = &[
    &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
    &["A", "S", "D", "F", "G", "H", "J", "K", "L"],
    &["Shift", "Z", "X", "C", "V", "B", "N", "M", "Backspace"],
    &["123", "Space", "Search"],
];

impl AtriumShellView {
    pub(crate) fn render_global_search(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let query_lower = self.search_query.to_ascii_lowercase();
        let filters = ["All", "Games", "Apps", "Media", "Settings"];

        let game_matches: Vec<(usize, &_)> = LIBRARY_ITEMS
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                query_lower.is_empty() || item.title.to_ascii_lowercase().contains(&query_lower)
            })
            .take(3)
            .collect();

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .flex_col()
            .justify_between()
            // Top bar: ▲ ATRIUM TVOS + centered search pill
            .child(
                div()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .w(s.px(220.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(12.0))
                            .child(theme::atrium_triangle(s.px(24.0)))
                            .child(
                                div()
                                    .text_size(s.px(17.0))
                                    .font_weight(FontWeight::BOLD)
                                    .letter_spacing(s.px(1.2))
                                    .text_color(theme::text_primary())
                                    .child("ATRIUM TVOS"),
                            ),
                    )
                    .child(
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .w(s.px(560.0))
                            .h(s.px(48.0))
                            .px(s.px(18.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(12.0))
                            .child(theme::icon_svg("search", s.px(19.0), false))
                            .child(
                                div()
                                    .text_size(s.px(18.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if self.search_query.is_empty() {
                                        theme::text_muted()
                                    } else {
                                        theme::text_primary()
                                    })
                                    .child(if self.search_query.is_empty() {
                                        "Search games, apps, media…|".to_string()
                                    } else {
                                        format!("{}|", self.search_query)
                                    }),
                            ),
                    )
                    .child(div().w(s.px(220.0))),
            )
            // Center filters + 4 result cards
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(24.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(s.px(24.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .children(filters.into_iter().enumerate().map(|(idx, lbl)| {
                                let active = self.search_filter_idx == idx;
                                div()
                                    .px(s.px(20.0))
                                    .py(s.px(8.0))
                                    .rounded(s.r_pill())
                                    .when(active, |d| {
                                        d.bg(theme::surface_cta_primary())
                                            .text_color(gpui::rgb(theme::CTA_TEXT_DARK))
                                    })
                                    .when(!active, |d| {
                                        d.bg(theme::surface_card(opaque))
                                            .border_1()
                                            .border_color(theme::border_chrome())
                                            .text_color(theme::text_primary())
                                    })
                                    .text_size(s.px(14.0))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.search_filter_idx = idx;
                                            cx.notify();
                                        }),
                                    )
                                    .child(lbl)
                            })),
                    )
                    // 4 equal-width result cards (3 library matches + 1 Settings match)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children(game_matches.into_iter().map(|(orig_idx, item)| {
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .flex_1()
                                    .min_w_0()
                                    .p(s.px(14.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(12.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.close_overlay(cx);
                                            v.router.navigate(
                                                ShellRoute::GameDetail(orig_idx),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("detail:play");
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(s.px(146.0))
                                            .rounded(s.r_tag())
                                            .overflow_hidden()
                                            .child(components::cover_image(item.thumb, s.r_tag())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(2.0))
                                            .child(s.title_card(div()).child(item.title))
                                            .child(s.caption_meta(div()).child(format!(
                                                "{}  •  {}",
                                                item.genre_meta,
                                                item.source.label()
                                            ))),
                                    )
                            }))
                            .child(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .flex_1()
                                    .min_w_0()
                                    .p(s.px(14.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(12.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_overlay(cx);
                                            v.router.navigate(
                                                ShellRoute::Settings(
                                                    SettingsCategory::DisplayAndUpscaling,
                                                ),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("settings:cat:0");
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(s.px(146.0))
                                            .rounded(s.r_tag())
                                            .bg(theme::surface_inset())
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(theme::icon_svg("sliders", s.px(52.0), true)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(2.0))
                                            .child(s.title_card(div()).child("Display & Upscaling"))
                                            .child(s.caption_meta(div()).child("Settings")),
                                    ),
                            ),
                    ),
            )
            // Docked full-width bottom QWERTY OSK sheet
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .rounded_b_none()
                    .border_b_0()
                    .px(s.margin_x())
                    .pt(s.px(24.0))
                    .pb(s.px(16.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(s.px(10.0))
                    .children(OSK_ROWS.iter().enumerate().map(|(r_idx, row)| {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(s.px(10.0))
                            .children(row.iter().enumerate().map(|(c_idx, key)| {
                                let w = match *key {
                                    "Space" => 490.0,
                                    "Backspace" | "Shift" | "123" | "Search" => 112.0,
                                    _ => 68.0,
                                };
                                let focused = self.osk_row == r_idx && self.osk_col == c_idx;
                                let key_owned = (*key).to_string();
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Inset, s, opaque)
                                        .w(s.px(w))
                                        .h(s.px(48.0))
                                        .bg(theme::surface_elevated(opaque))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.osk_row = r_idx;
                                                v.osk_col = c_idx;
                                                match key_owned.as_str() {
                                                    "Space" => v.search_query.push(' '),
                                                    "Backspace" => {
                                                        v.search_query.pop();
                                                    }
                                                    "Shift" | "123" => {}
                                                    "Search" => v.close_overlay(cx),
                                                    ch => v.search_query.push_str(ch),
                                                }
                                                cx.notify();
                                            }),
                                        )
                                        .text_size(s.px(if key.len() > 1 { 14.0 } else { 17.0 }))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text_primary())
                                        .child(*key),
                                    focused,
                                )
                            }))
                    }))
                    // Inline OSK bottom prompt bar
                    .child(
                        div()
                            .w_full()
                            .pt(s.px(14.0))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().w(s.px(80.0)))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(20.0))
                                    .child(components::control_prompt("LB/RB", "Cursor", s))
                                    .child(components::control_prompt("A", "Type", s))
                                    .child(components::control_prompt("X", "Backspace", s))
                                    .child(components::control_prompt("Y", "Space", s))
                                    .child(components::control_prompt("Start", "Search", s)),
                            )
                            .child(
                                div()
                                    .w(s.px(80.0))
                                    .flex()
                                    .justify_end()
                                    .text_size(s.px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(self.telemetry.clock_label.clone()),
                            ),
                    ),
            )
    }
}
