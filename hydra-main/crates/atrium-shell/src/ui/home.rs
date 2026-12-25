//! Screen 1 — Home Screen: Original Console Layout 1 (Match Reference 1).
//!
//! Asymmetric centered stage:
//! - Far left: tall vertical smoked-glass `STORE` anchor card.
//! - Center-left: tall focused Hero Card (`2px` solid white border, title + meta below).
//! - Center-right: compact `2x2` square quick-app grid (Jellyfin, Moonfin, Steam, Epic Games).
//! - Far right: tall vertical smoked-glass `LIBRARY` anchor card.

use std::time::Instant;

use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::{LIBRARY_ITEMS, QUICK_APP_TILES};
use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_home(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let hero_idx = self.hero_index.min(LIBRARY_ITEMS.len().saturating_sub(1));
        let hero = &LIBRARY_ITEMS[hero_idx];
        let active_user = if self.active_profile.is_empty() {
            self.telemetry.active_user.clone()
        } else {
            self.active_profile.clone()
        };

        let store_focused = self.focus.is_focused("home:store");
        let hero_focused = self.focus.is_focused("home:hero");
        let lib_focused = self.focus.is_focused("home:library");

        // Rating glyphs rendered strictly with monochrome `star` SVGs.
        let stars = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(s.px(3.0))
            .children((0..5u8).map(|i| {
                div()
                    .when(i >= hero.rating_stars, |d| d.opacity(0.28))
                    .child(theme::icon_svg("star", s.px(13.0), i < hero.rating_stars))
            }));

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some(hero.backdrop),
                18.0,
                false,
                opaque,
            ))
            // Top bar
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
                    // Left: Home icon + active user pill
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(18.0))
                            .child(theme::icon_svg("home", s.px(24.0), true))
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(14.0))
                                    .py(s.px(7.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(8.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Greeter, Instant::now());
                                            v.focus.reset_to("greeter:profile:0");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("user", s.px(16.0), false))
                                    .child(
                                        div()
                                            .text_size(s.px(14.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child(active_user),
                                    ),
                                self.focus.is_focused("home:profile"),
                            )),
                    )
                    // Right: Search, Settings, Power
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(22.0))
                            .child(
                                div()
                                    .p(s.px(6.0))
                                    .rounded(s.r_pill())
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
                                    .p(s.px(6.0))
                                    .rounded(s.r_pill())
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
                                    .p(s.px(6.0))
                                    .rounded(s.r_pill())
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.open_overlay(
                                                OverlayMode::QuickOverlay,
                                                "overlay:dock:1",
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(theme::icon_svg("power", s.px(22.0), false)),
                            ),
                    ),
            )
            // Centered Asymmetric Console Stage
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .flex_col()
                    .justify_center()
                    .items_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(s.px(1180.0))
                            .flex()
                            .flex_row()
                            .items_start()
                            .justify_center()
                            .gap(s.px(20.0))
                            // Far-left tall vertical STORE card
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(s.px(184.0))
                                    .h(s.px(368.0))
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(s.px(14.0))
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
                                    .child(theme::icon_svg("store", s.px(42.0), store_focused))
                                    .child(
                                        div()
                                            .text_size(s.px(17.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .letter_spacing(s.px(1.2))
                                            .text_color(theme::text_primary())
                                            .child("STORE"),
                                    ),
                                store_focused,
                            ))
                            // Center-left tall focused Hero Card + title/meta directly below
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .gap(s.px(14.0))
                                    .child(components::apply_focus_border(
                                        div()
                                            .relative()
                                            .w(s.px(368.0))
                                            .h(s.px(368.0))
                                            .rounded(s.r_panel())
                                            .overflow_hidden()
                                            .border_1()
                                            .border_color(theme::border_card())
                                            .shadow(theme::card_shadow())
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.router.navigate(
                                                        ShellRoute::GameDetail(hero_idx),
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("detail:play");
                                                    cx.notify();
                                                }),
                                            )
                                            .child(components::cover_image(
                                                hero.thumb,
                                                s.r_panel(),
                                            )),
                                        hero_focused,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(4.0))
                                            .child(
                                                div()
                                                    .text_size(s.px(24.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .letter_spacing(s.px(-0.4))
                                                    .text_color(theme::text_primary())
                                                    .child(hero.title.to_uppercase()),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(s.px(8.0))
                                                    .child(
                                                        s.caption_meta(div())
                                                            .text_color(theme::text_secondary())
                                                            .child(format!(
                                                                "{}  •  {}  •",
                                                                hero.source.label(),
                                                                hero.playtime
                                                            )),
                                                    )
                                                    .child(stars),
                                            ),
                                    ),
                            )
                            // Center-right compact 2x2 square quick-app grid
                            .child(
                                div()
                                    .w(s.px(368.0))
                                    .h(s.px(368.0))
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .gap(s.gutter_sm())
                                    .child(self.render_quick_row(0..2, s, opaque, cx))
                                    .child(self.render_quick_row(2..4, s, opaque, cx)),
                            )
                            // Far-right tall vertical LIBRARY card
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(s.px(184.0))
                                    .h(s.px(368.0))
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(s.px(14.0))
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
                                    .child(theme::icon_svg("library", s.px(40.0), lib_focused))
                                    .child(
                                        div()
                                            .text_size(s.px(17.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .letter_spacing(s.px(1.2))
                                            .text_color(theme::text_primary())
                                            .child("LIBRARY"),
                                    ),
                                lib_focused,
                            )),
                    ),
            )
            // Bottom telemetry bar
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[("A", "Launch"), ("X", "Options"), ("Y", "Search")],
                s,
                opaque,
            ))
    }

    fn render_quick_row(
        &self,
        range: std::ops::Range<usize>,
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
                let tile = &QUICK_APP_TILES[idx];
                let fid = format!("home:quick:{idx}");
                let focused = self.focus.is_focused(&fid);
                let id_str = tile.id;
                components::apply_focus_border(
                    components::glass_surface(GlassVariant::Panel, s, opaque)
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(s.px(12.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.activate_quick_app(id_str, cx);
                            }),
                        )
                        .child(theme::icon_svg(tile.icon_name, s.px(42.0), focused))
                        .child(
                            div()
                                .text_size(s.px(15.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_primary())
                                .child(tile.label),
                        ),
                    focused,
                )
            }))
    }
}
