//! Embedded `Inter` font, white equilateral triangle mark, monochrome SVGs, and backdrop
//! for `atrium-installer`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::{App, AssetSource, Image, ImageFormat, Result, SharedString};

pub static FONTS: &[&[u8]] = &[
    include_bytes!("../../atrium-shell/assets/fonts/InterVariable.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-SemiBold.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Bold.ttf"),
];

static INLINE_SVGS: &[(&str, &str)] = &[
    (
        "icons/check.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 5 5L20 7"/></svg>"##,
    ),
    (
        "icons/check-circle.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="m8.5 12 2.5 2.5 4.5-5"/></svg>"##,
    ),
    (
        "icons/alert.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><path d="M12 9v4M12 17h.01"/></svg>"##,
    ),
    (
        "icons/cpu.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9" y="9" width="6" height="6" rx="0.5"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>"##,
    ),
    (
        "icons/log.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="3" width="16" height="18" rx="2"/><path d="M8 8h8M8 12h8M8 16h5"/></svg>"##,
    ),
    (
        "icons/hard-drive.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="5" width="20" height="14" rx="2"/><path d="M2 13h20M6 16h.01M10 16h.01"/></svg>"##,
    ),
    (
        "icons/nvme.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="8" width="18" height="8" rx="1.5"/><rect x="6" y="10.5" width="4" height="3" rx="0.5"/><rect x="12" y="10.5" width="5" height="3" rx="0.5"/></svg>"##,
    ),
    (
        "icons/pie-chart.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12A9 9 0 1 1 12 3v9z"/><path d="M14.5 3.4A9 9 0 0 1 20.6 9.5H14.5z"/></svg>"##,
    ),
    (
        "icons/wifi.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5a11 11 0 0 1 14 0M8.5 16a6 6 0 0 1 7 0"/><circle cx="12" cy="19" r="1" fill="#fff"/></svg>"##,
    ),
];

pub struct InstallerAssets;

impl AssetSource for InstallerAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, svg)) = INLINE_SVGS.iter().find(|(k, _)| *k == path) {
            return Ok(Some(Cow::Borrowed(svg.as_bytes())));
        }
        let bytes: Option<&'static [u8]> = match path {
            "branding/atrium-mark.svg" => Some(include_bytes!(
                "../../atrium-shell/assets/branding/atrium-mark.svg"
            )),
            "backdrops/hero-glass.webp" => Some(include_bytes!(
                "../../atrium-shell/assets/backdrops/hero-glass.webp"
            )),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _prefix: &str) -> Result<Vec<SharedString>> {
        let mut items = vec![
            SharedString::from("branding/atrium-mark.svg"),
            SharedString::from("backdrops/hero-glass.webp"),
        ];
        for (k, _) in INLINE_SVGS {
            items.push(SharedString::from(*k));
        }
        Ok(items)
    }
}

pub fn cached_image(path: &str) -> Option<Arc<Image>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert(
            "backdrops/hero-glass.webp",
            Arc::new(Image::from_bytes(
                ImageFormat::Webp,
                include_bytes!("../../atrium-shell/assets/backdrops/hero-glass.webp").to_vec(),
            )),
        );
        m.insert(
            "branding/atrium-mark.svg",
            Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                include_bytes!("../../atrium-shell/assets/branding/atrium-mark.svg").to_vec(),
            )),
        );
        m
    });
    map.get(path).cloned()
}

pub fn register_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("atrium-installer: failed to register fonts: {err}");
    }
}
