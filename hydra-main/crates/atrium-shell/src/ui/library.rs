//! Screen 4 — Library Grid (Pass 1 Two-Renderer Card Architecture).
//!
//! - **Card Type A (Games: Steam, Epic, Hydra, Open Source):** full-bleed `2:3` vertical cover art.
//! - **Card Type B (Apps: Flathub / Media):** crisp centered icon over dark tonal gradient.
//! - Desktop utility Flatpaks (`VS Code`, `VLC`, etc.) live strictly under `Library -> Apps`.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::library_scanner::{InstalledItem, SourceKind};
use atrium_shell::router::{LibraryFilter, OverlayMode, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

fn matches_library_filter(item: &InstalledItem, filter: LibraryFilter) -> bool {
    match filter {
        LibraryFilter::All | LibraryFilter::Installed => !item.is_desktop_utility,
        LibraryFilter::Steam => item.source == SourceKind::Steam,
        LibraryFilter::Epic => item.source == SourceKind::Epic,
        LibraryFilter::Apps => item.source == SourceKind::Flathub,
        LibraryFilter::Favorites => item.favorite,
    }
}

impl AtriumShellView {
    pub(crate) fn render_library(
        &mut self,
        filter: LibraryFilter,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let items: Vec<(usize, InstalledItem)> = self
            .library_items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches_library_filter(item, filter))
            .take(10)
            .map(|(i, it)| (i, it.clone()))
            .collect();

        let backdrop_img = items.first().and_then(|(_, item)| {
            item.hero_key
                .as_deref()
                .or(item.cover_key.as_deref())
                .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)))
        });

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop_dynamic(
                backdrop_img,
                0.0,
                true,
                opaque,
            ))
            // Header (`68px` at 1080p)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(s.px(68.0))
                    .px(s.margin_x())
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
                                    .child(theme::icon_svg("home", s.px(24.0), false)),
                            )
                            .child(theme::icon_svg("library", s.px(24.0), true)),
                    )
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
                                        .px(s.px(20.0))
                                        .py(s.px(8.0))
                                        .rounded(s.r_pill())
                                        .bg(theme::surface_cta_primary())
                                        .text_size(s.px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(gpui::rgb(theme::CTA_TEXT_DARK))
                                        .child(f.label())
                                } else {
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .px(s.px(20.0))
                                        .py(s.px(8.0))
                                        .text_size(s.px(15.0))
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
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(22.0))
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
                                    .child(theme::icon_svg("search", s.px(24.0), false)),
                            )
                            .child(theme::icon_svg("sort", s.px(24.0), false))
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
                                    .child(theme::icon_svg("user", s.px(24.0), false)),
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
                    .gap(s.px(22.0))
                    .when(items.is_empty(), |d| {
                        d.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(s.px(18.0))
                                .child(components::empty_state_card(
                                    "library",
                                    if self.library_items.is_empty() {
                                        "No games installed yet"
                                    } else {
                                        "No Items Match This Filter"
                                    },
                                    "Open Store to install Steam, Epic, or Flathub titles.",
                                    s,
                                    opaque,
                                ))
                                .child(
                                    components::primary_pill_button(
                                        "Open Store",
                                        Some("store"),
                                        self.focus.is_focused("library:item:0")
                                            || self.focus.is_focused("library:open_store"),
                                        false,
                                        s,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(
                                                ShellRoute::Store(StoreTab::Catalogue),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("store:spotlight");
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        )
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
                    ActionPrompt::new(UiAction::SwitchTabs, "Filter"),
                    ActionPrompt::new(UiAction::Confirm, "Launch"),
                    ActionPrompt::new(UiAction::Options, "Manage"),
                    ActionPrompt::new(UiAction::Search, "Search"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }

    fn render_library_row(
        items: &[(usize, InstalledItem)],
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
            .gap(s.px(20.0))
            .children(range.map(|slot| {
                let Some((orig_idx, item)) = items.get(slot) else {
                    return div().flex_1().h_full().into_any_element();
                };
                let orig_idx = *orig_idx;
                let fid = format!("library:item:{slot}");
                let focused = active_focus == fid;
                let media = if item.is_app_card() {
                    components::app_icon_tile(
                        item.cover_key.as_deref(),
                        item.source.icon_name(),
                        s.r_cover(),
                        s,
                    )
                    .into_any_element()
                } else {
                    components::async_cover_image(
                        item.cover_key.as_deref(),
                        item.source.icon_name(),
                        s.r_cover(),
                        s,
                    )
                    .into_any_element()
                };

                div()
                    .id(("library-card-hover", orig_idx))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |v, hovered: &bool, _, _| {
                        if *hovered && let Some(it) = v.library_items.get(orig_idx) {
                            let req = AtriumShellView::detail_request_for_installed(it);
                            v.schedule_detail_prefetch(req);
                        }
                    }))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.open_installed_detail(orig_idx, cx);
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
                            .child(media)
                            // Subtle monochrome true-source icon bottom-left
                            .child(
                                div()
                                    .absolute()
                                    .left(s.px(12.0))
                                    .bottom(s.px(12.0))
                                    .size(s.px(28.0))
                                    .rounded(s.r_pill())
                                    .bg(theme::scrim_bottom())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(theme::icon_svg(
                                        item.source.icon_name(),
                                        s.px(15.0),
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
                            .text_size(s.px(16.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_primary())
                            .truncate()
                            .child(item.title.clone()),
                    )
                    .into_any_element()
            }))
    }
}
