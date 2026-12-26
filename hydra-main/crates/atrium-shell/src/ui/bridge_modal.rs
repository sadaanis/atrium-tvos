//! Screen 16 — Atrium Bridge (ESP32) Plug-and-Flash Modal (matched to Reference `30112753`).
//!
//! Renders top-left `▲ ATRIUM BRIDGE` header above the dimmed backdrop, centered modal with
//! `cpu` icon, live board/USB pill, 3 equal selectable firmware cards (`tv`, `remote`, `cube`),
//! smooth in-place flashing progress bar swap, and slim bottom bar.

use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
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
                "Power on your TV, switch HDMI inputs, and wake from sleep",
                "tv",
            ),
            (
                "IR Receiver & Blaster",
                "Control your console with any TV remote via built-in learning",
                "remote",
            ),
            (
                "Community Modules",
                "Browse verified hardware bridges from the Atrium manifest",
                "cube",
            ),
        ];

        div()
            .absolute()
            .inset_0()
            .bg(theme::scrim_deep())
            .flex()
            .flex_col()
            .justify_between()
            // Top bar: ▲ ATRIUM BRIDGE
            .child(
                div()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(s.px(12.0))
                    .child(theme::atrium_triangle(s.px(24.0)))
                    .child(
                        div()
                            .text_size(s.px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .letter_spacing(s.px(1.2))
                            .text_color(theme::text_primary())
                            .child("ATRIUM BRIDGE"),
                    ),
            )
            // Centered Smoked-Glass Modal
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .w_full()
                            .max_w(s.px(960.0))
                            .min_h(s.px(420.0))
                            .p(s.px(36.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .gap(s.px(26.0))
                            // Modal Header
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .justify_between()
                                    .gap(s.px(16.0))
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
                                                    .child(theme::icon_svg("cpu", s.px(30.0), true))
                                                    .child(
                                                        s.display_hero(div())
                                                            .child("Atrium Bridge Detected"),
                                                    ),
                                            )
                                            .child(s.body(div()).child(
                                                "Select a firmware module to flash directly to this device.",
                                            )),
                                    )
                                    .child(components::badge_pill(&board_pill, true, s)),
                            )
                            // Center: 3 selectable cards OR inline flashing progress bar
                            .child(if self.bridge_flashing {
                                div()
                                    .h(s.px(176.0))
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
                                                        (self.bridge_progress * 100.0).round()
                                                            as u32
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
                                    .h(s.px(176.0))
                                    .flex()
                                    .flex_row()
                                    .gap(s.gutter_sm())
                                    .children(firmware_cards.into_iter().enumerate().map(
                                        |(idx, (title, desc, icon))| {
                                            let selected = self.bridge_fw_idx == idx;
                                            let fid = format!("bridge:fw:{idx}");
                                            let focused = self.focus.is_focused(&fid);
                                            components::apply_focus_border(
                                                components::apply_selected_surface(
                                                    components::glass_surface(
                                                        GlassVariant::Card,
                                                        s,
                                                        opaque,
                                                    )
                                                    .flex_1()
                                                    .min_w_0()
                                                    .h_full()
                                                    .p(s.px(22.0))
                                                    .flex()
                                                    .flex_col()
                                                    .justify_between()
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        gpui::MouseButton::Left,
                                                        cx.listener(move |v, _, _, cx| {
                                                            v.bridge_fw_idx = idx;
                                                            v.focus.set(format!("bridge:fw:{idx}"));
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child(theme::icon_svg(icon, s.px(28.0), selected))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(s.px(6.0))
                                                            .child(s.title_card(div()).child(title))
                                                            .child(s.caption_meta(div()).child(desc)),
                                                    ),
                                                    selected && !focused,
                                                    opaque,
                                                ),
                                                focused,
                                            )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            // Footer CTAs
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
                    ),
            )
            // Slim Bottom Bar
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Select Module"),
                    ActionPrompt::new(UiAction::Back, "Dismiss"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }
}
