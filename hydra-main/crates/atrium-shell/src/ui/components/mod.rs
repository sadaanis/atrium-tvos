//! Shared Smoked Liquid-Glass UI component primitives (`src/ui/components/`).
//!
//! Built strictly on `theme.rs` tokens with zero hardcoded hex literals or neon effects.

use std::time::Duration;

use atrium_shell::input::{ActionPrompt, ActiveInputDevice, InputState, UiAction};
use atrium_shell::telemetry::SystemTelemetry;
use atrium_shell::{artwork, assets};
use gpui::{
    Animation, AnimationExt, Div, FontWeight, ImageSource, InteractiveElement, IntoElement,
    ObjectFit, ParentElement, Pixels, Styled, StyledImage, div, ease_out_quint, img,
    linear_color_stop, linear_gradient, px, rgb, rgba,
};

use super::theme::{self, Scale, WhenExt};

/// Optical glass container elevation variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassVariant {
    Panel,
    Card,
    Pill,
    Inset,
}

/// Returns a styled Smoked Liquid-Glass container with native GPU backdrop blur (`26px`,
/// or active Hydra CSS theme `backdrop-filter: blur()` clamped to `<= 40px`),
/// inner top-edge specular gradient, `1px` hairline perimeter border, sheen, and opaque fallback.
#[must_use]
pub fn glass_surface(variant: GlassVariant, s: Scale, opaque_fallback: bool) -> Div {
    let css_card_bg = if opaque_fallback {
        None
    } else {
        super::theme_css::card_bg_override()
    };
    let css_chrome_bg = if opaque_fallback {
        None
    } else {
        super::theme_css::chrome_bg_override()
    };
    let css_border = if opaque_fallback {
        None
    } else {
        super::theme_css::border_card_override()
    };
    let css_blur = if opaque_fallback {
        None
    } else {
        super::theme_css::backdrop_blur_override()
    };

    let base = match variant {
        GlassVariant::Panel => div()
            .relative()
            .overflow_hidden()
            .rounded(s.r_panel())
            .bg(css_card_bg.unwrap_or_else(|| theme::surface_panel(opaque_fallback)))
            .border_1()
            .border_color(css_border.unwrap_or_else(theme::border_card))
            .shadow(theme::card_shadow())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(s.px(44.0))
                    .rounded_t(s.r_panel())
                    .bg(theme::specular_top_gradient()),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(s.px(20.0))
                    .right(s.px(20.0))
                    .h(px(1.0))
                    .bg(theme::top_sheen()),
            ),
        GlassVariant::Card => div()
            .relative()
            .overflow_hidden()
            .rounded(s.r_card())
            .bg(css_card_bg.unwrap_or_else(|| theme::surface_card(opaque_fallback)))
            .border_1()
            .border_color(css_border.unwrap_or_else(theme::border_card))
            .shadow(theme::card_shadow())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(s.px(36.0))
                    .rounded_t(s.r_card())
                    .bg(theme::specular_top_gradient()),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(s.px(16.0))
                    .right(s.px(16.0))
                    .h(px(1.0))
                    .bg(theme::top_sheen()),
            ),
        GlassVariant::Pill => div()
            .rounded(s.r_pill())
            .bg(css_chrome_bg.unwrap_or_else(|| theme::surface_chrome(opaque_fallback)))
            .border_1()
            .border_color(css_border.unwrap_or_else(theme::border_chrome)),
        GlassVariant::Inset => div()
            .rounded(s.r_tag())
            .bg(theme::surface_inset())
            .border_1()
            .border_color(theme::border_chrome()),
    };
    if !opaque_fallback && !matches!(variant, GlassVariant::Inset) {
        let blur_px = css_blur.unwrap_or(26.0);
        base.backdrop_blur(theme::clamped_backdrop_blur(blur_px, s))
    } else {
        base
    }
}

