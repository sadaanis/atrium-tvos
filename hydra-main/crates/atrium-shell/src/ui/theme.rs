//! Atrium Liquid Glass console design tokens and reusable GPUI primitives.

use atrium_shell::assets;
use gpui::{
    FontWeight, ImageSource, IntoElement, ObjectFit, ParentElement, Rgba, Styled, StyledImage, div,
    img, linear_color_stop, linear_gradient, px, rgb, rgba, svg,
};

pub const FONT_FAMILY: &str = "Space Grotesk";

// Core atmospheric palette (PS5 / tvOS inspired, restrained accents — no wireframe neon spam)
pub const BG_VOID: u32 = 0x05060a;
pub const TEXT_PRIMARY: u32 = 0xf5f7fc;
pub const TEXT_SECONDARY: u32 = 0xb8c2d9;
pub const TEXT_MUTED: u32 = 0x7f8ba6;
pub const ACCENT_CYAN: u32 = 0x38bdf8;
pub const ACCENT_VIOLET: u32 = 0x8b5cf6;
pub const STATUS_OK: u32 = 0x34d399;
pub const STATUS_WARN: u32 = 0xfbbf24;
pub const STATUS_ERR: u32 = 0xf87171;

/// Translucent dark glass surface fill (alpha in 0..=255).
#[must_use]
pub fn glass_fill(alpha: u8) -> Rgba {
    let hex = (0x0c101a_u32 << 8) | u32::from(alpha);
    rgba(hex)
}

/// Subtle light specular hairline (alpha in 0..=255).
#[must_use]
pub fn white_alpha(alpha: u8) -> Rgba {
    let hex = (0xffffff_u32 << 8) | u32::from(alpha);
    rgba(hex)
}

/// Dark vignette scrim color (alpha in 0..=255).
#[must_use]
pub fn black_alpha(alpha: u8) -> Rgba {
    let hex = (0x05060a_u32 << 8) | u32::from(alpha);
    rgba(hex)
}

/// Renders a crisp tinted SVG icon from `AtriumAssets`.
#[must_use]
pub fn icon_svg(name: &str, size_px: f32, color_hex: u32) -> impl IntoElement {
    svg()
        .path(assets::icon(name))
        .size(px(size_px))
        .flex_none()
        .text_color(rgb(color_hex))
}

/// Renders an embedded JPEG asset covering its parent container.
#[must_use]
pub fn cover_img(path: &str) -> impl IntoElement {
    match assets::cached_image(path) {
        Some(image) => img(ImageSource::Image(image))
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => div().absolute().inset_0().into_any_element(),
    }
}

/// Renders the full-color faceted Atrium `A` emblem via `ImageFormat::Svg` (`resvg`).
#[must_use]
pub fn atrium_logo(size_px: f32) -> impl IntoElement {
    match assets::cached_image("branding/atrium-mark.svg") {
        Some(image) => img(ImageSource::Image(image))
            .size(px(size_px))
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => div().size(px(size_px)).flex_none().into_any_element(),
    }
}

/// Multi-stop cinematic scrim layered over full-bleed hero photography.
#[must_use]
pub fn hero_scrim() -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        // Bottom-to-top obsidian ramp for dock & hero title legibility
        .child(div().absolute().inset_0().bg(linear_gradient(
            0.0,
            linear_color_stop(black_alpha(0xf2), 0.0),
            linear_color_stop(black_alpha(0x18), 0.65),
        )))
        // Left-to-right directional scrim framing hero copy
        .child(div().absolute().inset_0().bg(linear_gradient(
            90.0,
            linear_color_stop(black_alpha(0xd8), 0.0),
            linear_color_stop(black_alpha(0x00), 0.68),
        )))
        // Subtle top gradient for crisp top status bar contrast
        .child(div().absolute().inset_0().bg(linear_gradient(
            180.0,
            linear_color_stop(black_alpha(0x9a), 0.0),
            linear_color_stop(black_alpha(0x00), 0.24),
        )))
}

/// Darker frosted atmospheric scrim for secondary routes (`Store`, `Settings`, `Onboarding`).
#[must_use]
pub fn page_scrim() -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .bg(black_alpha(0xb8))
        .child(div().absolute().inset_0().bg(linear_gradient(
            180.0,
            linear_color_stop(black_alpha(0xcc), 0.0),
            linear_color_stop(black_alpha(0xe8), 1.0),
        )))
}

/// Console toggle switch (`ON`/`OFF` capsule with sliding white thumb).
#[must_use]
pub fn toggle_switch(enabled: bool) -> impl IntoElement {
    div()
        .w(px(48.0))
        .h(px(26.0))
        .rounded(px(999.0))
        .flex_none()
        .p(px(3.0))
        .bg(if enabled {
            rgb(ACCENT_CYAN)
        } else {
            white_alpha(0x28)
        })
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .when(!enabled, |d| d.justify_start())
        .child(
            div()
                .size(px(20.0))
                .rounded(px(999.0))
                .bg(rgb(TEXT_PRIMARY)),
        )
}

/// Small metadata pill badge (`4K`, `HDR10`, `STEAM`, `VERIFIED`, etc.).
#[must_use]
pub fn meta_badge(label: &str, accent: bool) -> impl IntoElement {
    div()
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(if accent {
            rgba(0x38bdf828)
        } else {
            white_alpha(0x18)
        })
        .border_1()
        .border_color(if accent {
            rgba(0x38bdf866)
        } else {
            white_alpha(0x1f)
        })
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if accent { ACCENT_CYAN } else { TEXT_PRIMARY }))
        .child(label.to_string())
}

/// Compact key/button glyph legend chip (`[A] Play`).
#[must_use]
pub fn glyph_hint(key: &str, action: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .bg(white_alpha(0x1c))
                .border_1()
                .border_color(white_alpha(0x2a))
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_PRIMARY))
                .child(key.to_string()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT_SECONDARY))
                .child(action.to_string()),
        )
}

/// Helper trait for concise conditional styling without importing `FluentBuilder` everywhere.
pub trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }
}

impl<T> WhenExt for T {}
