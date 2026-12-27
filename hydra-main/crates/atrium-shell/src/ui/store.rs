//! Screen 3 — Hydra Neo Storefront, Real Pagination, Multi-Select Filters & Clean Flathub Apps.
//!
//! - Frosted 10-item Left Navigation Rail (`Catalogue`, `Trending`, `For You`, `Steam`, `Epic`,
//!   `Free`, `Classics & Recomps`, `Apps (Flathub)`, `Download Sources`, `Downloads`).
//! - Top controls bar: inline search input, multi-select Genre / Platform / Controller /
//!   Linux Gold+ / Flathub category chips, and Sort selector.
//! - Featured Hero Banner strictly excluded from the paginated 3-column grid below (zero dupes).
//! - Strict Two-Renderer Card Architecture:
//!   - Card Type A (Games): `460:215` / `16:9` landscape headers with zero sliced logos.
//!   - Card Type B (Flathub Apps): Apple tvOS centered high-res icon over dark tonal radial
//!     gradient (`components::app_icon_tile` — NEVER `screenshots[0]` desktop windows!).
//! - Muted shimmer skeletons while loading next page and explicit `Load More` + D-pad pagination.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::audio_haptics::UiCue;
use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use atrium_shell::store_api::{FlathubCategory, QUICK_GENRE_CHIPS, StoreEntry};
use gpui::{
    Context, FontWeight, ImageSource, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, div, img, linear_color_stop, linear_gradient,
    rgb, rgba,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

fn format_compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        let s = n.to_string();
        let mut out = String::with_capacity(s.len() + 2);
        for (i, ch) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        out.chars().rev().collect()
    } else {
        n.to_string()
    }
}

fn game_card_subtitle(entry: &StoreEntry) -> String {
    let mut parts: Vec<&str> = vec![entry.source.label()];
    if let Some(plat) = entry.platform_label.as_deref()
        && !plat.is_empty()
    {
        parts.push(plat);
    } else if !entry.price_label.is_empty() {
        parts.push(&entry.price_label);
    }
    let year_s = entry.release_year.map(|y| y.to_string());
    if let Some(y) = year_s.as_deref() {
        parts.push(y);
    }
    components::dedup_badges(&parts).join("  •  ")
}

fn app_card_subtitle(entry: &StoreEntry) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if let Some(dev) = entry.developer.as_deref()
        && !dev.is_empty()
    {
        parts.push(dev);
    } else {
        parts.push("Flathub");
    }
    if !entry.price_label.is_empty() {
        parts.push(&entry.price_label);
    }
    components::dedup_badges(&parts).join("  •  ")
}

