//! Screen 3 — Unified Storefront (Match Reference 3).
//!
//! 100% live data from Flathub API v2, Steam Store API, and Epic Games Storefront (`store_api.rs`).
//! Clicking `INSTALL` starts a real install task via `launcher::spawn_real_install` and opens
//! `Downloads & Storage` with live progress.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use atrium_shell::store_api::StoreEntry;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::catalog::SourceKind;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale};
use crate::{AtriumShellView, DetailTarget};

fn matches_store_tab(entry: &StoreEntry, tab: StoreTab) -> bool {
    match tab {
        StoreTab::Featured => true,
        StoreTab::Steam => entry.source == SourceKind::Steam,
        StoreTab::Epic => entry.source == SourceKind::Epic,
        StoreTab::Apps => entry.source == SourceKind::Flathub,
        StoreTab::Free => entry.is_free,
    }
}

impl AtriumShellView {
    pub(crate) fn render_store(
        &mut self,
        tab: StoreTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let filtered: Vec<(usize, StoreEntry)> = self
            .store_catalog
            .iter()
            .enumerate()
            .filter(|(_, item)| matches_store_tab(item, tab))
            .map(|(i, it)| (i, it.clone()))
            .collect();

        let backdrop_img = filtered
            .first()
            .and_then(|(_, it)| it.cover_key.as_deref())
            .and_then(artwork::get_cached);

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop_dynamic(
                backdrop_img,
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
                                components::apply_selected_surface(
                                    div()
                                        .px(s.px(20.0))
                                        .py(s.px(8.0))
                                        .rounded(s.r_pill())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.router
                                                    .navigate(ShellRoute::Store(t), Instant::now());
                                                v.store_focus = 0;
                                                v.focus.reset_to("store:spotlight");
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
                                        .child(t.label()),
                                    active,
                                    opaque,
                                )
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
            // Body
            .child(if let Some((spot_idx, spot_item)) = filtered.first() {
                let spot_idx = *spot_idx;
                let right_cards: Vec<(usize, StoreEntry)> =
                    filtered.iter().skip(1).take(4).cloned().collect();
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
                    .child(
                        div()
                            .relative()
                            .w(gpui::relative(0.41))
                            .h_full()
                            .rounded(s.r_panel())
                            .overflow_hidden()
                            .bg(theme::surface_panel(opaque))
                            .border_1()
                            .border_color(theme::border_card())
                            .shadow(theme::card_shadow())
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.detail_target = DetailTarget::Store(spot_idx);
                                    v.router
                                        .navigate(ShellRoute::GameDetail(spot_idx), Instant::now());
                                    v.focus.reset_to("detail:play");
                                    cx.notify();
                                }),
                            )
                            .child(components::async_cover_image(
                                spot_item.cover_key.as_deref(),
                                spot_item.source.icon_name(),
                                s.r_panel(),
                                s,
                            ))
                            .child(div().absolute().inset_0().bg(linear_gradient(
                                180.0,
                                linear_color_stop(theme::transparent(), 0.25),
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
                                            .text_size(s.px(32.0))
                                            .line_height(s.px(36.0))
                                            .font_weight(FontWeight::BOLD)
                                            .letter_spacing(s.px(-0.6))
                                            .text_color(theme::text_primary())
                                            .child(spot_item.title.to_uppercase()),
                                    )
                                    .child(
                                        components::primary_pill_button(
                                            "INSTALL",
                                            None,
                                            self.focus.is_focused("store:spotlight"),
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.start_store_install(spot_idx, cx);
                                            }),
                                        ),
                                    )
                                    .child(s.caption_meta(div()).child(format!(
                                        "{}  •  {}",
                                        spot_item.genre_meta, spot_item.source.label()
                                    ))),
                            ),
                    )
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
                    })
                    .into_any_element()
            } else {
                let (title, guidance) = if self.store_loading {
                    (
                        "Loading Live Catalog…",
                        "Fetching featured titles from Flathub API v2, Steam, and Epic Games.",
                    )
                } else {
                    (
                        "Store Catalog Unavailable Offline",
                        "Connect to the internet or switch tabs to browse available sources.",
                    )
                };
                div()
                    .relative()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(components::empty_state_card(
                        "store", title, guidance, s, opaque,
                    ))
                    .into_any_element()
            })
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
        cards: &[(usize, StoreEntry)],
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
            .children(range.map(|slot| {
                let Some((orig_idx, card)) = cards.get(slot) else {
                    return div().flex_1().h_full().into_any_element();
                };
                let orig_idx = *orig_idx;
                let fid = format!("store:card:{slot}");
                let focused = active_focus == fid;
                components::apply_focus_border(
                    components::glass_surface(GlassVariant::Card, s, opaque)
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .p(s.px(12.0))
                        .flex()
                        .flex_col()
                        .gap(s.px(10.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.detail_target = DetailTarget::Store(orig_idx);
                                v.router
                                    .navigate(ShellRoute::GameDetail(orig_idx), Instant::now());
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
                                .child(components::async_cover_image(
                                    card.cover_key.as_deref(),
                                    card.source.icon_name(),
                                    s.r_tag(),
                                    s,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(s.px(10.0))
                                .child(theme::icon_svg(card.source.icon_name(), s.px(20.0), true))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(s.px(1.0))
                                        .child(
                                            div()
                                                .text_size(s.px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::text_primary())
                                                .truncate()
                                                .child(card.title.clone()),
                                        )
                                        .child(s.caption_meta(div()).child(format!(
                                            "{}  •  {}",
                                            card.source.label(),
                                            card.price_label
                                        ))),
                                ),
                        ),
                    focused,
                )
                .into_any_element()
            }))
    }
}
