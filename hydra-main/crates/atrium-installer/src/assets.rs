//! Embedded fonts, branding mark, and atmospheric backdrop for `atrium-installer`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::{App, AssetSource, Image, ImageFormat, Result, SharedString};

pub static FONTS: &[&[u8]] = &[
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Regular.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Medium.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-SemiBold.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/SpaceGrotesk-Bold.ttf"),
];

pub struct InstallerAssets;

impl AssetSource for InstallerAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "branding/atrium-mark.svg" => Some(include_bytes!(
                "../../atrium-shell/assets/branding/atrium-mark.svg"
            )),
            "backdrops/hero-glass.webp" => Some(include_bytes!(
                "../../atrium-shell/assets/backdrops/hero-glass.webp"
            )),
            "icons/check.svg" => Some(include_bytes!(
                "../../hydra-gpui/assets/icons/check-circle-fill-18.svg"
            )),
            "icons/cpu.svg" => Some(include_bytes!("../../hydra-gpui/assets/icons/cpu-16.svg")),
            "icons/shield.svg" => Some(include_bytes!(
                "../../hydra-gpui/assets/icons/shield-check.svg"
            )),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _prefix: &str) -> Result<Vec<SharedString>> {
        Ok(vec![
            SharedString::from("branding/atrium-mark.svg"),
            SharedString::from("backdrops/hero-glass.webp"),
            SharedString::from("icons/check.svg"),
            SharedString::from("icons/cpu.svg"),
            SharedString::from("icons/shield.svg"),
        ])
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
