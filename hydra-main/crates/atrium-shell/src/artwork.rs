//! Dynamic image cache decoding real local and remote cover art into WebP `gpui::Image`s.
//!
//! `gpui-ce 0.3.0` enables only `gif` and `webp` decoding natively, so JPEG/PNG/ICO/BMP assets
//! from Steam, Epic, and Flathub are decoded via `image` and re-encoded to WebP once on a
//! background worker thread.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::{Image, ImageFormat};

fn cache() -> &'static Mutex<HashMap<String, Arc<Image>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Image>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Retrieves a previously decoded image by cache key.
#[must_use]
pub fn get_cached(key: &str) -> Option<Arc<Image>> {
    cache().lock().ok()?.get(key).cloned()
}

/// Returns `true` if `key` is already loaded in memory.
#[must_use]
pub fn has_cached(key: &str) -> bool {
    cache().lock().ok().is_some_and(|m| m.contains_key(key))
}

fn decode_to_gpui_webp(bytes: &[u8]) -> Option<Arc<Image>> {
    let img = image::load_from_memory(bytes).ok()?;
    // Cap oversized hero art to keep handheld iGPU memory fast and crisp.
    let resized = if img.width() > 1280 || img.height() > 1280 {
        img.resize(1280, 1280, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = Vec::new();
    let mut cursor = Cursor::new(&mut out);
    resized
        .write_to(&mut cursor, image::ImageFormat::WebP)
        .ok()?;
    Some(Arc::new(Image::from_bytes(ImageFormat::Webp, out)))
}

/// Decodes a local artwork file and stores it under `key` (returns `Some(key)` on success).
pub fn load_local_image(key: &str, path: &Path) -> Option<String> {
    if has_cached(key) {
        return Some(key.to_string());
    }
    let raw = std::fs::read(path).ok()?;
    let decoded = decode_to_gpui_webp(&raw)?;
    if let Ok(mut map) = cache().lock() {
        map.insert(key.to_string(), decoded);
    }
    Some(key.to_string())
}

/// Downloads a remote image URL with a 5s timeout, decodes to WebP, and caches it under `key`.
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
    let bytes = resp.bytes().await.ok()?;
    let decoded = decode_to_gpui_webp(&bytes)?;
    if let Ok(mut map) = cache().lock() {
        map.insert(key.to_string(), decoded);
    }
    Some(key.to_string())
}
