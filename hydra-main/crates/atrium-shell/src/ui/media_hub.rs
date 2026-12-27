//! Fused **Moonfin × HolyArrs** AIO Media Hub & Live TV EPG.
//!
//! - Lightweight background **HolyArrs** AIO *arr daemon (`127.0.0.1:6262`, `atrium-media.slice`,
//!   `MemoryHigh=128M`, `Nice=10`, auto-starts on boot and auto-throttles during gameplay).
//! - Built-in **Moonfin** 10-foot frontend fused directly with the HolyArrs backend and Legal IPTV.

use std::time::Instant;

use atrium_shell::router::{MediaTab, OverlayMode, SettingsCategory, ShellRoute};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient,
};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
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
        let backend_live = self.holyarrs_status.reachable;
        let backend_label = if backend_live {
            "HolyArrs Online (127.0.0.1:6262)"
        } else if self.holyarrs_status.autostart_enabled {
            "Auto-Start Enabled (127.0.0.1:6262)"
        } else {
            "Ready to Enable (127.0.0.1:6262)"
        };
        let slice_note = if self.holyarrs_status.slice_throttled {
            "Throttled (20% CPU • gameplay active)"
        } else {
            "Idle (100% available • 128M soft cap)"
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(10.0))
                                    .child(theme::atrium_triangle(s.px(22.0)))
                                    .child(
                                        div()
                                            .text_size(s.px(16.0))
                                            .font_weight(FontWeight::BOLD)
                                            .letter_spacing(s.px(1.2))
                                            .text_color(theme::text_primary())
                                            .child("MOONFIN"),
                                    ),
                            )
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
                                    .child(theme::icon_svg("home", s.px(20.0), false)),
                            )
                            .child(theme::icon_svg("moonfin", s.px(20.0), true)),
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
                                            v.focus.reset_to("settings:cat:5");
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
                    .py(s.px(26.0))
                    .flex()
                    .flex_col()
                    .gap(s.px(22.0))
                    // Upper Stage: Featured Moonfin Preview + HolyArrs AIO Backend Card
                    .child(
                        div()
                            .w_full()
                            .h(s.px(290.0))
                            .flex()
                            .flex_row()
                            .gap(s.gutter_lg())
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .rounded(s.r_panel())
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(theme::border_card())
                                    .child(components::cover_image(
                                        "backdrops/hero-cinema.webp",
                                        s.r_panel(),
                                    ))
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .rounded(s.r_panel())
                                            .bg(linear_gradient(
                                                180.0,
                                                linear_color_stop(theme::transparent(), 0.2),
                                                linear_color_stop(theme::scrim_bottom(), 1.0),
                                            )),
                                    )
                                    // Top-left status badge
                                    .child(
                                        components::glass_surface(GlassVariant::Pill, s, opaque)
                                            .absolute()
                                            .left(s.px(20.0))
                                            .top(s.px(20.0))
                                            .px(s.px(12.0))
                                            .py(s.px(5.0))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(7.0))
                                            .child(
                                                div()
                                                    .size(s.px(6.0))
                                                    .rounded(s.r_pill())
                                                    .bg(theme::text_primary()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(s.px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .letter_spacing(s.px(0.9))
                                                    .text_color(theme::text_primary())
                                                    .child(if backend_live {
                                                        "CONNECTED"
                                                    } else {
                                                        "FUSED HUB"
                                                    }),
                                            ),
                                    )
                                    // Bottom row: title + specs left, action right
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom_0()
                                            .p(s.px(24.0))
                                            .flex()
                                            .flex_row()
                                            .items_end()
                                            .justify_between()
                                            .gap(s.px(16.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(4.0))
                                                    .child(s.title_page(div()).child(
                                                        if tab == MediaTab::LiveTv {
                                                            "Moonfin Live TV & EPG"
                                                        } else {
                                                            "Moonfin × HolyArrs"
                                                        },
                                                    ))
                                                    .child(s.caption_meta(div()).child(
                                                        "Open-Source AIO *arr Backend  •  Hardware Decoded  •  Free IPTV",
                                                    )),
                                            )
                                            .child(
                                                components::primary_pill_button(
                                                    if backend_live {
                                                        "Refresh Hub"
                                                    } else {
                                                        "Start Background Service"
                                                    },
                                                    Some(if backend_live { "refresh" } else { "play" }),
                                                    self.focus.is_focused("media:0"),
                                                    false,
                                                    s,
                                                )
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    cx.listener(|v, _, _, cx| {
                                                        v.start_holyarrs_async(cx);
                                                    }),
                                                ),
                                            ),
                                    ),
                            )
                            // Compact HOLYARRS AIO BACKEND status card
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w(s.px(390.0))
                                    .h_full()
                                    .p(s.px(24.0))
                                    .flex_none()
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(16.0))
                                            .child(
                                                s.micro_label(div()).child("HOLYARRS AIO BACKEND"),
                                            )
                                            .child(status_icon_row(
                                                "automation",
                                                "Daemon",
                                                backend_label,
                                                s,
                                            ))
                                            .child(status_icon_row(
                                                "cpu",
                                                "HW Decode",
                                                hwaccel,
                                                s,
                                            ))
                                            .child(status_icon_row(
                                                "gauge",
                                                "Slice",
                                                slice_note,
                                                s,
                                            ))
                                            .child(status_icon_row(
                                                "refresh",
                                                "Guide Sync",
                                                &if channel_count == 0 {
                                                    "Not synced yet".to_string()
                                                } else {
                                                    format!("{channel_count} channels")
                                                },
                                                s,
                                            )),
                                    )
                                    .child(
                                        s.caption_meta(div())
                                            .text_color(theme::text_muted())
                                            .child("Lightweight systemd daemon • auto-starts on boot • throttles in-game."),
                                    ),
                            ),
                    )
                    // Lower Stage: Monochrome EPG table (or calm empty state)
                    .child(if self.epg_programs.is_empty() {
                        components::empty_state_card(
                            "moonfin",
                            "Moonfin × HolyArrs Ready",
                            "Configure your BYO indexers or Free-TV/IPTV playlist inside HolyArrs (127.0.0.1:6262) or Media Settings to populate your library and Live TV guide.",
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
                                    .child(div().w(s.px(180.0)))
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
                                let focused = self.focus.is_focused(&format!("media:{i}"));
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
                    ActionPrompt::new(UiAction::SwitchTabs, "Tabs"),
                    ActionPrompt::new(UiAction::Confirm, "Start / Open"),
                    ActionPrompt::new(UiAction::Options, "Record DVR"),
                    ActionPrompt::new(UiAction::Back, "Back"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }
}

fn status_icon_row(icon: &str, k: &str, v: &str, s: Scale) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(s.px(12.0))
        .child(theme::icon_svg(icon, s.px(18.0), false))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(s.px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(format!("{k} — {v}")),
        )
}
