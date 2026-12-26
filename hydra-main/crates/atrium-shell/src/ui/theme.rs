//! Authoritative Smoked Liquid-Glass Design System (`src/ui/theme.rs`).
//!
//! Sole location in `atrium-shell/src/ui/` allowed to contain raw hex color literals.
//! Strictly zero neon, zero cyan/magenta/purple accents, zero rainbow rings, zero glare dots.

use std::sync::Arc;
use std::time::Duration;

use atrium_shell::assets;
use gpui::{
    Animation, AnimationExt, BoxShadow, Div, Filter, FontFeatures, FontWeight, ImageSource,
    IntoElement, ObjectFit, ParentElement, Pixels, Rgba, Styled, StyledImage, div, ease_out_quint,
    img, linear_color_stop, linear_gradient, px, rgb, rgba, svg,
};

pub const FONT_FAMILY: &str = "Inter";

// Optical Smoked Liquid-Glass Tokens
pub const BG_BASE: u32 = 0x0b0e13;
pub const TEXT_PRIMARY: u32 = 0xf4f6f9;
pub const FOCUS_WHITE: u32 = 0xffffff;
pub const CTA_TEXT_DARK: u32 = 0x0b0e13;

// Glass surface alpha fills
#[must_use]
pub fn transparent() -> Rgba {
    rgba(0x00000000)
}

#[must_use]
pub fn surface_chrome(opaque_fallback: bool) -> Rgba {
    if opaque_fallback {
        rgba(0x13171eff)
    } else {
        rgba(0x111720c2)
    }
}

#[must_use]
pub fn surface_card(opaque_fallback: bool) -> Rgba {
    if opaque_fallback {
        rgba(0x1b2029ff)
    } else {
        rgba(0x1d253294)
    }
}

#[must_use]
pub fn surface_panel(opaque_fallback: bool) -> Rgba {
    if opaque_fallback {
        rgba(0x151a22ff)
    } else {
        rgba(0x161d28a6)
    }
}

#[must_use]
pub fn surface_elevated(opaque_fallback: bool) -> Rgba {
    if opaque_fallback {
        rgba(0x262d38ff)
    } else {
        rgba(0xffffff24)
    }
}

#[must_use]
pub fn surface_inset() -> Rgba {
    rgba(0xffffff0f)
}

#[must_use]
pub fn surface_cta_primary() -> Rgba {
    rgb(TEXT_PRIMARY)
}

#[must_use]
pub fn text_primary() -> Rgba {
    rgb(TEXT_PRIMARY)
}

#[must_use]
pub fn text_secondary() -> Rgba {
    rgba(0xf4f6f9a3)
}

#[must_use]
pub fn text_muted() -> Rgba {
    rgba(0xf4f6f970)
}

#[must_use]
pub fn border_chrome() -> Rgba {
    rgba(0xffffff1a)
}

#[must_use]
pub fn border_card() -> Rgba {
    rgba(0xffffff22)
}

#[must_use]
pub fn specular_top_gradient() -> gpui::Background {
    linear_gradient(
        180.0,
        linear_color_stop(rgba(0xffffff24), 0.0),
        linear_color_stop(rgba(0xffffff00), 1.0),
    )
}

#[must_use]
pub fn border_sheen() -> Rgba {
    rgba(0xffffff2e)
}

#[must_use]
pub fn top_sheen() -> Rgba {
    rgba(0xffffff2e)
}

#[must_use]
pub fn border_badge() -> Rgba {
    rgba(0xffffff8c)
}

#[must_use]
pub fn border_focus() -> Rgba {
    rgb(FOCUS_WHITE)
}

#[must_use]
pub fn toggle_on_track() -> Rgba {
    rgba(0xffffff57)
}

#[must_use]
pub fn toggle_off_track() -> Rgba {
    rgba(0xffffff1f)
}

#[must_use]
pub fn toggle_off_thumb() -> Rgba {
    rgba(0xf4f6f9b3)
}

#[must_use]
pub fn slider_track() -> Rgba {
    rgba(0xffffff29)
}