/// Applies tactile `130ms` ease-out lift + crisp `2px` white focus border on the active element.
#[must_use]
pub fn apply_focus_motion(el: Div, focused: bool, focus_gen: u64, s: Scale) -> gpui::AnyElement {
    use gpui::IntoElement;
    if focused {
        let lifted = el
            .border_2()
            .border_color(theme::border_focus())
            .shadow(theme::focus_shadow());
        lifted
            .with_animation(
                ("focus-lift", focus_gen),
                Animation::new(Duration::from_millis(130)).with_easing(ease_out_quint()),
                move |d, delta| d.mb(px(s.val(6.0) * delta)),
            )
            .into_any_element()
    } else {
        el.into_any_element()
    }
}

/// Applies the single authoritative `2px` solid `#FFFFFF` focus frame on the one active element.
#[must_use]
pub fn apply_focus_border(el: Div, focused: bool) -> Div {
    if focused {
        el.border_2()
            .border_color(theme::border_focus())
            .shadow(theme::focus_shadow())
    } else {
        el
    }
}

/// Subtle elevated fill for a selected-but-unfocused category/tab/card (NO `2px` white border!).
#[must_use]
pub fn apply_selected_surface(el: Div, selected: bool, opaque: bool) -> Div {
    if selected {
        el.bg(theme::surface_elevated(opaque))
            .border_1()
            .border_color(theme::border_sheen())
    } else {
        el
    }
}

/// Natural pointer hover highlight when `KeyboardMouse` is the active modality.
#[must_use]
pub fn apply_pointer_hover(el: Div, pointer_mode: bool, opaque: bool) -> Div {
    if pointer_mode {
        el.hover(move |st| {
            st.bg(theme::surface_elevated(opaque))
                .border_color(theme::border_sheen())
        })
    } else {
        el
    }
}

/// Solid white primary action pill (`PLAY`, `INSTALL`, `Continue`, `Flash Firmware`).
/// Supports a crisp `2px` outer offset focus ring so focus stays unmistakable on white pills.
#[must_use]
pub fn primary_pill_button(
    label: &str,
    icon_name: Option<&str>,
    focused: bool,
    disabled: bool,
    s: Scale,
) -> Div {
    let pill = div()
        .px(s.px(26.0))
        .py(s.px(11.0))
        .rounded(s.r_pill())
        .bg(theme::surface_cta_primary())
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(s.px(8.0))
        .when(disabled, |d| d.opacity(0.45))
        .when_some_icon(icon_name, s)
        .child(
            div()
                .text_size(s.px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::CTA_TEXT_DARK))
                .child(label.to_string()),
        );

    // Outer offset ring keeps focus crisp on solid-white CTAs.
    div()
        .p(s.px(3.0))
        .rounded(s.r_pill())
        .border_2()
        .border_color(if focused {
            theme::border_focus()
        } else {
            theme::transparent()
        })
        .flex_none()
        .child(pill)
}

trait IconHelper: Sized {
    fn when_some_icon(self, icon: Option<&str>, s: Scale) -> Self;
}

impl IconHelper for Div {
    fn when_some_icon(self, icon: Option<&str>, s: Scale) -> Self {
        match icon {
            Some(name) => self.child(theme::icon_svg_dark(name, s.px(15.0))),
            None => self,
        }
    }
}

