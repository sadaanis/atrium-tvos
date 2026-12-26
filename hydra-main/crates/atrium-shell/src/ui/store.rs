//! Screen 3 — Unified Storefront (Pass 1 Two-Renderer Card Architecture & Rich Live Tabs).
//!
//! - `Featured`: Hydra Hot Catalogue (distinct from `Steam`!)
//! - `Steam`: Steam `featuredcategories` + `featured` (hardware filtered out)
//! - `Epic`: Epic `storefrontLayout` + `freeGamesPromotions` (12+ live games!)
//! - `Apps`: Flathub API v2 high-res icons ONLY via Card Type B `app_icon_tile` (zero screenshots!)
//! - Deduplicated subtitles (`components::dedup_badges`) and honest external handoff on `INSTALL`.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use atrium_shell::store_api::StoreEntry;
use gpui::{
    Context, FontWeight, ImageSource, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    Styled, StyledImage, div, img, linear_color_stop, linear_gradient, rgb, rgba,
};

use super::catalog::SourceKind;
use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

fn matches_store_tab(entry: &StoreEntry, tab: StoreTab) -> bool {
    match tab {
        StoreTab::Featured => entry.is_featured_pick,
        StoreTab::Steam => entry.source == SourceKind::Steam && !entry.is_featured_pick,
        StoreTab::Epic => entry.source == SourceKind::Epic,
        StoreTab::Apps => entry.source == SourceKind::Flathub,
        StoreTab::Free => entry.is_free,
    }
}

fn store_card_subtitle(entry: &StoreEntry) -> String {
    components::dedup_badges(&[entry.source.label(), &entry.price_label]).join("  •  ")
}

