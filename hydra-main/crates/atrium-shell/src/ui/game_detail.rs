//! Screen 2 — Phase 5 Instant Game Detail, Prefetch Cache, ProtonDB, Reviews,
//! Screenshot Lightbox, Download Options Modal & SteamGridDB / Local Custom Artwork Picker.
//!
//! - Zero-blink blurred seed backdrop crossfading (`250ms`) into full-res `library_hero` or
//!   custom Hero override.
//! - Scrollable Hydra-style content sections below the hero:
//!   About This Game (expandable), Screenshots & Trailers Gallery (8x 16:9 + Lightbox),
//!   System Requirements (Min / Rec), Community Reviews (playtime-gated user rating), and
//!   Achievements Preview (real earned/total counts — never fake `0 / 100`).
//! - Zero raw hex literals outside `theme.rs`; zero emojis; strict single-ring `FocusCoordinator`.

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::audio_haptics::UiCue;
use atrium_shell::detail_api::{self, ArtworkSlot, REVIEW_PLAYTIME_GATE_SECS};
use atrium_shell::router::{OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, ImageSource, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, div, img,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::{AtriumShellView, DetailTarget};

fn format_protondb_pill(tier: &str, reports: Option<u64>) -> String {
    let label = match tier.trim().to_ascii_lowercase().as_str() {
        "native" => "NATIVE",
        "platinum" => "PROTONDB PLATINUM",
        "gold" => "PROTONDB GOLD",
        "silver" => "PROTONDB SILVER",
        "bronze" => "PROTONDB BRONZE",
        "borked" => "PROTONDB BORKED",
        other => {
            return format!("PROTONDB {}", other.to_ascii_uppercase());
        }
    };
    if let Some(n) = reports
        && n > 0
    {
        format!("{label}  •  {n}")
    } else {
        label.to_string()
    }
}

fn format_hours(secs: u64) -> String {
    let hrs = secs as f64 / 3600.0;
    if hrs >= 1.0 {
        format!("{hrs:.1} hrs")
    } else {
        format!("{} min", (secs / 60).max(1))
    }
}

impl AtriumShellView {
    pub(crate) fn render_game_detail(
        &mut self,
        _route_index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let pointer_mode = self.input.is_pointer_mode();
        let active_focus = self.focus.active().as_str().to_string();

        let (
            game_key,
            base_title,
            source,
            base_genre,
            base_price_or_size,
            base_synopsis,
            base_hero_key,
            base_cover_key,
            base_poster_key,
            is_installed,
            is_app_card,
            eac_protected,
            steam_ach,
            target_clone,
        ) = match self.detail_target {
            DetailTarget::Installed(idx) => {
                if let Some(it) = self.library_items.get(idx) {
                    (
                        it.id.clone(),
                        it.title.clone(),
                        it.source,
                        it.runtime.clone(),
                        format!("{}  •  {}", it.playtime_label, it.size_label),
                        it.synopsis.clone(),
                        it.hero_key.clone(),
                        it.cover_key.clone(),
                        None::<String>,
                        true,
                        it.is_app_card(),
                        it.eac_protected,
                        it.steam_achievements,
                        DetailTarget::Installed(idx),
                    )
                } else {
                    return self.render_detail_empty(s, opaque, cx).into_any_element();
                }
            }
            DetailTarget::Store(idx) => {
                if let Some(st) = self.store_catalog.get(idx) {
                    (
                        st.id.clone(),
                        st.title.clone(),
                        st.source,
                        st.genre_meta.clone(),
                        st.price_label.clone(),
                        st.description.clone(),
                        st.hero_key.clone(),
                        st.cover_key.clone(),
                        st.poster_key.clone(),
                        false,
                        st.is_app_icon,
                        false,
                        None,
                        DetailTarget::Store(idx),
                    )
                } else {
                    return self.render_detail_empty(s, opaque, cx).into_any_element();
                }
            }
        };

        let rich = self
            .detail_rich
            .as_ref()
            .filter(|d| d.game_key == game_key)
            .cloned();

        let title = rich
            .as_ref()
            .filter(|d| !d.title.trim().is_empty())
            .map(|d| d.title.clone())
            .unwrap_or(base_title);

        let hero_key = rich
            .as_ref()
            .and_then(|d| d.hero_key.clone())
            .or(base_hero_key);
        let cover_key = rich
            .as_ref()
            .and_then(|d| d.cover_key.clone())
            .or(base_cover_key);
        let logo_key = rich.as_ref().and_then(|d| d.logo_key.clone());

        // Zero-blink blurred seed backdrop + 250ms crossfade into crisp hero artwork.
        let seed_key = self
            .detail_prev_backdrop_key
            .as_deref()
            .or(cover_key.as_deref())
            .or(base_poster_key.as_deref());
        let prev_blurred = seed_key
            .and_then(|k| artwork::get_blurred_backdrop(k).or_else(|| artwork::get_cached(k)));
        let (curr_img, deep_scrim) = if let Some(hk) = hero_key.as_deref()
            && let Some(img) = artwork::get_cached(hk)
        {
            (Some(img), false)
        } else {
            (prev_blurred.clone(), true)
        };

        // Metadata badges
        let mut badge_raw: Vec<String> = vec![source.label().to_string()];
        if let Some(d) = &rich {
            for g in d.genres.iter().take(3) {
                badge_raw.push(g.clone());
            }
            if let Some(cs) = &d.controller_support {
                badge_raw.push(cs.clone());
            }
        } else if !base_genre.trim().is_empty() {
            badge_raw.push(base_genre.clone());
        }
        if !base_price_or_size.trim().is_empty() {
            badge_raw.push(base_price_or_size.clone());
        }
        let badge_refs: Vec<&str> = badge_raw.iter().map(String::as_str).collect();
        let badges = components::dedup_badges(&badge_refs);

        let proton_pill = rich
            .as_ref()
            .and_then(|d| d.protondb_tier.as_deref().map(|t| (t, d.protondb_reports)))
            .map(|(t, r)| format_protondb_pill(t, r));

        let dev_pub_line = rich.as_ref().and_then(|d| {
            let mut parts: Vec<String> = Vec::new();
            if !d.developers.is_empty() {
                parts.push(d.developers.join(", "));
            }
            if !d.publishers.is_empty() && d.publishers != d.developers {
                parts.push(d.publishers.join(", "));
            }
            if let Some(rd) = &d.release_date {
                parts.push(rd.clone());
            }
            (!parts.is_empty()).then(|| parts.join("  •  "))
        });

        let short_desc = rich
            .as_ref()
            .map(|d| d.short_description.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(base_synopsis);
        let full_desc = rich
            .as_ref()
            .map(|d| d.full_description.clone())
            .unwrap_or_default();
        let dl_count = rich.as_ref().map(|d| d.download_options_count).unwrap_or(0);
        let ach_total = rich.as_ref().and_then(|d| d.achievements_total);
        let screenshots = rich
            .as_ref()
            .map(|d| d.screenshots.clone())
            .unwrap_or_default();
        let trailers = rich
            .as_ref()
            .map(|d| d.trailers.clone())
            .unwrap_or_default();
        let reviews = rich.as_ref().map(|d| d.reviews.clone()).unwrap_or_default();
        let reviews_total = rich.as_ref().map(|d| d.reviews_total).unwrap_or(0);
        let req_min = rich
            .as_ref()
            .and_then(|d| d.pc_requirements.minimum.clone());
        let req_rec = rich
            .as_ref()
            .and_then(|d| d.pc_requirements.recommended.clone());

        let playtime_secs: u64 = self
            .detail_save_stats
            .as_ref()
            .map(|st| st.playtime_secs.max(0) as u64)
            .unwrap_or(0);
        let review_unlocked = is_installed && playtime_secs >= REVIEW_PLAYTIME_GATE_SECS;

        let prompts: Vec<ActionPrompt> = if self.detail_lightbox_idx.is_some() {
            vec![
                ActionPrompt::new(UiAction::SwitchTabs, "Prev / Next"),
                ActionPrompt::new(UiAction::Back, "Close Lightbox"),
            ]
        } else if self.detail_artwork_modal_open {
            vec![
                ActionPrompt::new(UiAction::SwitchTabs, "Slot"),
                ActionPrompt::new(UiAction::Confirm, "Apply"),
                ActionPrompt::new(UiAction::Back, "Close"),
            ]
        } else if self.detail_download_options_open {
            vec![
                ActionPrompt::new(UiAction::Confirm, "Select"),
                ActionPrompt::new(UiAction::Back, "Close"),
            ]
        } else {
            vec![
                ActionPrompt::new(
                    UiAction::Confirm,
                    if is_installed {
                        "Play"
                    } else {
                        "Download Options"
                    },
                ),
                ActionPrompt::new(UiAction::Options, "Game Options"),
                ActionPrompt::new(UiAction::Back, "Back"),
            ]
        };

        // Top transparent logo or bold title
        let title_lockup = match logo_key.as_deref().and_then(artwork::get_cached) {
            Some(logo_img) => img(ImageSource::Image(logo_img))
                .max_w(s.px(460.0))
                .max_h(s.px(110.0))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => s
                .display_hero(div())
                .max_w(s.px(780.0))
                .child(title.clone())
                .into_any_element(),
        };

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop_crossfade_ms(
                prev_blurred,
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
                                    .p(s.px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.back(Instant::now());
                                            v.focus.reset_to("home:hero");
                                            v.play_cue(UiCue::BackThud);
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
                            .gap(s.px(20.0))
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
            // Scrollable Hydra-style Game Detail Content
            .child(
                div()
                    .id("detail-page-scroll")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.detail_scroll)
                    .px(s.margin_x())
                    .pb(s.px(32.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(22.0))
                    // Hero Lockup
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .min_h(s.px(360.0))
                            .pt(s.px(96.0))
                            .pb(s.px(10.0))
                            .flex()
                            .flex_col()
                            .justify_end()
                            .items_start()
                            .gap(s.px(14.0))
                            .child(title_lockup)
                            .children(dev_pub_line.map(|line| s.caption_meta(div()).child(line)))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(s.px(8.0))
                                    .children(
                                        badges
                                            .into_iter()
                                            .map(|b| components::badge_pill(&b, false, s)),
                                    )
                                    .children(
                                        proton_pill.map(|p| components::badge_pill(&p, true, s)),
                                    )
                                    .when(eac_protected, |d| {
                                        d.child(components::badge_pill("EAC v2 PROTECTED", true, s))
                                    })
                                    .when(!eac_protected && self.anticheat_safe_mode, |d| {
                                        d.child(components::badge_pill("SAFE MODE READY", false, s))
                                    }),
                            )
                            .child(
                                div()
                                    .pt(s.px(6.0))
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .child(if is_installed {
                                        components::primary_pill_button(
                                            "PLAY",
                                            Some("play"),
                                            active_focus == "detail:play",
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                if let DetailTarget::Installed(idx) = target_clone {
                                                    if eac_protected {
                                                        v.router.navigate(
                                                            ShellRoute::EacMode,
                                                            Instant::now(),
                                                        );
                                                        v.focus.reset_to("eac:enable");
                                                    } else {
                                                        v.launch_library_item(idx, cx);
                                                    }
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .into_any_element()
                                    } else {
                                        components::primary_pill_button(
                                            &format!("Download Options ({dl_count})"),
                                            Some("download"),
                                            active_focus == "detail:play",
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.open_download_options_modal(cx);
                                            }),
                                        )
                                        .into_any_element()
                                    })
                                    .when(is_installed, |d| {
                                        d.child(
                                            components::glass_pill_button(
                                                "Per-Game Settings",
                                                Some("sliders"),
                                                active_focus == "detail:settings",
                                                s,
                                                opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.open_game_settings_modal(cx);
                                                }),
                                            ),
                                        )
                                    })
                                    .when(!is_installed, |d| {
                                        d.child(
                                            components::glass_pill_button(
                                                "Add to Library",
                                                Some("library"),
                                                active_focus == "detail:add",
                                                s,
                                                opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    if let DetailTarget::Store(idx) = target_clone {
                                                        v.add_store_item_to_library(idx, cx);
                                                    }
                                                }),
                                            ),
                                        )
                                        .child(
                                            components::glass_pill_button(
                                                "Open Store Page",
                                                Some("store"),
                                                active_focus == "detail:store_url",
                                                s,
                                                opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    if let DetailTarget::Store(idx) = target_clone {
                                                        v.open_store_page_external(idx, cx);
                                                    }
                                                }),
                                            ),
                                        )
                                    })
                                    .child(
                                        components::glass_pill_button(
                                            "Customize Artwork",
                                            Some("palette"),
                                            active_focus == "detail:artwork",
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.open_artwork_modal(cx);
                                            }),
                                        ),
                                    )
                                    .when(is_installed, |d| {
                                        d.child(
                                            components::glass_pill_button(
                                                "Manage Files",
                                                Some("hard-drive"),
                                                active_focus == "detail:files",
                                                s,
                                                opaque,
                                            )
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    if let DetailTarget::Installed(idx) =
                                                        target_clone
                                                    {
                                                        v.manage_installed_files(idx, cx);
                                                    }
                                                }),
                                            ),
                                        )
                                    }),
                            ),
                    )
                    // 1. About This Game (Expandable Synopsis)
                    .child(self.render_about_card(&short_desc, &full_desc, s, opaque, cx))
                    // 2. Horizontal 16:9 Screenshot & Trailer Gallery
                    .when(
                        !is_app_card && (!screenshots.is_empty() || !trailers.is_empty()),
                        |d| {
                            d.child(self.render_gallery_card(
                                &screenshots,
                                &trailers,
                                source.icon_name(),
                                s,
                                opaque,
                                pointer_mode,
                                cx,
                            ))
                        },
                    )
                    // 3. System Requirements (2-Column Minimum vs Recommended)
                    .when(req_min.is_some() || req_rec.is_some(), |d| {
                        d.child(Self::render_requirements_card(
                            req_min.as_deref(),
                            req_rec.as_deref(),
                            s,
                            opaque,
                        ))
                    })
                    // 4. Community Reviews (60%) + Achievements Preview (40%)
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(s.px(20.0))
                            .child(self.render_reviews_card(
                                &reviews,
                                reviews_total,
                                review_unlocked,
                                s,
                                opaque,
                                cx,
                            ))
                            .child(self.render_achievements_card(
                                steam_ach,
                                ach_total,
                                is_installed,
                                s,
                                opaque,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(s.px(20.0))
                            .child(self.render_save_stats_card(s, opaque))
                            .child(self.render_detail_souvenirs_card(s, opaque, cx)),
                    ),
            )
            // Bottom Telemetry Bar
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &prompts,
                &self.input,
                s,
                opaque,
            ));

        if let Some(lb_idx) = self.detail_lightbox_idx {
            root = root.child(self.render_screenshot_lightbox(lb_idx, &screenshots, s, opaque, cx));
        } else if self.detail_artwork_modal_open {
            root = root.child(self.render_artwork_picker_modal(s, opaque, pointer_mode, cx));
        } else if self.detail_game_settings_modal_open {
            root = root.child(self.render_game_settings_modal(&title, s, opaque, cx));
        } else if self.detail_download_options_open {
            root = root.child(self.render_download_options_modal(
                &title,
                dl_count,
                target_clone,
                s,
                opaque,
                cx,
            ));
        }

        root.into_any_element()
    }

    fn render_about_card(
        &self,
        short_desc: &str,
        full_desc: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let can_expand = !full_desc.trim().is_empty() && full_desc.trim() != short_desc.trim();
        let showing_text = if self.detail_synopsis_expanded && can_expand {
            full_desc.trim()
        } else {
            short_desc.trim()
        };

        components::glass_surface(GlassVariant::Card, s, opaque)
            .flex_none()
            .w_full()
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .gap(s.px(12.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(s.micro_label(div()).child("ABOUT THIS GAME"))
                    .when(can_expand, |d| {
                        let lbl = if self.detail_synopsis_expanded {
                            "Show Less"
                        } else {
                            "Read More"
                        };
                        d.child(
                            div()
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.detail_synopsis_expanded = !v.detail_synopsis_expanded;
                                        v.play_cue(UiCue::FocusTick);
                                        cx.notify();
                                    }),
                                )
                                .text_size(s.px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_primary())
                                .child(lbl),
                        )
                    }),
            )
            .child(if !showing_text.is_empty() {
                s.body(div())
                    .child(showing_text.to_string())
                    .into_any_element()
            } else if self.detail_loading {
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(8.0))
                    .child(
                        div()
                            .w(gpui::relative(0.88))
                            .h(s.px(14.0))
                            .rounded(s.r_tag())
                            .bg(theme::surface_inset()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.64))
                            .h(s.px(14.0))
                            .rounded(s.r_tag())
                            .bg(theme::surface_inset()),
                    )
                    .into_any_element()
            } else {
                s.caption_meta(div())
                    .child("No store synopsis provided for this title yet.")
                    .into_any_element()
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn render_gallery_card(
        &self,
        screenshots: &[detail_api::ScreenshotEntry],
        trailers: &[detail_api::GameTrailer],
        fallback_icon: &str,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .flex_none()
            .w_full()
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(s.micro_label(div()).child("SCREENSHOTS & TRAILERS"))
                    .child(s.caption_meta(div()).child(format!(
                        "{} captures  •  Click to enlarge",
                        screenshots.len()
                    ))),
            )
            .child(
                div()
                    .id("detail-gallery-scroll")
                    .w_full()
                    .overflow_x_scroll()
                    .flex()
                    .flex_row()
                    .gap(s.px(14.0))
                    .children(screenshots.iter().enumerate().map(|(idx, ss)| {
                        components::apply_pointer_hover(
                            div()
                                .relative()
                                .flex_none()
                                .w(s.px(268.0))
                                .h(s.px(150.0))
                                .rounded(s.r_tag())
                                .overflow_hidden()
                                .border_1()
                                .border_color(theme::border_card())
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.open_detail_lightbox(idx, cx);
                                    }),
                                )
                                .child(components::async_cover_image(
                                    ss.thumb_key.as_deref(),
                                    fallback_icon,
                                    s.r_tag(),
                                    s,
                                )),
                            pointer_mode,
                            opaque,
                        )
                    }))
                    .children(trailers.iter().map(|tr| {
                        div()
                            .relative()
                            .flex_none()
                            .w(s.px(268.0))
                            .h(s.px(150.0))
                            .rounded(s.r_tag())
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme::border_card())
                            .child(components::async_cover_image(
                                tr.thumb_key.as_deref(),
                                "play",
                                s.r_tag(),
                                s,
                            ))
                            .child(
                                div()
                                    .absolute()
                                    .bottom(s.px(8.0))
                                    .left(s.px(8.0))
                                    .child(components::badge_pill("TRAILER", true, s)),
                            )
                    })),
            )
    }

    fn render_requirements_card(
        min_opt: Option<&str>,
        rec_opt: Option<&str>,
        s: Scale,
        opaque: bool,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .flex_none()
            .w_full()
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(s.micro_label(div()).child("SYSTEM REQUIREMENTS"))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(s.px(24.0))
                    .children(min_opt.map(|m| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(s.px(16.0))
                            .rounded(s.r_tag())
                            .bg(theme::surface_inset())
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .child(
                                div()
                                    .text_size(s.px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child("Minimum"),
                            )
                            .child(s.caption_meta(div()).child(m.to_string()))
                    }))
                    .children(rec_opt.map(|r| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(s.px(16.0))
                            .rounded(s.r_tag())
                            .bg(theme::surface_inset())
                            .flex()
                            .flex_col()
                            .gap(s.px(8.0))
                            .child(
                                div()
                                    .text_size(s.px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child("Recommended"),
                            )
                            .child(s.caption_meta(div()).child(r.to_string()))
                    })),
            )
    }

    fn render_reviews_card(
        &self,
        reviews: &[detail_api::GameReview],
        total: u64,
        unlocked: bool,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        components::glass_surface(GlassVariant::Card, s, opaque)
            .w(gpui::relative(0.6))
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .gap(s.px(14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(s.micro_label(div()).child("COMMUNITY REVIEWS"))
                    .when(total > 0, |d| {
                        d.child(
                            s.caption_meta(div())
                                .font_features(theme::tabular_nums())
                                .child(format!("{total} reviews")),
                        )
                    }),
            )
            .child(if reviews.is_empty() {
                s.caption_meta(div())
                    .child("No community reviews returned yet for this title.")
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .children(reviews.iter().take(3).map(|rev| {
                        let clipped: String = rev.text.chars().take(180).collect();
                        let body = if rev.text.chars().count() > 180 {
                            format!("{clipped}…")
                        } else {
                            clipped
                        };
                        div()
                            .p(s.px(14.0))
                            .rounded(s.r_tag())
                            .bg(theme::surface_inset())
                            .flex()
                            .flex_col()
                            .gap(s.px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(s.px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_primary())
                                            .child(format!("{}  •  {}/5", rev.author, rev.score)),
                                    )
                                    .child(
                                        s.caption_meta(div())
                                            .font_features(theme::tabular_nums())
                                            .child(format!(
                                                "{}  •  {}",
                                                format_hours(rev.playtime_secs),
                                                rev.created_at
                                            )),
                                    ),
                            )
                            .child(s.caption_meta(div()).child(body))
                    }))
                    .into_any_element()
            })
            .child(if unlocked {
                div()
                    .mt(s.px(4.0))
                    .p(s.px(12.0))
                    .rounded(s.r_tag())
                    .bg(theme::surface_inset())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(s.px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(6.0))
                            .children((1u8..=5).map(|star| {
                                let active = star <= self.detail_user_rating;
                                div()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.detail_user_rating = star;
                                            v.play_cue(UiCue::FocusTick);
                                            cx.notify();
                                        }),
                                    )
                                    .child(components::badge_pill(&star.to_string(), active, s))
                            })),
                    )
                    .when(!self.detail_user_review_text.is_empty(), |d| {
                        d.child(
                            s.caption_meta(div())
                                .flex_1()
                                .truncate()
                                .child(self.detail_user_review_text.clone()),
                        )
                    })
                    .child(
                        components::primary_pill_button(
                            if self.detail_review_focused {
                                "Saving…"
                            } else {
                                "Save Rating"
                            },
                            None,
                            false,
                            false,
                            s,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.submit_user_review(cx);
                            }),
                        ),
                    )
                    .into_any_element()
            } else {
                div()
                    .mt(s.px(4.0))
                    .p(s.px(12.0))
                    .rounded(s.r_tag())
                    .bg(theme::surface_inset())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        s.caption_meta(div())
                            .child("Play more than 15 minutes to unlock your rating & review."),
                    )
                    .child(components::badge_pill("PLAYTIME GATE", false, s))
                    .into_any_element()
            })
    }

    fn render_achievements_card(
        &self,
        steam_ach: Option<(u32, u32)>,
        ach_total: Option<u32>,
        is_installed: bool,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let db_total = self.detail_achievements.len() as u32;
        let db_unlocked = self
            .detail_achievements
            .iter()
            .filter(|a| a.unlocked)
            .count() as u32;
        let (headline, frac) = if db_total > 0 {
            (
                format!("{db_unlocked} / {db_total} unlocked"),
                db_unlocked as f32 / db_total as f32,
            )
        } else {
            match (steam_ach, ach_total) {
                (Some((earned, total)), _) if total > 0 => (
                    format!("{earned} / {total} unlocked"),
                    earned as f32 / total as f32,
                ),
                (None, Some(total)) if total > 0 => (
                    format!("{total} achievements available  •  Not synced yet"),
                    0.0,
                ),
                _ => ("Link account or play to sync.".to_string(), 0.0),
            }
        };

        components::glass_surface(GlassVariant::Card, s, opaque)
            .flex_1()
            .min_w_0()
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(s.px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(12.0))
                    .child(s.micro_label(div()).child("ACHIEVEMENTS"))
                    .child(
                        div()
                            .text_size(s.px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_features(theme::tabular_nums())
                            .text_color(theme::text_primary())
                            .child(headline),
                    )
                    .child(components::monochrome_progress_bar(frac, 8.0, s))
                    .child(
                        s.caption_meta(div())
                            .child("Merged from Steam, Epic, RetroAchievements, RPCS3 & shadPS4."),
                    ),
            )
            .when(is_installed || db_total > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(s.px(8.0))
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
                                    v.sync_all_achievements_async(cx);
                                }),
                            ),
                        )
                        .child(
                            components::glass_pill_button(
                                "View Trophies",
                                Some("star"),
                                false,
                                s,
                                opaque,
                            )
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.open_trophies_modal(cx);
                                }),
                            ),
                        ),
                )
            })
    }

    fn render_save_stats_card(&self, s: Scale, opaque: bool) -> impl IntoElement {
        let rep = self.detail_save_stats.as_ref();
        let playtime = rep.map_or(0, |r| r.playtime_secs.max(0));
        let pt_label = if playtime >= 3600 {
            format!("{:.1} hrs", playtime as f64 / 3600.0)
        } else if playtime >= 60 {
            format!("{} min", playtime / 60)
        } else if playtime > 0 {
            format!("{playtime} sec")
        } else {
            "Not tracked yet".to_string()
        };
        let save_count = rep.map_or(0, |r| r.save_file_count);
        let save_bytes = rep.map_or(0, |r| r.total_save_bytes);
        let save_size = if save_bytes >= 1024 * 1024 {
            format!("{:.1} MB", save_bytes as f64 / (1024.0 * 1024.0))
        } else if save_bytes >= 1024 {
            format!("{} KB", save_bytes / 1024)
        } else {
            format!("{save_bytes} B")
        };
        let locs = rep.map(|r| r.save_locations.as_slice()).unwrap_or(&[]);

        components::glass_surface(GlassVariant::Card, s, opaque)
            .flex_1()
            .min_w_0()
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .gap(s.px(12.0))
            .child(s.micro_label(div()).child("SAVE STATS & PLAYTIME"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(s.px(24.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(s.caption_meta(div()).child("Tracked Playtime"))
                            .child(
                                div()
                                    .text_size(s.px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(pt_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(s.caption_meta(div()).child("Local Saves"))
                            .child(
                                div()
                                    .text_size(s.px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(theme::tabular_nums())
                                    .text_color(theme::text_primary())
                                    .child(if save_count > 0 {
                                        format!("{save_count} files  •  {save_size}")
                                    } else {
                                        "No local saves".to_string()
                                    }),
                            ),
                    ),
            )
            .when(!locs.is_empty(), |d| {
                d.children(locs.iter().take(3).map(|loc| {
                    s.caption_meta(div()).truncate().child(format!(
                        "{}: {} ({} files)",
                        loc.label, loc.path, loc.file_count
                    ))
                }))
            })
    }

    fn render_detail_souvenirs_card(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let count = self.detail_souvenirs.len();
        components::glass_surface(GlassVariant::Card, s, opaque)
            .flex_1()
            .min_w_0()
            .p(s.px(24.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(s.px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(10.0))
                    .child(s.micro_label(div()).child("SOUVENIRS"))
                    .child(if count == 0 {
                        s.caption_meta(div())
                            .child(
                                "Automatic screenshots captured on achievement unlocks or via F12.",
                            )
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_row()
                            .gap(s.px(8.0))
                            .children(self.detail_souvenirs.iter().take(3).map(|sv| {
                                let p = std::path::PathBuf::from(&sv.image_path);
                                if p.is_file() {
                                    img(ImageSource::from(p))
                                        .flex_1()
                                        .h(s.px(68.0))
                                        .rounded(s.r_tag())
                                        .object_fit(ObjectFit::Cover)
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex_1()
                                        .h(s.px(68.0))
                                        .rounded(s.r_tag())
                                        .bg(theme::surface_inset())
                                        .into_any_element()
                                }
                            }))
                            .into_any_element()
                    }),
            )
            .child(
                components::glass_pill_button("Capture Souvenir", Some("camera"), false, s, opaque)
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.capture_souvenir_async(cx);
                        }),
                    ),
            )
    }

    fn render_screenshot_lightbox(
        &self,
        idx: usize,
        screenshots: &[detail_api::ScreenshotEntry],
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let total = screenshots.len().max(1);
        let safe_idx = idx % total;
        let ss = screenshots.get(safe_idx);
        let img_opt = ss.and_then(|entry| {
            entry
                .full_key
                .as_deref()
                .and_then(artwork::get_cached)
                .or_else(|| entry.thumb_key.as_deref().and_then(artwork::get_cached))
        });

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(s.px(36.0))
            .gap(s.px(18.0))
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap(s.px(20.0))
                    .child(
                        components::glass_pill_button("Prev", Some("arrow-left"), false, s, opaque)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.handle_tab_cycle(false, cx);
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .rounded(s.r_panel())
                            .overflow_hidden()
                            .bg(theme::surface_inset())
                            .border_1()
                            .border_color(theme::border_card())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(match img_opt {
                                Some(im) => img(ImageSource::Image(im))
                                    .size_full()
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element(),
                                None => {
                                    theme::icon_svg("image", s.px(48.0), false).into_any_element()
                                }
                            }),
                    )
                    .child(
                        components::glass_pill_button("Next", None, false, s, opaque)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.handle_tab_cycle(true, cx);
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(16.0))
                    .child(div().font_features(theme::tabular_nums()).child(
                        components::badge_pill(
                            &format!("{} / {}", safe_idx + 1, screenshots.len()),
                            true,
                            s,
                        ),
                    ))
                    .child(
                        components::glass_pill_button("Close", None, true, s, opaque)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.close_detail_lightbox(cx);
                                }),
                            ),
                    ),
            )
    }

    fn render_artwork_picker_modal(
        &self,
        s: Scale,
        opaque: bool,
        pointer_mode: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sgdb_configured = detail_api::load_sgdb_api_key().is_some();
        let search_txt = if self.artwork_search_query.is_empty() {
            "Search SteamGridDB title…".to_string()
        } else if self.artwork_search_focused {
            format!("{}|", self.artwork_search_query)
        } else {
            self.artwork_search_query.clone()
        };
        let local_txt = if self.artwork_local_path.is_empty() {
            "/path/to/custom/image.png or .jpg or .svg".to_string()
        } else if self.artwork_local_focused {
            format!("{}|", self.artwork_local_path)
        } else {
            self.artwork_local_path.clone()
        };
        let key_txt = if self.artwork_sgdb_key_input.is_empty() {
            if sgdb_configured {
                "SteamGridDB API key configured (enter to replace)".to_string()
            } else {
                "Optional SteamGridDB API key".to_string()
            }
        } else {
            "•".repeat(self.artwork_sgdb_key_input.len().min(28))
        };

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.px(32.0))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(1080.0))
                    .max_w(gpui::relative(0.92))
                    .max_h(s.px(820.0))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(16.0))
                    // Modal Header
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(s.px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(4.0))
                                    .child(s.title_page(div()).child("Customize Artwork"))
                                    .child(s.caption_meta(div()).child(
                                        "Overrides cache locally in ~/.local/share/atrium/artwork/ and persist in atrium.db.",
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(s.px(10.0))
                                    .child(
                                        components::glass_pill_button(
                                            "Reset Slot",
                                            None,
                                            false,
                                            s,
                                            opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.reset_artwork_slot(cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Close", None, false, s, opaque,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.close_artwork_modal(cx);
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // 4 Slot Tabs
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(s.px(8.0))
                            .children(ArtworkSlot::ALL.into_iter().map(|slot| {
                                let selected = slot == self.artwork_slot;
                                let base = if selected {
                                    div()
                                        .bg(theme::text_primary())
                                        .text_color(gpui::rgb(theme::BG_BASE))
                                } else {
                                    components::apply_pointer_hover(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .text_color(theme::text_secondary()),
                                        pointer_mode,
                                        opaque,
                                    )
                                };
                                base.px(s.px(16.0))
                                    .py(s.px(8.0))
                                    .rounded(s.r_pill())
                                    .cursor_pointer()
                                    .text_size(s.px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.artwork_slot = slot;
                                            v.fetch_artwork_candidates_for_active(cx);
                                        }),
                                    )
                                    .child(slot.label())
                            })),
                    )
                    // Search & Local File Rows
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(s.px(12.0))
                            .child(
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .flex_1()
                                        .h(s.px(40.0))
                                        .px(s.px(16.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.artwork_search_focused = true;
                                                v.artwork_local_focused = false;
                                                v.artwork_sgdb_key_focused = false;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(13.0))
                                                .text_color(if self.artwork_search_query.is_empty() {
                                                    theme::text_muted()
                                                } else {
                                                    theme::text_primary()
                                                })
                                                .child(search_txt),
                                        ),
                                    self.artwork_search_focused,
                                ),
                            )
                            .child(
                                components::primary_pill_button("Search", None, false, false, s)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.artwork_search_focused = false;
                                            v.fetch_artwork_candidates_for_active(cx);
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(s.px(12.0))
                            .child(
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .flex_1()
                                        .h(s.px(38.0))
                                        .px(s.px(16.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.artwork_local_focused = true;
                                                v.artwork_search_focused = false;
                                                v.artwork_sgdb_key_focused = false;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(12.5))
                                                .text_color(if self.artwork_local_path.is_empty() {
                                                    theme::text_muted()
                                                } else {
                                                    theme::text_primary()
                                                })
                                                .child(local_txt),
                                        ),
                                    self.artwork_local_focused,
                                ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Apply File",
                                    None,
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.apply_artwork_local_path(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Pill, s, opaque)
                                        .w(s.px(290.0))
                                        .h(s.px(38.0))
                                        .px(s.px(14.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.artwork_sgdb_key_focused = true;
                                                v.artwork_search_focused = false;
                                                v.artwork_local_focused = false;
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(s.px(12.0))
                                                .text_color(theme::text_muted())
                                                .child(key_txt),
                                        ),
                                    self.artwork_sgdb_key_focused,
                                ),
                            ),
                    )
                    // Candidate 3-column grid
                    .child(
                        div()
                            .id("artwork-candidates-scroll")
                            .flex_1()
                            .min_h(s.px(280.0))
                            .max_h(s.px(460.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(s.px(12.0))
                            .child(if self.artwork_loading {
                                s.caption_meta(div())
                                    .child("Searching SteamGridDB & CDN artwork…")
                                    .into_any_element()
                            } else if self.artwork_candidates.is_empty() {
                                components::empty_state_card(
                                    "image",
                                    "No Artwork Candidates Found",
                                    "Paste a local image path above or add a SteamGridDB API key.",
                                    s,
                                    opaque,
                                )
                                .into_any_element()
                            } else {
                                let mut row_els = Vec::new();
                                for chunk in self.artwork_candidates.chunks(3) {
                                    let missing = 3usize.saturating_sub(chunk.len());
                                    row_els.push(
                                        div()
                                            .w_full()
                                            .flex()
                                            .flex_row()
                                            .gap(s.px(12.0))
                                            .children(chunk.iter().map(|cand| {
                                                let url = cand.full_url.clone();
                                                components::apply_pointer_hover(
                                                    components::glass_surface(
                                                        GlassVariant::Card,
                                                        s,
                                                        opaque,
                                                    )
                                                    .flex_1()
                                                    .min_w_0()
                                                    .p(s.px(10.0))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(8.0))
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(move |v, _, _, cx| {
                                                            v.apply_artwork_candidate_url(
                                                                url.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .h(s.px(150.0))
                                                            .rounded(s.r_tag())
                                                            .overflow_hidden()
                                                            .bg(theme::surface_inset())
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(match cand
                                                                .thumb_key
                                                                .as_deref()
                                                                .and_then(artwork::get_cached)
                                                            {
                                                                Some(im) => img(ImageSource::Image(
                                                                    im,
                                                                ))
                                                                .size_full()
                                                                .rounded(s.r_tag())
                                                                .object_fit(ObjectFit::Contain)
                                                                .into_any_element(),
                                                                None => theme::icon_svg(
                                                                    "image",
                                                                    s.px(28.0),
                                                                    false,
                                                                )
                                                                .into_any_element(),
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .justify_between()
                                                            .child(
                                                                s.caption_meta(div())
                                                                    .truncate()
                                                                    .text_color(
                                                                        theme::text_primary(),
                                                                    )
                                                                    .child(cand.label.clone()),
                                                            )
                                                            .child(components::badge_pill(
                                                                &cand.source_tag,
                                                                false,
                                                                s,
                                                            )),
                                                    ),
                                                    pointer_mode,
                                                    opaque,
                                                )
                                            }))
                                            .children((0..missing).map(|_| {
                                                div().flex_1().min_w_0().into_any_element()
                                            })),
                                    );
                                }
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(12.0))
                                    .children(row_els)
                                    .into_any_element()
                            }),
                    ),
            )
    }

    fn render_download_options_modal(
        &self,
        title: &str,
        _dl_count: usize,
        target: DetailTarget,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let picker_active = self.torrent_picker_option.is_some();

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.px(32.0))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(880.0))
                    .max_w(gpui::relative(0.92))
                    .max_h(s.px(780.0))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(s.px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(4.0))
                                    .child(s.title_page(div()).child(if picker_active {
                                        "Select Torrent Files"
                                    } else {
                                        "Download Options"
                                    }))
                                    .child(s.caption_meta(div()).child(if picker_active {
                                        self.torrent_picker_option
                                            .as_ref()
                                            .map(|o| o.release_title.clone())
                                            .unwrap_or_else(|| title.to_string())
                                    } else {
                                        title.to_string()
                                    })),
                            )
                            .when(!picker_active && !self.detail_matched_options.is_empty(), |d| {
                                d.child(div().font_features(theme::tabular_nums()).child(
                                    components::badge_pill(
                                        &format!("{} options", self.detail_matched_options.len()),
                                        true,
                                        s,
                                    ),
                                ))
                            }),
                    )
                    .child(if picker_active {
                        self.render_torrent_file_picker_body(s, opaque, cx)
                            .into_any_element()
                    } else if self.detail_matched_options.is_empty() {
                        components::empty_state_card(
                            "download",
                            "No download options available",
                            "Add Hydra JSON download sources in Store → Download Sources, or open the official storefront below.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .id("detail-download-options-scroll")
                            .flex_1()
                            .min_h(s.px(200.0))
                            .max_h(s.px(500.0))
                            .overflow_y_scroll()
                            .pr(s.px(6.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .children(self.detail_matched_options.iter().map(|opt| {
                                let opt_dl = opt.clone();
                                let opt_files = opt.clone();
                                let is_torrent = opt.protocol
                                    == atrium_shell::download_sources::MirrorProtocol::Torrent;
                                let mut meta_parts: Vec<String> = vec![opt.file_size.clone()];
                                if !opt.upload_date.is_empty() {
                                    meta_parts.push(opt.upload_date.clone());
                                }
                                if opt.part_count > 1 {
                                    meta_parts.push(format!("{} parts", opt.part_count));
                                }
                                let meta_line = meta_parts.join("  •  ");
                                let badge_label = if opt.part_count > 1 {
                                    format!("{} • {}p", opt.hoster_badge, opt.part_count)
                                } else {
                                    opt.hoster_badge.clone()
                                };

                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(18.0))
                                    .py(s.px(14.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(14.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(5.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(s.px(8.0))
                                                    .child(components::badge_pill(
                                                        &opt.source_name,
                                                        false,
                                                        s,
                                                    ))
                                                    .child(components::badge_pill(
                                                        &badge_label,
                                                        true,
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(s.px(14.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::text_primary())
                                                    .truncate()
                                                    .child(opt.release_title.clone()),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .child(meta_line),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(8.0))
                                            .when(is_torrent, |d| {
                                                d.child(
                                                    components::glass_pill_button(
                                                        "Files", None, false, s, opaque,
                                                    )
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(move |v, _, _, cx| {
                                                            v.inspect_torrent_option(
                                                                opt_files.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    ),
                                                )
                                            })
                                            .child(
                                                components::primary_pill_button(
                                                    "Download",
                                                    Some("download"),
                                                    false,
                                                    false,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(move |v, _, _, cx| {
                                                        v.enqueue_matched_download(
                                                            opt_dl.clone(),
                                                            None,
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    })
                    .child(if picker_active {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(s.px(12.0))
                            .child(
                                components::glass_pill_button("Back", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.torrent_picker_option = None;
                                            v.torrent_picker_files.clear();
                                            v.torrent_picker_selected.clear();
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Download Selected",
                                    Some("download"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.confirm_torrent_picker_download(cx);
                                    }),
                                ),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(s.px(12.0))
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_download_options_modal(cx);
                                        }),
                                    ),
                            )
                            .child(
                                components::glass_pill_button(
                                    "Open Official Store",
                                    Some("store"),
                                    false,
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        v.close_download_options_modal(cx);
                                        if let DetailTarget::Store(idx) = target {
                                            v.start_store_install(idx, cx);
                                        }
                                    }),
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Manage Download Sources",
                                    Some("hard-drive"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.close_download_options_modal(cx);
                                        v.router.navigate(
                                            ShellRoute::Store(StoreTab::DownloadSources),
                                            Instant::now(),
                                        );
                                        v.focus.reset_to("store:spotlight");
                                        cx.notify();
                                    }),
                                ),
                            )
                            .into_any_element()
                    }),
            )
    }

    fn render_torrent_file_picker_body(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.torrent_picker_loading {
            return components::empty_state_card(
                "hard-drive",
                "Fetching Torrent Metadata…",
                "Contacting DHT and trackers to inspect file listing without downloading payload bytes.",
                s,
                opaque,
            )
            .into_any_element();
        }
        if let Some(err) = &self.torrent_picker_error {
            return components::empty_state_card(
                "alert",
                "Could Not Inspect Files",
                err,
                s,
                opaque,
            )
            .into_any_element();
        }
        if self.torrent_picker_files.is_empty() {
            return components::empty_state_card(
                "download",
                "No File Metadata Returned",
                "You can still go back and start downloading the full torrent.",
                s,
                opaque,
            )
            .into_any_element();
        }
        div()
            .id("torrent-picker-scroll")
            .flex_1()
            .min_h(s.px(200.0))
            .max_h(s.px(440.0))
            .overflow_y_scroll()
            .pr(s.px(6.0))
            .flex()
            .flex_col()
            .gap(s.px(8.0))
            .children(self.torrent_picker_files.iter().map(|f| {
                let idx = f.index;
                let selected = self.torrent_picker_selected.contains(&idx);
                let size_mb = f.size_bytes as f64 / (1024.0 * 1024.0);
                let size_txt = if size_mb >= 1024.0 {
                    format!("{:.2} GB", size_mb / 1024.0)
                } else {
                    format!("{size_mb:.1} MB")
                };
                components::glass_surface(GlassVariant::Card, s, opaque)
                    .w_full()
                    .flex_none()
                    .px(s.px(16.0))
                    .py(s.px(10.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(s.px(12.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.toggle_torrent_file_selection(idx, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(10.0))
                            .child(if selected {
                                theme::icon_svg("check-circle", s.px(16.0), true).into_any_element()
                            } else {
                                div()
                                    .size(s.px(16.0))
                                    .rounded(s.r_pill())
                                    .border_1()
                                    .border_color(theme::border_sheen())
                                    .into_any_element()
                            })
                            .child(
                                s.caption_meta(div())
                                    .text_color(theme::text_primary())
                                    .truncate()
                                    .child(f.path.clone()),
                            ),
                    )
                    .child(
                        s.caption_meta(div())
                            .font_features(theme::tabular_nums())
                            .child(size_txt),
                    )
            }))
            .into_any_element()
    }

    fn render_game_settings_modal(
        &self,
        title: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let gs = &self.detail_game_settings;
        let proton_label = gs
            .proton_version
            .clone()
            .unwrap_or_else(|| "Auto (Global Default)".to_string());
        let umu_label = gs
            .umu_game_id
            .clone()
            .unwrap_or_else(|| "umu-default (auto lookup)".to_string());
        let upscaler_label = match gs.upscaling_mode.as_str() {
            "fsr4" => "FSR 4",
            "xess" => "XeSS",
            "dlss" => "DLSS",
            "off" => "Off",
            _ => "Auto",
        };
        let res_label = format!(
            "{}x{} @ {} Hz",
            gs.gamescope_w, gs.gamescope_h, gs.gamescope_hz
        );
        let args_display = if gs.launch_args.is_empty() {
            "-novid -high  (optional custom arguments)".to_string()
        } else if self.game_settings_args_focused {
            format!("{}|", gs.launch_args)
        } else {
            gs.launch_args.clone()
        };

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .p(s.px(32.0))
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w(s.px(880.0))
                    .max_w(gpui::relative(0.92))
                    .max_h(s.px(820.0))
                    .p(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(4.0))
                                    .child(s.title_page(div()).child("Per-Game Settings"))
                                    .child(
                                        s.caption_meta(div())
                                            .child(format!("{title}  •  UMU ID: {umu_label}")),
                                    ),
                            )
                            .child(
                                components::glass_pill_button("Close", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_game_settings_modal(cx);
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("per-game-settings-scroll")
                            .flex_1()
                            .min_h(s.px(240.0))
                            .max_h(s.px(540.0))
                            .overflow_y_scroll()
                            .pr(s.px(6.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            // Proton Version selector
                            .child(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(18.0))
                                    .py(s.px(14.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.cycle_game_proton_version(cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .child(theme::icon_svg("cpu", s.px(18.0), true))
                                            .child(s.body(div()).child("Proton Version")),
                                    )
                                    .child(components::badge_pill(&proton_label, true, s)),
                            )
                            // Upscaler selector
                            .child(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(18.0))
                                    .py(s.px(14.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.cycle_game_upscaler(cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .child(theme::icon_svg("monitor", s.px(18.0), false))
                                            .child(s.body(div()).child("Upscaling Mode")),
                                    )
                                    .child(components::badge_pill(upscaler_label, false, s)),
                            )
                            // Toggles Grid (GameMode / MangoHud / Gamescope / HDR / Safe Mode)
                            .child(
                                div()
                                    .w_full()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .gap(s.px(10.0))
                                    .child(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .px(s.px(18.0))
                                            .py(s.px(12.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.detail_game_settings.use_gamemode =
                                                        !v.detail_game_settings.use_gamemode;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(s.body(div()).child("GameMode"))
                                            .child(components::monochrome_toggle(
                                                gs.use_gamemode,
                                                false,
                                                s,
                                            )),
                                    )
                                    .child(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .px(s.px(18.0))
                                            .py(s.px(12.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.detail_game_settings.use_mangohud =
                                                        !v.detail_game_settings.use_mangohud;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(s.body(div()).child("MangoHud"))
                                            .child(components::monochrome_toggle(
                                                gs.use_mangohud,
                                                false,
                                                s,
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .gap(s.px(10.0))
                                    .child(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .px(s.px(18.0))
                                            .py(s.px(12.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.detail_game_settings.use_gamescope =
                                                        !v.detail_game_settings.use_gamescope;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(s.body(div()).child("Gamescope"))
                                            .child(components::monochrome_toggle(
                                                gs.use_gamescope,
                                                false,
                                                s,
                                            )),
                                    )
                                    .child(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .px(s.px(18.0))
                                            .py(s.px(12.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.detail_game_settings.safe_mode =
                                                        !v.detail_game_settings.safe_mode;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(s.body(div()).child("Anti-Cheat Safe Mode"))
                                            .child(components::monochrome_toggle(
                                                gs.safe_mode,
                                                false,
                                                s,
                                            )),
                                    ),
                            )
                            // Gamescope Output / HDR row
                            .child(
                                div()
                                    .w_full()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .gap(s.px(10.0))
                                    .child(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .px(s.px(18.0))
                                            .py(s.px(12.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.cycle_game_gamescope_mode(cx);
                                                }),
                                            )
                                            .child(s.body(div()).child("Gamescope Output"))
                                            .child(
                                                div().font_features(theme::tabular_nums()).child(
                                                    components::badge_pill(&res_label, false, s),
                                                ),
                                            ),
                                    )
                                    .child(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .px(s.px(18.0))
                                            .py(s.px(12.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.detail_game_settings.gamescope_hdr =
                                                        !v.detail_game_settings.gamescope_hdr;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(s.body(div()).child("Gamescope HDR"))
                                            .child(components::monochrome_toggle(
                                                gs.gamescope_hdr,
                                                false,
                                                s,
                                            )),
                                    ),
                            )
                            // Custom Launch Arguments input
                            .child(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(18.0))
                                    .py(s.px(12.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(8.0))
                                    .child(s.micro_label(div()).child("CUSTOM LAUNCH ARGUMENTS"))
                                    .child(components::apply_focus_border(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .w_full()
                                            .h(s.px(38.0))
                                            .px(s.px(16.0))
                                            .flex()
                                            .items_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|v, _, _, cx| {
                                                    v.game_settings_args_focused = true;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(s.px(13.0))
                                                    .text_color(if gs.launch_args.is_empty() {
                                                        theme::text_muted()
                                                    } else {
                                                        theme::text_primary()
                                                    })
                                                    .child(args_display),
                                            ),
                                        self.game_settings_args_focused,
                                    )),
                            )
                            // Quick Winetricks row
                            .child(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .flex_none()
                                    .px(s.px(18.0))
                                    .py(s.px(12.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(12.0))
                                    .child(s.body(div()).child("Prefix Winetricks"))
                                    .child(
                                        div().flex().flex_row().gap(s.px(8.0)).children(
                                            [
                                                ("vcrun2022", "vcrun2022"),
                                                ("d3dcompiler_47", "d3dcompiler_47"),
                                                ("gui", "Open GUI"),
                                            ]
                                            .into_iter()
                                            .map(
                                                |(verb, label)| {
                                                    components::glass_pill_button(
                                                        label, None, false, s, opaque,
                                                    )
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(move |v, _, _, cx| {
                                                            v.run_game_winetricks(verb, cx);
                                                        }),
                                                    )
                                                },
                                            ),
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(s.px(12.0))
                            .child(
                                components::glass_pill_button("Cancel", None, false, s, opaque)
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.close_game_settings_modal(cx);
                                        }),
                                    ),
                            )
                            .child(
                                components::primary_pill_button(
                                    "Save Settings",
                                    Some("check-circle"),
                                    true,
                                    false,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.save_game_settings_modal(cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn render_detail_empty(
        &self,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .bg(gpui::rgb(theme::BG_BASE))
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(s.px(18.0))
                    .child(components::empty_state_card(
                        "gamepad",
                        "No Title Selected",
                        "Select an installed game from Library or browse titles in the Store.",
                        s,
                        opaque,
                    ))
                    .child(
                        components::primary_pill_button("Go Home", Some("home"), true, false, s)
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.router.navigate(ShellRoute::Home, Instant::now());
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