/// Secondary translucent smoked-glass pill button.
#[must_use]
pub fn glass_pill_button(
    label: &str,
    icon_name: Option<&str>,
    focused: bool,
    s: Scale,
    opaque: bool,
) -> Div {
    let mut d = glass_surface(GlassVariant::Pill, s, opaque)
        .px(s.px(20.0))
        .py(s.px(10.0))
        .bg(theme::surface_elevated(opaque))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(s.px(8.0))
        .flex_none();
    if let Some(name) = icon_name {
        d = d.child(theme::icon_svg(name, s.px(15.0), true));
    }
    d = d.child(
        div()
            .text_size(s.px(14.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::text_primary())
            .child(label.to_string()),
    );
    apply_focus_border(d, focused)
}

/// Quiet frosted metadata tag (`Open Source`, `Steam`, `Proton`, `4K`, `AUTO-DETECTED`).
#[must_use]
pub fn badge_pill(label: &str, bordered: bool, s: Scale) -> impl IntoElement + use<> {
    div()
        .px(s.px(10.0))
        .py(s.px(4.0))
        .rounded(s.r_tag())
        .bg(theme::surface_inset())
        .when(bordered, |d| {
            d.border_1().border_color(theme::border_sheen())
        })
        .flex_none()
        .text_size(s.px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::text_secondary())
        .child(label.to_string())
}

/// Dynamic button/keycap badge driven by the active [`InputState`].
///
/// Renders sleek monochrome rounded-rect keycaps in `KeyboardMouse` mode and crisp
/// circular/pill outlined controller glyphs for `PlayStation`, `Xbox`, and `Nintendo`.
#[must_use]
pub fn action_badge(action: UiAction, input: &InputState, s: Scale) -> impl IntoElement {
    let spec = input.glyph_for(action);
    let h_px = s.val(24.0).max(22.0);
    let min_w = if spec.is_wide || spec.is_keycap {
        s.val(32.0).max(28.0)
    } else {
        h_px
    };
    let is_ps_symbol = input.active_device == ActiveInputDevice::PlayStation && !spec.is_wide;
    let font_px = if spec.is_keycap {
        s.val(11.0).max(10.5)
    } else if is_ps_symbol {
        s.val(13.0).max(12.0)
    } else {
        s.val(12.0).max(11.0)
    };
    let radius = if spec.is_keycap {
        s.px(6.0)
    } else {
        s.r_pill()
    };
    let pad_x = if spec.is_wide || spec.is_keycap {
        s.val(8.0).max(6.0)
    } else {
        0.0
    };
    div()
        .min_w(px(min_w))
        .h(px(h_px))
        .px(px(pad_x))
        .rounded(radius)
        .bg(theme::surface_inset())
        .border_1()
        .border_color(theme::border_badge())
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .text_size(px(font_px))
        .line_height(px(font_px))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text_primary())
        .child(spec.glyph)
}

/// Reactive prompt pair (`[Enter] Launch` / `[✕] Launch` / `[A] Launch`).
#[must_use]
pub fn action_prompt(prompt: ActionPrompt, input: &InputState, s: Scale) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(s.px(9.0))
        .child(action_badge(prompt.action, input, s))
        .child(
            div()
                .text_size(s.px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_secondary())
                .child(prompt.label),
        )
}

