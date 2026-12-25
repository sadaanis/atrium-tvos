//! Screen 4 — Library Grid (Match Reference 4).
//!
//! Centered horizontal filter pills (`All` solid white active, `Installed`, `Steam`, `Epic`,
//! `Apps`, `Favorites`) and a spacious `5x2` grid of rounded cover-art tiles with a subtle
//! monochrome true-source icon anchored bottom-left inside each cover and centered title below.

use std::time::Instant;

use atrium_shell::router::{LibraryFilter, OverlayMode, ShellRoute};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::LIBRARY_ITEMS;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_library(
        &mut self,
        filter: LibraryFilter,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let items: Vec<(usize, &_)> = LIBRARY_ITEMS
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.source
                    .matches_library_filter(filter, item.installed, item.favorite)
            })
            .take(10)
            .collect();

        let backdrop = items
            .first()
            .map(|(_, item)| item.backdrop)
            .unwrap_or("backdrops/hero-waves.webp");

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(Some(backdrop), 22.0, true, opaque))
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
                            .child(theme::icon_svg("library", s.px(22.0), true)),
                    )
                    // Centered filter pills (`All` solid white when active)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .children(LibraryFilter::ALL.into_iter().map(|f| {
                                let active = f == filter;
                                let pill = if active {
                                    div()
                                        .px(s.px(18.0))
                                        .py(s.px(7.0))
                                        .rounded(s.r_pill())
                                        .bg(theme::surface_cta_primary())
                                        .text_size(s.px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(theme::CTA_TEXT_DARK))
                                        .child(f.label())
                                } else {
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .px(s.px(18.0))
                                        .py(s.px(7.0))
                                        .text_size(s.px(14.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::text_primary())
                                        .child(f.label())
                                };
                                pill.cursor_pointer().on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.router.navigate(ShellRoute::Library(f), Instant::now());
                                        v.focus.reset_to("library:item:0");
                                        cx.notify();
                                    }),
                                )
                            })),
                    )
                    // Right: Search, Sort, Profile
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
                            .child(theme::icon_svg("sort", s.px(22.0), false))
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
            // Spacious 5x2 Grid
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(26.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(s.px(20.0))
                    .when(items.is_empty(), |d| {
                        d.child(components::empty_state_card(
                            "library",
                            "No Items Match This Filter",
                            "Choose another filter pill or install new games from the Store.",
                            s,
                            opaque,
                        ))
                    })
                    .when(!items.is_empty(), |d| {
                        d.child(Self::render_library_row(
                            &items,
                            0..5,
                            self.focus.active().as_str(),
                            s,
                            cx,
                        ))
                        .child(Self::render_library_row(
                            &items,
                            5..10,
                            self.focus.active().as_str(),
                            s,
                            cx,
                        ))
                    }),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ("LB/RB", "Filter"),
                    ("A", "Launch"),
                    ("X", "Manage"),
                    ("Y", "Search"),
                ],
                s,
                opaque,
            ))
    }

    fn render_library_row(
        items: &[(usize, &super::catalog::LibraryItem)],
        range: std::ops::Range<usize>,
        active_focus: &str,
        s: Scale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .w_full()
            .flex()
            .flex_row()
            .gap(s.px(18.0))
            .children(range.map(|slot| {
                let Some((orig_idx, item)) = items.get(slot).copied() else {
                    return div().flex_1().h_full().into_any_element();
                };
                let fid = format!("library:item:{slot}");
                let focused = active_focus == fid;
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(s.px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.router
                                .navigate(ShellRoute::GameDetail(orig_idx), Instant::now());
                            v.focus.reset_to("detail:play");
                            cx.notify();
                        }),
                    )
                    .child(components::apply_focus_border(
                        div()
                            .relative()
                            .flex_1()
                            .w_full()
                            .rounded(s.r_cover())
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme::border_card())
                            .shadow(theme::card_shadow())
                            .child(components::cover_image(item.thumb, s.r_cover()))
                            // Subtle monochrome true-source icon bottom-left
                            .child(
                                div()
                                    .absolute()
                                    .left(s.px(10.0))
                                    .bottom(s.px(10.0))
                                    .size(s.px(26.0))
                                    .rounded(s.r_pill())
                                    .bg(theme::scrim_bottom())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(theme::icon_svg(
                                        item.source.icon_name(),
                                        s.px(14.0),
                                        true,
                                    )),
                            ),
                        focused,
                    ))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .text_size(s.px(15.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .child(item.title),
                    )
                    .into_any_element()
            }))
    }
}
