//! Clean 3×3 modular First-Boot Onboarding Wizard with zero clipping.

use std::time::Instant;

use atrium_shell::audio_haptics::UiCue;
use atrium_shell::router::ShellRoute;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgb,
};

use super::theme::{self, BG_VOID, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_onboarding(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.wizard.cards();
        let mut rows = Vec::new();

        for chunk in cards.chunks(3) {
            rows.push(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(16.0))
                    .children(chunk.iter().map(|card| {
                        let id = card.id.clone();
                        let active = card.enabled;
                        div()
                            .flex_1()
                            .min_h(px(134.0))
                            .p(px(22.0))
                            .rounded(px(18.0))
                            .bg(theme::glass_fill(if active { 0xd4 } else { 0xa0 }))
                            .when(active, |d| {
                                d.border_1().border_color(theme::white_alpha(0x36))
                            })
                            .when(!active, |d| {
                                d.border_1().border_color(theme::white_alpha(0x14))
                            })
                            .flex()
                            .flex_col()
                            .justify_between()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_feature_flag(&id, cx);
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_start()
                                    .gap(px(14.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_size(px(16.0))
                                            .line_height(px(22.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(card.title.clone()),
                                    )
                                    .child(theme::toggle_switch(active)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .line_height(px(19.0))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(card.description.clone()),
                            )
                    })),
            );
        }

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
                    .px(px(64.0))
                    .py(px(44.0))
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
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(12.0))
                                            .child(theme::atrium_logo(30.0))
                                            .child(
                                                div()
                                                    .text_size(px(34.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child("Customize Your Console"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child("Choose the modular features to enable. Every switch can be changed later in Settings."),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(26.0))
                                    .py(px(13.0))
                                    .rounded(px(999.0))
                                    .bg(rgb(TEXT_PRIMARY))
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(BG_VOID))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.wizard.apply_recommended_defaults();
                                            this.last_cue = Some(UiCue::ConfirmChime);
                                            this.set_toast("Recommended defaults applied");
                                            this.router.navigate(ShellRoute::Home, Instant::now());
                                            cx.notify();
                                        }),
                                    )
                                    .child("Use Recommended Defaults"),
                            ),
                    )
                    .child(div().flex().flex_col().gap(px(16.0)).children(rows))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("Step 1 of 1  ·  Persisted via org.atrium.System"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.0))
                                    .child(theme::glyph_hint("Click / A", "Toggle"))
                                    .child(theme::glyph_hint("Enter", "Finish")),
                            ),
                    ),
            )
    }
}