/// Monochrome pill toggle (`ON` / `OFF` track + white thumb).
#[must_use]
pub fn monochrome_toggle(enabled: bool, show_label: bool, s: Scale) -> impl IntoElement {
    div()
        .w(s.px(if show_label { 72.0 } else { 48.0 }))
        .h(s.px(28.0))
        .rounded(s.r_pill())
        .bg(if enabled {
            theme::toggle_on_track()
        } else {
            theme::toggle_off_track()
        })
        .border_1()
        .border_color(if enabled {
            theme::border_sheen()
        } else {
            theme::border_chrome()
        })
        .px(s.px(4.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_none()
        .when(enabled, |d| {
            d.when(show_label, |d| {
                d.child(
                    div()
                        .pl(s.px(6.0))
                        .text_size(s.px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_primary())
                        .child("ON"),
                )
            })
            .child(
                div()
                    .size(s.px(20.0))
                    .rounded(s.r_pill())
                    .bg(theme::text_primary()),
            )
        })
        .when(!enabled, |d| {
            d.child(
                div()
                    .size(s.px(20.0))
                    .rounded(s.r_pill())
                    .bg(theme::toggle_off_thumb()),
            )
            .when(show_label, |d| {
                d.child(
                    div()
                        .pr(s.px(5.0))
                        .text_size(s.px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_muted())
                        .child("OFF"),
                )
            })
        })
}

/// Horizontal monochrome slider (`0.0..=1.0`).
#[must_use]
pub fn monochrome_slider_h(frac: f32, track_w: f32, s: Scale) -> impl IntoElement {
    let clamped = frac.clamp(0.0, 1.0);
    let w_px = s.val(track_w);
    let fill_w = (w_px * clamped).max(0.0);
    let thumb_x = (fill_w - s.val(7.0)).clamp(0.0, (w_px - s.val(14.0)).max(0.0));
    div()
        .relative()
        .w(px(w_px))
        .h(s.px(16.0))
        .flex()
        .items_center()
        .child(
            div()
                .w_full()
                .h(s.px(4.0))
                .rounded(s.r_pill())
                .bg(theme::slider_track())
                .child(
                    div()
                        .h_full()
                        .w(px(fill_w))
                        .rounded(s.r_pill())
                        .bg(theme::slider_fill()),
                ),
        )
        .child(
            div()
                .absolute()
                .left(px(thumb_x))
                .size(s.px(14.0))
                .rounded(s.r_pill())
                .bg(theme::border_focus()),
        )
}

/// Vertical monochrome slider (`0.0..=1.0`) for Screen 6 Audio Mixer.
#[must_use]
pub fn monochrome_slider_v(frac: f32, track_h: f32, s: Scale) -> impl IntoElement {
    let clamped = frac.clamp(0.0, 1.0);
    let h_px = s.val(track_h).max(52.0);
    let fill_h = (h_px * clamped).max(2.0);
    let thumb_sz = s.val(14.0).max(12.0);
    let thumb_bottom = (fill_h - thumb_sz * 0.5).clamp(0.0, (h_px - thumb_sz).max(0.0));
    div()
        .relative()
        .w(px(s.val(20.0).max(18.0)))
        .h(px(h_px))
        .flex()
        .justify_center()
        .child(
            div()
                .w(px(s.val(6.0).max(5.0)))
                .h_full()
                .rounded(s.r_pill())
                .bg(theme::slider_track_v())
                .flex()
                .flex_col()
                .justify_end()
                .overflow_hidden()
                .child(
                    div()
                        .w_full()
                        .h(px(fill_h))
                        .rounded(s.r_pill())
                        .bg(theme::border_focus()),
                ),
        )
        .child(
            div()
                .absolute()
                .bottom(px(thumb_bottom))
                .size(px(thumb_sz))
                .rounded(s.r_pill())
                .bg(theme::border_focus())
                .shadow(theme::focus_shadow()),
        )
}

/// Ultra-thin monochrome progress bar.
#[must_use]
pub fn monochrome_progress_bar(frac: f32, height_1080: f32, s: Scale) -> impl IntoElement {
    let pct = (frac.clamp(0.0, 1.0) * 100.0).max(0.0);
    div()
        .w_full()
        .h(s.px(height_1080))
        .rounded(s.r_pill())
        .bg(theme::slider_track())
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(pct / 100.0))
                .rounded(s.r_pill())
                .bg(theme::slider_fill()),
        )
}

/// 3-segment monochrome shared console storage bar.
#[must_use]
pub fn storage_bar_3seg(
    seg1: u64,
    seg2: u64,
    seg3: u64,
    height_1080: f32,
    s: Scale,
) -> impl IntoElement {
    let total = (seg1 + seg2 + seg3).max(1) as f32;
    let f1 = (seg1 as f32 / total).clamp(0.02, 1.0);
    let f2 = (seg2 as f32 / total).clamp(0.02, 1.0);
    let f3 = (seg3 as f32 / total).clamp(0.02, 1.0);
    div()
        .w_full()
        .h(s.px(height_1080))
        .rounded(s.r_pill())
        .overflow_hidden()
        .bg(theme::bar_segment_dark())
        .flex()
        .flex_row()
        .gap(s.px(2.0))
        .child(
            div()
                .h_full()
                .w(gpui::relative(f1))
                .bg(theme::bar_segment_light()),
        )
        .child(
            div()
                .h_full()
                .w(gpui::relative(f2))
                .bg(theme::bar_segment_mid()),
        )
        .child(
            div()
                .h_full()
                .w(gpui::relative(f3))
                .bg(theme::bar_segment_dark()),
        )
}

