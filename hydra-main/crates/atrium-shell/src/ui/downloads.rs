//! Screen 17 — Downloads & Shared Console Storage Manager.
//!
//! Displays live host disk usage (`df`) in a 3-segment monochrome bar alongside active and queued
//! download cards (with a calm empty state when the download queue is idle).

use std::time::Instant;

use atrium_shell::router::{OverlayMode, SettingsCategory, ShellRoute};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_downloads(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let active_dl = self.downloads.iter().find(|d| d.active).cloned();
        let queued: Vec<_> = self
            .downloads
            .iter()
            .filter(|d| !d.active)
            .cloned()
            .collect();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some("backdrops/hero-waves.webp"),
                22.0,
                true,
                opaque,
            ))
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
                                            v.router.back(Instant::now());
                                            v.focus.reset_to("home:hero");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("arrow-left", s.px(22.0), false)),
                            )
                            .child(theme::icon_svg("download", s.px(22.0), true))
                            .child(s.title_page(div()).child("DOWNLOADS & STORAGE")),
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
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.navigate(
                                                ShellRoute::Settings(SettingsCategory::System),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("settings:cat:7");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("settings", s.px(22.0), false)),
                            ),
                    ),
            )
            // Body
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(28.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(s.px(20.0))
                    // Active download hero card (or clean empty state)
                    .child(if let Some(dl) = active_dl {
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .w_full()
                            .p(s.px(22.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(22.0))
                            .child(
                                div()
                                    .w(s.px(220.0))
                                    .h(s.px(124.0))
                                    .flex_none()
                                    .rounded(s.r_card())
                                    .overflow_hidden()
                                    .child(components::cover_image(dl.thumb, s.r_card())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(12.0))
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
                                                    .gap(s.px(12.0))
                                                    .child(s.title_page(div()).child(dl.title))
                                                    .child(components::badge_pill(
                                                        dl.source.label(),
                                                        true,
                                                        s,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(s.px(22.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .font_features(theme::tabular_nums())
                                                    .text_color(theme::text_primary())
                                                    .child(format!(
                                                        "{}%",
                                                        (dl.progress * 100.0).round() as u32
                                                    )),
                                            ),
                                    )
                                    .child(components::monochrome_progress_bar(dl.progress, 6.0, s))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .child(format!(
                                                        "{}  •  {}",
                                                        dl.size_label, dl.speed_eta
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .gap(s.px(10.0))
                                                    .child(
                                                        components::glass_pill_button(
                                                            if dl.paused { "Resume" } else { "Pause" },
                                                            None,
                                                            self.focus.is_focused("downloads:pause"),
                                                            s,
                                                            opaque,
                                                        )
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            gpui::MouseButton::Left,
                                                            cx.listener(|v, _, _, cx| {
                                                                if let Some(d) = v
                                                                    .downloads
                                                                    .iter_mut()
                                                                    .find(|x| x.active)
                                                                {
                                                                    d.paused = !d.paused;
                                                                }
                                                                cx.notify();
                                                            }),
                                                        ),
                                                    )
                                                    .child(
                                                        components::glass_pill_button(
                                                            "Cancel",
                                                            None,
                                                            self.focus
                                                                .is_focused("downloads:cancel"),
                                                            s,
                                                            opaque,
                                                        )
                                                        .cursor_pointer()
                                                        .on_mouse_down(
                                                            gpui::MouseButton::Left,
                                                            cx.listener(|v, _, _, cx| {
                                                                v.downloads.retain(|x| !x.active);
                                                                cx.notify();
                                                            }),
                                                        ),
                                                    ),
                                            ),
                                    ),
                            )
                            .into_any_element()
                    } else {
                        components::empty_state_card(
                            "download",
                            "No Active Downloads",
                            "Games and app updates you start from Store or Library appear here.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    })
                    // Queued items
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .child(s.micro_label(div()).child("QUEUE"))
                            .children(queued.into_iter().map(|q| {
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .px(s.px(18.0))
                                    .py(s.px(12.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(14.0))
                                            .child(
                                                div()
                                                    .w(s.px(64.0))
                                                    .h(s.px(38.0))
                                                    .rounded(s.r_tag())
                                                    .overflow_hidden()
                                                    .child(components::cover_image(
                                                        q.thumb,
                                                        s.r_tag(),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .text_size(s.px(15.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::text_primary())
                                                            .child(q.title),
                                                    )
                                                    .child(
                                                        s.caption_meta(div())
                                                            .font_features(theme::tabular_nums())
                                                            .child(q.size_label),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .child(components::badge_pill(
                                                q.source.label(),
                                                false,
                                                s,
                                            ))
                                            .child(s.caption_meta(div()).child(q.status_label)),
                                    )
                            })),
                    )
                    // Shared Console Storage 3-segment monochrome bar (live df stats)
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .w_full()
                            .p(s.px(24.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .child(s.micro_label(div()).child("SHARED CONSOLE STORAGE"))
                                    .child(
                                        s.caption_meta(div())
                                            .font_features(theme::tabular_nums())
                                            .text_color(theme::text_primary())
                                            .child(format!(
                                                "{} GB free of {} GB",
                                                self.telemetry.storage_free_gb,
                                                self.telemetry.storage_total_gb
                                            )),
                                    ),
                            )
                            .child(components::storage_bar_3seg(
                                self.telemetry.storage_games_gb,
                                self.telemetry.storage_media_gb,
                                self.telemetry.storage_free_gb,
                                12.0,
                                s,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(6.0))
                                    .child(
                                        s.caption_meta(div())
                                            .font_features(theme::tabular_nums())
                                            .text_color(theme::text_primary())
                                            .child(format!(
                                                "Games {} GB  •  Media & Cache {} GB  •  Free {} GB",
                                                self.telemetry.storage_games_gb,
                                                self.telemetry.storage_media_gb,
                                                self.telemetry.storage_free_gb
                                            )),
                                    )
                                    .child(s.caption_meta(div()).child(
                                        "Shared game binaries in /var/lib/atrium/games • saves isolated per profile.",
                                    )),
                            ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[("A", "Pause / Resume"), ("X", "Cancel"), ("B", "Back")],
                s,
                opaque,
            ))
    }
}
