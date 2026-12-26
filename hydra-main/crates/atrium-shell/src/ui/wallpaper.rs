//! GPUI shared-tile renderer for the 5-backend `WallpaperLayer` behind Liquid Glass.
//!
//! Uses a single reused GPU atlas tile (`RenderImage::new_shared_tile()`) so streaming
//! procedural shaders, video frames, and animated GIF/WebP frames never leak GPU atlas memory.

use std::sync::Arc;

use atrium_shell::wallpaper::{WallpaperBackendKind, parallax_offset};
use gpui::{
    ImageId, ImageSource, IntoElement, ObjectFit, ParentElement, RenderImage, Styled, StyledImage,
    div, img, px, rgb,
};

use super::theme;

/// Holds the single reused GPU atlas tile for live wallpaper frame uploads.
pub struct WallpaperRenderer {
    tile: ImageId,
    current_image: Option<Arc<RenderImage>>,
}

impl Default for WallpaperRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Render parameters for [`WallpaperRenderer::render_layer`].
pub struct WallpaperLayerParams {
    pub backend: WallpaperBackendKind,
    pub web_surface_active: bool,
    pub suspended: bool,
    pub reduced_motion: bool,
    pub elapsed_secs: f32,
    pub keyframe_opacity: f32,
    pub opaque_fallback: bool,
    pub reactive_prev: Option<Arc<gpui::Image>>,
    pub reactive_curr: Option<Arc<gpui::Image>>,
    pub reactive_fade_gen: u64,
}

impl WallpaperRenderer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            tile: RenderImage::new_shared_tile(),
            current_image: None,
        }
    }

    /// Swaps a freshly decoded BGRA frame into the reused GPU atlas tile.
    pub fn upload_frame(&mut self, bgra: image::RgbaImage) {
        let render =
            Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]).sharing_tile(self.tile));
        self.current_image = Some(render);
    }

    /// Renders the composited wallpaper layer strictly behind Liquid Glass UI chrome.
    #[must_use]
    pub fn render_layer(&self, params: WallpaperLayerParams) -> impl IntoElement {
        let WallpaperLayerParams {
            backend,
            web_surface_active,
            suspended,
            reduced_motion,
            elapsed_secs,
            keyframe_opacity,
            opaque_fallback,
            reactive_prev,
            reactive_curr,
            reactive_fade_gen,
        } = params;

        if suspended || opaque_fallback {
            // Mandatory 0% GPU/CPU overhead when a game/fullscreen client is active.
            return div()
                .absolute()
                .inset_0()
                .bg(rgb(theme::BG_BASE))
                .into_any_element();
        }

        match backend {
            WallpaperBackendKind::WebDynamicTheme if web_surface_active => {
                // Transparent backing lets the sandboxed Wayland BACKGROUND WebKit layer show through.
                div()
                    .absolute()
                    .inset_0()
                    .bg(theme::wallpaper_web_scrim())
                    .into_any_element()
            }
            WallpaperBackendKind::GameReactive => {
                let (dx, dy) = parallax_offset(elapsed_secs, reduced_motion, suspended);
                let overscan = div()
                    .absolute()
                    .top(px(-16.0 + dy))
                    .bottom(px(-16.0 - dy))
                    .left(px(-20.0 + dx))
                    .right(px(-20.0 - dx))
                    .opacity(keyframe_opacity)
                    .child(theme::ambient_backdrop_crossfade_ms(
                        reactive_prev,
                        reactive_curr,
                        reactive_fade_gen,
                        true,
                        false,
                        350,
                    ));
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .bg(rgb(theme::BG_BASE))
                    .child(overscan)
                    .into_any_element()
            }
            WallpaperBackendKind::ProceduralShader
            | WallpaperBackendKind::LoopingVideo
            | WallpaperBackendKind::AnimatedImage
            | WallpaperBackendKind::WebDynamicTheme => {
                let mut base = div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .bg(rgb(theme::BG_BASE));
                if let Some(frame) = &self.current_image {
                    base = base.child(
                        img(ImageSource::Render(frame.clone()))
                            .absolute()
                            .inset_0()
                            .size_full()
                            .opacity(keyframe_opacity)
                            .object_fit(ObjectFit::Cover),
                    );
                } else {
                    base = base.child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(theme::wallpaper_fallback_gradient()),
                    );
                }
                // Balanced charcoal scrim preserves >= 7:1 white text contrast.
                base.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(theme::wallpaper_contrast_scrim()),
                )
                .into_any_element()
            }
        }
    }
}

impl Drop for WallpaperRenderer {
    fn drop(&mut self) {
        gpui::release_shared_tile(self.tile);
    }
}