/// Deduplicates metadata badge labels case-insensitively and removes redundant
/// containment pairs (e.g. `["Steam", "Steam Store"]` -> `["Steam"]`,
/// `["Flatpak", "Flatpak App"]` -> `["Flatpak"]`, `["Flathub", "Flathub App"]` -> `["Flathub"]`).
#[must_use]
pub fn dedup_badges(raw: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in raw {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        let low = trimmed.to_ascii_lowercase();
        let canonical = match low.as_str() {
            "steam store" | "steam library" => "steam",
            "epic games" | "epic library" => "epic",
            "flathub app" | "flathub flatpak" => "flathub",
            "flatpak app" | "flatpak application" => "flatpak",
            other => other,
        };
        let redundant = out.iter().any(|existing| {
            let ex_low = existing.to_ascii_lowercase();
            ex_low == canonical
                || ex_low == low
                || ex_low.contains(canonical)
                || low.contains(&ex_low)
        });
        if !redundant {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Card Type B — Apple tvOS / PS5 Media-style app icon tile.
///
/// Centered crisp `76px` icon (`ObjectFit::Contain`, NEVER stretched edge-to-edge!) over a calm
/// dark tonal gradient sampled from the icon's dominant hue (`#141922`–`#1E2633` range).
#[must_use]
pub fn app_icon_tile(
    key_opt: Option<&str>,
    fallback_icon: &str,
    radius: Pixels,
    s: Scale,
) -> impl IntoElement {
    let tint = key_opt.map(artwork::get_tint_rgb).unwrap_or(0x19212c);
    let tint_rgba = (tint << 8) | 0xff;
    let frame = div()
        .relative()
        .size_full()
        .rounded(radius)
        .overflow_hidden()
        .bg(linear_gradient(
            150.0,
            linear_color_stop(rgba(tint_rgba), 0.0),
            linear_color_stop(rgb(theme::BG_BASE), 1.0),
        ))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(gpui::relative(0.42))
                .rounded_t(radius)
                .bg(theme::specular_top_gradient()),
        )
        .flex()
        .items_center()
        .justify_center();

    let icon_sz = s.px(76.0);
    match key_opt.and_then(artwork::get_cached) {
        Some(image) => frame.child(
            img(ImageSource::Image(image))
                .size(icon_sz)
                .rounded(s.px(16.0))
                .object_fit(ObjectFit::Contain),
        ),
        None => frame.child(
            div()
                .size(icon_sz)
                .rounded(s.px(16.0))
                .bg(theme::surface_inset())
                .border_1()
                .border_color(theme::border_sheen())
                .flex()
                .items_center()
                .justify_center()
                .child(theme::icon_svg(fallback_icon, s.px(38.0), true)),
        ),
    }
}

/// Dynamic cover artwork loaded from `atrium_shell::artwork` cache, falling back to a calm
/// smoked-glass frame with a centered monochrome icon (never black flash boxes or random art).
#[must_use]
pub fn async_cover_image(
    key_opt: Option<&str>,
    fallback_icon: &str,
    radius: Pixels,
    s: Scale,
) -> impl IntoElement {
    let frame = div()
        .relative()
        .size_full()
        .rounded(radius)
        .overflow_hidden()
        .bg(theme::surface_inset())
        .flex()
        .items_center()
        .justify_center();
    match key_opt.and_then(artwork::get_cached) {
        Some(image) => frame.child(
            img(ImageSource::Image(image))
                .absolute()
                .inset_0()
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover),
        ),
        None => frame.child(div().opacity(0.65).child(theme::icon_svg(
            fallback_icon,
            s.px(36.0),
            false,
        ))),
    }
}

/// Clean cover artwork image with muted charcoal placeholder fallback (never black flash boxes).
#[must_use]
pub fn cover_image(path: &str, radius: Pixels) -> impl IntoElement {
    let frame = div()
        .relative()
        .size_full()
        .rounded(radius)
        .overflow_hidden()
        .bg(theme::surface_inset());
    match assets::cached_image(path) {
        Some(image) => frame.child(
            img(ImageSource::Image(image))
                .absolute()
                .inset_0()
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover),
        ),
        None => frame,
    }
}