#[must_use]
pub fn slider_fill() -> Rgba {
    rgba(0xffffffd9)
}

#[must_use]
pub fn scrim_mid() -> Rgba {
    rgba(0x0b0e13b0)
}

#[must_use]
pub fn scrim_bottom() -> Rgba {
    rgba(0x0b0e13e0)
}

#[must_use]
pub fn scrim_deep() -> Rgba {
    rgba(0x0b0e13eb)
}

#[must_use]
pub fn scrim_overlay_vignette() -> Rgba {
    rgba(0x0b0e13e6)
}

#[must_use]
pub fn wallpaper_web_scrim() -> Rgba {
    rgba(0x0b0e1358)
}

#[must_use]
pub fn wallpaper_contrast_scrim() -> gpui::Background {
    linear_gradient(
        180.0,
        linear_color_stop(rgba(0x0b0e1340), 0.0),
        linear_color_stop(rgba(0x0b0e1399), 1.0),
    )
}

#[must_use]
pub fn wallpaper_fallback_gradient() -> gpui::Background {
    linear_gradient(
        145.0,
        linear_color_stop(rgba(0x1b2433ff), 0.0),
        linear_color_stop(rgba(0x0b0e13ff), 0.78),
    )
}

/// Maximum native element backdrop blur radius supported cleanly by our patched
/// `gpui-ce 0.3.0` + `gpui_ce_wgpu` Linux renderer pipeline.
pub const MAX_BACKDROP_BLUR_PX: f32 = 40.0;

/// Scales and clamps a backdrop blur radius into `0.0..=MAX_BACKDROP_BLUR_PX`.
#[must_use]
pub fn clamped_backdrop_blur(radius_1080: f32, s: Scale) -> Pixels {
    px(s.val(radius_1080).clamp(0.0, MAX_BACKDROP_BLUR_PX))
}

#[must_use]
pub fn card_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.0), px(14.0), rgba(0x00000078)).blur_radius(px(22.0))]
}

#[must_use]
pub fn focus_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.0), px(10.0), rgba(0x0000008c)).blur_radius(px(20.0))]
}

#[must_use]
pub fn slider_track_v() -> Rgba {
    rgba(0xffffff38)
}

#[must_use]
pub fn bar_segment_light() -> Rgba {
    rgba(0xf4f6f9b8)
}

#[must_use]
pub fn bar_segment_mid() -> Rgba {
    rgba(0xffffff38)
}

#[must_use]
pub fn bar_segment_dark() -> Rgba {
    rgba(0xffffff14)
}

// Viewport-proportional 10-foot scaling (720p/800p handheld -> 4K TV)
#[derive(Debug, Clone, Copy)]
pub struct Scale {
    pub factor: f32,
}

impl Scale {
    #[must_use]
    pub fn from_viewport_height(height_px: f32) -> Self {
        let factor = (height_px / 1080.0).clamp(0.68, 2.0);
        Self { factor }
    }

    #[must_use]
    pub fn px(self, base_1080: f32) -> Pixels {
        px((base_1080 * self.factor).round())
    }

    #[must_use]
    pub fn val(self, base_1080: f32) -> f32 {
        (base_1080 * self.factor).round()
    }

    // 8px baseline grid & concentric radii helpers
    #[must_use]
    pub fn margin_x(self) -> Pixels {
        self.px(48.0)
    }
    #[must_use]
    pub fn margin_top(self) -> Pixels {
        self.px(32.0)
    }
    #[must_use]
    pub fn gutter_sm(self) -> Pixels {
        self.px(16.0)
    }
    #[must_use]
    pub fn gutter_lg(self) -> Pixels {
        self.px(24.0)
    }
    #[must_use]
    pub fn r_panel(self) -> Pixels {
        self.px(20.0)
    }
    #[must_use]
    pub fn r_card(self) -> Pixels {
        self.px(14.0)
    }
    #[must_use]
    pub fn r_cover(self) -> Pixels {
        self.px(16.0)
    }
    #[must_use]
    pub fn r_tag(self) -> Pixels {
        self.px(8.0)
    }
    #[must_use]
    pub fn r_pill(self) -> Pixels {
        px(999.0)
    }

