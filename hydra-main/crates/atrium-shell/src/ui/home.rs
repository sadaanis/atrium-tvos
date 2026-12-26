//! Screen 1 — Home Screen: Full 10-Foot Console Stage (Pass 1 AAA Density Overhaul).
//!
//! - Top bar height: `68px` (at 1080p); Bottom telemetry bar: `56px`.
//! - Central stage fills `72%–76%` of viewport height (`max_h(800px)` at 1080p = `74.1%`) inside
//!   `48px` horizontal safe margins — zero wasted giant black slabs top/bottom.
//! - Hero strictly prioritizes installed games (`Steam`/`Epic`/`Hydra`), falling back to TV/media
//!   Flatpaks (`Jellyfin`/`Moonfin`/`Delfin`/`Spotify`). Desktop utilities (`VS Code`, `VLC`) are
//!   excluded from Home Hero and live strictly under `Library -> Apps`.
//! - Smooth `320ms` Gaussian-blurred ambient backdrop crossfade + `140ms` focus lift motion.
//! - `Party` opens the Party Voice drawer; `Trophies` opens the real Achievements/Trophies panel.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::library_scanner::InstalledItem;
use atrium_shell::router::{LibraryFilter, OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::catalog::QUICK_APP_TILES;
use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    /// Returns Home Hero eligible items: installed games first, then TV/media Flatpaks
    /// (strictly excluding desktop utility/IDE Flatpaks like VS Code and VLC).
    pub(crate) fn home_hero_items(&self) -> Vec<(usize, InstalledItem)> {
        let mut games: Vec<(usize, InstalledItem)> = self
            .library_items
            .iter()
            .enumerate()
            .filter(|(_, it)| !it.is_app_card())
            .map(|(i, it)| (i, it.clone()))
            .collect();
        if !games.is_empty() {
            games.sort_by_key(|(_, it)| std::cmp::Reverse(it.size_bytes));
            return games;
        }
        self.library_items
            .iter()
            .enumerate()
            .filter(|(_, it)| !it.is_desktop_utility)
            .map(|(i, it)| (i, it.clone()))
            .collect()
    }

    pub(crate) fn render_home(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let focus_gen = self.focus_generation;

        let active_user = if self.active_profile.is_empty() {
            self.telemetry.active_user.clone()
        } else {
            self.active_profile.clone()
        };

        let store_focused = self.focus.is_focused("home:store");
        let hero_focused = self.focus.is_focused("home:hero");
        let lib_focused = self.focus.is_focused("home:library");
        let focus_in_right_cluster = (0..4)
            .any(|i| self.focus.is_focused(&format!("home:quick:{i}")))
            || self.focus.is_focused("home:util:downloads")
            || self.focus.is_focused("home:util:party")
            || self.focus.is_focused("home:util:trophies");

        let hero_pool = self.home_hero_items();
        let hero_count = hero_pool.len();
        let hero_opt = if hero_pool.is_empty() {
            None
        } else {
            let slot = self.hero_index % hero_pool.len();
            Some(hero_pool[slot].clone())
        };

        let curr_key = hero_opt
            .as_ref()
            .and_then(|(_, item)| item.hero_key.clone().or_else(|| item.cover_key.clone()));
        let curr_blurred = curr_key
            .as_deref()
            .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)));
        let prev_blurred = self
            .prev_backdrop_key
            .as_deref()
            .filter(|k| curr_key.as_deref() != Some(*k))
            .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)));
        let show_local_backdrop = self.wallpaper.backend
            == atrium_shell::wallpaper::WallpaperBackendKind::GameReactive
            && curr_blurred.is_some();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .when(show_local_backdrop, |d| {
                d.child(theme::ambient_backdrop_crossfade_ms(
                    prev_blurred,
                    curr_blurred,
                    self.backdrop_generation,
                    false,
                    opaque,
                    350,
                ))
            })
            // Top bar (`68px` at 1080p)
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
                            .gap(s.px(18.0))
                            .child(theme::icon_svg("home", s.px(26.0), true))
                            .child(components::apply_focus_border(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(16.0))
                                    .py(s.px(8.0))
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
                                    .child(theme::icon_svg("user", s.px(17.0), false))
                                    .child(
                                        div()
                                            .text_size(s.px(15.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child(active_user),
                                    ),
                                self.focus.is_focused("home:profile"),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(24.0))
                            .child(
                                div()
                                    .p(s.px(8.0))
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
                                    .child(theme::icon_svg("search", s.px(24.0), false)),
                            )
                            .child(
                                div()
                                    .p(s.px(8.0))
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
                                    .child(theme::icon_svg("settings", s.px(24.0), false)),
                            )
                            .child(
                                div()
                                    .p(s.px(8.0))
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
                                    .child(theme::icon_svg("power", s.px(24.0), false)),
                            ),
                    ),
            )
            // Central 10-Foot Console Stage (`72%–76%` of viewport height, `48px` side margins)
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(24.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .h_full()
                            .max_h(s.px(800.0))
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(s.px(20.0))
                            // Far-left tall vertical STORE anchor (~13%)
                            .child(components::apply_focus_motion(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(gpui::relative(0.13))
                                    .min_w(s.px(160.0))
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(s.px(16.0))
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
                                    )
                                    .child(theme::icon_svg("store", s.px(48.0), store_focused))
                                    .child(
                                        div()
                                            .text_size(s.px(18.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .letter_spacing(s.px(1.4))
                                            .text_color(theme::text_primary())
                                            .child("STORE"),
                                    ),
                                store_focused,
                                focus_gen,
                                s,
                            ))
                            // Center-left tall Hero Card (Card Type A for games / Type B for media)
                            .child(if let Some((orig_idx, hero)) = hero_opt {
                                let cover_key = hero
                                    .hero_key
                                    .as_deref()
                                    .or(hero.cover_key.as_deref())
                                    .map(ToString::to_string);
                                let fallback_icon = hero.source.icon_name();
                                let badges = components::dedup_badges(&[
                                    hero.source.label(),
                                    &hero.runtime,
                                    &hero.size_label,
                                ]);
                                let subtitle = badges.join("  •  ");
                                let hero_media = if hero.is_app_card() {
                                    components::app_icon_tile(
                                        cover_key.as_deref(),
                                        fallback_icon,
                                        s.r_panel(),
                                        s,
                                    )
                                    .into_any_element()
                                } else {
                                    components::async_cover_image(
                                        cover_key.as_deref(),
                                        fallback_icon,
                                        s.r_panel(),
                                        s,
                                    )
                                    .into_any_element()
                                };

                                components::apply_focus_motion(
                                    div()
                                        .relative()
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .rounded(s.r_panel())
                                        .overflow_hidden()
                                        .bg(theme::surface_panel(opaque))
                                        .border_1()
                                        .border_color(theme::border_card())
                                        .shadow(theme::card_shadow())
                                        .when(focus_in_right_cluster, |d| d.opacity(0.78))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                v.open_installed_detail(orig_idx, cx);
                                            }),
                                        )
                                        .child(hero_media)
                                        .child(div().absolute().inset_0().bg(linear_gradient(
                                            180.0,
                                            linear_color_stop(theme::transparent(), 0.42),
                                            linear_color_stop(theme::scrim_bottom(), 1.0),
                                        )))
                                        .when(hero_count > 1, |d| {
                                            d.child(
                                                div()
                                                    .absolute()
                                                    .top(s.px(20.0))
                                                    .right(s.px(20.0))
                                                    .px(s.px(12.0))
                                                    .py(s.px(5.0))
                                                    .rounded(s.r_pill())
                                                    .bg(theme::surface_chrome(opaque))
                                                    .border_1()
                                                    .border_color(theme::border_sheen())
                                                    .text_size(s.px(12.0))
                                                    .font_features(theme::tabular_nums())
                                                    .text_color(theme::text_primary())
                                                    .child(format!(
                                                        "{} / {}",
                                                        (self.hero_index % hero_count) + 1,
                                                        hero_count
                                                    )),
                                            )
                                        })
                                        .child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .right_0()
                                                .bottom_0()
                                                .p(s.px(32.0))
                                                .flex()
                                                .flex_col()
                                                .gap(s.px(10.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(s.px(8.0))
                                                        .children(badges.into_iter().take(2).map(
                                                            |b| components::badge_pill(&b, true, s),
                                                        )),
                                                )
                                                .child(
                                                    s.display_hero(div())
                                                        .child(hero.title.to_uppercase()),
                                                )
                                                .child(
                                                    s.caption_meta(div())
                                                        .text_color(theme::text_secondary())
                                                        .child(subtitle),
                                                ),
                                        ),
                                    hero_focused,
                                    focus_gen,
                                    s,
                                )
                            } else {
                                components::apply_focus_motion(
                                    components::glass_surface(GlassVariant::Panel, s, opaque)
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .p(s.px(40.0))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .justify_center()
                                        .gap(s.px(18.0))
                                        .child(theme::icon_svg("gamepad", s.px(56.0), false))
                                        .child(s.title_page(div()).child("No games installed yet"))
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
                                                        ShellRoute::Store(StoreTab::Catalogue),
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("store:spotlight");
                                                    cx.notify();
                                                }),
                                            ),
                                        ),
                                    false,
                                    focus_gen,
                                    s,
                                )
                            })
                            // Center-right: 2x2 Quick Apps + 3 Utility Pills flush with stage bottom
                            .child(
                                div()
                                    .w(gpui::relative(0.35))
                                    .min_w(s.px(360.0))
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .gap(s.gutter_sm())
                                    .child(self.render_quick_row(0..2, s, opaque, focus_gen, cx))
                                    .child(self.render_quick_row(2..4, s, opaque, focus_gen, cx))
                                    .child(
                                        div()
                                            .w_full()
                                            .h(s.px(66.0))
                                            .flex_none()
                                            .flex()
                                            .flex_row()
                                            .gap(s.px(14.0))
                                            .child(self.utility_pill(
                                                "home:util:downloads",
                                                "download",
                                                "Downloads",
                                                s,
                                                opaque,
                                                focus_gen,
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
                                                focus_gen,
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
                                                focus_gen,
                                                cx,
                                                |v, cx| {
                                                    v.open_trophies_modal(cx);
                                                },
                                            )),
                                    ),
                            )
                            // Far-right tall vertical LIBRARY anchor (~13%)
                            .child(components::apply_focus_motion(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(gpui::relative(0.13))
                                    .min_w(s.px(160.0))
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(s.px(16.0))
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
                                    .child(theme::icon_svg("library", s.px(46.0), lib_focused))
                                    .child(
                                        div()
                                            .text_size(s.px(18.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .letter_spacing(s.px(1.4))
                                            .text_color(theme::text_primary())
                                            .child("LIBRARY"),
                                    ),
                                lib_focused,
                                focus_gen,
                                s,
                            )),
                    ),
            )
            // Real Trophies & Achievements modal (never a no-op or fake 0/100!)
            .when(self.trophies_modal_open, |d| {
                d.child(self.render_trophies_modal(s, opaque, cx))
            })
            // Zero-config Media Hub prompt when local Jellyfin isn't enabled yet
            .when(self.media_hub_prompt_open, |d| {
                d.child(self.render_media_hub_prompt_modal(s, opaque, cx))
            })
            // Bottom telemetry bar (`56px` at 1080p)
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Launch"),
                    ActionPrompt::new(UiAction::Options, "Options"),
                    ActionPrompt::new(UiAction::Search, "Search"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }

    fn render_trophies_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let games: Vec<_> = self
            .library_items
            .iter()
            .filter(|it| !it.is_app_card())
            .cloned()
            .collect();

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.margin_x())
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(820.0))
                    .p(s.px(32.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(s.px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .child(theme::icon_svg("star", s.px(26.0), true))
                                    .child(s.title_page(div()).child("TROPHIES & ACHIEVEMENTS")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .child(
                                        components::glass_pill_button(
                                            "Sync Steam",
                                            Some("refresh"),
                                            self.focus.is_focused("modal:trophies:sync"),
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.trigger_sync_steam_achievements(cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Close",
                                            None,
                                            self.focus.is_focused("modal:trophies:close"),
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.close_trophies_modal(cx);
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .child(if games.is_empty() {
                        components::empty_state_card(
                            "star",
                            "No Game Achievements Tracked Yet",
                            "Install a Steam, Epic, or Hydra game to sync achievement progress.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(12.0))
                            .children(games.into_iter().take(6).map(|g| {
                                let (status_text, progress) = match g.steam_achievements {
                                    Some((unlocked, total)) if total > 0 => (
                                        format!("{unlocked} / {total}"),
                                        (unlocked as f32 / total as f32).clamp(0.0, 1.0),
                                    ),
                                    _ => ("Not synced yet — Press Sync Steam".to_string(), 0.0_f32),
                                };
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .px(s.px(22.0))
                                    .py(s.px(16.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(s.px(16.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(2.0))
                                                    .child(s.title_card(div()).child(g.title))
                                                    .child(s.caption_meta(div()).child(format!(
                                                        "{}  •  {}",
                                                        g.source.label(),
                                                        g.size_label
                                                    ))),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .text_color(theme::text_primary())
                                                    .child(status_text),
                                            ),
                                    )
                                    .child(components::monochrome_progress_bar(progress, 5.0, s))
                            }))
                            .into_any_element()
                    }),
            )
    }

    fn render_media_hub_prompt_modal(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.margin_x())
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(660.0))
                    .p(s.px(32.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(12.0))
                            .child(theme::icon_svg("jellyfin", s.px(28.0), true))
                            .child(s.title_page(div()).child("Media Hub Not Running")),
                    )
                    .child(s.body(div()).child(
                        "Local Jellyfin (127.0.0.1:8096) is not running yet. Start & enable Media Hub to auto-seed your server before opening Delfin.",
                    ))
                    .child(
                        div()
                            .pt(s.px(8.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .flex_wrap()
                            .gap(s.px(12.0))
                            .child(
                                components::primary_pill_button(
                                    "Start & Enable Jellyfin",
                                    Some("play"),
                                    self.focus.is_focused("modal:media:start"),
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.close_media_hub_prompt(cx);
                                        v.start_and_enable_jellyfin(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Media Settings",
                                    Some("settings"),
                                    self.focus.is_focused("modal:media:settings"),
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.close_media_hub_prompt(cx);
                                        v.router.navigate(
                                            ShellRoute::Settings(
                                                atrium_shell::router::SettingsCategory::MediaHub,
                                            ),
                                            Instant::now(),
                                        );
                                        v.focus.reset_to("settings:cat:5");
                                        v.play_cue(
                                            atrium_shell::audio_haptics::UiCue::ConfirmChime,
                                        );
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Launch Delfin Anyway",
                                    None,
                                    self.focus.is_focused("modal:media:force"),
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.close_media_hub_prompt(cx);
                                        v.launch_delfin_force(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Dismiss",
                                    None,
                                    self.focus.is_focused("modal:media:dismiss"),
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.close_media_hub_prompt(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_quick_row(
        &self,
        range: std::ops::Range<usize>,
        s: Scale,
        opaque: bool,
        focus_gen: u64,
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
                components::apply_focus_motion(
                    components::glass_surface(GlassVariant::Panel, s, opaque)
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(s.px(14.0))
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.activate_quick_app(id_str, cx);
                            }),
                        )
                        .child(theme::icon_svg(tile.icon_name, s.px(48.0), focused))
                        .child(s.title_card(div()).child(tile.label)),
                    focused,
                    focus_gen,
                    s,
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
        focus_gen: u64,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let focused = self.focus.is_focused(focus_id);
        components::apply_focus_motion(
            components::glass_surface(GlassVariant::Card, s, opaque)
                .flex_1()
                .h_full()
                .px(s.px(14.0))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(s.px(10.0))
                .cursor_pointer()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |v, _, _, cx| on_click(v, cx)),
                )
                .child(theme::icon_svg(icon, s.px(19.0), focused))
                .child(
                    div()
                        .text_size(s.px(15.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_primary())
                        .child(label.to_string()),
                ),
            focused,
            focus_gen,
            s,
        )
    }
}
