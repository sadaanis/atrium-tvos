//! Screen 17 — Downloads & Shared Console Storage Manager (matched to Reference `34578914`).
//!
//! Fixes:
//! - Eliminated the giant empty black void between empty queue state and `SHARED CONSOLE STORAGE`
//!   by wrapping both inside a balanced centered vertical stack (`max_w(1100)` + `24px` gap).
//! - Renders real active download cover artwork via `async_cover_image` (no fake `dl.thumb` strings).

use std::time::Instant;

use atrium_shell::artwork;
use atrium_shell::router::{OverlayMode, SettingsCategory, ShellRoute, StoreTab};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::catalog::DownloadItem;
use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

fn render_download_thumb(
    dl: &DownloadItem,
    radius: gpui::Pixels,
    icon_px: f32,
    s: Scale,
) -> gpui::AnyElement {
    if dl.is_runtime {
        return div()
            .size_full()
            .rounded(radius)
            .bg(theme::surface_inset())
            .border_1()
            .border_color(theme::border_sheen())
            .flex()
            .items_center()
            .justify_center()
            .child(theme::icon_svg("cpu", s.px(icon_px), true))
            .into_any_element();
    }
    if dl.source == atrium_shell::library_scanner::SourceKind::Flathub {
        return components::app_icon_tile(
            dl.cover_key.as_deref(),
            dl.source.icon_name(),
            radius,
            s,
        )
        .into_any_element();
    }
    if dl
        .cover_key
        .as_deref()
        .and_then(artwork::get_cached)
        .is_some()
    {
        return components::async_cover_image(
            dl.cover_key.as_deref(),
            dl.source.icon_name(),
            radius,
            s,
        )
        .into_any_element();
    }
    div()
        .size_full()
        .rounded(radius)
        .bg(theme::surface_inset())
        .border_1()
        .border_color(theme::border_sheen())
        .flex()
        .items_center()
        .justify_center()
        .child(theme::icon_svg(dl.source.icon_name(), s.px(icon_px), true))
        .into_any_element()
}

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
        let used_gb = self
            .telemetry
            .storage_total_gb
            .saturating_sub(self.telemetry.storage_free_gb);

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            // Lets root WallpaperLayer refract cleanly behind Liquid Glass.
            // Header: ▲ <- download DOWNLOADS & STORAGE
            .child(
                div()
                    .relative()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .pb(s.px(16.0))
                    .border_b_1()
                    .border_color(theme::border_chrome())
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(16.0))
                            .child(theme::atrium_triangle(s.px(24.0)))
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
                                            v.focus.reset_to("settings:cat:8");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("settings", s.px(22.0), false)),
                            ),
                    ),
            )
            // Balanced centered stack (zero giant black void!)
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(28.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(s.px(1100.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(22.0))
                            // Active download hero card (or compact empty state with Store shortcut)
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
                                            .w(s.px(200.0))
                                            .h(s.px(112.0))
                                            .flex_none()
                                            .rounded(s.r_card())
                                            .overflow_hidden()
                                            .child(render_download_thumb(&dl, s.r_card(), 36.0, s)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(10.0))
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
                                            .child(components::monochrome_progress_bar(
                                                dl.progress,
                                                6.0,
                                                s,
                                            ))
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .child(format!(
                                                        "{:.0}%  •  {}  •  {}",
                                                        dl.progress * 100.0,
                                                        dl.status_label,
                                                        dl.speed_eta
                                                    )),
                                            ),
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
                                                    self.focus.is_focused("downloads:cancel"),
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
                                    )
                                    .into_any_element()
                            } else {
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w_full()
                                    .p(s.px(28.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(s.px(20.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(18.0))
                                            .child(theme::icon_svg("download", s.px(32.0), false))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(4.0))
                                                    .child(
                                                        s.title_card(div())
                                                            .child("No Active Downloads"),
                                                    )
                                                    .child(s.body(div()).child(
                                                        "Install games or apps from the Store to track live download progress here.",
                                                    )),
                                            ),
                                    )
                                    .child(
                                        components::primary_pill_button(
                                            "Open Store",
                                            Some("store"),
                                            self.focus.is_focused("downloads:pause")
                                                || self.focus.is_focused("downloads:open_store"),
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
                                    )
                                    .into_any_element()
                            })
                            // Queued items (only rendered when non-empty so zero blank void)
                            .when(!queued.is_empty(), |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(s.px(10.0))
                                        .children(queued.into_iter().map(|q| {
                                            components::glass_surface(GlassVariant::Card, s, opaque)
                                                .w_full()
                                                .px(s.px(20.0))
                                                .py(s.px(14.0))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(s.px(16.0))
                                                        .child(
                                                            div()
                                                                .w(s.px(88.0))
                                                                .h(s.px(50.0))
                                                                .rounded(s.r_tag())
                                                                .overflow_hidden()
                                                                .child(render_download_thumb(
                                                                    &q,
                                                                    s.r_tag(),
                                                                    24.0,
                                                                    s,
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(s.px(2.0))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_row()
                                                                        .items_center()
                                                                        .gap(s.px(10.0))
                                                                        .child(
                                                                            div()
                                                                                .text_size(s.px(
                                                                                    16.0,
                                                                                ))
                                                                                .font_weight(
                                                                                    FontWeight::SEMIBOLD,
                                                                                )
                                                                                .text_color(
                                                                                    theme::text_primary(),
                                                                                )
                                                                                .child(q.title),
                                                                        )
                                                                        .child(
                                                                            components::badge_pill(
                                                                                q.source.label(),
                                                                                false,
                                                                                s,
                                                                            ),
                                                                        ),
                                                                )
                                                                .child(
                                                                    s.caption_meta(div())
                                                                        .font_features(
                                                                            theme::tabular_nums(),
                                                                        )
                                                                        .child(q.size_label),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    s.caption_meta(div()).child(q.status_label),
                                                )
                                        })),
                                )
                            })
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
                                            .child(
                                                s.micro_label(div())
                                                    .child("SHARED CONSOLE STORAGE"),
                                            )
                                            .child(
                                                s.caption_meta(div())
                                                    .font_features(theme::tabular_nums())
                                                    .text_color(theme::text_primary())
                                                    .child(format!(
                                                        "{used_gb} GB Used of {} GB",
                                                        self.telemetry.storage_total_gb
                                                    )),
                                            ),
                                    )
                                    .child(components::storage_bar_3seg(
                                        self.telemetry.storage_games_gb,
                                        self.telemetry.storage_media_gb,
                                        self.telemetry.storage_free_gb,
                                        10.0,
                                        s,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(22.0))
                                            .child(legend_dot(
                                                "Games",
                                                self.telemetry.storage_games_gb,
                                                theme::bar_segment_light(),
                                                s,
                                            ))
                                            .child(legend_dot(
                                                "Media & Cache",
                                                self.telemetry.storage_media_gb,
                                                theme::bar_segment_mid(),
                                                s,
                                            ))
                                            .child(legend_dot(
                                                "Free Space",
                                                self.telemetry.storage_free_gb,
                                                theme::bar_segment_dark(),
                                                s,
                                            )),
                                    )
                                    .child(s.caption_meta(div()).child(
                                        "Game binaries are shared across profiles while saves and logins stay private per user.",
                                    )),
                            ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Manage"),
                    ActionPrompt::new(UiAction::Options, "Pause All"),
                    ActionPrompt::new(UiAction::Back, "Back"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }
}

fn legend_dot(label: &str, gb: u64, color: gpui::Rgba, s: Scale) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(s.px(8.0))
        .child(div().size(s.px(8.0)).rounded(s.r_pill()).bg(color))
        .child(
            s.caption_meta(div())
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(format!("{label} {gb} GB")),
        )
}