/// Calm monochrome empty/offline state card inside `GlassSurface`.
#[must_use]
pub fn empty_state_card(
    icon_name: &str,
    title: &str,
    guidance: &str,
    s: Scale,
    opaque: bool,
) -> impl IntoElement {
    glass_surface(GlassVariant::Card, s, opaque)
        .w_full()
        .p(s.px(28.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(s.px(10.0))
        .child(theme::icon_svg(icon_name, s.px(28.0), false))
        .child(s.title_card(div()).child(title.to_string()))
        .child(s.body(div()).child(guidance.to_string()))
}

/// Unified slim `56px` bottom telemetry bar with live °C, controller count, reactive prompts, and clock.
#[must_use]
pub fn bottom_telemetry_bar(
    telemetry: &SystemTelemetry,
    prompts: &[ActionPrompt],
    input: &InputState,
    s: Scale,
    opaque: bool,
) -> impl IntoElement {
    let temp_str = telemetry
        .temp_celsius
        .map_or_else(|| "—°C".to_string(), |t| format!("{t}°C"));
    let pad_str = telemetry.controller_count.to_string();

    div()
        .w_full()
        .h(s.px(56.0))
        .px(s.margin_x())
        .bg(theme::surface_chrome(opaque))
        .border_t_1()
        .border_color(theme::border_chrome())
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .flex_none()
        // Left live telemetry
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(s.px(6.0))
                        .child(theme::icon_svg("thermometer", s.px(15.0), false))
                        .child(
                            div()
                                .text_size(s.px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .font_features(theme::tabular_nums())
                                .text_color(theme::text_primary())
                                .child(temp_str),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(s.px(6.0))
                        .child(theme::icon_svg("gamepad", s.px(16.0), false))
                        .child(
                            div()
                                .text_size(s.px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .font_features(theme::tabular_nums())
                                .text_color(theme::text_primary())
                                .child(pad_str),
                        ),
                ),
        )
        // Center context prompts
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(22.0))
                .children(prompts.iter().copied().map(|p| action_prompt(p, input, s))),
        )
        // Right tabular clock
        .child(
            div()
                .text_size(s.px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .font_features(theme::tabular_nums())
                .text_color(theme::text_primary())
                .child(telemetry.clock_label.clone()),
        )
}

/// Alternate bottom bar for Pre-Session (`Greeter`, `Create Profile`, `Onboarding`).
#[must_use]
pub fn bottom_minimal_bar(
    left_label: Option<&str>,
    prompts: &[ActionPrompt],
    input: &InputState,
    show_power: bool,
    s: Scale,
    opaque: bool,
) -> impl IntoElement {
    div()
        .w_full()
        .h(s.px(52.0))
        .px(s.margin_x())
        .bg(theme::surface_chrome(opaque))
        .border_t_1()
        .border_color(theme::border_chrome())
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .flex_none()
        .child(match left_label {
            Some(txt) => div()
                .text_size(s.px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_secondary())
                .child(txt.to_string()),
            None => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(20.0))
                .children(prompts.iter().copied().map(|p| action_prompt(p, input, s))),
        })
        .child(if left_label.is_some() {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(s.px(20.0))
                .children(prompts.iter().copied().map(|p| action_prompt(p, input, s)))
        } else if show_power {
            div().child(theme::icon_svg("power", s.px(18.0), false))
        } else {
            div()
        })
}
