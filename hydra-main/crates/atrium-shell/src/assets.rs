//! Embedded fonts, curated SVG icons, branding mark, and optimized 1080p artwork
//! for `atrium-shell` and `atrium-installer`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::{App, AssetSource, Image, ImageFormat, Result, SharedString};

/// Embedded `Space Grotesk` (300–700) and `Noto Sans` (400–700) fonts from `hydra-gpui`.
pub static FONTS: &[&[u8]] = &[
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Light.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Regular.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Medium.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-SemiBold.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Bold.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-SemiBold.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Bold.ttf"),
];

/// Inline crisp SVGs for console chrome icons missing from `hydra-gpui/assets/icons`.
static INLINE_SVGS: &[(&str, &str)] = &[
    (
        "branding/atrium-mark.svg",
        include_str!("../assets/branding/atrium-mark.svg"),
    ),
    (
        "icons/wifi.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M1.42 9a16 16 0 0 1 21.16 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><circle cx="12" cy="20" r="1" fill="#fff"/></svg>"##,
    ),
    (
        "icons/tv.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="7" width="20" height="15" rx="2" ry="2"/><polyline points="17 2 12 7 7 2"/></svg>"##,
    ),
    (
        "icons/hard-drive.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="22" y1="12" x2="2" y2="12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><line x1="6" y1="16" x2="6.01" y2="16"/><line x1="10" y1="16" x2="10.01" y2="16"/></svg>"##,
    ),
    (
        "icons/film.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="2" width="20" height="20" rx="2.18" ry="2.18"/><line x1="7" y1="2" x2="7" y2="22"/><line x1="17" y1="2" x2="17" y2="22"/><line x1="2" y1="12" x2="22" y2="12"/><line x1="2" y1="7" x2="7" y2="7"/><line x1="2" y1="17" x2="7" y2="17"/><line x1="17" y1="17" x2="22" y2="17"/><line x1="17" y1="7" x2="22" y2="7"/></svg>"##,
    ),
    (
        "icons/mic.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" y1="19" x2="12" y2="22"/></svg>"##,
    ),
    (
        "icons/camera.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/><circle cx="12" cy="13" r="3"/></svg>"##,
    ),
    (
        "icons/store.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4z"/><line x1="3" y1="6" x2="21" y2="6"/><path d="M16 10a4 4 0 0 1-8 0"/></svg>"##,
    ),
    (
        "icons/bluetooth.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6.5 6.5 17.5 17.5 12 23 12 1 17.5 6.5 6.5 17.5"/></svg>"##,
    ),
    (
        "icons/windows.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="#fff"><path d="M3 5.5L10.5 4.4V11.5H3V5.5ZM11.5 4.25L21 2.9V11.5H11.5V4.25ZM3 12.5H10.5V19.6L3 18.5V12.5ZM11.5 12.5H21V21.1L11.5 19.75V12.5Z"/></svg>"##,
    ),
    (
        "icons/sun.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>"##,
    ),
    (
        "icons/dots.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="#fff"><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/></svg>"##,
    ),
];

