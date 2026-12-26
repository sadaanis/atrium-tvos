//! Screen 8 — P2P Party Voice Drawer & Hermes Couch AI Bar (Match Reference 8).
//!
//! Renders over a dimmed active screen:
//! - Right detached drawer (~26%): `PARTY VOICE` (`P2P Direct • Encrypted`), clean member/empty
//!   rows (active speaker has a subtle 3-bar white waveform), bottom `Mute Mic` + `Leave` pills.
//! - Bottom-center Hermes Couch AI command pill (`2px` white border, 4-bar monochrome waveform,
//!   NO glowing AI orbs, live transcript, hairline divider, muted single-line summary + Bonsai tier).

use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

/// Peer voice participant (empty by default until a real iroh peer connects).
#[derive(Debug, Clone)]
pub struct PartyMember {
    pub name: String,
    pub status: String,
    pub speaking: bool,
    pub muted: bool,
}

impl AtriumShellView {
    pub(crate) fn render_party_and_ai(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;
        let tier = self
            .couch_ai_tier_label
            .clone()
            .unwrap_or_else(|| "Ternary Bonsai 2 4B (PQ2_0 MTP)".to_string());
        let transcript = if self.ai_transcript.is_empty() {
            "Ask Atrium to switch inputs, adjust frame caps, or launch a game".to_string()
        } else {
            self.ai_transcript.clone()
        };
        let summary = if self.ai_summary.is_empty() {
            format!("Ready  •  Local inference  •  {tier}")
        } else {
            format!("{}  •  {tier}", self.ai_summary)
        };

        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .justify_between()
            .bg(theme::scrim_mid())
            // Main floating area
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(32.0))
                    // Right detached PARTY VOICE drawer (~26%)
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .absolute()
                            .right(s.margin_x())
                            .top(s.px(44.0))
                            .bottom(s.px(152.0))
                            .w(s.px(320.0))
                            .p(s.px(24.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(22.0))
                                    // Drawer Header
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(12.0))
                                            .child(theme::icon_svg("headphones", s.px(26.0), true))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(2.0))
                                                    .child(s.title_card(div()).child("PARTY VOICE"))
                                                    .child(
                                                        s.caption_meta(div())
                                                            .child("P2P Direct  •  Encrypted"),
                                                    ),
                                            ),
                                    )
                                    // Member rows or clean empty state
                                    .child(if self.party_members.is_empty() {
                                        div()
                                            .p(s.px(18.0))
                                            .rounded(s.r_card())
                                            .bg(theme::surface_inset())
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(6.0))
                                            .child(
                                                div()
                                                    .text_size(s.px(15.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child("No Peers Connected"),
                                            )
                                            .child(s.caption_meta(div()).child(
                                                "Direct peer-to-peer rooms use zero relay servers.",
                                            ))
                                            .into_any_element()
                                    } else {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(14.0))
                                            .children(self.party_members.iter().map(|m| {
                                                let initial = m
                                                    .name
                                                    .chars()
                                                    .next()
                                                    .unwrap_or('?')
                                                    .to_string();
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
                                                            .child(
                                                                div()
                                                                    .size(s.px(38.0))
                                                                    .rounded(s.r_pill())
                                                                    .bg(theme::surface_inset())
                                                                    .border_1()
                                                                    .border_color(
                                                                        theme::border_sheen(),
                                                                    )
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_size(s.px(15.0))
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(
                                                                        theme::text_primary(),
                                                                    )
                                                                    .child(initial),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .child(
                                                                        div()
                                                                            .text_size(s.px(15.0))
                                                                            .font_weight(
                                                                                FontWeight::SEMIBOLD,
                                                                            )
                                                                            .text_color(
                                                                                theme::text_primary(),
                                                                            )
                                                                            .child(m.name.clone()),
                                                                    )
                                                                    .child(
                                                                        s.caption_meta(div()).child(
                                                                            m.status.clone(),
                                                                        ),
                                                                    ),
                                                            ),
                                                    )
                                                    .when(m.speaking, |d| {
                                                        d.child(theme::icon_svg(
                                                            "waveform-3",
                                                            s.px(18.0),
                                                            true,
                                                        ))
                                                    })
                                                    .when(m.muted, |d| {
                                                        d.child(theme::icon_svg(
                                                            "mic-off",
                                                            s.px(18.0),
                                                            false,
                                                        ))
                                                    })
                                            }))
                                            .into_any_element()
                                    }),
                            )
                            // Bottom Mute / Leave pills
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(s.px(12.0))
                                    .child(
                                        components::glass_pill_button(
                                            if self.mic_muted {
                                                "Unmute"
                                            } else {
                                                "Mute Mic"
                                            },
                                            None,
                                            self.focus.is_focused("party:mute"),
                                            s,
                                            opaque,
                                        )
                                        .flex_1()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.mic_muted = !v.mic_muted;
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Leave",
                                            None,
                                            self.focus.is_focused("party:leave"),
                                            s,
                                            opaque,
                                        )
                                        .flex_1()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.close_overlay(cx);
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // Bottom-center Hermes Couch AI command pill (ZERO glowing orbs)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(s.px(28.0))
                            .flex()
                            .justify_center()
                            .child(
                                components::apply_focus_border(
                                    components::glass_surface(GlassVariant::Panel, s, opaque)
                                        .w(s.px(660.0))
                                        .px(s.px(24.0))
                                        .py(s.px(16.0))
                                        .flex()
                                        .flex_col()
                                        .gap(s.px(10.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(s.px(14.0))
                                                .child(theme::icon_svg(
                                                    "waveform",
                                                    s.px(22.0),
                                                    true,
                                                ))
                                                .child(
                                                    div()
                                                        .text_size(s.px(18.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme::text_primary())
                                                        .child(transcript),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(s.px(1.0))
                                                .bg(theme::border_chrome()),
                                        )
                                        .child(s.caption_meta(div()).child(summary)),
                                    self.focus.is_focused("ai:input"),
                                ),
                            ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Confirm"),
                    ActionPrompt::new(UiAction::Options, "Voice Input"),
                    ActionPrompt::new(UiAction::Back, "Dismiss"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }
}
