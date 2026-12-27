//! Dynamic image cache decoding real local & remote artwork (raster + SVG) into `gpui::Image`s.
//!
//! Features:
//! - Raster assets (JPEG/PNG/ICO/BMP/WebP) decoded via `image`, capped to 1280px, re-encoded to WebP.
//! - SVG assets (`.svg` Flatpak icons like `Spotify` and `Delfin`) cached directly as `ImageFormat::Svg`.
//! - `BLUR_CACHE`: downsampled `320x180` buffer blurred with Gaussian blur (`sigma = 14.0`, ~28–32px
//!   at 1080p) and subtly brightened (`+8%`) for lush GPU-upscaled frosted-glass backdrops.
//! - `TINT_CACHE`: calm dark tonal hex color (`#141922`–`#1E2633` range) sampled from each icon/cover.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::{Image, ImageFormat};
use image::{DynamicImage, GenericImageView, imageops::FilterType};

const BASE_DARK_RGB: (f32, f32, f32) = (20.0, 25.0, 34.0); // #141922
const DEFAULT_TINT: u32 = 0x19212c;

fn cache() -> &'static Mutex<HashMap<String, Arc<Image>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Image>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn blur_cache() -> &'static Mutex<HashMap<String, Arc<Image>>> {
    static BLUR: OnceLock<Mutex<HashMap<String, Arc<Image>>>> = OnceLock::new();
    BLUR.get_or_init(|| Mutex::new(HashMap::new()))
}

fn tint_cache() -> &'static Mutex<HashMap<String, u32>> {
    static TINT: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    TINT.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Retrieves a previously decoded image by cache key.
#[must_use]
pub fn get_cached(key: &str) -> Option<Arc<Image>> {
    cache().lock().ok()?.get(key).cloned()
}

/// Retrieves the cached blurred ambient backdrop for a given artwork key.
#[must_use]
pub fn get_blurred_backdrop(key: &str) -> Option<Arc<Image>> {
    blur_cache().lock().ok()?.get(key).cloned()
}

/// Retrieves a calm darkened tonal RGB (`0xRRGGBB`) sampled from the artwork/icon.
#[must_use]
pub fn get_tint_rgb(key: &str) -> u32 {
    tint_cache()
        .lock()
        .ok()
        .and_then(|m| m.get(key).copied())
        .unwrap_or(DEFAULT_TINT)
}

/// Returns `true` if `key` is already loaded in memory.
#[must_use]
pub fn has_cached(key: &str) -> bool {
    cache().lock().ok().is_some_and(|m| m.contains_key(key))
}

fn blend_with_dark(r: f32, g: f32, b: f32) -> u32 {
    // 22% dominant hue + 78% #141922, clamped to stay calm & dark (never neon).
    let rr = (BASE_DARK_RGB.0 * 0.78 + r * 0.22).clamp(18.0, 52.0) as u32;
    let gg = (BASE_DARK_RGB.1 * 0.78 + g * 0.22).clamp(22.0, 58.0) as u32;
    let bb = (BASE_DARK_RGB.2 * 0.78 + b * 0.22).clamp(30.0, 68.0) as u32;
    (rr << 16) | (gg << 8) | bb
}

fn sample_raster_tint(img: &DynamicImage) -> u32 {
    let thumb = img.resize_exact(32, 32, FilterType::Nearest);
    let mut sum_r = 0.0_f32;
    let mut sum_g = 0.0_f32;
    let mut sum_b = 0.0_f32;
    let mut count = 0.0_f32;

    for (_, _, px) in thumb.pixels() {
        let [r, g, b, a] = px.0;
        if a < 128 {
            continue;
        }
        let rf = f32::from(r) / 255.0;
        let gf = f32::from(g) / 255.0;
        let bf = f32::from(b) / 255.0;
        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let lum = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
        let sat = if max > 0.001 { (max - min) / max } else { 0.0 };
        if sat > 0.20 && (0.15..=0.85).contains(&lum) {
            sum_r += f32::from(r);
            sum_g += f32::from(g);
            sum_b += f32::from(b);
            count += 1.0;
        }
    }

    if count > 0.0 {
        blend_with_dark(sum_r / count, sum_g / count, sum_b / count)
    } else {
        DEFAULT_TINT
    }
}

fn sample_svg_tint(bytes: &[u8]) -> u32 {
    let text = String::from_utf8_lossy(bytes);
    let raw = text.as_bytes();
    let mut i = 0;
    while i + 7 <= raw.len() {
        if raw[i] == b'#'
            && raw[i + 1..i + 7].iter().all(|b| b.is_ascii_hexdigit())
            && let Ok(hex_str) = std::str::from_utf8(&raw[i + 1..i + 7])
            && let Ok(val) = u32::from_str_radix(hex_str, 16)
        {
            let r = f32::from(((val >> 16) & 0xff) as u8);
            let g = f32::from(((val >> 8) & 0xff) as u8);
            let b = f32::from((val & 0xff) as u8);
            let max = r.max(g).max(b) / 255.0;
            let min = r.min(g).min(b) / 255.0;
            let sat = if max > 0.001 { (max - min) / max } else { 0.0 };
            if sat > 0.22 && max > 0.20 {
                return blend_with_dark(r, g, b);
            }
        }
        i += 1;
    }
    DEFAULT_TINT
}

fn encode_webp(img: &DynamicImage) -> Option<Arc<Image>> {
    let mut out = Vec::new();
    let mut cursor = Cursor::new(&mut out);
    img.write_to(&mut cursor, image::ImageFormat::WebP).ok()?;
    Some(Arc::new(Image::from_bytes(ImageFormat::Webp, out)))
}