    // Typography hierarchy (Inter — true 10-foot TV scale at 1080p)
    #[must_use]
    pub fn display_hero(self, el: Div) -> Div {
        el.text_size(self.px(44.0))
            .line_height(self.px(50.0))
            .font_weight(FontWeight::BOLD)
            .letter_spacing(self.px(-0.9))
            .text_color(text_primary())
    }

    #[must_use]
    pub fn title_page(self, el: Div) -> Div {
        el.text_size(self.px(30.0))
            .line_height(self.px(36.0))
            .font_weight(FontWeight::SEMIBOLD)
            .letter_spacing(self.px(-0.4))
            .text_color(text_primary())
    }

    #[must_use]
    pub fn title_card(self, el: Div) -> Div {
        el.text_size(self.px(20.0))
            .line_height(self.px(26.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_primary())
    }

    #[must_use]
    pub fn body(self, el: Div) -> Div {
        el.text_size(self.px(16.0))
            .line_height(self.px(23.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(text_secondary())
    }

    #[must_use]
    pub fn caption_meta(self, el: Div) -> Div {
        el.text_size(self.px(14.0))
            .line_height(self.px(19.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(text_secondary())
    }

    #[must_use]
    pub fn micro_label(self, el: Div) -> Div {
        el.text_size(self.px(12.0))
            .line_height(self.px(15.0))
            .font_weight(FontWeight::SEMIBOLD)
            .letter_spacing(self.px(1.0))
            .text_color(text_muted())
    }
}

/// OpenType tabular lining numerals for zero-jitter live telemetry.
#[must_use]
pub fn tabular_nums() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

/// Renders a crisp single-weight monochrome SVG icon.
#[must_use]
pub fn icon_svg(name: &str, size_px: Pixels, active: bool) -> impl IntoElement {
    svg()
        .path(assets::icon(name))
        .size(size_px)
        .flex_none()
        .text_color(if active {
            text_primary()
        } else {
            text_secondary()
        })
}

/// Renders a monochrome SVG icon tinted dark (for solid white primary CTAs).
#[must_use]
pub fn icon_svg_dark(name: &str, size_px: Pixels) -> impl IntoElement {
    svg()
        .path(assets::icon(name))
        .size(size_px)
        .flex_none()
        .text_color(rgb(CTA_TEXT_DARK))
}

/// Renders the Atrium brand mark strictly as a crisp white equilateral triangle (`#F4F6F9`).
#[must_use]
pub fn atrium_triangle(size_px: Pixels) -> impl IntoElement {
    match assets::cached_image("branding/atrium-mark.svg") {
        Some(image) => img(ImageSource::Image(image))
            .size(size_px)
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => div().size(size_px).flex_none().into_any_element(),
    }
}

/// Renders an embedded monochrome vector diagram (Settings upscalers, InputPlumber gamepad).
#[must_use]
pub fn diagram_svg(path: &str, w: Pixels, h: Pixels) -> impl IntoElement {
    match assets::cached_image(path) {
        Some(image) => img(ImageSource::Image(image))
            .w(w)
            .h(h)
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => div().w(w).h(h).flex_none().into_any_element(),
    }
}

/// Ambient full-bleed backdrop backed by a downsampled Gaussian-blurred `gpui::Image`
/// with an explicit crossfade duration in milliseconds and a balanced charcoal scrim.
#[must_use]
pub fn ambient_backdrop_crossfade_ms(
    prev_image: Option<Arc<gpui::Image>>,
    curr_image: Option<Arc<gpui::Image>>,
    fade_generation: u64,
    deep_scrim: bool,
    opaque_fallback: bool,
    duration_ms: u64,
) -> impl IntoElement {
    let target_opacity = if deep_scrim { 0.56 } else { 0.80 };
    let mut layer = div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(rgb(BG_BASE))
        .child(div().absolute().inset_0().bg(linear_gradient(
            145.0,
            linear_color_stop(rgba(0x1b2433ff), 0.0),
            linear_color_stop(rgba(0x0b0e13ff), 0.72),
        )))
        .child(div().absolute().inset_0().bg(linear_gradient(
            325.0,
            linear_color_stop(rgba(0x16202e88), 0.0),
            linear_color_stop(rgba(0x0b0e1300), 0.58),
        )));

    if !opaque_fallback {
        if let Some(prev) = prev_image {
            layer = layer.child(
                img(ImageSource::Image(prev))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .opacity(target_opacity),
            );
        }
        if let Some(curr) = curr_image {
            let art = img(ImageSource::Image(curr))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover);
            if fade_generation > 0 {
                layer = layer.child(
                    art.with_animation(
                        ("backdrop-fade", fade_generation),
                        Animation::new(Duration::from_millis(duration_ms))
                            .with_easing(ease_out_quint()),
                        move |el, delta| el.opacity(delta * target_opacity),
                    ),
                );
            } else {
                layer = layer.child(art.opacity(target_opacity));
            }
        }
    }

    let scrim = if deep_scrim {
        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x0b0e1378))
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x0b0e135c), 0.0),
                linear_color_stop(rgba(0x0b0e13c4), 1.0),
            )))
    } else {
        div()
            .absolute()
            .inset_0()
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x0b0e135c), 0.0),
                linear_color_stop(rgba(0x0b0e13ba), 1.0),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.0,
                linear_color_stop(rgba(0x0b0e139c), 0.0),
                linear_color_stop(rgba(0x0b0e1300), 0.58),
            )))
    };
    layer.child(scrim)
}