fn protondb_label(tier: &str) -> String {
    let low = tier.trim().to_ascii_lowercase();
    match low.as_str() {
        "native" => "Native".to_string(),
        "platinum" => "Platinum".to_string(),
        "gold" => "Gold".to_string(),
        "silver" => "Silver".to_string(),
        "bronze" => "Bronze".to_string(),
        "borked" => "Borked".to_string(),
        _ => tier.trim().to_string(),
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
        let pointer_mode = self.input.is_pointer_mode();
        let active_focus = self.focus.active().as_str().to_string();
        let active_downloads = self.downloads.iter().filter(|d| d.active).count();

        let count_pill_label = match tab {
            StoreTab::DownloadSources => {
                let user_n = self.download_sources.len();
                if user_n == 0 {
                    "4 built-in".to_string()
                } else {
                    format!("4 built-in • {user_n} custom")
                }
            }
            StoreTab::Downloads => format!("{active_downloads} active"),
            StoreTab::Apps => {
                if self.store_total_count > 0 {
                    format!("{} apps", format_compact_count(self.store_total_count))
                } else if self.store_page_loading {
                    "Loading…".to_string()
                } else {
                    "Flathub v2".to_string()
                }
            }
            _ => {
                if self.store_total_count > 0 {
                    format!("{} titles", format_compact_count(self.store_total_count))
                } else if self.store_page_loading {
                    "Loading…".to_string()
                } else {
                    tab.label().to_string()
                }
            }
        };

        let backdrop_img = self.store_catalog.first().and_then(|it| {
            it.hero_key
                .as_deref()
                .or(it.cover_key.as_deref())
                .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)))
        });

        let prompts: Vec<ActionPrompt> = if matches!(tab, StoreTab::DownloadSources) {
            vec![
                ActionPrompt::new(UiAction::SwitchTabs, "Sections"),
                ActionPrompt::new(UiAction::Confirm, "Select"),
                ActionPrompt::new(UiAction::Back, "Back"),
            ]
        } else {
            vec![
                ActionPrompt::new(UiAction::SwitchTabs, "Sections"),
                ActionPrompt::new(UiAction::Confirm, "Open / Install"),
                ActionPrompt::new(UiAction::Options, "Sort"),
                ActionPrompt::new(UiAction::Search, "Search"),
                ActionPrompt::new(UiAction::Back, "Back"),
            ]
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(
                self.wallpaper.backend
                    == atrium_shell::wallpaper::WallpaperBackendKind::GameReactive,
                |d| {
                    d.child(theme::ambient_backdrop_dynamic(
                        backdrop_img,
                        0.0,
                        true,
                        opaque,
                    ))
                },
            )
            // Header (`64px` at 1080p)
            .child(self.render_store_header(&count_pill_label, s, opaque, cx))
            // Main 2-column Hydra Neo body: Left Navigation Rail + Right Paginated Canvas
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(s.margin_x())
                    .pb(s.px(12.0))
                    .flex()
                    .flex_row()
                    .gap(s.px(20.0))
                    .child(self.render_store_rail(
                        tab,
                        active_downloads,
                        s,
                        opaque,
                        pointer_mode,
                        cx,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap(s.px(14.0))
                            .when(
                                !matches!(tab, StoreTab::DownloadSources)
                                    && !(tab == StoreTab::Classics
                                        && self.classics_sub_tab
                                            != atrium_shell::router::ClassicsSubTab::Catalogue),
                                |d| {
                                    d.child(self.render_store_controls_bar(
                                        tab,
                                        &active_focus,
                                        s,
                                        opaque,
                                        pointer_mode,
                                        cx,
                                    ))
                                },
                            )
                            .when(tab == StoreTab::Classics, |d| {
                                d.child(self.render_classics_subtab_strip(s, opaque, cx))
                            })
                            .child(self.render_store_canvas(
                                tab,
                                &active_focus,
                                s,
                                opaque,
                                pointer_mode,
                                cx,
                            )),
                    ),
            )
            // Anchored Bottom Telemetry Bar
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &prompts,
                &self.input,
                s,
                opaque,
            ))
            .when(self.ps2_memcards_modal_open, |d| {
                d.child(self.render_ps2_memcards_modal(s, opaque, cx))
            })
            .when(self.ps4_pkg_modal_open, |d| {
                d.child(self.render_ps4_pkg_modal(s, opaque, cx))
            })
            .when(self.rom_rematch_modal_open, |d| {
                d.child(self.render_rom_rematch_modal(s, opaque, cx))
            })
            .when(self.recomp_rom_modal_open, |d| {
                d.child(self.render_recomp_rom_modal(s, opaque, cx))
            })
    }

    fn render_store_header(
        &self,
        count_label: &str,
        s: Scale,
        _opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .relative()
            .w_full()
            .h(s.px(64.0))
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
                    .gap(s.px(18.0))
                    .child(
                        div()
                            .p(s.px(4.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.store_search_focused = false;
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
                                    v.store_search_focused = false;
                                    v.router.navigate(
                                        ShellRoute::Library(LibraryFilter::All),
                                        Instant::now(),
                                    );
                                    v.focus.reset_to("library:item:0");
                                    cx.notify();
                                }),
                            )
                            .child(theme::icon_svg("library", s.px(22.0), false)),
                    )
                    .child(div().w(s.px(1.0)).h(s.px(20.0)).bg(theme::border_chrome()))
                    .child(s.title_page(div()).child("STORE"))
                    .child(
                        div()
                            .font_features(theme::tabular_nums())
                            .child(components::badge_pill(count_label, false, s)),
                    ),
            )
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
                                    v.open_overlay(OverlayMode::GlobalSearch, "search:input", cx);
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
                                    v.store_search_focused = false;
                                    v.router.navigate(
                                        ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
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
                                    v.store_search_focused = false;
                                    v.router.navigate(ShellRoute::Greeter, Instant::now());
                                    v.focus.reset_to("greeter:profile:0");
                                    cx.notify();
                                }),
                            )
                            .child(theme::icon_svg("user", s.px(22.0), false)),
                    ),
            )
    }

    fn render_store_rail(
        &self,
        active_tab: StoreTab,
        active_downloads: usize,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Panel, s, opaque)
            .w(s.px(228.0))
            .h_full()
            .flex_none()
            .p(s.px(12.0))
            .flex()
            .flex_col()
            .gap(s.px(4.0))
            .child(
                div()
                    .px(s.px(10.0))
                    .pt(s.px(4.0))
                    .pb(s.px(6.0))
                    .child(s.micro_label(div()).child("DISCOVER & SOURCES")),
            )
            .children(StoreTab::ALL.into_iter().map(|t| {
                let selected = t == active_tab;
                components::apply_pointer_hover(
                    components::apply_selected_surface(
                        div()
                            .w_full()
                            .h(s.px(40.0))
                            .px(s.px(12.0))
                            .rounded(s.r_tag())
                            .border_1()
                            .border_color(theme::transparent())
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(s.px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.store_search_focused = false;
                                    if t == StoreTab::Downloads {
                                        v.router.navigate(ShellRoute::Downloads, Instant::now());
                                        v.focus.reset_to("downloads:pause");
                                        v.play_cue(UiCue::ConfirmChime);
                                        cx.notify();
                                    } else {
                                        v.router.navigate(ShellRoute::Store(t), Instant::now());
                                        v.focus.reset_to("store:spotlight");
                                        v.play_cue(UiCue::FocusTick);
                                        v.fetch_store_tab_page(t, 0, true, cx);
                                    }
                                }),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .child(theme::icon_svg(t.icon_name(), s.px(16.0), selected))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(s.px(14.0))
                                            .font_weight(if selected {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if selected {
                                                theme::text_primary()
                                            } else {
                                                theme::text_secondary()
                                            })
                                            .child(t.label()),
                                    ),
                            )
                            .when(t == StoreTab::Downloads && active_downloads > 0, |d| {
                                d.child(div().font_features(theme::tabular_nums()).child(
                                    components::badge_pill(&active_downloads.to_string(), true, s),
                                ))
                            }),
                        selected,
                        opaque,
                    ),
                    pointer_mode && !selected,
                    opaque,
                )
            }))
    }

    fn render_store_controls_bar(
        &self,
        tab: StoreTab,
        active_focus: &str,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let search_focused = active_focus == "store:search" || self.store_search_focused;
        let query_text = if self.store_filters.query.is_empty() {
            if tab == StoreTab::Apps {
                "Search Flathub apps…".to_string()
            } else {
                "Search Hydra, Steam, Epic, Classics…".to_string()
            }
        } else {
            self.store_filters.query.clone()
        };
        let has_query = !self.store_filters.query.is_empty();
        let sort_label = format!("Sort: {}", self.store_filters.sort.label());
        let is_apps = tab == StoreTab::Apps;

        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(s.px(10.0))
            // Row 1: Inline search pill + Sort selector
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(12.0))
                    .child(components::apply_focus_border(
                        components::glass_surface(GlassVariant::Pill, s, opaque)
                            .flex_1()
                            .min_w_0()
                            .h(s.px(42.0))
                            .px(s.px(16.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(s.px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.store_search_focused = true;
                                    v.focus.set("store:search");
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .child(theme::icon_svg("search", s.px(16.0), search_focused))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(s.px(14.0))
                                            .text_color(if has_query {
                                                theme::text_primary()
                                            } else {
                                                theme::text_muted()
                                            })
                                            .child(if self.store_search_focused && has_query {
                                                format!("{}|", self.store_filters.query)
                                            } else {
                                                query_text
                                            }),
                                    ),
                            )
                            .when(has_query, |d| {
                                d.child(
                                    div()
                                        .px(s.px(8.0))
                                        .py(s.px(3.0))
                                        .rounded(s.r_pill())
                                        .bg(theme::surface_inset())
                                        .text_size(s.px(12.0))
                                        .text_color(theme::text_secondary())
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.store_filters.query.clear();
                                                v.store_search_focused = false;
                                                v.fetch_store_tab_page(tab, 0, true, cx);
                                            }),
                                        )
                                        .child("Clear"),
                                )
                            }),
                        search_focused,
                    ))
                    .child(components::apply_pointer_hover(
                        components::glass_surface(GlassVariant::Pill, s, opaque)
                            .h(s.px(42.0))
                            .px(s.px(16.0))
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(8.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.store_filters.sort = v.store_filters.sort.next();
                                    v.play_cue(UiCue::FocusTick);
                                    v.fetch_store_tab_page(tab, 0, true, cx);
                                }),
                            )
                            .child(
                                div()
                                    .text_size(s.px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(sort_label),
                            ),
                        pointer_mode,
                        opaque,
                    )),
            )
            // Row 2: Multi-select filter chips (Games vs Flathub categories)
            .child(if is_apps {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(s.px(8.0))
                    .children(FlathubCategory::ALL.into_iter().map(|cat| {
                        let selected = self.store_filters.flathub_category == cat;
                        Self::render_filter_chip(
                            cat.label(),
                            selected,
                            s,
                            opaque,
                            pointer_mode,
                            cx.listener(move |v, _, _, cx| {
                                v.store_filters.flathub_category = cat;
                                v.play_cue(UiCue::FocusTick);
                                v.fetch_store_tab_page(tab, 0, true, cx);
                            }),
                        )
                    }))
                    .child(Self::render_filter_chip(
                        "Verified Only",
                        self.store_filters.verified_only,
                        s,
                        opaque,
                        pointer_mode,
                        cx.listener(move |v, _, _, cx| {
                            v.store_filters.verified_only = !v.store_filters.verified_only;
                            v.play_cue(UiCue::FocusTick);
                            v.fetch_store_tab_page(tab, 0, true, cx);
                        }),
                    ))
                    .into_any_element()
            } else {
                let any_active = !self.store_filters.genres.is_empty()
                    || self.store_filters.controller_only
                    || self.store_filters.linux_gold_plus;
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(s.px(8.0))
                    .children(QUICK_GENRE_CHIPS.iter().map(|genre| {
                        let g_static = *genre;
                        let selected = self.store_filters.has_genre(g_static);
                        Self::render_filter_chip(
                            g_static,
                            selected,
                            s,
                            opaque,
                            pointer_mode,
                            cx.listener(move |v, _, _, cx| {
                                v.store_filters.toggle_genre(g_static);
                                v.play_cue(UiCue::FocusTick);
                                v.fetch_store_tab_page(tab, 0, true, cx);
                            }),
                        )
                    }))
                    .child(Self::render_filter_chip(
                        "Controller",
                        self.store_filters.controller_only,
                        s,
                        opaque,
                        pointer_mode,
                        cx.listener(move |v, _, _, cx| {
                            v.store_filters.controller_only = !v.store_filters.controller_only;
                            v.play_cue(UiCue::FocusTick);
                            v.fetch_store_tab_page(tab, 0, true, cx);
                        }),
                    ))
                    .child(Self::render_filter_chip(
                        "Linux / Gold+",
                        self.store_filters.linux_gold_plus,
                        s,
                        opaque,
                        pointer_mode,
                        cx.listener(move |v, _, _, cx| {
                            v.store_filters.linux_gold_plus = !v.store_filters.linux_gold_plus;
                            v.play_cue(UiCue::FocusTick);
                            v.fetch_store_tab_page(tab, 0, true, cx);
                        }),
                    ))
                    .when(any_active, |d| {
                        d.child(Self::render_filter_chip(
                            "Reset Filters",
                            false,
                            s,
                            opaque,
                            pointer_mode,
                            cx.listener(move |v, _, _, cx| {
                                v.store_filters.genres.clear();
                                v.store_filters.controller_only = false;
                                v.store_filters.linux_gold_plus = false;
                                v.play_cue(UiCue::FocusTick);
                                v.fetch_store_tab_page(tab, 0, true, cx);
                            }),
                        ))
                    })
                    .into_any_element()
            })
    }

    fn render_filter_chip(
        label: &str,
        selected: bool,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        on_click: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        let base = if selected {
            div()
                .bg(theme::text_primary())
                .border_1()
                .border_color(theme::text_primary())
                .text_color(rgb(theme::BG_BASE))
        } else {
            components::apply_pointer_hover(
                components::glass_surface(GlassVariant::Pill, s, opaque)
                    .text_color(theme::text_secondary()),
                pointer_mode,
                opaque,
            )
        };
        base.h(s.px(32.0))
            .px(s.px(14.0))
            .rounded(s.r_pill())
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_mouse_down(gpui::MouseButton::Left, on_click)
            .text_size(s.px(12.5))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .child(label.to_string())
    }

    fn render_store_canvas(
        &self,
        tab: StoreTab,
        active_focus: &str,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if tab == StoreTab::DownloadSources {
            return self
                .render_download_sources_view(s, opaque, pointer_mode, cx)
                .into_any_element();
        }
        if tab == StoreTab::Classics {
            match self.classics_sub_tab {
                atrium_shell::router::ClassicsSubTab::Emulators => {
                    return self
                        .render_classics_emulators_view(s, opaque, cx)
                        .into_any_element();
                }
                atrium_shell::router::ClassicsSubTab::Recomps => {
                    return self
                        .render_classics_recomps_view(s, opaque, cx)
                        .into_any_element();
                }
                atrium_shell::router::ClassicsSubTab::Roms => {
                    return self
                        .render_classics_roms_view(s, opaque, cx)
                        .into_any_element();
                }
                atrium_shell::router::ClassicsSubTab::Catalogue => {}
            }
        }

        let scroll = div()
            .id("store-browse-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.store_scroll)
            .pr(s.px(6.0))
            .flex()
            .flex_col()
            .gap(s.px(18.0));

        if self.store_catalog.is_empty() && self.store_page_loading {
            return scroll
                .child(Self::render_hero_skeleton(s, opaque))
                .child(Self::render_grid_skeleton_rows(2, s, opaque))
                .into_any_element();
        }

        if self.store_catalog.is_empty() {
            let (title, guidance) = if !self.store_filters.is_unfiltered() {
                (
                    "No Matching Titles",
                    "Try clearing one or more active filters or widening your search query.",
                )
            } else {
                (
                    "Store Catalog Unavailable Offline",
                    "Check your network connection or select another section from the left rail.",
                )
            };
            let btn_label = if !self.store_filters.is_unfiltered() {
                "Reset Filters"
            } else {
                "Retry"
            };
            return scroll
                .child(
                    div()
                        .w_full()
                        .pt(s.px(40.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(s.px(16.0))
                        .child(components::empty_state_card(
                            "store", title, guidance, s, opaque,
                        ))
                        .child(
                            components::glass_pill_button(btn_label, None, false, s, opaque)
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.store_filters.genres.clear();
                                        v.store_filters.query.clear();
                                        v.store_filters.controller_only = false;
                                        v.store_filters.linux_gold_plus = false;
                                        v.store_filters.verified_only = false;
                                        v.fetch_store_tab_page(tab, 0, true, cx);
                                    }),
                                ),
                        ),
                )
                .into_any_element();
        }

        // Featured Hero Banner (`store_catalog[0]`) — strictly excluded from the grid below!
        let spot = &self.store_catalog[0];
        let grid_entries: Vec<(usize, StoreEntry)> = self
            .store_catalog
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, e)| (i, e.clone()))
            .collect();

        let rows: Vec<Vec<(usize, StoreEntry)>> =
            grid_entries.chunks(3).map(|chunk| chunk.to_vec()).collect();

        let shown = self.store_catalog.len();
        let total = self.store_total_count.max(shown as u64);
        let footer_text = if self.store_has_more {
            format!(
                "Showing {} of {} {}",
                format_compact_count(shown as u64),
                format_compact_count(total),
                if tab == StoreTab::Apps {
                    "apps"
                } else {
                    "titles"
                }
            )
        } else {
            format!(
                "Showing all {} {}",
                format_compact_count(shown as u64),
                if tab == StoreTab::Apps {
                    "apps"
                } else {
                    "titles"
                }
            )
        };

        let mut row_els = Vec::with_capacity(rows.len());
        for row in rows {
            row_els.push(Self::render_store_grid_row(
                row,
                active_focus,
                s,
                opaque,
                pointer_mode,
                cx,
            ));
        }

        scroll
            .child(self.render_featured_hero_banner(
                spot,
                active_focus == "store:spotlight",
                s,
                opaque,
                cx,
            ))
            .children(row_els)
            .when(self.store_page_loading, |d| {
                d.child(Self::render_grid_skeleton_rows(2, s, opaque))
            })
            .child(
                div()
                    .w_full()
                    .pt(s.px(4.0))
                    .pb(s.px(18.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        s.caption_meta(div())
                            .font_features(theme::tabular_nums())
                            .child(footer_text),
                    )
                    .when(self.store_has_more && !self.store_page_loading, |d| {
                        d.child(
                            components::glass_pill_button(
                                "Load More",
                                None,
                                active_focus == "store:load_more",
                                s,
                                opaque,
                            )
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |v, _, _, cx| {
                                    v.fetch_store_tab_page(tab, v.store_page + 1, false, cx);
                                }),
                            ),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_featured_hero_banner(
        &self,
        spot: &StoreEntry,
        focused: bool,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if spot.is_app_icon {
            // Card Type B — Apple tvOS App Spotlight (high-res icon ONLY, zero screenshots!)
            let tint = spot
                .cover_key
                .as_deref()
                .map(artwork::get_tint_rgb)
                .unwrap_or(0x19212c);
            let tint_rgba = (tint << 8) | 0xff;
            let emblem_content = match spot.cover_key.as_deref().and_then(artwork::get_cached) {
                Some(image) => img(ImageSource::Image(image))
                    .size(s.px(104.0))
                    .rounded(s.px(20.0))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => {
                    theme::icon_svg(spot.source.icon_name(), s.px(56.0), true).into_any_element()
                }
            };
            let summary = if spot.description.trim().is_empty() {
                "Verified Flatpak application ready for living-room use.".to_string()
            } else {
                let chars = spot.description.trim().chars().count();
                let clipped: String = spot.description.trim().chars().take(150).collect();
                if chars > 150 {
                    format!("{clipped}…")
                } else {
                    clipped
                }
            };
            let mut badge_row = vec!["FLATHUB".to_string()];
            if spot.verified {
                badge_row.push("VERIFIED".to_string());
            }
            if let Some(cat) = spot.flathub_category {
                badge_row.push(cat.label().to_uppercase());
            }

            return components::apply_focus_border(
                div()
                    .relative()
                    .w_full()
                    .h(s.px(220.0))
                    .flex_none()
                    .rounded(s.r_panel())
                    .overflow_hidden()
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgba(tint_rgba), 0.0),
                        linear_color_stop(rgb(theme::BG_BASE), 1.0),
                    ))
                    .border_1()
                    .border_color(theme::border_card())
                    .shadow(theme::card_shadow())
                    .px(s.px(32.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(30.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.open_store_detail(0, cx);
                        }),
                    )
                    .child(
                        div()
                            .size(s.px(136.0))
                            .flex_none()
                            .rounded(s.px(26.0))
                            .bg(theme::surface_elevated(opaque))
                            .border_1()
                            .border_color(theme::border_sheen())
                            .shadow(theme::card_shadow())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(emblem_content),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(s.px(10.0))
                            .child(
                                div().flex().flex_row().flex_wrap().gap(s.px(8.0)).children(
                                    badge_row
                                        .into_iter()
                                        .map(|b| components::badge_pill(&b, b == "VERIFIED", s)),
                                ),
                            )
                            .child(s.display_hero(div()).truncate().child(spot.title.clone()))
                            .child(s.body(div()).max_w(s.px(760.0)).truncate().child(summary))
                            .child(
                                div()
                                    .pt(s.px(2.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(14.0))
                                    .child(
                                        components::primary_pill_button(
                                            "INSTALL", None, false, false, s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.start_store_install(0, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        s.caption_meta(div())
                                            .font_features(theme::tabular_nums())
                                            .child(app_card_subtitle(spot)),
                                    ),
                            ),
                    ),
                focused,
            )
            .into_any_element();
        }

        // Card Type A — Landscape Featured Game Hero Banner (uncropped side cover for Classics)
        let hero_key = spot.hero_key.as_deref().or(spot.cover_key.as_deref());
        let art_layer = if spot.is_classic {
            let blurred = hero_key
                .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)));
            let tint = hero_key.map(artwork::get_tint_rgb).unwrap_or(0x161c26);
            let tint_rgba = (tint << 8) | 0xff;
            div()
                .absolute()
                .inset_0()
                .rounded(s.r_panel())
                .bg(linear_gradient(
                    135.0,
                    linear_color_stop(rgba(tint_rgba), 0.0),
                    linear_color_stop(rgb(theme::BG_BASE), 1.0),
                ))
                .children(blurred.map(|image| {
                    img(ImageSource::Image(image))
                        .absolute()
                        .inset_0()
                        .size_full()
                        .rounded(s.r_panel())
                        .object_fit(ObjectFit::Cover)
                        .opacity(0.45)
                }))
                .into_any_element()
        } else {
            match hero_key.and_then(artwork::get_cached) {
                Some(image) => img(ImageSource::Image(image))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(s.r_panel())
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => div()
                    .absolute()
                    .inset_0()
                    .bg(theme::surface_inset())
                    .flex()
                    .items_center()
                    .justify_end()
                    .pr(s.px(48.0))
                    .opacity(0.35)
                    .child(theme::icon_svg(spot.source.icon_name(), s.px(96.0), false))
                    .into_any_element(),
            }
        };
        let classic_cover_card = if spot.is_classic {
            spot.cover_key
                .as_deref()
                .and_then(artwork::get_cached)
                .map(|image| {
                    div()
                        .absolute()
                        .right(s.px(32.0))
                        .top(s.px(28.0))
                        .w(s.px(156.0))
                        .h(s.px(212.0))
                        .rounded(s.r_tag())
                        .overflow_hidden()
                        .bg(theme::surface_inset())
                        .border_1()
                        .border_color(theme::border_sheen())
                        .shadow(theme::card_shadow())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(ImageSource::Image(image))
                                .size_full()
                                .object_fit(ObjectFit::Contain),
                        )
                })
        } else {
            None
        };
        let show_extra_price_pill = !spot.price_label.is_empty()
            && spot
                .release_year
                .is_none_or(|y| spot.price_label.trim() != y.to_string());

        let mut pills: Vec<String> = vec![spot.source.label().to_uppercase()];
        if let Some(plat) = spot.platform_label.as_deref()
            && !plat.is_empty()
        {
            pills.push(plat.to_uppercase());
        }
        if let Some(tier) = spot.protondb_tier.as_deref() {
            pills.push(format!("PROTONDB {}", protondb_label(tier).to_uppercase()));
        }
        if spot.controller_supported {
            pills.push("CONTROLLER".to_string());
        }
        if let Some(year) = spot.release_year {
            pills.push(year.to_string());
        }

        let subtitle = if !spot.genres.is_empty() {
            spot.genres
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("  •  ")
        } else if !spot.genre_meta.is_empty() {
            spot.genre_meta.clone()
        } else {
            game_card_subtitle(spot)
        };

        components::apply_focus_border(
            div()
                .relative()
                .w_full()
                .h(s.px(268.0))
                .flex_none()
                .rounded(s.r_panel())
                .overflow_hidden()
                .bg(theme::surface_panel(opaque))
                .border_1()
                .border_color(theme::border_card())
                .shadow(theme::card_shadow())
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|v, _, _, cx| {
                        v.open_store_detail(0, cx);
                    }),
                )
                .child(art_layer)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(s.r_panel())
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(theme::transparent(), 0.08),
                            linear_color_stop(theme::scrim_bottom(), 1.0),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(s.r_panel())
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(theme::scrim_bottom(), 0.0),
                            linear_color_stop(theme::transparent(), 0.72),
                        )),
                )
                .children(classic_cover_card)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .p(s.px(28.0))
                        .flex()
                        .flex_col()
                        .justify_end()
                        .items_start()
                        .gap(s.px(10.0))
                        .child(
                            div().flex().flex_row().flex_wrap().gap(s.px(8.0)).children(
                                pills
                                    .into_iter()
                                    .take(5)
                                    .map(|p| components::badge_pill(&p, false, s)),
                            ),
                        )
                        .child(
                            s.display_hero(div())
                                .max_w(s.px(820.0))
                                .truncate()
                                .child(spot.title.clone()),
                        )
                        .child(s.body(div()).truncate().child(subtitle))
                        .child(
                            div()
                                .pt(s.px(2.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(s.px(12.0))
                                .child(
                                    components::primary_pill_button(
                                        "VIEW DETAILS",
                                        None,
                                        false,
                                        false,
                                        s,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.open_store_detail(0, cx);
                                        }),
                                    ),
                                )
                                .when(show_extra_price_pill, |d| {
                                    d.child(components::badge_pill(&spot.price_label, true, s))
                                }),
                        ),
                ),
            focused,
        )
        .into_any_element()
    }

    fn render_store_grid_row(
        row: Vec<(usize, StoreEntry)>,
        active_focus: &str,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let missing = 3usize.saturating_sub(row.len());
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_row()
            .gap(s.gutter_sm())
            .children(row.into_iter().map(|(orig_idx, card)| {
                let fid = format!("store:card:{}", orig_idx.saturating_sub(1));
                let focused = active_focus == fid;
                Self::render_store_card(orig_idx, &card, focused, s, opaque, pointer_mode, cx)
            }))
            .children((0..missing).map(|_| div().flex_1().min_w_0().into_any_element()))
            .into_any_element()
    }

    fn render_store_card(
        orig_idx: usize,
        card: &StoreEntry,
        focused: bool,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if card.is_app_icon {
            // Card Type B — Apple tvOS App Card (icon over dark radial gradient ONLY!)
            let summary = if card.description.trim().is_empty() {
                "Verified Flatpak app".to_string()
            } else {
                card.description.trim().to_string()
            };
            return components::apply_focus_border(
                components::apply_pointer_hover(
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
                                v.open_store_detail(orig_idx, cx);
                            }),
                        )
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(s.px(134.0))
                                .rounded(s.r_tag())
                                .overflow_hidden()
                                .child(components::app_icon_tile(
                                    card.cover_key.as_deref(),
                                    card.source.icon_name(),
                                    s.r_tag(),
                                    s,
                                ))
                                .when(card.verified, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .top(s.px(8.0))
                                            .right(s.px(8.0))
                                            .child(components::badge_pill("Verified", true, s)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(s.px(3.0))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(15.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text_primary())
                                        .child(card.title.clone()),
                                )
                                .child(s.caption_meta(div()).truncate().child(summary))
                                .child(
                                    div()
                                        .text_size(s.px(12.0))
                                        .font_features(theme::tabular_nums())
                                        .text_color(theme::text_muted())
                                        .truncate()
                                        .child(app_card_subtitle(card)),
                                ),
                        ),
                    pointer_mode && !focused,
                    opaque,
                ),
                focused,
            )
            .into_any_element();
        }

        // Card Type A — Landscape Game Card (`ObjectFit::Cover` eliminates gray pillarboxes)
        // vs Classics 2:3 Box Art (`ObjectFit::Contain` over calm dominant-hue tonal backdrop).
        let is_classic = card.is_classic;
        let art_height = if is_classic { s.px(210.0) } else { s.px(164.0) };
        let art_node = match card.cover_key.as_deref().and_then(artwork::get_cached) {
            Some(image) => img(ImageSource::Image(image))
                .size_full()
                .rounded(s.r_tag())
                .object_fit(if is_classic {
                    ObjectFit::Contain
                } else {
                    ObjectFit::Cover
                })
                .into_any_element(),
            None => div()
                .opacity(0.45)
                .child(theme::icon_svg(card.source.icon_name(), s.px(34.0), false))
                .into_any_element(),
        };
        let art_bg = if is_classic {
            let tint = card
                .cover_key
                .as_deref()
                .map(artwork::get_tint_rgb)
                .unwrap_or(0x161c26);
            let tint_rgba = (tint << 8) | 0xff;
            div()
                .relative()
                .w_full()
                .h(art_height)
                .rounded(s.r_tag())
                .overflow_hidden()
                .bg(linear_gradient(
                    155.0,
                    linear_color_stop(rgba(tint_rgba), 0.0),
                    linear_color_stop(rgb(theme::BG_BASE), 1.0),
                ))
        } else {
            div()
                .relative()
                .w_full()
                .h(art_height)
                .rounded(s.r_tag())
                .overflow_hidden()
                .bg(theme::surface_inset())
        };

        let badge_overlay = card
            .protondb_tier
            .as_deref()
            .map(protondb_label)
            .or_else(|| is_classic.then(|| "Classic".to_string()));

        let card_div = components::apply_focus_border(
            components::apply_pointer_hover(
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .flex_1()
                    .min_w_0()
                    .p(s.px(12.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.open_store_detail(orig_idx, cx);
                        }),
                    )
                    .child(
                        art_bg
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(art_node)
                            .children(badge_overlay.map(|b| {
                                div()
                                    .absolute()
                                    .bottom(s.px(8.0))
                                    .left(s.px(8.0))
                                    .child(components::badge_pill(&b, false, s))
                            })),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .child(theme::icon_svg(card.source.icon_name(), s.px(18.0), true))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(2.0))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(s.px(15.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_primary())
                                            .child(card.title.clone()),
                                    )
                                    .child(
                                        s.caption_meta(div())
                                            .font_features(theme::tabular_nums())
                                            .truncate()
                                            .child(game_card_subtitle(card)),
                                    ),
                            ),
                    ),
                pointer_mode && !focused,
                opaque,
            ),
            focused,
        );
        card_div
            .id(("store-card-hover", orig_idx))
            .on_hover(cx.listener(move |v, hovered: &bool, _, _| {
                if *hovered && let Some(en) = v.store_catalog.get(orig_idx) {
                    let req = AtriumShellView::detail_request_for_store(en);
                    v.schedule_detail_prefetch(req);
                }
            }))
            .into_any_element()
    }

    fn render_hero_skeleton(s: Scale, opaque: bool) -> impl IntoElement {
        components::glass_surface(GlassVariant::Panel, s, opaque)
            .w_full()
            .h(s.px(268.0))
            .flex_none()
            .p(s.px(28.0))
            .flex()
            .flex_col()
            .justify_end()
            .gap(s.px(12.0))
            .child(
                div()
                    .w(s.px(140.0))
                    .h(s.px(22.0))
                    .rounded(s.r_pill())
                    .bg(theme::surface_inset()),
            )
            .child(
                div()
                    .w(s.px(380.0))
                    .h(s.px(38.0))
                    .rounded(s.r_tag())
                    .bg(theme::surface_inset()),
            )
            .child(
                div()
                    .w(s.px(150.0))
                    .h(s.px(40.0))
                    .rounded(s.r_pill())
                    .bg(theme::surface_inset()),
            )
    }

    fn render_grid_skeleton_rows(rows: usize, s: Scale, opaque: bool) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(s.gutter_sm())
            .children((0..rows).map(|_| {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.gutter_sm())
                    .children((0..3).map(|_| {
                        components::glass_surface(GlassVariant::Card, s, opaque)
                            .flex_1()
                            .min_w_0()
                            .p(s.px(12.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .child(
                                div()
                                    .w_full()
                                    .h(s.px(158.0))
                                    .rounded(s.r_tag())
                                    .bg(theme::surface_inset()),
                            )
                            .child(
                                div()
                                    .w(gpui::relative(0.68))
                                    .h(s.px(16.0))
                                    .rounded(s.r_tag())
                                    .bg(theme::surface_inset()),
                            )
                            .child(
                                div()
                                    .w(gpui::relative(0.42))
                                    .h(s.px(12.0))
                                    .rounded(s.r_tag())
                                    .bg(theme::surface_inset()),
                            )
                    }))
            }))
    }

    fn render_download_sources_view(
        &self,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let url_display = if self.source_url_input.is_empty() {
            "https://example.com/sources/feed.json  or  hydralauncher://install-source?urls=..."
                .to_string()
        } else if self.source_url_focused {
            format!("{}|", self.source_url_input)
        } else {
            self.source_url_input.clone()
        };

        div()
            .id("store-sources-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .pr(s.px(6.0))
            .flex()
            .flex_col()
            .gap(s.px(18.0))
            // Title & global actions
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(s.px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.0))
                            .child(s.title_page(div()).child("Download Sources"))
                            .child(s.body(div()).child(
                                "Manage official stores and custom Hydra JSON download feeds.",
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .child(
                                components::glass_pill_button(
                                    "Sync All",
                                    Some("refresh"),
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.sync_all_download_sources(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Register URI",
                                    Some("link"),
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.register_uri_handler(cx);
                                    }),
                                ),
                            )
                            .when(!self.download_sources.is_empty(), |d| {
                                d.child(
                                    components::glass_pill_button(
                                        "Remove All",
                                        None,
                                        false,
                                        s,
                                        opaque,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.remove_all_download_sources(cx);
                                        }),
                                    ),
                                )
                            }),
                    ),
            )
            // Add Hydra JSON source URL bar
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .flex_none()
                    .p(s.px(18.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(12.0))
                    .child(
                        components::apply_focus_border(
                            components::glass_surface(GlassVariant::Pill, s, opaque)
                                .flex_1()
                                .min_w_0()
                                .h(s.px(42.0))
                                .px(s.px(18.0))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.source_url_focused = true;
                                        v.store_search_focused = false;
                                        cx.notify();
                                    }),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(s.px(13.5))
                                        .text_color(if self.source_url_input.is_empty() {
                                            theme::text_muted()
                                        } else {
                                            theme::text_primary()
                                        })
                                        .child(url_display),
                                ),
                            self.source_url_focused,
                        ),
                    )
                    .child(
                        components::primary_pill_button(
                            "Add Source",
                            Some("plus"),
                            false,
                            false,
                            s,
                        )
                        .flex_none()
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.submit_download_source_input(cx);
                            }),
                        ),
                    ),
            )
            // Built-in official catalog sources (2x2)
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .child(s.micro_label(div()).child("OFFICIAL & BUILT-IN SOURCES"))
                    .children(
                        atrium_shell::download_sources::BUILTIN_OFFICIAL_SOURCES
                            .chunks(2)
                            .map(|pair| {
                                div()
                                    .w_full()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .gap(s.gutter_sm())
                                    .children(pair.iter().map(|info| {
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .min_w_0()
                                            .p(s.px(20.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(8.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(s.px(10.0))
                                                            .child(theme::icon_svg(
                                                                info.icon_name,
                                                                s.px(20.0),
                                                                true,
                                                            ))
                                                            .child(
                                                                s.title_card(div())
                                                                    .child(info.name),
                                                            ),
                                                    )
                                                    .child(components::badge_pill(
                                                        info.badge, true, s,
                                                    )),
                                            )
                                            .child(s.caption_meta(div()).child(info.description))
                                    }))
                            }),
                    ),
            )
            // Custom Hydra JSON sources list
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .pb(s.px(18.0))
                    .child(s.micro_label(div()).child(format!(
                        "CUSTOM HYDRA JSON SOURCES  •  {}",
                        self.download_sources.len()
                    )))
                    .child(if self.download_sources.is_empty() {
                        components::empty_state_card(
                            "hard-drive",
                            "No Custom Download Sources Yet",
                            "Paste a Hydra-compatible .json URL above or open a hydralauncher://install-source link.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .children(self.download_sources.iter().map(|src| {
                                let src_id_toggle = src.id.clone();
                                let next_enabled = !src.enabled;
                                let src_id_sync = src.id.clone();
                                let src_url_sync = src.url.clone();
                                let src_id_rm = src.id.clone();
                                let status_label = match src.status.as_str() {
                                    "updating" => "Updating…".to_string(),
                                    "error" => "Error".to_string(),
                                    "offline" => "Offline".to_string(),
                                    _ => format!("Up to date • {}", src.entry_count),
                                };
                                let status_active = src.status == "ok" || src.status == "up_to_date";

                                components::apply_pointer_hover(
                                    components::glass_surface(GlassVariant::Card, s, opaque)
                                        .w_full()
                                        .flex_none()
                                        .px(s.px(20.0))
                                        .py(s.px(16.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(s.px(16.0)),
                                    pointer_mode,
                                    opaque,
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(s.px(4.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(s.px(10.0))
                                                .child(
                                                    s.title_card(div())
                                                        .truncate()
                                                        .child(src.name.clone()),
                                                )
                                                .child(div().font_features(theme::tabular_nums()).child(
                                                    components::badge_pill(
                                                        &status_label,
                                                        status_active,
                                                        s,
                                                    ),
                                                )),
                                        )
                                        .child(
                                            s.caption_meta(div())
                                                .truncate()
                                                .child(src.url.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(s.px(12.0))
                                        .child(
                                            div()
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.toggle_download_source(
                                                            src_id_toggle.clone(),
                                                            next_enabled,
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(components::monochrome_toggle(
                                                    src.enabled,
                                                    false,
                                                    s,
                                                )),
                                        )
                                        .child(
                                            components::glass_pill_button(
                                                "Sync", None, false, s, opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.sync_download_source(
                                                        src_id_sync.clone(),
                                                        src_url_sync.clone(),
                                                        cx,
                                                    );
                                                }),
                                            ),
                                        )
                                        .child(
                                            components::glass_pill_button(
                                                "Remove", None, false, s, opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.remove_download_source(
                                                        src_id_rm.clone(),
                                                        cx,
                                                    );
                                                }),
                                            ),
                                        ),
                                )
                            }))
                            .into_any_element()
                    }),
            )
    }
}
