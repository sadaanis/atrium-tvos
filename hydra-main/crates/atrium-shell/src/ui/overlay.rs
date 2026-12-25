//! Floating Layer 3 Liquid Glass Control Center sidebar & docked PS5 bottom quick-action pill.

use std::time::Instant;

use atrium_shell::audio_haptics::UiCue;
use atrium_shell::router::{SettingsCategory, ShellRoute, StoreTab};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px, rgb, rgba,
};

use super::settings::{POWER_OPTIONS, UPSCALER_OPTIONS};
use super::theme::{
    self, ACCENT_CYAN, BG_VOID, STATUS_ERR, STATUS_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::AtriumShellView;

impl AtriumShellView {
    /// Renders the floating translucent Layer 3 overlay directly *over* the live underlying route.
    pub(crate) fn render_floating_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let upscaler_name = UPSCALER_OPTIONS
            .get(self.upscaler_idx)
            .copied()
            .unwrap_or("Auto");

        div()
            .absolute()
            .inset_0()
            .bg(theme::black_alpha(0x6e))
            .flex()
            .flex_col()
            .justify_between()
            .p(px(28.0))
            // Right-docked detached Liquid Glass sidebar
            .child(
                div().w_full().flex().flex_row().justify_end().child(
                    div()
                        .w(px(396.0))
                        .p(px(24.0))
                        .rounded(px(26.0))
                        .bg(theme::glass_fill(0xe4))
                        .border_1()
                        .border_color(theme::white_alpha(0x28))
                        .flex()
                        .flex_col()
                        .gap(px(16.0))
                        // Header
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
                                        .child(theme::atrium_logo(24.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_size(px(17.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .child("Quick Control Center"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(TEXT_MUTED))
                                                        .child(
                                                            "Layer 3  ·  Press F12 or Esc to close",
                                                        ),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .size(px(32.0))
                                        .rounded(px(999.0))
                                        .bg(theme::white_alpha(0x16))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.overlay_open = false;
                                                this.last_cue = Some(UiCue::BackThud);
                                                cx.notify();
                                            }),
                                        )
                                        .child(theme::icon_svg("close", 14.0, TEXT_PRIMARY)),
                                ),
                        )
                        // Sliders (Volume & Brightness)
                        .child(self.overlay_meter(
                            "speaker-high",
                            "Volume",
                            self.volume_pct,
                            cx,
                            |t| t.volume_pct = t.volume_pct.saturating_sub(10),
                            |t| t.volume_pct = (t.volume_pct + 10).min(100),
                        ))
                        .child(self.overlay_meter(
                            "sun",
                            "Brightness",
                            self.brightness_pct,
                            cx,
                            |t| t.brightness_pct = t.brightness_pct.saturating_sub(10),
                            |t| t.brightness_pct = (t.brightness_pct + 10).min(100),
                        ))
                        // Performance quick-grid
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_MUTED))
                                        .child("POWER PROFILE"),
                                )
                                .child(div().flex().flex_row().gap(px(8.0)).children(
                                    POWER_OPTIONS.iter().map(|(key, label)| {
                                        let active = self.power_profile == *key;
                                        let key_str = *key;
                                        div()
                                            .flex_1()
                                            .py(px(10.0))
                                            .rounded(px(12.0))
                                            .bg(if active {
                                                rgb(TEXT_PRIMARY)
                                            } else {
                                                theme::white_alpha(0x14)
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(if active {
                                                BG_VOID
                                            } else {
                                                TEXT_PRIMARY
                                            }))
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.set_power_profile(key_str, cx);
                                                }),
                                            )
                                            .child(*label)
                                    }),
                                )),
                        )
                        // Quick status cards
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .p(px(12.0))
                                        .rounded(px(14.0))
                                        .bg(theme::white_alpha(0x10))
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.upscaler_idx = (this.upscaler_idx + 1)
                                                    % UPSCALER_OPTIONS.len();
                                                this.last_cue = Some(UiCue::FocusTick);
                                                cx.notify();
                                            }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(rgb(TEXT_MUTED))
                                                .child("UPSCALER"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(ACCENT_CYAN))
                                                .child(upscaler_name),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .p(px(12.0))
                                        .rounded(px(14.0))
                                        .bg(theme::white_alpha(0x10))
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(rgb(TEXT_MUTED))
                                                .child("PARTY VOICE"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .size(px(7.0))
                                                        .rounded(px(999.0))
                                                        .bg(rgb(STATUS_OK)),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(14.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .child("iroh P2P"),
                                                ),
                                        ),
                                ),
                        )
                        // Footer power actions
                        .child(
                            div()
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(theme::white_alpha(0x16))
                                .flex()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .py(px(10.0))
                                        .rounded(px(12.0))
                                        .bg(theme::white_alpha(0x14))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.set_toast(
                                                    "Sleep requested (Wake-on-Controller armed)",
                                                );
                                                cx.notify();
                                            }),
                                        )
                                        .child(theme::icon_svg("moon", 14.0, TEXT_PRIMARY))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .child("Sleep"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .py(px(10.0))
                                        .rounded(px(12.0))
                                        .bg(rgba(0xf8717126))
                                        .border_1()
                                        .border_color(rgba(0xf8717148))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.set_toast(
                                                    "Power menu safe-guarded in dev session",
                                                );
                                                cx.notify();
                                            }),
                                        )
                                        .child(theme::icon_svg("power", 14.0, STATUS_ERR))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(STATUS_ERR))
                                                .child("Power"),
                                        ),
                                ),
                        ),
                ),
            )
            // Bottom-docked detached PS5 Quick-Action Pill
            .child(
                div().w_full().flex().flex_row().justify_center().child(
                    div()
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(999.0))
                        .bg(theme::glass_fill(0xe4))
                        .border_1()
                        .border_color(theme::white_alpha(0x28))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(pill_btn("home", "Home", cx, |this| {
                            this.overlay_open = false;
                            this.router.navigate(ShellRoute::Home, Instant::now());
                        }))
                        .child(pill_btn("store", "Store", cx, |this| {
                            this.overlay_open = false;
                            this.router
                                .navigate(ShellRoute::Store(StoreTab::Games), Instant::now());
                        }))
                        .child(pill_btn("sliders", "Settings", cx, |this| {
                            this.overlay_open = false;
                            this.router.navigate(
                                ShellRoute::Settings(SettingsCategory::DisplayAndUpscaling),
                                Instant::now(),
                            );
                        }))
                        .child(pill_btn("mic", "Hermes AI", cx, |this| {
                            this.set_toast("Hold-to-Talk Hermes ready (Bonsai 2)");
                        }))
                        .child(pill_btn("camera", "Capture", cx, |this| {
                            this.set_toast("Saved screenshot to ~/Pictures/Atrium");
                        }))
                        .child(pill_btn("users", "Profiles", cx, |this| {
                            this.overlay_open = false;
                            this.router.navigate(ShellRoute::Greeter, Instant::now());
                        })),
                ),
            )
    }

    fn overlay_meter(
        &self,
        icon: &'static str,
        label: &'static str,
        pct: u8,
        cx: &mut Context<Self>,
        on_dec: impl Fn(&mut AtriumShellView) + 'static,
        on_inc: impl Fn(&mut AtriumShellView) + 'static,
    ) -> impl IntoElement {
        let frac = (f32::from(pct) / 100.0).clamp(0.0, 1.0);
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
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
                            .gap(px(8.0))
                            .child(theme::icon_svg(icon, 15.0, TEXT_PRIMARY))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(label),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("{pct}%")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(999.0))
                            .bg(theme::white_alpha(0x16))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    on_dec(this);
                                    this.last_cue = Some(UiCue::FocusTick);
                                    cx.notify();
                                }),
                            )
                            .child("-"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(px(8.0))
                            .rounded(px(999.0))
                            .bg(theme::white_alpha(0x1e))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(px(268.0 * frac))
                                    .rounded(px(999.0))
                                    .bg(rgb(ACCENT_CYAN)),
                            ),
                    )
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(999.0))
                            .bg(theme::white_alpha(0x16))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    on_inc(this);
                                    this.last_cue = Some(UiCue::FocusTick);
                                    cx.notify();
                                }),
                            )
                            .child("+"),
                    ),
            )
    }
}

fn pill_btn(
    icon: &'static str,
    label: &'static str,
    cx: &mut Context<AtriumShellView>,
    action: impl Fn(&mut AtriumShellView) + 'static,
) -> impl IntoElement {
    div()
        .px(px(16.0))
        .py(px(10.0))
        .rounded(px(999.0))
        .bg(theme::white_alpha(0x0c))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                action(this);
                this.last_cue = Some(UiCue::FocusTick);
                cx.notify();
            }),
        )
        .child(theme::icon_svg(icon, 16.0, TEXT_PRIMARY))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT_PRIMARY))
                .child(label),
        )
}
