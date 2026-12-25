//! Unified "Fake App" Store (`Games` / `Apps` via Flathub API v2 / `Atrium Essentials`).

use std::time::Instant;

use atrium_shell::audio_haptics::UiCue;
use atrium_shell::router::{ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgb, rgba,
};

use super::catalog::{ESSENTIALS, STORE_GAMES};
use super::theme::{
    self, ACCENT_CYAN, BG_VOID, STATUS_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WhenExt,
};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_store(&self, tab: StoreTab, cx: &mut Context<Self>) -> impl IntoElement {
        let sub_tab = |label: &'static str, target: StoreTab, icon: &'static str| {
            let active = tab == target;
            div()
                .px(px(18.0))
                .py(px(10.0))
                .rounded(px(999.0))
                .bg(if active {
                    rgb(TEXT_PRIMARY)
                } else {
                    theme::white_alpha(0x14)
                })
                .border_1()
                .border_color(if active {
                    rgb(TEXT_PRIMARY)
                } else {
                    theme::white_alpha(0x1c)
                })
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.router
                            .navigate(ShellRoute::Store(target), Instant::now());
                        this.last_cue = Some(UiCue::FocusTick);
                        cx.notify();
                    }),
                )
                .child(theme::icon_svg(
                    icon,
                    15.0,
                    if active { BG_VOID } else { TEXT_PRIMARY },
                ))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if active { BG_VOID } else { TEXT_PRIMARY }))
                        .child(label),
                )
        };
        let tab_games = sub_tab("Games", StoreTab::Games, "gamepad");
        let tab_apps = sub_tab("Apps (Flathub)", StoreTab::Apps, "apps");
        let tab_essentials = sub_tab("Essentials", StoreTab::Essentials, "sparkle");

        let content = match tab {
            StoreTab::Games => self.render_store_games(cx).into_any_element(),
            StoreTab::Apps => self.render_store_apps(cx).into_any_element(),
            StoreTab::Essentials => self.render_store_essentials(cx).into_any_element(),
        };

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG_VOID))
            .child(theme::cover_img("backdrops/hero-waves.webp"))
            .child(theme::page_scrim())
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(self.render_top_bar(cx))
                    .child(
                        div()
                            .flex_1()
                            .px(px(56.0))
                            .pt(px(12.0))
                            .pb(px(30.0))
                            .flex()
                            .flex_col()
                            .gap(px(22.0))
                            // Store header & sub-tabs
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .text_size(px(34.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child("Atrium Store"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(14.0))
                                                    .text_color(rgb(TEXT_SECONDARY))
                                                    .child(match tab {
                                                        StoreTab::Games => {
                                                            "Steam · Epic WebKitGTK Checkout · Hydra Neo Library"
                                                        }
                                                        StoreTab::Apps => {
                                                            "TV & controller-ready apps sourced live from Flathub API v2"
                                                        }
                                                        StoreTab::Essentials => {
                                                            "Signed Atrium TVOS optional packages from GitHub Releases"
                                                        }
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(10.0))
                                            .child(tab_games)
                                            .child(tab_apps)
                                            .child(tab_essentials),
                                    ),
                            )
                            .child(content),
                    ),
            )
    }

    fn render_store_games(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for (row_idx, chunk) in STORE_GAMES.chunks(4).enumerate() {
            rows.push(div().w_full().flex().flex_row().gap(px(16.0)).children(
                chunk.iter().enumerate().map(|(col_idx, game)| {
                    let idx = row_idx * 4 + col_idx;
                    let focused = self.store_focus == idx;
                    let title = game.title;
                    let action = game.action;
                    div()
                        .flex_1()
                        .rounded(px(16.0))
                        .overflow_hidden()
                        .bg(theme::glass_fill(0xc4))
                        .when(focused, |d| d.border_2().border_color(rgb(TEXT_PRIMARY)))
                        .when(!focused, |d| {
                            d.border_1().border_color(theme::white_alpha(0x16))
                        })
                        .flex()
                        .flex_col()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.store_focus = idx;
                                this.last_cue = Some(UiCue::ConfirmChime);
                                this.set_toast(format!("{action} queued for {title}"));
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(148.0))
                                .child(theme::cover_img(game.thumb))
                                .child(
                                    div().absolute().top(px(10.0)).left(px(10.0)).child(
                                        theme::meta_badge(game.source, game.source == "STEAM"),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .p(px(14.0))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child(game.title),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(rgb(TEXT_MUTED))
                                                .child(format!(
                                                    "{} · {}",
                                                    game.publisher, game.badge
                                                )),
                                        )
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(4.0))
                                                .rounded(px(999.0))
                                                .bg(if focused {
                                                    rgb(TEXT_PRIMARY)
                                                } else {
                                                    theme::white_alpha(0x1a)
                                                })
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(if focused {
                                                    BG_VOID
                                                } else {
                                                    TEXT_PRIMARY
                                                }))
                                                .child(game.action),
                                        ),
                                ),
                        )
                }),
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                // Featured wide spotlight banner
                div()
                    .relative()
                    .w_full()
                    .h(px(196.0))
                    .rounded(px(20.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme::white_alpha(0x1f))
                    .child(theme::cover_img("backdrops/hero-racing.webp"))
                    .child(div().absolute().inset_0().bg(gpui::linear_gradient(
                        90.0,
                        gpui::linear_color_stop(theme::black_alpha(0xe6), 0.0),
                        gpui::linear_color_stop(theme::black_alpha(0x28), 0.72),
                    )))
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .p(px(28.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(theme::meta_badge("SPOTLIGHT", true))
                                    .child(theme::meta_badge("4K 60 · HDR10", false)),
                            )
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Apex GT: Midnight — Season II"),
                            )
                            .child(
                                div()
                                    .max_w(px(560.0))
                                    .text_size(px(14.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Native Epic checkout inside a sandboxed WebKitGTK modal with PayPal, 3DS, and QR escape hatch."),
                            ),
                    ),
            )
            .children(rows)
    }

    fn render_store_apps(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for chunk in self.tv_shelf.chunks(3) {
            let pad = 3usize.saturating_sub(chunk.len());
            rows.push(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(16.0))
                    .children(chunk.iter().map(|app| {
                        let name = app.name.clone();
                        let toast_name = name.clone();
                        let app_id = app.app_id.clone();
                        let summary = app.summary.clone();
                        let verified = app.verified;
                        div()
                            .flex_1()
                            .p(px(20.0))
                            .rounded(px(16.0))
                            .bg(theme::glass_fill(0xc4))
                            .border_1()
                            .border_color(theme::white_alpha(0x16))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .gap(px(14.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.last_cue = Some(UiCue::ConfirmChime);
                                    this.set_toast(format!(
                                        "Ready to install Flatpak: {toast_name}"
                                    ));
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .size(px(40.0))
                                                            .rounded(px(10.0))
                                                            .bg(rgba(0x38bdf822))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(theme::icon_svg(
                                                                "apps",
                                                                20.0,
                                                                ACCENT_CYAN,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .child(
                                                                div()
                                                                    .text_size(px(17.0))
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(rgb(TEXT_PRIMARY))
                                                                    .child(name.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(TEXT_MUTED))
                                                                    .child(app_id),
                                                            ),
                                                    ),
                                            )
                                            .when(verified, |d| {
                                                d.child(theme::icon_svg(
                                                    "check-circle",
                                                    18.0,
                                                    STATUS_OK,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .line_height(px(19.0))
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(summary),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(6.0))
                                            .child(theme::meta_badge("TV Ready", false))
                                            .when(verified, |d| {
                                                d.child(theme::meta_badge("Verified", true))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .px(px(14.0))
                                            .py(px(6.0))
                                            .rounded(px(999.0))
                                            .bg(theme::white_alpha(0x1a))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(theme::icon_svg("download", 12.0, TEXT_PRIMARY))
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child("Install"),
                                            ),
                                    ),
                            )
                    }))
                    .children((0..pad).map(|_| div().flex_1())),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(div().size(px(8.0)).rounded(px(999.0)).bg(rgb(if self.flathub_live {
                        STATUS_OK
                    } else {
                        ACCENT_CYAN
                    })))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(if self.flathub_live {
                                "Connected to Flathub API v2 — showing verified controller-friendly apps"
                            } else {
                                "Showing curated TV & controller-ready Flathub catalog"
                            }),
                    ),
            )
            .children(rows)
    }

    fn render_store_essentials(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for chunk in ESSENTIALS.chunks(2) {
            rows.push(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(18.0))
                    .children(chunk.iter().map(|item| {
                        let enabled = match item.id {
                            "desktop_mode" => self.wizard.flags.desktop_mode,
                            "windows_mode" => self.wizard.flags.windows_mode,
                            "holyarrs" => self.wizard.flags.holyarrs,
                            _ => true,
                        };
                        let id = item.id;
                        let title = item.title;
                        div()
                            .relative()
                            .flex_1()
                            .h(px(210.0))
                            .rounded(px(20.0))
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme::white_alpha(0x18))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if id != "atrium_bridge" {
                                        this.toggle_feature_flag(id, cx);
                                    } else {
                                        this.set_toast(
                                            "Atrium Bridge auto-prompts when an ESP32 is connected",
                                        );
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(theme::cover_img(item.thumb))
                            .child(div().absolute().inset_0().bg(gpui::linear_gradient(
                                90.0,
                                gpui::linear_color_stop(theme::black_alpha(0xee), 0.0),
                                gpui::linear_color_stop(theme::black_alpha(0xa8), 1.0),
                            )))
                            .child(
                                div()
                                    .relative()
                                    .size_full()
                                    .p(px(24.0))
                                    .flex()
                                    .flex_col()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(12.0))
                                                    .child(
                                                        div()
                                                            .size(px(42.0))
                                                            .rounded(px(12.0))
                                                            .bg(theme::white_alpha(0x18))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(theme::icon_svg(
                                                                item.icon,
                                                                20.0,
                                                                TEXT_PRIMARY,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0))
                                                            .child(
                                                                div()
                                                                    .text_size(px(20.0))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(TEXT_PRIMARY))
                                                                    .child(title),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(12.0))
                                                                    .text_color(rgb(ACCENT_CYAN))
                                                                    .child(item.tag),
                                                            ),
                                                    ),
                                            )
                                            .child(theme::toggle_switch(enabled)),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(520.0))
                                            .text_size(px(14.0))
                                            .line_height(px(21.0))
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(item.description),
                                    ),
                            )
                    })),
            );
        }

        div().flex().flex_col().gap(px(18.0)).children(rows)
    }
}
