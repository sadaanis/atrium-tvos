//! Screen 3 — Unified Storefront (Match Reference 3).
//!
//! Top header: Home & Library icons left; centered frosted tab pill
//! (`Featured`, `Steam`, `Epic`, `Apps`, `Free`); Search, Settings, Profile icons right.
//! Asymmetric 2-column body (`24px` gap):
//! - Left (`~40%`): tall Featured Spotlight card with solid white `INSTALL` CTA.
//! - Right (`~60%`): symmetrical `2x2` smoked-glass grid across Steam, Epic, and Flathub.

use std::time::Instant;

use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::catalog::{LIBRARY_ITEMS, SourceKind};
use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

struct StoreCardEntry {
    title: String,
    source: SourceKind,
    subtitle: String,
    thumb: &'static str,
    detail_idx: usize,
}

impl AtriumShellView {
    pub(crate) fn render_store(
        &mut self,
        tab: StoreTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let filtered: Vec<(usize, &_)> = LIBRARY_ITEMS
            .iter()
            .enumerate()
            .filter(|(_, item)| item.source.matches_store_tab(tab, item.is_free))
            .collect();

        let spotlight = filtered.first().copied().unwrap_or((0, &LIBRARY_ITEMS[0]));
        let (spot_idx, spot_item) = spotlight;

        // Build up to 4 right-side cards (integrating live Flathub API v2 apps when on Apps tab).
        let mut right_cards: Vec<StoreCardEntry> = Vec::new();
        if tab == StoreTab::Apps {
            for (i, app) in self.tv_shelf.iter().take(4).enumerate() {
                let thumb = match i % 4 {
                    0 => "thumbs/hero-cinema.webp",
                    1 => "thumbs/hero-glass.webp",
                    2 => "thumbs/hero-waves.webp",
                    _ => "thumbs/hero-skyline.webp",
                };
                right_cards.push(StoreCardEntry {
                    title: app.name.clone(),
                    source: SourceKind::Flathub,
                    subtitle: format!(
                        "Flathub  •  {}",
                        if app.verified { "Verified" } else { "Free" }
                    ),
                    thumb,
                    detail_idx: 7 + (i % 3),
                });
            }
        } else {
            for (idx, item) in filtered.iter().skip(1).take(4) {
                right_cards.push(StoreCardEntry {
                    title: item.title.to_string(),
                    source: item.source,
                    subtitle: format!("{}  •  {}", item.source.label(), item.price_label),
                    thumb: item.thumb,
                    detail_idx: *idx,
                });
            }
        }

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some(spot_item.backdrop),
                20.0,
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
                            .gap(s.px(20.0))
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
                                                ShellRoute::Library(LibraryFilter::All),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("library:item:0");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("library", s.px(22.0), false)),
                            ),
                    )
                    // Centered frosted tab pill
                    .child(
                        components::glass_surface(GlassVariant::Pill, s, opaque)
                            .p(s.px(4.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(4.0))
                            .children(StoreTab::ALL.into_iter().map(|t| {
                                let active = t == tab;
                                div()
                                    .px(s.px(20.0))
                                    .py(s.px(8.0))
                                    .rounded(s.r_pill())
                                    .when(active, |d| d.bg(theme::surface_elevated(opaque)))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Store(t), Instant::now());
                                            v.store_focus = 0;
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
                                    .child(t.label())
                            })),
                    )
                    // Right icons
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(20.0))
                            .child(
                                div()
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
                                    .child(theme::icon_svg("search", s.px(22.0), false)),
                            )
                            .child(
                                div()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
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
                                    .child(theme::icon_svg("settings", s.px(22.0), false)),
                            )
                            .child(
                                div()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Greeter, Instant::now());
                                            v.focus.reset_to("greeter:profile:0");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("user", s.px(22.0), false)),
                            ),
                    ),
            )
            // Asymmetric 2-column body (40% spotlight / 60% 2x2 grid)
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(28.0))
                    .flex()
                    .flex_row()
                    .gap(s.gutter_lg())
                    // Left Spotlight (~40%)
                    .child(components::apply_focus_border(
                        div()
                            .relative()
                            .w(gpui::relative(0.41))
                            .h_full()
                            .rounded(s.r_panel())
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme::border_card())
                            .shadow(theme::card_shadow())
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.router
                                        .navigate(ShellRoute::GameDetail(spot_idx), Instant::now());
                                    v.focus.reset_to("detail:play");
                                    cx.notify();
                                }),
                            )
                            .child(components::cover_image(spot_item.backdrop, s.r_panel()))
                            .child(div().absolute().inset_0().bg(linear_gradient(
                                180.0,
                                linear_color_stop(theme::transparent(), 0.28),
                                linear_color_stop(theme::scrim_bottom(), 1.0),
                            )))
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom_0()
                                    .p(s.px(26.0))
                                    .flex()
                                    .flex_col()
                                    .items_start()
                                    .gap(s.px(12.0))
                                    .child(components::badge_pill(
                                        &format!(
                                            "{}  •  {}",
                                            spot_item.price_label.to_uppercase(),
                                            spot_item.source.label().to_uppercase()
                                        ),
                                        true,
                                        s,
                                    ))
                                    .child(
                                        div()
                                            .text_size(s.px(34.0))
                                            .font_weight(FontWeight::BOLD)
                                            .letter_spacing(s.px(-0.6))
                                            .text_color(theme::text_primary())
                                            .child(spot_item.title.to_uppercase()),
                                    )
                                    .child(components::primary_pill_button(
                                        if spot_item.installed {
                                            "PLAY"
                                        } else {
                                            "INSTALL"
                                        },
                                        None,
                                        self.focus.is_focused("store:spotlight"),
                                        false,
                                        s,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(8.0))
                                            .child(s.caption_meta(div()).child(format!(
                                                "{}  •  {}  •",
                                                spot_item.genre_meta, spot_item.size_label
                                            )))
                                            .children((0..5u8).map(|i| {
                                                div()
                                                    .when(i >= spot_item.rating_stars, |d| {
                                                        d.opacity(0.28)
                                                    })
                                                    .child(theme::icon_svg(
                                                        "star",
                                                        s.px(12.0),
                                                        i < spot_item.rating_stars,
                                                    ))
                                            })),
                                    ),
                            ),
                        false,
                    ))
                    // Right 2x2 Grid (~60%)
                    .child(if right_cards.is_empty() {
                        div().flex_1().h_full().flex().items_center().child(
                            components::empty_state_card(
                                "store",
                                "No Additional Titles in This Filter",
                                "Switch tabs with LB / RB to browse Steam, Epic, and Flathub.",
                                s,
                                opaque,
                            ),
                        )
                    } else {
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap(s.gutter_sm())
                            .child(Self::render_store_row(
                                &right_cards,
                                0..2,
                                self.focus.active().as_str(),
                                s,
                                opaque,
                                cx,
                            ))
                            .child(Self::render_store_row(
                                &right_cards,
                                2..4,
                                self.focus.active().as_str(),
                                s,
                                opaque,
                                cx,
                            ))
                    }),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ("LB/RB", "Tabs"),
                    ("A", "Select"),
                    ("B", "Back"),
                    ("Y", "Search"),
                ],
                s,
                opaque,
            ))
    }

    fn render_store_row(
        cards: &[StoreCardEntry],
        range: std::ops::Range<usize>,
        active_focus: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .w_full()
            .flex()
            .flex_row()
            .gap(s.gutter_sm())
            .children(range.map(|idx| {
                let Some(card) = cards.get(idx) else {
                    return div().flex_1().h_full().into_any_element();
                };
                let fid = format!("store:card:{idx}");
                let focused = active_focus == fid;
                let detail_idx = card.detail_idx;
                components::apply_focus_border(
                    components::glass_surface(GlassVariant::Card, s, opaque)
                        .flex_1()
                        .h_full()
                        .p(s.px(12.0))
                        .flex()
                        .flex_col()
                        .gap(s.px(10.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.router
                                    .navigate(ShellRoute::GameDetail(detail_idx), Instant::now());
                                v.focus.reset_to("detail:play");
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .w_full()
                                .rounded(s.r_tag())
                                .overflow_hidden()
                                .child(components::cover_image(card.thumb, s.r_tag())),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(s.px(10.0))
                                .child(theme::icon_svg(card.source.icon_name(), s.px(22.0), true))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(s.px(1.0))
                                        .child(
                                            div()
                                                .text_size(s.px(16.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::text_primary())
                                                .child(card.title.clone()),
                                        )
                                        .child(s.caption_meta(div()).child(card.subtitle.clone())),
                                ),
                        ),
                    focused,
                )
                .into_any_element()
            }))
    }
}
