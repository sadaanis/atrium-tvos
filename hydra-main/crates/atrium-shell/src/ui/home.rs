//! Screen 1 — Home Screen: Original Console Layout 1 (Match Reference 1).
//!
//! Full-width smoked liquid-glass stage (~90% viewport width inside `48px` margins):
//! - Far left: tall vertical `STORE` anchor card.
//! - Center-left: tall Hero Card for the real active/last-played title (or clean `EmptyStateCard`
//!   with `Open Store` CTA if no games/apps are installed yet).
//! - Center-right: `2x2` Quick Apps (`Jellyfin`, `Moonfin`, `Steam`, `Epic Games` wired to real
//!   launchers) + 3 compact frosted utility pills (`Downloads`, `Party`, `Trophies`) aligned flush.
//! - Far right: tall vertical `LIBRARY` anchor card.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::catalog::QUICK_APP_TILES;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale};
use crate::{AtriumShellView, DetailTarget};

impl AtriumShellView {
    pub(crate) fn render_home(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let active_user = if self.active_profile.is_empty() {
            self.telemetry.active_user.clone()
        } else {
            self.active_profile.clone()
        };

        let store_focused = self.focus.is_focused("home:store");
        let hero_focused = self.focus.is_focused("home:hero");
        let lib_focused = self.focus.is_focused("home:library");

        let hero_opt = if self.library_items.is_empty() {
            None
        } else {
            let idx = self.hero_index.min(self.library_items.len() - 1);
            Some((idx, self.library_items[idx].clone()))
        };

        let backdrop_img = hero_opt.as_ref().and_then(|(_, item)| {
            item.hero_key
                .as_deref()
                .or(item.cover_key.as_deref())
                .and_then(artwork::get_cached)
        });

        let stage_h = s.px(440.0);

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
            // Full-width Asymmetric Console Stage (~90% of viewport width)
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(s.px(20.0))
                            // Far-left tall vertical STORE card (~13%)
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(gpui::relative(0.13))
                                    .min_w(s.px(148.0))
                                    .h(stage_h)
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
                                            .text_size(s.px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .letter_spacing(s.px(1.2))
                                            .text_color(theme::text_primary())
                                            .child("STORE"),
                                    ),
                                store_focused,
                            ))
                            // Center-left tall Hero Card (~34%)
                            .child(if let Some((idx, hero)) = hero_opt {
                                let cover_key = hero
                                    .hero_key
                                    .as_deref()
                                    .or(hero.cover_key.as_deref())
                                    .map(ToString::to_string);
                                let fallback_icon = hero.source.icon_name();
                                let subtitle = format!(
                                    "{}  •  {}  •  {}",
                                    hero.source.label(),
                                    hero.genre_meta,
                                    hero.size_label
                                );
                                components::apply_focus_border(
                                    div()
                                        .relative()
                                        .flex_1()
                                        .min_w_0()
                                        .h(stage_h)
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
                                                v.detail_target = DetailTarget::Installed(idx);
                                                v.router.navigate(
                                                    ShellRoute::GameDetail(idx),
                                                    Instant::now(),
                                                );
                                                v.focus.reset_to("detail:play");
                                                cx.notify();
                                            }),
                                        )
                                        .child(components::async_cover_image(
                                            cover_key.as_deref(),
                                            fallback_icon,
                                            s.r_panel(),
                                            s,
                                        ))
                                        .child(div().absolute().inset_0().bg(linear_gradient(
                                            180.0,
                                            linear_color_stop(theme::transparent(), 0.42),
                                            linear_color_stop(theme::scrim_bottom(), 1.0),
                                        )))
                                        .child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .right_0()
                                                .bottom_0()
                                                .p(s.px(24.0))
                                                .flex()
                                                .flex_col()
                                                .gap(s.px(6.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(s.px(8.0))
                                                        .child(components::badge_pill(
                                                            hero.source.label(),
                                                            true,
                                                            s,
                                                        ))
                                                        .child(components::badge_pill(
                                                            &hero.runtime,
                                                            false,
                                                            s,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(s.px(28.0))
                                                        .line_height(s.px(32.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .letter_spacing(s.px(-0.4))
                                                        .text_color(theme::text_primary())
                                                        .child(hero.title.to_uppercase()),
                                                )
                                                .child(
                                                    s.caption_meta(div())
                                                        .text_color(theme::text_secondary())
                                                        .child(subtitle),
                                                ),
                                        ),
                                    hero_focused,
                                )
                                .into_any_element()
                            } else {
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Panel, s, opaque)
                                        .flex_1()
                                        .min_w_0()
                                        .h(stage_h)
                                        .p(s.px(32.0))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .justify_center()
                                        .gap(s.px(16.0))
                                        .child(theme::icon_svg("gamepad", s.px(48.0), false))
                                        .child(
                                            s.title_page(div()).child("No games installed yet"),
                                        )
                                        .child(s.body(div()).child(
                                            "Open Store to install Steam, Epic, or Flathub titles.",
                                        ))
                                        .child(
                                            components::primary_pill_button(
                                                "Open Store",
                                                Some("store"),
                                                hero_focused,
                                                false,
                                                s,
                                            )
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
                                            ),
                                        ),
                                    false,
                                )
                                .into_any_element()
                            })
                            // Center-right: 2x2 Quick Apps + 3 Utility Pills flush with bottom edge
                            .child(
                                div()
                                    .w(gpui::relative(0.36))
                                    .min_w(s.px(340.0))
                                    .h(stage_h)
                                    .flex()
                                    .flex_col()
                                    .gap(s.gutter_sm())
                                    .child(self.render_quick_row(0..2, s, opaque, cx))
                                    .child(self.render_quick_row(2..4, s, opaque, cx))
                                    // 3 compact frosted utility pills flush with bottom of STORE/Hero/LIBRARY
                                    .child(
                                        div()
                                            .w_full()
                                            .h(s.px(54.0))
                                            .flex_none()
                                            .flex()
                                            .flex_row()
                                            .gap(s.px(12.0))
                                            .child(self.utility_pill(
                                                "home:util:downloads",
                                                "download",
                                                "Downloads",
                                                s,
                                                opaque,
                                                cx,
                                                |v, cx| {
                                                    v.router.navigate(
                                                        ShellRoute::Downloads,
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("downloads:pause");
                                                    cx.notify();
                                                },
                                            ))
                                            .child(self.utility_pill(
                                                "home:util:party",
                                                "users",
                                                "Party",
                                                s,
                                                opaque,
                                                cx,
                                                |v, cx| {
                                                    v.open_overlay(
                                                        OverlayMode::PartyVoiceAndAi,
                                                        "ai:input",
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .child(self.utility_pill(
                                                "home:util:trophies",
                                                "star",
                                                "Trophies",
                                                s,
                                                opaque,
                                                cx,
                                                |v, cx| {
                                                    v.router.navigate(
                                                        ShellRoute::Library(
                                                            LibraryFilter::Favorites,
                                                        ),
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("library:item:0");
                                                    cx.notify();
                                                },
                                            )),
                                    ),
                            )
                            // Far-right tall vertical LIBRARY card (~13%)
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(gpui::relative(0.13))
                                    .min_w(s.px(148.0))
                                    .h(stage_h)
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
                                            .text_size(s.px(16.0))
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
                        .child(theme::icon_svg(tile.icon_name, s.px(40.0), focused))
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

    #[allow(clippy::too_many_arguments)]
    fn utility_pill(
        &self,
        focus_id: &str,
        icon: &str,
        label: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let focused = self.focus.is_focused(focus_id);
        components::apply_focus_border(
            components::glass_surface(GlassVariant::Card, s, opaque)
                .flex_1()
                .h_full()
                .px(s.px(12.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(s.px(8.0))
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |v, _, _, cx| on_click(v, cx)),
                )
                .child(theme::icon_svg(icon, s.px(16.0), focused))
                .child(
                    div()
                        .text_size(s.px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(label.to_string()),
                ),
            focused,
        )
    }
}