/// Binary assets embedded directly from `hydra-gpui/assets/icons/` and `atrium-shell/assets/`.
static BINARY_ASSETS: &[(&str, &[u8])] = &[
    // Curated Phosphor/Octicon icons from Hydra Neo
    (
        "icons/home.svg",
        include_bytes!("../../hydra-gpui/assets/icons/home.svg"),
    ),
    (
        "icons/apps.svg",
        include_bytes!("../../hydra-gpui/assets/icons/apps.svg"),
    ),
    (
        "icons/play.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-play-fill.svg"),
    ),
    (
        "icons/gamepad.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-game-controller.svg"),
    ),
    (
        "icons/gear.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-gear-six.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../../hydra-gpui/assets/icons/search-24.svg"),
    ),
    (
        "icons/bell.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-bell-20.svg"),
    ),
    (
        "icons/power.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-power.svg"),
    ),
    (
        "icons/lock.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-lock.svg"),
    ),
    (
        "icons/user.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-user-circle.svg"),
    ),
    (
        "icons/users.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-users-fill.svg"),
    ),
    (
        "icons/headphones.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-fe-headphones.svg"),
    ),
    (
        "icons/speaker-high.svg",
        include_bytes!("../../hydra-gpui/assets/icons/speaker-high.svg"),
    ),
    (
        "icons/speaker-low.svg",
        include_bytes!("../../hydra-gpui/assets/icons/speaker-low.svg"),
    ),
    (
        "icons/monitor.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-monitor.svg"),
    ),
    (
        "icons/sliders.svg",
        include_bytes!("../../hydra-gpui/assets/icons/sliders.svg"),
    ),
    (
        "icons/shield-check.svg",
        include_bytes!("../../hydra-gpui/assets/icons/shield-check.svg"),
    ),
    (
        "icons/shield.svg",
        include_bytes!("../../hydra-gpui/assets/icons/shield.svg"),
    ),
    (
        "icons/cpu.svg",
        include_bytes!("../../hydra-gpui/assets/icons/cpu-16.svg"),
    ),
    (
        "icons/sparkle.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-sparkle-fill.svg"),
    ),
    (
        "icons/download.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-download-simple-bold.svg"),
    ),
    (
        "icons/check-circle.svg",
        include_bytes!("../../hydra-gpui/assets/icons/check-circle-fill-18.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-check-bold.svg"),
    ),
    (
        "icons/trophy.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-trophy-fill.svg"),
    ),
    (
        "icons/clock.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-clock.svg"),
    ),
    (
        "icons/moon.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-moon.svg"),
    ),
    (
        "icons/close.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-x.svg"),
    ),
    (
        "icons/arrow-left.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bp-arrow-left-bold.svg"),
    ),
    (
        "icons/chevron-right.svg",
        include_bytes!("../../hydra-gpui/assets/icons/lucide-chevron-right.svg"),
    ),
    (
        "icons/steam.svg",
        include_bytes!("../../hydra-gpui/assets/icons/bi-steam.svg"),
    ),
    // 1080p full-bleed hero backdrops
    (
        "backdrops/hero-samurai.webp",
        include_bytes!("../assets/backdrops/hero-samurai.webp"),
    ),
    (
        "backdrops/hero-castle.webp",
        include_bytes!("../assets/backdrops/hero-castle.webp"),
    ),
    (
        "backdrops/hero-racing.webp",
        include_bytes!("../assets/backdrops/hero-racing.webp"),
    ),
    (
        "backdrops/hero-panther.webp",
        include_bytes!("../assets/backdrops/hero-panther.webp"),
    ),
    (
        "backdrops/hero-cinema.webp",
        include_bytes!("../assets/backdrops/hero-cinema.webp"),
    ),
    (
        "backdrops/hero-pagoda.webp",
        include_bytes!("../assets/backdrops/hero-pagoda.webp"),
    ),
    (
        "backdrops/hero-skyline.webp",
        include_bytes!("../assets/backdrops/hero-skyline.webp"),
    ),
    (
        "backdrops/hero-glass.webp",
        include_bytes!("../assets/backdrops/hero-glass.webp"),
    ),
    (
        "backdrops/hero-waves.webp",
        include_bytes!("../assets/backdrops/hero-waves.webp"),
    ),
    // Fast 480x270 thumbnails for dock tiles & store cards
    (
        "thumbs/hero-samurai.webp",
        include_bytes!("../assets/thumbs/hero-samurai.webp"),
    ),
    (
        "thumbs/hero-castle.webp",
        include_bytes!("../assets/thumbs/hero-castle.webp"),
    ),
    (
        "thumbs/hero-racing.webp",
        include_bytes!("../assets/thumbs/hero-racing.webp"),
    ),
    (
        "thumbs/hero-panther.webp",
        include_bytes!("../assets/thumbs/hero-panther.webp"),
    ),
    (
        "thumbs/hero-cinema.webp",
        include_bytes!("../assets/thumbs/hero-cinema.webp"),
    ),
    (
        "thumbs/hero-pagoda.webp",
        include_bytes!("../assets/thumbs/hero-pagoda.webp"),
    ),
    (
        "thumbs/hero-skyline.webp",
        include_bytes!("../assets/thumbs/hero-skyline.webp"),
    ),
    (
        "thumbs/hero-glass.webp",
        include_bytes!("../assets/thumbs/hero-glass.webp"),
    ),
    (
        "thumbs/hero-waves.webp",
        include_bytes!("../assets/thumbs/hero-waves.webp"),
    ),
];

/// GPUI `AssetSource` serving all embedded Atrium TVOS icons, branding, and backdrops.
pub struct AtriumAssets;

impl AssetSource for AtriumAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = BINARY_ASSETS.iter().find(|(k, _)| *k == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some((_, svg)) = INLINE_SVGS.iter().find(|(k, _)| *k == path) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        Ok(None)
    }

    fn list(&self, prefix: &str) -> Result<Vec<SharedString>> {
        let mut out = Vec::new();
        for (k, _) in BINARY_ASSETS {
            if k.starts_with(prefix) {
                out.push(SharedString::from(*k));
            }
        }
        for (k, _) in INLINE_SVGS {
            if k.starts_with(prefix) {
                out.push(SharedString::from(*k));
            }
        }
        Ok(out)
    }
}

/// Registers `Space Grotesk` and `Noto Sans` with GPUI's text system.
pub fn register_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("atrium-shell: failed to register embedded fonts: {err}");
    }
}

/// Returns the asset path for a named icon (`"play"` -> `"icons/play.svg"`).
#[must_use]
pub fn icon(name: &str) -> SharedString {
    SharedString::from(format!("icons/{name}.svg"))
}

/// Returns a cached `Arc<gpui::Image>` for embedded JPEG backdrops/thumbs or SVG branding.
///
/// `gpui-ce 0.3.0`'s `img(SharedString)` resolves via `AssetRegistry` rather than `AssetSource`,
/// so passing `ImageSource::Image(arc)` guarantees reliable zero-latency embedded rendering.
#[must_use]
pub fn cached_image(path: &str) -> Option<Arc<Image>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| {
        let mut m = HashMap::new();
        for (key, bytes) in BINARY_ASSETS {
            if key.ends_with(".webp") {
                m.insert(
                    *key,
                    Arc::new(Image::from_bytes(ImageFormat::Webp, (*bytes).to_vec())),
                );
            }
        }
        for (key, svg) in INLINE_SVGS {
            if *key == "branding/atrium-mark.svg" {
                m.insert(
                    *key,
                    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec())),
                );
            }
        }
        m
    });
    map.get(path).cloned()
}
