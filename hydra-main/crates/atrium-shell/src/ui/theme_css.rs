//! UI-thread bridge applying active Hydra CSS theme overrides, custom fonts, and
//! `@keyframes` motion phasing cleanly to `components::glass_surface` and shell chrome.

use std::borrow::Cow;
use std::cell::RefCell;
use std::path::PathBuf;

use atrium_shell::theme_manager::{CompiledThemeCss, DiscoveredTheme, RgbaU8};
use gpui::{App, Rgba, rgba};

/// Active Hydra CSS theme snapshot held on the GPUI UI thread.
#[derive(Debug, Clone, Default)]
pub struct ActiveCssTheme {
    pub id: String,
    pub name: String,
    pub compiled: CompiledThemeCss,
    pub achievement_sound: Option<PathBuf>,
    pub font_files: Vec<PathBuf>,
    pub html_path: Option<PathBuf>,
}

impl ActiveCssTheme {
    #[must_use]
    pub fn from_discovered(theme: &DiscoveredTheme, reduced_motion: bool) -> Self {
        let compiled =
            atrium_shell::theme_manager::compile_hydra_css(&theme.css_code, reduced_motion);
        Self {
            id: theme.id.clone(),
            name: theme.name.clone(),
            compiled,
            achievement_sound: theme.achievement_sound.clone(),
            font_files: theme.font_files.clone(),
            html_path: theme.html_path.clone(),
        }
    }

    #[must_use]
    pub fn is_default(&self) -> bool {
        self.id.is_empty() || self.id == "atrium-default"
    }

    /// Evaluates subtle `@keyframes` breathing opacity when enabled (frozen when reduced/suspended).
    #[must_use]
    pub fn keyframe_opacity(&self, phase_secs: f32, reduced_motion: bool, suspended: bool) -> f32 {
        if !self.compiled.has_animations || reduced_motion || suspended {
            return 1.0;
        }
        0.96 + 0.04 * (phase_secs * 1.05).sin().abs()
    }
}

thread_local! {
    static ACTIVE_CSS: RefCell<Option<ActiveCssTheme>> = const { RefCell::new(None) };
}

/// Updates the active UI-thread CSS theme snapshot read by `components::glass_surface`.
pub fn set_active_css_theme(theme: ActiveCssTheme) {
    ACTIVE_CSS.with(|slot| {
        *slot.borrow_mut() = if theme.is_default() {
            None
        } else {
            Some(theme)
        };
    });
}

fn to_gpui_rgba(c: RgbaU8) -> Rgba {
    rgba(c.to_argb_u32_rgba())
}

#[must_use]
pub fn card_bg_override() -> Option<Rgba> {
    ACTIVE_CSS.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|t| t.compiled.surface_card)
            .map(to_gpui_rgba)
    })
}

#[must_use]
pub fn chrome_bg_override() -> Option<Rgba> {
    ACTIVE_CSS.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|t| t.compiled.surface_chrome)
            .map(to_gpui_rgba)
    })
}

#[must_use]
pub fn border_card_override() -> Option<Rgba> {
    ACTIVE_CSS.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|t| t.compiled.border_card)
            .map(to_gpui_rgba)
    })
}

#[must_use]
pub fn backdrop_blur_override() -> Option<f32> {
    ACTIVE_CSS.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|t| t.compiled.backdrop_blur_px)
    })
}

/// Registers any custom `.ttf`/`.otf`/`.woff` fonts bundled with the active theme.
pub fn register_theme_fonts(font_files: &[PathBuf], cx: &mut App) {
    let mut blobs: Vec<Cow<'static, [u8]>> = Vec::new();
    for path in font_files {
        if let Ok(bytes) = std::fs::read(path) {
            blobs.push(Cow::Owned(bytes));
        }
    }
    if !blobs.is_empty() {
        let _ = cx.text_system().add_fonts(blobs);
    }
}
