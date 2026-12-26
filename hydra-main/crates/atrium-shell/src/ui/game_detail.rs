//! Screen 2 — Game Detail Screen (Match Reference 2).
//!
//! Dynamically bound to real `InstalledItem` (Library) or live `StoreEntry` (Storefront).
//! `PLAY` invokes real `launcher::launch_installed_item`; `INSTALL` enqueues a real install task
//! via `launcher::spawn_real_install` and opens `Downloads & Storage`.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::router::{OverlayMode, SettingsCategory, ShellRoute};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale};
use crate::{AtriumShellView, DetailTarget};

impl AtriumShellView {
    pub(crate) fn render_game_detail(
        &mut self,
        _route_index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let (
            title,
            source,
            runtime,
            size_or_playtime,
            synopsis,
            hero_key,
            cover_key,
            poster_key,
            screenshots,
            is_installed,
            is_app_card,
            eac,
            target_clone,
        ) = match self.detail_target {
            DetailTarget::Installed(idx) => {
                if let Some(it) = self.library_items.get(idx) {
                    (
                        it.title.clone(),
                        it.source,
                        it.runtime.clone(),
                        format!("{}  •  {}", it.playtime_label, it.size_label),
                        it.synopsis.clone(),
                        it.hero_key.clone(),
                        it.cover_key.clone(),
                        None::<String>,
                        it.screenshots.clone(),
                        true,
                        it.is_app_card(),
                        it.eac_protected,
                        DetailTarget::Installed(idx),
                    )
                } else {
                    return self.render_detail_empty(s, opaque, cx).into_any_element();
                }
            }
            DetailTarget::Store(idx) => {
                if let Some(st) = self.store_catalog.get(idx) {
                    (
                        st.title.clone(),
                        st.source,
                        st.genre_meta.clone(),
                        st.price_label.clone(),
                        st.description.clone(),
                        st.hero_key.clone(),
                        st.cover_key.clone(),
                        st.poster_key.clone(),
                        st.screenshots.clone(),
                        false,
                        st.is_app_icon,
                        false,
                        DetailTarget::Store(idx),
                    )
                } else {
                    return self.render_detail_empty(s, opaque, cx).into_any_element();
                }
            }
        };

        // Instant blurred seed (zero 1.5s dark blink!) + 250ms crossfade into crisp library_hero.
        let seed_key = self
            .detail_prev_backdrop_key
            .as_deref()
            .or(cover_key.as_deref())
            .or(poster_key.as_deref());
        let prev_blurred_img = seed_key
            .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)));
        let (curr_img, deep_scrim) = if let Some(hk) = hero_key.as_deref()
            && let Some(img) = artwork::get_cached(hk)
        {
            (Some(img), false)
        } else {
            (prev_blurred_img.clone(), true)
        };

        let display_synopsis = if !synopsis.trim().is_empty() {
            let trimmed: String = synopsis.trim().chars().take(240).collect();
            Some(if synopsis.trim().chars().count() > 240 {
                format!("{trimmed}…")
            } else {
                trimmed
            })
        } else if self.detail_loading {
            Some("Loading description…".to_string())
        } else {
            None
        };
        let badges = components::dedup_badges(&[
            source.label(),
            &runtime,
            &size_or_playtime,
            if eac { "EAC Protected" } else { "Ready" },
        ]);
        let upscaler_label = self.active_upscaler_label();
        let safe_mode_label = if self.anticheat_safe_mode {
            "Safe Mode"
        } else {
            "Standard Mode"
        };
        let friends_label = if self.party_members.is_empty() {
            "Party Voice  •  Ready".to_string()
        } else {
            format!("{} Friends in Party", self.party_members.len())
        };
        let cta_label = if is_installed { "PLAY" } else { "INSTALL" };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop_crossfade_ms(
                prev_blurred_img,
                curr_img,
                self.detail_backdrop_gen,
                deep_scrim,
                opaque,
                250,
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
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(20.0))
                            .child(
                                div()
                                    .p(s.px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.back(Instant::now());
                                            v.focus.reset_to("home:hero");
                                            v.play_cue(
                                                atrium_shell::audio_haptics::UiCue::BackThud,
                                            );
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("arrow-left", s.px(22.0), false)),
                            )
                            .child(
                                div()
                                    .p(s.px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(ShellRoute::Home, Instant::now());
                                            v.focus.reset_to("home:hero");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("home", s.px(22.0), true)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(22.0))
                            .child(
                                div()
                                    .p(s.px(6.0))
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
                            ),
                    ),
            )
            // Lower editorial lockup
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .pb(s.px(36.0))
                    .flex()
                    .flex_row()
                    .items_end()
                    .justify_between()
                    .gap(s.px(32.0))
                    // Lower-left editorial block
                    .child(
                        div()
                            .w(s.px(660.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(16.0))
                            .child(s.display_hero(div()).child(title.to_uppercase()))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .children(
                                        badges
                                            .into_iter()
                                            .map(|b| components::badge_pill(&b, true, s)),
                                    ),
                            )
                            .children(
                                display_synopsis
                                    .map(|text| s.body(div()).max_w(s.px(560.0)).child(text)),
                            )
                            .child(
                                div()
                                    .pt(s.px(6.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .child(
                                        components::primary_pill_button(
                                            cta_label,
                                            None,
                                            self.focus.is_focused("detail:play"),
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                match target_clone {
                                                    DetailTarget::Installed(idx) => {
                                                        if eac {
                                                            v.router.navigate(
                                                                ShellRoute::EacMode,
                                                                Instant::now(),
                                                            );
                                                            v.focus.reset_to("eac:enable");
                                                        } else {
                                                            v.launch_library_item(idx, cx);
                                                        }
                                                    }
                                                    DetailTarget::Store(idx) => {
                                                        v.start_store_install(idx, cx);
                                                    }
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            &format!("Upscaling: {upscaler_label}"),
                                            None,
                                            self.focus.is_focused("detail:upscaling"),
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.upscaler_idx = (v.upscaler_idx + 1) % 3;
                                                v.play_cue(
                                                    atrium_shell::audio_haptics::UiCue::FocusTick,
                                                );
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            safe_mode_label,
                                            None,
                                            self.focus.is_focused("detail:safe"),
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.anticheat_safe_mode = !v.anticheat_safe_mode;
                                                v.play_cue(
                                                    atrium_shell::audio_haptics::UiCue::FocusTick,
                                                );
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Options",
                                            None,
                                            self.focus.is_focused("detail:options"),
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.open_overlay(
                                                    OverlayMode::ExpandedSidebar,
                                                    "sidebar:nav:2",
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // Lower-right 3 aligned 16:9 gameplay thumbnails (never duplicating main cover!)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap(s.px(14.0))
                            .children((!is_app_card && !screenshots.is_empty()).then(|| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_end()
                                    .gap(s.px(12.0))
                                    .children(screenshots.iter().take(3).map(|ss_key| {
                                        div()
                                            .w(s.px(192.0))
                                            .h(s.px(108.0))
                                            .rounded(s.r_card())
                                            .border_1()
                                            .border_color(theme::border_card())
                                            .shadow(theme::card_shadow())
                                            .overflow_hidden()
                                            .child(components::async_cover_image(
                                                Some(ss_key.as_str()),
                                                source.icon_name(),
                                                s.r_card(),
                                                s,
                                            ))
                                    }))
                            }))
                            .child(
                                components::glass_surface(GlassVariant::Pill, s, opaque)
                                    .px(s.px(16.0))
                                    .py(s.px(8.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.open_overlay(
                                                OverlayMode::PartyVoiceAndAi,
                                                "ai:input",
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(theme::icon_svg("users", s.px(16.0), true))
                                    .child(
                                        s.caption_meta(div())
                                            .text_color(theme::text_primary())
                                            .child(friends_label),
                                    ),
                            ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(
                        UiAction::Confirm,
                        if is_installed { "Play" } else { "Install" },
                    ),
                    ActionPrompt::new(UiAction::Options, "Game Options"),
                    ActionPrompt::new(UiAction::Back, "Back"),
                ],
                &self.input,
                s,
                opaque,
            ))
            .into_any_element()
    }

    fn render_detail_empty(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .child(theme::ambient_backdrop_dynamic(None, 0.0, true, opaque))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(s.px(16.0))
                    .child(components::empty_state_card(
                        "gamepad",
                        "Title Unavailable",
                        "Return to Library or Store to pick another game or app.",
                        s,
                        opaque,
                    ))
                    .child(
                        components::primary_pill_button(
                            "Back",
                            None,
                            self.focus.is_focused("detail:play"),
                            false,
                            s,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.router.back(Instant::now());
                                v.focus.reset_to("home:hero");
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[ActionPrompt::new(UiAction::Back, "Back")],
                &self.input,
                s,
                opaque,
            ))
    }
}
