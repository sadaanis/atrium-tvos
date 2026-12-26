//! Screen 10 — First-Boot Onboarding (Match Reference 10).
//!
//! Symmetrical `3x3` smoked-glass feature cards with monochrome icons, `MonochromeToggle`
//! (`ON`/`OFF`), and consumer-clean copy. Top-right solid white `Use Recommended Defaults` pill.

use std::time::Instant;

use atrium_shell::router::ShellRoute;
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_onboarding(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let cards = self.wizard.cards();

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some("backdrops/hero-waves.webp"),
                20.0,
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
                    .flex_none()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(14.0))
                                    .child(theme::atrium_triangle(s.px(26.0)))
                                    .child(s.display_hero(div()).child("Set Up Your Console")),
                            )
                            .child(s.body(div()).child(
                                "Choose the features you want ready out of the box. You can change these anytime in Settings.",
                            )),
                    )
                    .child(
                        components::primary_pill_button(
                            "Use Recommended Defaults",
                            None,
                            self.focus.is_focused("onboarding:defaults"),
                            false,
                            s,
                        )
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, _, cx| {
                                v.wizard.apply_recommended_defaults();
                                v.set_toast("Recommended defaults applied");
                                cx.notify();
                            }),
                        ),
                    ),
            )
            // Symmetrical 3x3 Grid
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(28.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(s.gutter_sm())
                    .child(Self::render_onboarding_row(
                        &cards,
                        0..3,
                        self.focus.active().as_str(),
                        s,
                        opaque,
                        cx,
                    ))
                    .child(Self::render_onboarding_row(
                        &cards,
                        3..6,
                        self.focus.active().as_str(),
                        s,
                        opaque,
                        cx,
                    ))
                    .child(Self::render_onboarding_row(
                        &cards,
                        6..9,
                        self.focus.active().as_str(),
                        s,
                        opaque,
                        cx,
                    )),
            )
            .child(components::bottom_minimal_bar(
                Some("Step 1 of 2"),
                &[
                    ActionPrompt::new(UiAction::Confirm, "Toggle"),
                    ActionPrompt::new(UiAction::Options, "Recommended Defaults"),
                    ActionPrompt::new(UiAction::Continue, "Continue"),
                ],
                &self.input,
                false,
                s,
                opaque,
            ))
    }

    fn render_onboarding_row(
        cards: &[atrium_shell::onboarding::OnboardingCard],
        range: std::ops::Range<usize>,
        active_focus: &str,
        s: Scale,
        opaque: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .flex_row()
            .gap(s.gutter_sm())
            .children(range.map(|idx| {
                let card = &cards[idx];
                let fid = format!("onboarding:{idx}");
                let focused = active_focus == fid;
                let card_id = card.id.clone();
                components::apply_focus_border(
                    components::glass_surface(GlassVariant::Panel, s, opaque)
                        .flex_1()
                        .h(s.px(142.0))
                        .p(s.px(22.0))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .cursor_pointer()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |v, _, _, cx| {
                                v.toggle_feature_flag(&card_id, cx);
                                if card_id == "atrium_bridge" {
                                    v.router.navigate(ShellRoute::Home, Instant::now());
                                    v.focus.reset_to("home:hero");
                                }
                            }),
                        )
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
                                        .child(theme::icon_svg(&card.icon_name, s.px(22.0), true))
                                        .child(s.title_card(div()).child(card.title.clone())),
                                )
                                .child(components::monochrome_toggle(card.enabled, true, s)),
                        )
                        .child(s.body(div()).child(card.description.clone())),
                    focused,
                )
            }))
    }
}
