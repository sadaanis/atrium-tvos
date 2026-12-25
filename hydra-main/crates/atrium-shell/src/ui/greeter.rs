//! Atmospheric PS5-grade console profile greeter with 4-button Controller PIN pad.

use std::time::Instant;

use atrium_shell::audio_haptics::UiCue;
use atrium_shell::router::ShellRoute;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgb,
};

use super::theme::{
    self, ACCENT_CYAN, ACCENT_VIOLET, BG_VOID, STATUS_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
    WhenExt,
};
use crate::AtriumShellView;

const PROFILES: &[(&str, &str, &str, u32)] = &[
    ("Local Profile", "Offline · /home/local", "L", ACCENT_CYAN),
    ("Hydra Account", "Library & cloud list sync", "H", 0x60a5fa),
    (
        "Atrium ID",
        "Decentralized Nostr + iroh",
        "A",
        ACCENT_VIOLET,
    ),
    ("Hybrid Profile", "Hydra + Atrium ID", "X", STATUS_OK),
];

impl AtriumShellView {
    pub(crate) fn render_greeter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons = ["UP", "DOWN", "A", "B", "X", "Y"];

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG_VOID))
            .child(theme::cover_img("backdrops/hero-castle.webp"))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(theme::black_alpha(0x74))
                    .child(div().absolute().inset_0().bg(gpui::linear_gradient(
                        180.0,
                        gpui::linear_color_stop(theme::black_alpha(0x90), 0.0),
                        gpui::linear_color_stop(theme::black_alpha(0xd4), 1.0),
                    ))),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .px(px(64.0))
                    .py(px(48.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .items_center()
                    // Top brand + clock
                    .child(
                        div()
                            .w_full()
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
                                    .child(theme::atrium_logo(34.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("ATRIUM TVOS"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(self.clock_label.clone()),
                            ),
                    )
                    // Center profile cards + PIN pad
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1100.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(30.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(42.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Welcome Back"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child("Choose your console profile to sign in"),
                                    ),
                            )
                            .child(div().w_full().flex().flex_row().gap(px(18.0)).children(
                                PROFILES.iter().enumerate().map(
                                    |(idx, (name, sub, mono, color))| {
                                        let selected = self.selected_profile_idx == idx;
                                        let profile_name = *name;
                                        div()
                                            .flex_1()
                                            .p(px(26.0))
                                            .rounded(px(22.0))
                                            .bg(theme::glass_fill(if selected {
                                                0xd8
                                            } else {
                                                0x9a
                                            }))
                                            .when(selected, |d| {
                                                d.border_2().border_color(rgb(TEXT_PRIMARY))
                                            })
                                            .when(!selected, |d| {
                                                d.border_1().border_color(theme::white_alpha(0x18))
                                            })
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .gap(px(14.0))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.selected_profile_idx = idx;
                                                    this.active_profile = profile_name.to_string();
                                                    this.last_cue = Some(UiCue::FocusTick);
                                                    cx.notify();
                                                }),
                                            )
                                            .child(
                                                div()
                                                    .size(px(76.0))
                                                    .rounded(px(999.0))
                                                    .bg(rgb(*color))
                                                    .border_2()
                                                    .border_color(theme::white_alpha(0x88))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(30.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(BG_VOID))
                                                    .child(*mono),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(18.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(TEXT_PRIMARY))
                                                            .child(profile_name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .text_color(rgb(TEXT_SECONDARY))
                                                            .child(*sub),
                                                    ),
                                            )
                                    },
                                ),
                            ))
                            // Tactile glass PIN card
                            .child(
                                div()
                                    .p(px(22.0))
                                    .rounded(px(22.0))
                                    .bg(theme::glass_fill(0xc8))
                                    .border_1()
                                    .border_color(theme::white_alpha(0x1a))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(16.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(12.0))
                                            .child(
                                                div()
                                                    .text_size(px(14.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(TEXT_SECONDARY))
                                                    .child("Controller PIN"),
                                            )
                                            .child(div().flex().flex_row().gap(px(10.0)).children(
                                                (0..4).map(|slot| {
                                                    let filled = slot < self.pin_entry.len();
                                                    div()
                                                        .size(px(14.0))
                                                        .rounded(px(999.0))
                                                        .bg(if filled {
                                                            rgb(TEXT_PRIMARY)
                                                        } else {
                                                            theme::white_alpha(0x22)
                                                        })
                                                        .border_1()
                                                        .border_color(theme::white_alpha(0x40))
                                                }),
                                            )),
                                    )
                                    .child(div().flex().flex_row().gap(px(10.0)).children(
                                        buttons.into_iter().map(|tok| {
                                            div()
                                                .px(px(22.0))
                                                .py(px(11.0))
                                                .rounded(px(12.0))
                                                .bg(theme::white_alpha(0x16))
                                                .border_1()
                                                .border_color(theme::white_alpha(0x24))
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        if this.pin_entry.len() < 4 {
                                                            this.pin_entry.push(tok);
                                                            this.last_cue = Some(UiCue::FocusTick);
                                                        }
                                                        if this.pin_entry.len() == 4 {
                                                            this.last_cue =
                                                                Some(UiCue::ConfirmChime);
                                                            this.pin_entry.clear();
                                                            this.router.navigate(
                                                                ShellRoute::Home,
                                                                Instant::now(),
                                                            );
                                                        }
                                                        cx.notify();
                                                    }),
                                                )
                                                .child(tok)
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .px(px(24.0))
                                            .py(px(9.0))
                                            .rounded(px(999.0))
                                            .bg(rgb(TEXT_PRIMARY))
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(BG_VOID))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.last_cue = Some(UiCue::ConfirmChime);
                                                    this.router
                                                        .navigate(ShellRoute::Home, Instant::now());
                                                    cx.notify();
                                                }),
                                            )
                                            .child("Sign In Now"),
                                    ),
                            ),
                    )
                    // Bottom security badge
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(theme::icon_svg("shield-check", 15.0, STATUS_OK))
                            .child(div().text_size(px(13.0)).text_color(rgb(TEXT_MUTED)).child(
                                "Steam & Epic are isolated storefronts — never OS login providers.",
                            )),
                    ),
            )
    }
}