impl AtriumShellView {
    pub(crate) fn render_store(
        &mut self,
        tab: StoreTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let mut filtered: Vec<(usize, StoreEntry)> = self
            .store_catalog
            .iter()
            .enumerate()
            .filter(|(_, item)| matches_store_tab(item, tab))
            .map(|(i, it)| (i, it.clone()))
            .collect();

        // Fallback if Hydra Hot endpoint is unreachable: show cross-store highlights on Featured.
        if tab == StoreTab::Featured && filtered.is_empty() {
            filtered = self
                .store_catalog
                .iter()
                .enumerate()
                .filter(|(_, it)| !it.is_app_icon)
                .take(8)
                .map(|(i, it)| (i, it.clone()))
                .collect();
        }

        let backdrop_img = filtered.first().and_then(|(_, it)| {
            it.cover_key
                .as_deref()
                .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)))
        });

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .when(
                self.wallpaper.backend
                    == atrium_shell::wallpaper::WallpaperBackendKind::GameReactive,
                |d| d.child(theme::ambient_backdrop_dynamic(backdrop_img, 0.0, true, opaque)),
            )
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
                                    .child(theme::icon_svg("library", s.px(24.0), false)),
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
                                        .px(s.px(22.0))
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
                                                v.play_cue(
                                                    atrium_shell::audio_haptics::UiCue::FocusTick,
                                                );
                                                cx.notify();
                                            }),
                                        )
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
                                    .child(theme::icon_svg("settings", s.px(24.0), false)),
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
                                    .child(theme::icon_svg("user", s.px(24.0), false)),
                            ),
                    ),
            )
            // Body
            .child(if let Some((spot_idx, spot_item)) = filtered.first() {
                let spot_idx = *spot_idx;
                let right_cards: Vec<(usize, StoreEntry)> =
                    filtered.iter().skip(1).take(4).cloned().collect();
                let spot_media = if spot_item.is_app_icon {
                    let tint = spot_item
                        .cover_key
                        .as_deref()
                        .map(artwork::get_tint_rgb)
                        .unwrap_or(0x19212c);
                    let tint_rgba = (tint << 8) | 0xff;
                    let emblem_content = match spot_item
                        .cover_key
                        .as_deref()
                        .and_then(artwork::get_cached)
                    {
                        Some(image) => img(ImageSource::Image(image))
                            .size(s.px(112.0))
                            .rounded(s.px(20.0))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        None => theme::icon_svg(spot_item.source.icon_name(), s.px(64.0), true)
                            .into_any_element(),
                    };
                    div()
                        .relative()
                        .size_full()
                        .rounded(s.r_panel())
                        .overflow_hidden()
                        .bg(linear_gradient(
                            155.0,
                            linear_color_stop(rgba(tint_rgba), 0.0),
                            linear_color_stop(rgb(theme::BG_BASE), 1.0),
                        ))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(gpui::relative(0.45))
                                .bg(theme::specular_top_gradient()),
                        )
                        .child(
                            div()
                                .absolute()
                                .top(gpui::relative(0.14))
                                .left_0()
                                .right_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .size(s.px(144.0))
                                        .rounded(s.px(28.0))
                                        .bg(theme::surface_elevated(opaque))
                                        .border_1()
                                        .border_color(theme::border_sheen())
                                        .shadow(theme::card_shadow())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(emblem_content),
                                ),
                        )
                        .into_any_element()
                } else {
                    components::async_cover_image(
                        spot_item
                            .poster_key
                            .as_deref()
                            .or(spot_item.cover_key.as_deref()),
                        spot_item.source.icon_name(),
                        s.r_panel(),
                        s,
                    )
                    .into_any_element()
                };
                let spot_badges =
                    components::dedup_badges(&[&spot_item.price_label, spot_item.source.label()]);
                let spot_meta =
                    components::dedup_badges(&[&spot_item.genre_meta, spot_item.source.label()])
                        .join("  •  ");
                let spot_desc = if spot_item.is_app_icon && !spot_item.description.trim().is_empty()
                {
                    let trimmed: String = spot_item.description.trim().chars().take(120).collect();
                    Some(if spot_item.description.trim().chars().count() > 120 {
                        format!("{trimmed}…")
                    } else {
                        trimmed
                    })
                } else {
                    None
                };

                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(24.0))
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
                                    v.open_store_detail(spot_idx, cx);
                                }),
                            )
                            .child(spot_media)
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
                                    .p(s.px(28.0))
                                    .flex()
                                    .flex_col()
                                    .items_start()
                                    .gap(s.px(12.0))
                                    .child(components::badge_pill(
                                        &spot_badges.join("  •  ").to_uppercase(),
                                        true,
                                        s,
                                    ))
                                    .child(
                                        s.display_hero(div())
                                            .child(spot_item.title.to_uppercase()),
                                    )
                                    .children(spot_desc.map(|desc| {
                                        s.body(div())
                                            .max_w_full()
                                            .max_h(s.px(48.0))
                                            .overflow_hidden()
                                            .child(desc)
                                    }))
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
                                    .child(s.caption_meta(div()).child(spot_meta)),
                            ),
                    )
                    // Right 2x2 Grid (~60%)
                    .child(if right_cards.is_empty() {
                        div().flex_1().h_full().flex().items_center().child(
                            components::empty_state_card(
                                "store",
                                "No Additional Titles in This Filter",
                                "Switch tabs with LB / RB to browse Hydra, Steam, Epic, and Flathub.",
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
                        "Fetching featured titles from Hydra, Steam, Epic Games, and Flathub.",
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
                    ActionPrompt::new(UiAction::SwitchTabs, "Tabs"),
                    ActionPrompt::new(UiAction::Confirm, "Select"),
                    ActionPrompt::new(UiAction::Back, "Back"),
                    ActionPrompt::new(UiAction::Search, "Search"),
                ],
                &self.input,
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
                let is_app = card.is_app_icon;
                let genre_badge =
                    (!is_app && !card.genre_meta.is_empty()).then(|| card.genre_meta.clone());

                let media_node = if is_app {
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .rounded(s.r_tag())
                        .overflow_hidden()
                        .child(components::app_icon_tile(
                            card.cover_key.as_deref(),
                            card.source.icon_name(),
                            s.r_tag(),
                            s,
                        ))
                        .into_any_element()
                } else {
                    // Exact 460:215 / landscape container with ObjectFit::Contain so box-art logos
                    // (`Spider-Man`, `Red Dead Redemption 2`, `Ghost of Tsushima`) never slice!
                    let art_content = match card.cover_key.as_deref().and_then(artwork::get_cached)
                    {
                        Some(image) => img(ImageSource::Image(image))
                            .size_full()
                            .rounded(s.r_tag())
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        None => div()
                            .opacity(0.65)
                            .child(theme::icon_svg(card.source.icon_name(), s.px(36.0), false))
                            .into_any_element(),
                    };
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w_full()
                                .h(s.px(232.0))
                                .rounded(s.r_tag())
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(art_content),
                        )
                        .into_any_element()
                };

                components::apply_focus_border(
                    components::glass_surface(GlassVariant::Card, s, opaque)
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .p(s.px(14.0))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .gap(s.px(12.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.open_store_detail(orig_idx, cx);
                            }),
                        )
                        .child(media_node)
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(s.px(10.0))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(s.px(10.0))
                                        .child(theme::icon_svg(
                                            card.source.icon_name(),
                                            s.px(20.0),
                                            true,
                                        ))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap(s.px(1.0))
                                                .child(
                                                    div()
                                                        .text_size(s.px(16.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme::text_primary())
                                                        .truncate()
                                                        .child(card.title.clone()),
                                                )
                                                .child(
                                                    s.caption_meta(div())
                                                        .truncate()
                                                        .child(store_card_subtitle(card)),
                                                ),
                                        ),
                                )
                                .children(
                                    genre_badge.map(|g| components::badge_pill(&g, false, s)),
                                ),
                        ),
                    focused,
                )
                .into_any_element()
            }))
    }
}
