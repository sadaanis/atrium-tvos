//! Screen 18a — Global Search & Console On-Screen Keyboard (OSK).
//!
//! Centered smoked-glass search bar, filter pills (`All`, `Games`, `Apps`, `Media`, `Settings`),
//! up to 4 instant-match glass cards, and a spacious monochrome QWERTY OSK with D-pad traversal
//! and physical keyboard passthrough.

use std::time::Instant;

use atrium_shell::router::ShellRoute;
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::LIBRARY_ITEMS;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

const OSK_ROWS: &[&[&str]] = &[
    &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    &["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
    &["A", "S", "D", "F", "G", "H", "J", "K", "L"],
    &["Z", "X", "C", "V", "B", "N", "M", "SPACE", "DEL"],
];

impl AtriumShellView {
    pub(crate) fn render_global_search(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let query_lower = self.search_query.to_ascii_lowercase();
        let filters = ["All", "Games", "Apps", "Media", "Settings"];

        let matches: Vec<(usize, &_)> = LIBRARY_ITEMS
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                query_lower.is_empty() || item.title.to_ascii_lowercase().contains(&query_lower)
            })
            .take(4)
            .collect();

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .pt(s.px(44.0))
                    .pb(s.px(24.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap(s.px(22.0))
                    // Search bar + filter pills
                    .child(
                        div()
                            .w(s.px(820.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(s.px(16.0))
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w_full()
                                    .h(s.px(60.0))
                                    .px(s.px(22.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(14.0))
                                    .child(theme::icon_svg("search", s.px(22.0), true))
                                    .child(
                                        div()
                                            .text_size(s.px(20.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if self.search_query.is_empty() {
                                                theme::text_muted()
                                            } else {
                                                theme::text_primary()
                                            })
                                            .child(if self.search_query.is_empty() {
                                                "Search games, apps, media, and settings…|"
                                                    .to_string()
                                            } else {
                                                format!("{}|", self.search_query)
                                            }),
                                    ),
                                true,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .children(filters.into_iter().enumerate().map(|(idx, lbl)| {
                                        let active = self.search_filter_idx == idx;
                                        div()
                                            .px(s.px(18.0))
                                            .py(s.px(7.0))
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
                                            .font_weight(FontWeight::MEDIUM)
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
                            ),
                    )
                    // Up to 4 instant-match glass cards
                    .child(
                        div()
                            .w(s.px(980.0))
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children(matches.into_iter().map(|(orig_idx, item)| {
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .flex_1()
                                    .p(s.px(12.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(10.0))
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
                                            .h(s.px(110.0))
                                            .rounded(s.r_tag())
                                            .overflow_hidden()
                                            .child(components::cover_image(item.thumb, s.r_tag())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(8.0))
                                            .child(theme::icon_svg(
                                                item.source.icon_name(),
                                                s.px(15.0),
                                                true,
                                            ))
                                            .child(
                                                div()
                                                    .text_size(s.px(14.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::text_primary())
                                                    .child(item.title),
                                            ),
                                    )
                            })),
                    )
                    // Spacious Monochrome QWERTY OSK
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .w(s.px(920.0))
                            .p(s.px(22.0))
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
                                        let wide = *key == "SPACE" || *key == "DEL";
                                        let focused =
                                            self.osk_row == r_idx && self.osk_col == c_idx;
                                        let key_owned = (*key).to_string();
                                        components::apply_focus_border(
                                            components::glass_surface(
                                                GlassVariant::Inset,
                                                s,
                                                opaque,
                                            )
                                            .w(s.px(if *key == "SPACE" {
                                                152.0
                                            } else if *key == "DEL" {
                                                96.0
                                            } else {
                                                72.0
                                            }))
                                            .h(s.px(50.0))
                                            .when(focused, |d| {
                                                d.bg(theme::surface_elevated(opaque))
                                            })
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
                                                        "SPACE" => v.search_query.push(' '),
                                                        "DEL" => {
                                                            v.search_query.pop();
                                                        }
                                                        ch => v.search_query.push_str(ch),
                                                    }
                                                    cx.notify();
                                                }),
                                            )
                                            .text_size(s.px(if wide { 13.0 } else { 17.0 }))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_primary())
                                            .child(*key),
                                            focused,
                                        )
                                    }))
                            })),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ("LB/RB", "Cursor"),
                    ("X", "Backspace"),
                    ("Y", "Space"),
                    ("Start", "Search"),
                ],
                s,
                opaque,
            ))
    }
}
