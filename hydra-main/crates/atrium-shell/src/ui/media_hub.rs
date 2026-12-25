//! Screen 18b — All-in-One Media Hub & Live TV EPG.
//!
//! Centered tabs (`Continue Watching`, `Movies & Shows`, `Live TV`, `Recordings`).
//! Upper stage pairs a featured Live TV preview card beside a compact `MEDIA STATUS` card
//! bound to live `atrium-tvd` hardware-decode state. Lower stage renders a monochrome
//! smoked-glass EPG timeline grid (or calm empty state when no IPTV playlist is synced).

use std::time::Instant;

use atrium_shell::router::{MediaTab, OverlayMode, SettingsCategory, ShellRoute};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_media_hub(
        &mut self,
        tab: MediaTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let hwaccel = self.hwaccel_label.as_deref().unwrap_or("VA-API / QSV Auto");
        let channel_count = self.epg_programs.len();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some("backdrops/hero-cinema.webp"),
                18.0,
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
                            .child(theme::icon_svg("tv", s.px(22.0), true)),
                    )
                    .child(
                        components::glass_surface(GlassVariant::Pill, s, opaque)
                            .p(s.px(4.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(4.0))
                            .children(MediaTab::ALL.into_iter().map(|t| {
                                let active = t == tab;
                                div()
                                    .px(s.px(18.0))
                                    .py(s.px(8.0))
                                    .rounded(s.r_pill())
                                    .when(active, |d| d.bg(theme::surface_elevated(opaque)))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |v, _, _, cx| {
                                            v.router
                                                .navigate(ShellRoute::MediaHub(t), Instant::now());
                                            cx.notify();
                                        }),
                                    )
                                    .text_size(s.px(14.0))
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
                                    .child(t.label())
                            })),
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
                                                ShellRoute::Settings(SettingsCategory::MediaHub),
                                                Instant::now(),
                                            );
                                            v.focus.reset_to("settings:cat:4");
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
                    .py(s.px(24.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(20.0))
                    // Upper Stage: Featured Preview + Compact MEDIA STATUS
                    .child(
                        div()
                            .w_full()
                            .h(s.px(250.0))
                            .flex()
                            .flex_row()
                            .gap(s.gutter_lg())
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .h_full()
                                    .rounded(s.r_panel())
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(theme::border_card())
                                    .child(components::cover_image(
                                        "backdrops/hero-skyline.webp",
                                        s.r_panel(),
                                    ))
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .bg(linear_gradient(
                                                180.0,
                                                linear_color_stop(theme::transparent(), 0.2),
                                                linear_color_stop(theme::scrim_bottom(), 1.0),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom_0()
                                            .p(s.px(24.0))
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(8.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(s.px(10.0))
                                                    .child(components::badge_pill("LIVE", true, s))
                                                    .child(
                                                        s.caption_meta(div())
                                                            .child("Public Free-TV Stream"),
                                                    ),
                                            )
                                            .child(
                                                s.title_page(div()).child(if tab == MediaTab::LiveTv {
                                                    "Atrium Live TV & Public Channels"
                                                } else {
                                                    "Jellyfin & Moonfin Media Hub"
                                                }),
                                            )
                                            .child(s.caption_meta(div()).child(
                                                "Hardware-decoded playback  •  Remote and controller ready",
                                            )),
                                    ),
                            )
                            // Compact MEDIA STATUS card
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(s.px(320.0))
                                    .h_full()
                                    .p(s.px(22.0))
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(s.micro_label(div()).child("MEDIA STATUS"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(12.0))
                                            .child(status_kv(
                                                "Client",
                                                "Jellyfin / Moonfin",
                                                s,
                                            ))
                                            .child(status_kv("Decode", hwaccel, s))
                                            .child(status_kv(
                                                "Channels",
                                                &if channel_count == 0 {
                                                    "None synced".to_string()
                                                } else {
                                                    format!("{channel_count} synced")
                                                },
                                                s,
                                            )),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Open Media Settings",
                                            None,
                                            false,
                                            s,
                                            opaque,
                                        )
                                        .w_full()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.router.navigate(
                                                    ShellRoute::Settings(
                                                        SettingsCategory::MediaHub,
                                                    ),
                                                    Instant::now(),
                                                );
                                                v.focus.reset_to("settings:cat:4");
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // Lower Stage: Monochrome EPG timeline grid (or calm empty state)
                    .child(if self.epg_programs.is_empty() {
                        components::empty_state_card(
                            "tv",
                            "No Live TV Guide Synced Yet",
                            "Connect a Jellyfin server or enable Free-TV playlist sync in Media Settings to populate the guide.",
                            s,
                            opaque,
                        )
                        .into_any_element()
                    } else {
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .w_full()
                            .flex_1()
                            .p(s.px(20.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(10.0))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .border_b_1()
                                    .border_color(theme::border_chrome())
                                    .pb(s.px(8.0))
                                    .child(
                                        div()
                                            .w(s.px(180.0))
                                            .child(s.micro_label(div()).child("CHANNEL")),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .font_features(theme::tabular_nums())
                                            .child(s.micro_label(div()).child("NOW"))
                                            .child(s.micro_label(div()).child("+30m"))
                                            .child(s.micro_label(div()).child("+60m"))
                                            .child(s.micro_label(div()).child("+90m")),
                                    ),
                            )
                            .children(self.epg_programs.iter().enumerate().map(|(i, prog)| {
                                let focused = i == 0;
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(12.0))
                                    .child(
                                        div()
                                            .w(s.px(168.0))
                                            .flex_none()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(s.px(14.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::text_primary())
                                                    .child(prog.channel.clone()),
                                            )
                                            .child(
                                                s.caption_meta(div()).child(prog.category.clone()),
                                            ),
                                    )
                                    .child(
                                        components::apply_focus_border(
                                            components::glass_surface(
                                                GlassVariant::Inset,
                                                s,
                                                opaque,
                                            )
                                            .flex_1()
                                            .px(s.px(16.0))
                                            .py(s.px(10.0))
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(s.px(14.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child(prog.title.clone()),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .child(format!(
                                                        "{} – {}",
                                                        prog.start_label, prog.end_label
                                                    )),
                                            ),
                                            focused,
                                        ),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ("LB/RB", "Tabs"),
                    ("A", "Watch Live"),
                    ("X", "Record DVR"),
                    ("B", "Back"),
                ],
                s,
                opaque,
            ))
    }
}

fn status_kv(k: &str, v: &str, s: Scale) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .child(s.caption_meta(div()).child(k.to_string()))
        .child(
            div()
                .text_size(s.px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(v.to_string()),
        )
}
