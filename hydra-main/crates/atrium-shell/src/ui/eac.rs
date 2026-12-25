//! Screen 15 — Guided Anti-Cheat Mode: EAC Linux v2.
//!
//! Balanced 2-column layout bound live to `eac_diag` (`atrium-tvd` `eac-status` JSON):
//! - Left: `HARDWARE READINESS` card with 4 inset rows + compact `ADVISORY` card.
//! - Right: `Automatic Anti-Cheat Switching` card, toggle, and dual CTAs (`Enable EAC Linux v2`
//!   cleanly disabled if TPM 2.0 or Secure Boot is absent, plus frosted `Reboot to BIOS`).

use std::time::Instant;

use atrium_shell::router::{SettingsCategory, ShellRoute};
use gpui::{Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::components::{self, GlassVariant};
use super::theme::{self, Scale};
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

        let status_label = |ok: bool| -> &'static str {
            if !diag_known {
                "Pending"
            } else if ok {
                "Ready"
            } else {
                "Action Needed"
            }
        };

        let rows = [
            ("UEFI Secure Boot", status_label(sb_ok), sb_ok),
            ("TPM 2.0 Measured Boot", status_label(tpm_ok), tpm_ok),
            ("IOMMU Isolation", status_label(iommu_ok), iommu_ok),
            ("Signed Kernel Chain", status_label(chain_ok), chain_ok),
        ];

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .child(theme::ambient_backdrop(
                Some("backdrops/hero-glass.webp"),
                22.0,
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
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(s.px(18.0))
                            .child(
                                div()
                                    .p(s.px(4.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(|v, _, _, cx| {
                                            v.router.back(Instant::now());
                                            v.focus.reset_to("settings:cat:5");
                                            cx.notify();
                                        }),
                                    )
                                    .child(theme::icon_svg("arrow-left", s.px(22.0), false)),
                            )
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
                                    v.focus.reset_to("settings:cat:5");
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
                    .py(s.px(32.0))
                    .flex()
                    .flex_row()
                    .gap(s.gutter_lg())
                    // Left column: Hardware Readiness + Advisory
                    .child(
                        div()
                            .flex_1()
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
                                    .children(rows.into_iter().map(|(label, status, ok)| {
                                        components::glass_surface(GlassVariant::Inset, s, opaque)
                                            .w_full()
                                            .px(s.px(16.0))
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
                                                    .gap(s.px(12.0))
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
                                                        div()
                                                            .text_size(s.px(15.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::text_primary())
                                                            .child(label),
                                                    ),
                                            )
                                            .child(components::badge_pill(status, false, s))
                                    })),
                            )
                            .child(
                                components::glass_surface(GlassVariant::Card, s, opaque)
                                    .w_full()
                                    .p(s.px(22.0))
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(8.0))
                                            .child(theme::icon_svg("alert", s.px(16.0), false))
                                            .child(s.micro_label(div()).child("ADVISORY")),
                                    )
                                    .child(s.body(div()).child(
                                        "Before changing Secure Boot or TPM settings, keep your BitLocker or disk encryption recovery keys available.",
                                    )),
                            ),
                    )
                    // Right column: Switching explanation + toggle + CTAs
                    .child(
                        components::glass_surface(GlassVariant::Panel, s, opaque)
                            .flex_1()
                            .p(s.px(28.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(16.0))
                                    .child(
                                        s.title_page(div())
                                            .child("Automatic Anti-Cheat Switching"),
                                    )
                                    .child(s.body(div()).child(
                                        "Atrium can prepare a one-shot verified boot entry whenever you launch a protected competitive title, then return cleanly to your normal console mode afterward.",
                                    ))
                                    .child(
                                        components::glass_surface(GlassVariant::Inset, s, opaque)
                                            .w_full()
                                            .px(s.px(18.0))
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
                                                    .text_size(s.px(15.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child("Auto-Switch on Protected Games"),
                                            )
                                            .child(components::monochrome_toggle(
                                                self.wizard.flags.guided_eac_v2,
                                                true,
                                                s,
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(s.px(14.0))
                                    .child(if !hw_ready {
                                        s.caption_meta(div()).child(
                                            "Enable TPM 2.0 and Secure Boot in firmware settings to activate EAC Linux v2.",
                                        )
                                    } else {
                                        s.caption_meta(div()).child(
                                            "Hardware checks passed. Ready to enable EAC Linux v2.",
                                        )
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(s.px(14.0))
                                            .child(components::primary_pill_button(
                                                "Enable EAC Linux v2",
                                                None,
                                                self.focus.is_focused("eac:enable"),
                                                !hw_ready,
                                                s,
                                            ))
                                            .child(
                                                components::glass_pill_button(
                                                    "Reboot to BIOS",
                                                    None,
                                                    self.focus.is_focused("eac:bios"),
                                                    s,
                                                    opaque,
                                                )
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
                                    ),
                            ),
                    ),
            )
            .child(components::bottom_telemetry_bar(
                &self.telemetry,
                &[("A", "Confirm"), ("B", "Back")],
                s,
                opaque,
            ))
    }
}