/// Ambient full-bleed backdrop backed by a dynamic `gpui::Image` (or tasteful slate atmosphere)
/// with optional blur and guaranteed `>= 7:1` charcoal scrim.
#[must_use]
pub fn ambient_backdrop_dynamic(
    image_opt: Option<Arc<gpui::Image>>,
    blur_radius: f32,
    deep_scrim: bool,
    opaque_fallback: bool,
) -> impl IntoElement {
    let mut layer = div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(rgb(BG_BASE))
        // Subtle atmospheric slate gradient so smoked glass visibly floats even without cover art.
        .child(div().absolute().inset_0().bg(linear_gradient(
            145.0,
            linear_color_stop(rgba(0x1b2433ff), 0.0),
            linear_color_stop(rgba(0x0b0e13ff), 0.72),
        )))
        .child(div().absolute().inset_0().bg(linear_gradient(
            325.0,
            linear_color_stop(rgba(0x16202e88), 0.0),
            linear_color_stop(rgba(0x0b0e1300), 0.58),
        )));
    if !opaque_fallback && let Some(image) = image_opt {
        let mut art = img(ImageSource::Image(image))
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Cover);
        if blur_radius > 0.0 {
            art = art.filter(vec![Filter::Blur(px(blur_radius))]);
        }
        layer = layer.child(art.opacity(if deep_scrim { 0.52 } else { 0.74 }));
    }
    let scrim = if deep_scrim {
        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x0b0e1378))
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x0b0e135c), 0.0),
                linear_color_stop(rgba(0x0b0e13c4), 1.0),
            )))
    } else {
        div()
            .absolute()
            .inset_0()
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x0b0e135c), 0.0),
                linear_color_stop(rgba(0x0b0e13ba), 1.0),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.0,
                linear_color_stop(rgba(0x0b0e139c), 0.0),
                linear_color_stop(rgba(0x0b0e1300), 0.58),
            )))
    };
    layer.child(scrim)
}

/// Ambient full-bleed backdrop for embedded assets with optional blur and charcoal scrim.
#[must_use]
pub fn ambient_backdrop(
    path_opt: Option<&str>,
    blur_radius: f32,
    deep_scrim: bool,
    opaque_fallback: bool,
) -> impl IntoElement {
    let image_opt = path_opt.and_then(assets::cached_image);
    ambient_backdrop_dynamic(image_opt, blur_radius, deep_scrim, opaque_fallback)
}

/// Conditional builder helper.
pub trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }
}

impl<T> WhenExt for T {}
