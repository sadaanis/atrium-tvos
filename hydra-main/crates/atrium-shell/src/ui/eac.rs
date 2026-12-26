//! Screen 15 — Guided Anti-Cheat Mode: EAC Linux v2 (matched to Reference `cada249a`).
//!
//! Balanced 2-column layout bound live to `eac_diag` (`atrium-tvd` `eac-status` JSON):
//! - Header: `← ▲ | shield ANTI-CHEAT MODE (EAC v2)` + settings gear.
//! - Left: `HARDWARE READINESS` card with ONE unified inset container holding all 4 rows
//!   separated by hairline dividers, plus compact `ADVISORY` card with `info` icon.
//! - Right: `AUTOMATIC ANTI-CHEAT SWITCHING` card, toggle row, and side-by-side CTAs.

use std::time::Instant;

use atrium_shell::router::{SettingsCategory, ShellRoute};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::input::{ActionPrompt, UiAction};
use super::theme::{self, Scale, WhenExt};
use crate::AtriumShellView;

impl AtriumShellView {
    pub(crate) fn render_eac_mode(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Scale::from_viewport_height(self.viewport_h);
        let opaque = self.opaque_glass;

        let (sb_ok, tpm_ok, iommu_ok, chain_ok, hw_ready, diag_known) = match &self.eac_diag {
            Some(d) => (
                d.secure_boot_enabled,
                d.tpm2_present,
                d.iommu_active,
                d.ready,
                d.tpm2_present && (d.secure_boot_enabled || d.setup_mode_disabled),
                true,
            ),
            None => (false, false, false, false, false, false),
        };

        let status_word = |ok: bool, ok_label: &'static str| -> &'static str {
            if !diag_known {
                "Pending"
            } else if ok {
                ok_label
            } else {
                "Action Needed"
            }
        };

        let rows = [
            ("UEFI Secure Boot", status_word(sb_ok, "Enabled"), sb_ok),
            (
                "TPM 2.0 Measured Boot",
                status_word(tpm_ok, "Active"),
                tpm_ok,
            ),
            (
                "IOMMU Isolation",
                status_word(iommu_ok, "Enabled"),
                iommu_ok,
            ),
            (
                "Signed Kernel Chain",
                status_word(chain_ok, "Ready"),
                chain_ok,
            ),
        ];

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            // Lets root WallpaperLayer refract cleanly behind Liquid Glass.
            // Header: <- ▲ | shield ANTI-CHEAT MODE (EAC v2)
            .child(
                div()
                    .relative()
                    .w_full()
                    .px(s.margin_x())
                    .pt(s.margin_top())
                    .pb(s.px(18.0))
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
                            .child(
                                div()
                                    .p(s.px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.back(Instant::now());
                                            v.focus.reset_to("settings:cat:6");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("arrow-left", s.px(22.0), false)),
                            )
                            .child(theme::atrium_triangle(s.px(24.0)))
                            .child(div().w(s.px(1.0)).h(s.px(22.0)).bg(theme::border_sheen()))
                            .child(theme::icon_svg("shield", s.px(22.0), true))
                            .child(s.title_page(div()).child("ANTI-CHEAT MODE (EAC v2)")),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|v, _, _, cx| {
                                    v.router.navigate(
                                        ShellRoute::Settings(SettingsCategory::AntiCheat),
                                        Instant::now(),
                                    );
                                    v.focus.reset_to("settings:cat:6");
                                    cx.notify();
                                }),
                            )
                            .child(theme::icon_svg("settings", s.px(22.0), false)),
                    ),
            )
            // Balanced 2-Column Body
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .px(s.margin_x())
                    .py(s.px(36.0))
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(s.gutter_lg())
                    // Left column: Hardware Readiness (unified inset box) + Advisory
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(s.gutter_sm())
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w_full()
                                    .p(s.px(26.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(16.0))
                                    .child(s.micro_label(div()).child("HARDWARE READINESS"))
                                    .child(
                                        components::glass_surface(GlassVariant::Inset, s, opaque)
                                            .w_full()
                                            .rounded(s.r_card())
                                            .flex()
                                            .flex_col()
                                            .children(rows.into_iter().enumerate().map(
                                                |(idx, (label, status, ok))| {
                                                    div()
                                                        .w_full()
                                                        .px(s.px(20.0))
                                                        .py(s.px(16.0))
                                                        .when(idx > 0, |d| {
                                                            d.border_t_1()
                                                                .border_color(theme::border_chrome())
                                                        })
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .text_size(s.px(16.0))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme::text_primary())
                                                                .child(label),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(s.px(8.0))
                                                                .child(theme::icon_svg(
                                                                    if diag_known && ok {
                                                                        "check-circle"
                                                                    } else {
                                                                        "alert"
                                                                    },
                                                                    s.px(18.0),
                                                                    ok,
                                                                ))
                                                                .child(
                                                                    s.caption_meta(div())
                                                                        .text_color(if diag_known && ok {
                                                                            theme::text_primary()
                                                                        } else {
                                                                            theme::text_secondary()
                                                                        })
                                                                        .child(status),
                                                                ),
                                                        )
                                                },
                                            )),
                                    ),
                            )
                            .child(
                                components::glass_surface(GlassVariant::Panel, s, opaque)
                                    .w_full()
                                    .p(s.px(22.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(8.0))
                                            .child(theme::icon_svg("info", s.px(16.0), false))
                                            .child(s.micro_label(div()).child("ADVISORY")),
                                    )
                                    .child(s.body(div()).child(
                                        "Dual-boot or encrypted systems: keep your Windows BitLocker or LUKS recovery key ready before enrolling keys.",
                                    )),
                            ),
                    )
                    // Right column: Switching explanation + toggle + dual CTAs
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .flex_1()
                            .min_w_0()
                            .p(s.px(28.0))
                            .flex()
                            .flex_col()
                            .gap(s.px(22.0))
                            .child(
                                s.micro_label(div())
                                    .child("AUTOMATIC ANTI-CHEAT SWITCHING"),
                            )
                            .child(s.body(div()).child(
                                "Atrium TVOS boots into a signed, locked-down EAC Linux v2 kernel only when launching protected games, then automatically returns to standard mode on your next reboot.",
                            ))
                            .child(
                                components::glass_surface(GlassVariant::Inset, s, opaque)
                                    .w_full()
                                    .rounded(s.r_card())
                                    .px(s.px(20.0))
                                    .py(s.px(16.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.toggle_feature_flag("guided_eac_v2", cx);
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_size(s.px(16.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child("Auto-Switch on Protected Games"),
                                    )
                                    .child(components::monochrome_toggle(
                                        self.wizard.flags.guided_eac_v2,
                                        false,
                                        s,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(s.px(14.0))
                                    .child(
                                        components::primary_pill_button(
                                            "Enable EAC Linux v2",
                                            None,
                                            self.focus.is_focused("eac:enable"),
                                            !hw_ready,
                                            s,
                                        )
                                        .flex_1(),
                                    )
                                    .child(
                                        components::glass_pill_button(
                                            "Reboot to BIOS",
                                            None,
                                            self.focus.is_focused("eac:bios"),
                                            s,
                                            opaque,
                                        )
                                        .flex_1()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|v, _, _, cx| {
                                                v.set_toast(
                                                    "Firmware reboot requested from BIOS action",
                                                );
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .when(!hw_ready, |d| {
                                d.child(s.caption_meta(div()).child(
                                    if diag_known {
                                        "Enable TPM 2.0 and Secure Boot in firmware settings to activate EAC Linux v2."
                                    } else {
                                        "Waiting for live security readiness check from atrium-tvd."
                                    },
                                ))
                            }),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[
                    ActionPrompt::new(UiAction::Confirm, "Select"),
                    ActionPrompt::new(UiAction::Back, "Back"),
                ],
                &self.input,
                s,
                opaque,
            ))
    }
}