fn make_blurred_backdrop(img: &DynamicImage) -> Option<Arc<Image>> {
    let small = img.resize_to_fill(320, 180, FilterType::Triangle);
    let mut blurred = image::imageops::blur(&small, 14.0);
    // Subtle +8% brightness lift so frosted panels clearly glow over the ambient scene.
    for px in blurred.pixels_mut() {
        px.0[0] = (f32::from(px.0[0]) * 1.08 + 6.0).clamp(0.0, 255.0) as u8;
        px.0[1] = (f32::from(px.0[1]) * 1.08 + 6.0).clamp(0.0, 255.0) as u8;
        px.0[2] = (f32::from(px.0[2]) * 1.08 + 8.0).clamp(0.0, 255.0) as u8;
    }
    encode_webp(&DynamicImage::ImageRgba8(blurred))
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let prefix_len = bytes.len().min(256);
    let head = String::from_utf8_lossy(&bytes[..prefix_len]);
    let trimmed = head.trim_start();
    trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && head.contains("<svg"))
}

fn store_image_and_meta(key: &str, bytes: &[u8], force_svg: bool) -> bool {
    if force_svg || looks_like_svg(bytes) {
        let tint = sample_svg_tint(bytes);
        let image = Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()));
        if let Ok(mut map) = cache().lock() {
            map.insert(key.to_string(), image);
        }
        if let Ok(mut tmap) = tint_cache().lock() {
            tmap.insert(key.to_string(), tint);
        }
        return true;
    }

    let Ok(img) = image::load_from_memory(bytes) else {
        return false;
    };
    let tint = sample_raster_tint(&img);
    let should_blur = img.width() > 128;

    // Preserve 100% original CDN sharpness (no lossy WebP double-compression!) for <= 1920px assets.
    // Downscale oversized images cleanly with sharp CatmullRom (matching Hydra Launcher).
    let detected_fmt = image::guess_format(bytes).ok();
    let (cached_img, blur_src) = if img.width() <= 1920 && img.height() <= 1920 {
        let gpui_fmt = match detected_fmt {
            Some(image::ImageFormat::Png) => Some(ImageFormat::Png),
            Some(image::ImageFormat::Jpeg) => Some(ImageFormat::Jpeg),
            Some(image::ImageFormat::WebP) => Some(ImageFormat::Webp),
            Some(image::ImageFormat::Gif) => Some(ImageFormat::Gif),
            _ => None,
        };
        if let Some(fmt) = gpui_fmt {
            (Arc::new(Image::from_bytes(fmt, bytes.to_vec())), img)
        } else {
            let Some(webp) = encode_webp(&img) else {
                return false;
            };
            (webp, img)
        }
    } else {
        let resized = img.resize(1920, 1920, FilterType::CatmullRom);
        let Some(webp) = encode_webp(&resized) else {
            return false;
        };
        (webp, resized)
    };
    let blur = if should_blur {
        make_blurred_backdrop(&blur_src)
    } else {
        None
    };

    if let Ok(mut map) = cache().lock() {
        map.insert(key.to_string(), cached_img);
    }
    if let Ok(mut tmap) = tint_cache().lock() {
        tmap.insert(key.to_string(), tint);
    }
    if let Some(b) = blur
        && let Ok(mut bmap) = blur_cache().lock()
    {
        bmap.insert(key.to_string(), b);
    }
    true
}

/// Decodes a local artwork file (raster or SVG) and caches image, tint, and blurred backdrop.
pub fn load_local_image(key: &str, path: &Path) -> Option<String> {
    if has_cached(key) {
        return Some(key.to_string());
    }
    load_local_image_replace(key, path)
}

/// Always reads `path` and replaces any existing cached image, tint, and blurred backdrop for `key`.
pub fn load_local_image_replace(key: &str, path: &Path) -> Option<String> {
    let raw = std::fs::read(path).ok()?;
    let is_svg = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    if store_image_and_meta(key, &raw, is_svg) {
        Some(key.to_string())
    } else {
        None
    }
}

/// Evicts `key` from image, tint, and blurred backdrop caches.
pub fn remove_cached(key: &str) {
    if let Ok(mut map) = cache().lock() {
        map.remove(key);
    }
    if let Ok(mut tmap) = tint_cache().lock() {
        tmap.remove(key);
    }
    if let Ok(mut bmap) = blur_cache().lock() {
        bmap.remove(key);
    }
}

/// Downloads a remote image URL with a 5s timeout, decodes raster/SVG, and caches tint + blur.
pub async fn fetch_remote_image(client: &reqwest::Client, key: &str, url: &str) -> Option<String> {
    if has_cached(key) {
        return Some(key.to_string());
    }
    if url.trim().is_empty() {
        return None;
    }
    let resp = client
        .get(url)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let is_svg = url
        .to_ascii_lowercase()
        .split('?')
        .next()
        .is_some_and(|p| p.ends_with(".svg"));
    let bytes = resp.bytes().await.ok()?;
    if store_image_and_meta(key, &bytes, is_svg) {
        Some(key.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_tint_stays_dark_and_calm() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg"><circle fill="#1DB954"/></svg>"##;
        let tint = sample_svg_tint(svg);
        let r = (tint >> 16) & 0xff;
        let g = (tint >> 8) & 0xff;
        let b = tint & 0xff;
        assert!(
            r <= 52 && g <= 58 && b <= 68,
            "tint too bright: #{tint:06x}"
        );
        assert!(g > r, "expected green-leaning dark tint for Spotify green");
    }
}
