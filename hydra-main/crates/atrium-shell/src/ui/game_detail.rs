//! Screen 2 — Game Detail Screen (Match Reference 2).
//!
//! Full-bleed dark hero artwork with smooth bottom and left charcoal scrims.
//! Lower-left editorial lockup (title, frosted meta pills, 2-line synopsis, action row
//! with solid white `PLAY`/`INSTALL` + `2px` outer focus ring).
//! Lower-right lockup (3 aligned 16:9 gameplay thumbnails + `Friends Playing` social pill).

use std::time::Instant;

use atrium_shell::router::{OverlayMode, SettingsCategory, ShellRoute};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::LIBRARY_ITEMS;
use super::components::{self, GlassVariant};
use super::theme::{self, Scale};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_game_detail(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let item = &LIBRARY_ITEMS[index.min(LIBRARY_ITEMS.len().saturating_sub(1))];
        let upscaler_label = self.active_upscaler_label();
        let safe_mode_label = if self.anticheat_safe_mode {
            "Safe Mode"
        } else {
            "Standard Mode"
        };
        let friends_label = if self.party_members.is_empty() {
            "Party Voice • Ready".to_string()
        } else {
            format!("{} Friends in Party", self.party_members.len())
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some(item.backdrop),
                0.0,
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
            // Lower editorial lockup split (left CTA / right 3 thumbs + social pill)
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
                            .w(s.px(620.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(16.0))
                            .child(s.display_hero(div()).child(item.title.to_uppercase()))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .child(components::badge_pill(item.source.label(), true, s))
                                    .child(components::badge_pill(item.runtime, true, s))
                                    .child(components::badge_pill(item.playtime, true, s))
                                    .child(components::badge_pill(item.achievements, true, s)),
                            )
                            .child(s.body(div()).max_w(s.px(540.0)).child(item.synopsis))
                            .child(
                                div()
                                    .pt(s.px(6.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .child(
                                        components::primary_pill_button(
                                            item.cta_label,
                                            None,
                                            self.focus.is_focused("detail:play"),
                                            false,
                                            s,
                                        )
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |v, _, _, cx| {
                                                if item.eac_protected {
                                                    v.router.navigate(
                                                        ShellRoute::EacMode,
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("eac:enable");
                                                } else if !item.installed {
                                                    v.router.navigate(
                                                        ShellRoute::Downloads,
                                                        Instant::now(),
                                                    );
                                                    v.focus.reset_to("downloads:pause");
                                                } else {
                                                    v.set_toast(format!(
                                                        "Launching {}…",
                                                        item.title
                                                    ));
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
                    // Lower-right 3 gameplay thumbnails + Friends Playing pill
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(s.px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .children(
                                        [item.shot_a, item.shot_b, item.shot_c].into_iter().map(
                                            |path| {
                                                div()
                                                    .w(s.px(164.0))
                                                    .h(s.px(92.0))
                                                    .rounded(s.r_card())
                                                    .border_1()
                                                    .border_color(theme::border_card())
                                                    .overflow_hidden()
                                                    .child(components::cover_image(
                                                        path,
                                                        s.r_card(),
                                                    ))
                                            },
                                        ),
                                    ),
                            )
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
                &[("A", "Play"), ("X", "Game Options"), ("B", "Back")],
                s,
                opaque,
            ))
    }
}
