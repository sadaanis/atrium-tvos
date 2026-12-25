//! Screen 16 — Atrium Bridge (ESP32) Plug-and-Flash Modal.
//!
//! Renders over a heavily dimmed active screen when an ESP32 is detected over USB or opened via
//! Settings -> Audio & TV Control. Swaps the 3 firmware cards in-place for an inline monochrome
//! progress bar while flashing so modal dimensions never jump.

use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_bridge_modal(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let board_pill = self
            .telemetry
            .esp32_device
            .as_ref()
            .map(|d| format!("{}  •  {}", d.board_label, d.port_hint))
            .unwrap_or_else(|| "No ESP32 Connected".to_string());
        let has_device = self.telemetry.esp32_device.is_some();

        let firmware_cards = [
            (
                "HDMI-CEC + Wi-Fi WoL",
                "Control TV power, inputs, and wake your console over wireless.",
                "tv",
            ),
            (
                "IR Receiver & Blaster",
                "Use standard living-room remotes and control legacy AV gear.",
                "monitor",
            ),
            (
                "Community Modules",
                "Load custom sensor and ambient bias lighting presets.",
                "bridge",
            ),
        ];

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .items_center()
            .justify_center()
            .child(
                components::glass_surface(GlassVariant::Panel, s, opaque)
                    .w_full()
                    .max_w(s.px(880.0))
                    .mx(s.margin_x())
                    .min_h(s.px(420.0))
                    .p(s.px(32.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(s.px(24.0))
                    // Header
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
                                    .gap(s.px(14.0))
                                    .child(theme::icon_svg("bridge", s.px(28.0), true))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(s.px(2.0))
                                            .child(
                                                s.title_page(div()).child("Atrium Bridge Detected"),
                                            )
                                            .child(s.caption_meta(div()).child(
                                                "Select a firmware profile to flash over USB.",
                                            )),
                                    ),
                            )
                            .child(components::badge_pill(&board_pill, true, s)),
                    )
                    // Center: 3 selectable cards OR inline flashing progress bar (zero height jump)
                    .child(if self.bridge_flashing {
                        div()
                            .h(s.px(164.0))
                            .w_full()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(s.px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(s.px(16.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child("Flashing firmware via espflash…"),
                                    )
                                    .child(
                                        div()
                                            .text_size(s.px(16.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_features(theme::tabular_nums())
                                            .text_color(theme::text_primary())
                                            .child(format!(
                                                "{}%",
                                                (self.bridge_progress * 100.0).round() as u32
                                            )),
                                    ),
                            )
                            .child(components::monochrome_progress_bar(
                                self.bridge_progress,
                                8.0,
                                s,
                            ))
                            .child(s.caption_meta(div()).child(
                                "Keep the USB-C cable connected until verification finishes.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .w_full()
                            .min_w_0()
                            .h(s.px(164.0))
                            .flex()
                            .flex_row()
                            .gap(s.gutter_sm())
                            .children(firmware_cards.into_iter().enumerate().map(
                                |(idx, (title, desc, icon))| {
                                    let selected = self.bridge_fw_idx == idx;
                                    components::apply_focus_border(
                                        components::glass_surface(GlassVariant::Card, s, opaque)
                                            .flex_1()
                                            .min_w_0()
                                            .h_full()
                                            .p(s.px(20.0))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(move |v, _, _, cx| {
                                                    v.bridge_fw_idx = idx;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(theme::icon_svg(icon, s.px(24.0), selected))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(s.px(4.0))
                                                    .child(s.title_card(div()).child(title))
                                                    .child(s.caption_meta(div()).child(desc)),
                                            ),
                                        selected,
                                    )
                                },
                            ))
                            .into_any_element()
                    })
                    // Footer actions
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .items_center()
                            .gap(s.px(14.0))
                            .child(
                                components::glass_pill_button(
                                    "Dismiss",
                                    None,
                                    self.focus.is_focused("bridge:dismiss"),
                                    s,
                                    opaque,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(|v, _, _, cx| {
                                        v.bridge_flashing = false;
                                        v.close_overlay(cx);
                                    }),
                                ),
                            )
                            .child(
                                components::primary_pill_button(
                                    if self.bridge_flashing {
                                        "Flashing…"
                                    } else {
                                        "Flash Firmware"
                                    },
                                    None,
                                    self.focus.is_focused("bridge:flash"),
                                    !has_device || self.bridge_flashing,
                                    s,
                                )
                                .cursor_pointer()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |v, _, _, cx| {
                                        if has_device && !v.bridge_flashing {
                                            v.bridge_flashing = true;
                                            v.bridge_progress = 0.62;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            ),
                    ),
            )
    }
}
