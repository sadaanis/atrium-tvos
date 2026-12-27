//! Embedded `Inter` font, crisp white equilateral triangle Atrium brand mark,
//! unified single-weight monochrome SVG icon set, wireframe upscaler previews,
//! dual-stick gamepad mapping vector, and WebP ambient/cover artwork for `atrium-shell`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::{App, AssetSource, Image, ImageFormat, Result, SharedString};

/// Embedded `InterVariable.ttf` (with `NotoSans` fallbacks) for clean 10-foot typography.
pub static FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/InterVariable.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Medium.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-SemiBold.ttf"),
    include_bytes!("../../hydra-gpui/assets/fonts/NotoSans-Bold.ttf"),
];

/// Single-weight (`1.6px` stroke) monochrome SVG icons + crisp brand silhouettes.
static INLINE_SVGS: &[(&str, &str)] = &[
    (
        "branding/atrium-mark.svg",
        include_str!("../assets/branding/atrium-mark.svg"),
    ),
    // Core navigation & chrome (1.6px uniform stroke)
    (
        "icons/home.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5.5v-6.5h-5V21H4a1 1 0 0 1-1-1z"/></svg>"##,
    ),
    (
        "icons/store.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9l1.5-5h15L21 9"/><path d="M3 9a3 3 0 0 0 6 0 3 3 0 0 0 6 0 3 3 0 0 0 6 0"/><path d="M5 12v8a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-8"/><path d="M10 21v-5h4v5"/></svg>"##,
    ),
    (
        "icons/library.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>"##,
    ),
    (
        "icons/search.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.8-3.8"/></svg>"##,
    ),
    (
        "icons/settings.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.09a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.09a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"##,
    ),
    (
        "icons/power.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.8 0"/></svg>"##,
    ),
    (
        "icons/arrow-left.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="m12 19-7-7 7-7"/><path d="M19 12H5"/></svg>"##,
    ),
    (
        "icons/chevron-down.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##,
    ),
    (
        "icons/user.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8" r="4"/><path d="M4 20c1.5-4 5-6 8-6s6.5 2 8 6"/></svg>"##,
    ),
    (
        "icons/user-solid.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#fff"><circle cx="12" cy="8" r="4"/><path d="M4 20c1.5-4 5-6 8-6s6.5 2 8 6v1H4z"/></svg>"##,
    ),
    (
        "icons/users.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="3.5"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a3.5 3.5 0 0 1 0 6.75"/></svg>"##,
    ),
    (
        "icons/gamepad.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="5"/><path d="M6 12h4M8 10v4"/><circle cx="15.5" cy="11" r="0.8" fill="#fff"/><circle cx="17.5" cy="13" r="0.8" fill="#fff"/></svg>"##,
    ),
    (
        "icons/thermometer.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M14 14.76V3.5a2.5 2.5 0 0 0-5 0v11.26a4.5 4.5 0 1 0 5 0z"/></svg>"##,
    ),
    (
        "icons/battery.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="7" width="17" height="10" rx="2"/><path d="M22 11v2"/><rect x="4.5" y="9.5" width="10" height="5" rx="0.5" fill="#fff" stroke="none"/></svg>"##,
    ),
    (
        "icons/gauge.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="m12 12 4-4"/><path d="M8 15h.01M16 15h.01M12 7h.01"/></svg>"##,
    ),
    (
        "icons/sliders.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="9" cy="6" r="2" fill="#0B0E13"/><circle cx="15" cy="12" r="2" fill="#0B0E13"/><circle cx="10" cy="18" r="2" fill="#0B0E13"/></svg>"##,
    ),
    (
        "icons/volume.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5 6 9H2v6h4l5 4V5z"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M18.8 5.5a9 9 0 0 1 0 13"/></svg>"##,
    ),
    (
        "icons/mic.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><path d="M12 19v3"/></svg>"##,
    ),
    (
        "icons/mic-off.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="m2 2 20 20"/><path d="M15 9.34V5a3 3 0 0 0-5.68-1.33"/><path d="M9 9v3a3 3 0 0 0 5.12 2.12"/><path d="M19 10v2a7 7 0 0 1-.66 2.97"/><path d="M5 10v2a7 7 0 0 0 11.4 5.4"/><path d="M12 19v3"/></svg>"##,
    ),
    (
        "icons/headphones.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M3 14v-3a9 9 0 0 1 18 0v3"/><path d="M21 15a2 2 0 0 1-2 2h-1a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1h3zM3 15a2 2 0 0 0 2 2h1a1 1 0 0 0 1-1v-3a1 1 0 0 0-1-1H3z"/></svg>"##,
    ),
    (
        "icons/monitor.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/></svg>"##,
    ),
    (
        "icons/tv.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="5" width="20" height="14" rx="2"/><path d="M9 19l-2 2M15 19l2 2"/><path d="m10 9 5 3-5 3z"/></svg>"##,
    ),
    (
        "icons/cpu.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9" y="9" width="6" height="6" rx="0.5"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>"##,
    ),
    (
        "icons/shield.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2 4 5v6c0 5.25 3.4 9.74 8 11 4.6-1.26 8-5.75 8-11V5l-8-3z"/><path d="m9 12 2 2 4-4"/></svg>"##,
    ),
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
        "icons/download.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/></svg>"##,
    ),
    (
        "icons/hard-drive.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="5" width="20" height="14" rx="2"/><path d="M2 13h20M6 16h.01M10 16h.01"/></svg>"##,
    ),
    (
        "icons/play.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#fff"><path d="M6 4.5v15l13-7.5z"/></svg>"##,
    ),
    (
        "icons/plus.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.75" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"##,
    ),
    (
        "icons/palette.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r=".9" fill="#fff"/><circle cx="17.5" cy="10.5" r=".9" fill="#fff"/><circle cx="8.5" cy="7.5" r=".9" fill="#fff"/><circle cx="6.5" cy="12.5" r=".9" fill="#fff"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/></svg>"##,
    ),
    (
        "icons/film.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="M7 4v16M17 4v16M2 12h20M2 8h5M2 16h5M17 8h5M17 16h5"/></svg>"##,
    ),
    (
        "icons/sort.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h12M3 12h8M3 18h4"/><path d="m15 15 3 3 3-3M18 18V7"/></svg>"##,
    ),
    (
        "icons/sparkle.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3 1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="m19 16 .8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z"/></svg>"##,
    ),
    (
        "icons/waveform.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round"><path d="M4 10v4M9 6v12M14 4v16M19 9v6"/></svg>"##,
    ),
    (
        "icons/waveform-3.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round"><path d="M6 9v6M12 5v14M18 8v8"/></svg>"##,
    ),
    (
        "icons/motion.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round"><path d="M3 12c2-4 4-4 6 0s4 4 6 0 4-4 6 0"/></svg>"##,
    ),
    (
        "icons/refresh.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="m8 15 4-4-4-4"/></svg>"##,
    ),
    (
        "icons/close.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.75" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>"##,
    ),
    (
        "icons/automation.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="7" rx="1.5"/><rect x="3" y="13" width="18" height="7" rx="1.5"/><path d="M7 7.5h.01M7 16.5h.01"/></svg>"##,
    ),
    (
        "icons/desktop.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="14" rx="2"/><path d="M6 20h12M12 18v2"/></svg>"##,
    ),
    (
        "icons/windows.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"><rect x="3" y="4" width="8" height="7" rx="1"/><rect x="13" y="4" width="8" height="7" rx="1"/><rect x="3" y="13" width="8" height="7" rx="1"/><rect x="13" y="13" width="8" height="7" rx="1"/></svg>"##,
    ),
    (
        "icons/bridge.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="7" width="10" height="10" rx="2"/><path d="M4 9h3M4 15h3M17 9h3M17 15h3M9 4v3M15 4v3M9 17v3M15 17v3"/></svg>"##,
    ),
    (
        "icons/record.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65"><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3" fill="#fff"/></svg>"##,
    ),
    (
        "icons/log.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="3" width="16" height="18" rx="2"/><path d="M8 8h8M8 12h8M8 16h5"/></svg>"##,
    ),
    (
        "icons/star.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#fff"><path d="m12 2.5 2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 17.4 6.1 20.5l1.2-6.5-4.8-4.6 6.6-.9z"/></svg>"##,
    ),
    (
        "icons/camera.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/><circle cx="12" cy="13" r="3.5"/></svg>"##,
    ),
    (
        "icons/moon.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79z"/></svg>"##,
    ),
    (
        "icons/film.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="M7 4v16M17 4v16M2 12h20"/></svg>"##,
    ),
    (
        "icons/key.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="15" r="4.5"/><path d="m11.3 11.7 8.2-8.2M16 7l3 3M19 4l2.2 2.2"/></svg>"##,
    ),
    (
        "icons/link.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.1 0l2.8-2.8a5 5 0 0 0-7.1-7.1L11.2 4.7"/><path d="M14 11a5 5 0 0 0-7.1 0l-2.8 2.8a5 5 0 0 0 7.1 7.1l1.6-1.6"/></svg>"##,
    ),
    (
        "icons/info.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 16v-4M12 8h.01"/></svg>"##,
    ),
    (
        "icons/remote.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="4" width="10" height="17" rx="3"/><circle cx="12" cy="10" r="1.6"/><path d="M10 15h4M10 18h4M9 2.5a4.5 4.5 0 0 1 6 0"/></svg>"##,
    ),
    (
        "icons/cube.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="m12 2.5 8 4.6v9.8l-8 4.6-8-4.6V7.1z"/><path d="M12 21.5V12M4 7.1 12 12l8-4.9"/></svg>"##,
    ),
    (
        "icons/menu.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round"><path d="M4 7h16M4 12h16M4 17h16"/></svg>"##,
    ),
    (
        "icons/nvme.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="8" width="18" height="8" rx="1.5"/><rect x="6" y="10.5" width="4" height="3" rx="0.5"/><rect x="12" y="10.5" width="5" height="3" rx="0.5"/></svg>"##,
    ),
    (
        "icons/pie-chart.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12A9 9 0 1 1 12 3v9z"/><path d="M14.5 3.4A9 9 0 0 1 20.6 9.5H14.5z"/></svg>"##,
    ),
    // Monochrome true-source & quick-app brand glyphs
    (
        "icons/steam.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9.5"/><circle cx="15" cy="9" r="2.6"/><circle cx="9" cy="15.5" r="2"/><path d="m10.4 14.1 2.7-3.2"/><path d="m3 13 4.2 1.8"/></svg>"##,
    ),
    (
        "icons/epic.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"><path d="M4 3h16v14l-8 4.5L4 17V3z"/><path d="M8.5 7.5h7M8.5 11h5M8.5 14.5h7"/></svg>"##,
    ),
    (
        "icons/flathub.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#fff"><circle cx="7" cy="7" r="3"/><circle cx="17" cy="7" r="2.6"/><rect x="4" y="13" width="6" height="6" rx="1.5"/><path d="m17 13 3.5 6h-7z"/></svg>"##,
    ),
    (
        "icons/jellyfin.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.7" stroke-linejoin="round"><path d="M12 3c-2.5 0-9 12-9 15s18 3 18 0-6.5-15-9-15z"/><path d="M12 9c-1.2 0-4 5.2-4 6.6s8 1.4 8 0-2.8-6.6-4-6.6z"/></svg>"##,
    ),
    (
        "icons/moonfin.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z"/></svg>"##,
    ),
    (
        "icons/open-source.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M10 15.5a4 4 0 1 1 4 0l1.2 3.2A9 9 0 0 1 8.8 18.7z"/></svg>"##,
    ),
    (
        "icons/hydra.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M5 19V5M19 19V5M5 12h14"/><circle cx="5" cy="4" r="1.2"/><circle cx="19" cy="4" r="1.2"/></svg>"##,
    ),
    // Monochrome wireframe preview diagrams for Screen 5 (Settings -> Display & Upscaling)
    (
        "diagrams/wireframe-auto.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 120" fill="none" stroke="#F4F6F9" stroke-opacity="0.55" stroke-width="1">
  <path d="M40 20 L95 36 L95 84 L40 100 Z" stroke-opacity="0.85" stroke-width="1.4"/>
  <path d="M95 36 L195 36 L195 84 L95 84" stroke-dasharray="4 3"/>
  <path d="M40 20 L195 20 L195 100 L40 100 Z" stroke-opacity="0.35"/>
  <path d="M58 25v70M76 30v60M40 40h55M40 60h55M40 80h55" stroke-opacity="0.45"/>
  <path d="M115 36v48M135 36v48M155 36v48M175 36v48M95 52h100M95 68h100" stroke-opacity="0.28"/>
  <path d="M10 108 L230 108 M30 98 L210 98" stroke-opacity="0.18"/>
</svg>"##,
    ),
    (
        "diagrams/wireframe-fsr4.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 120" fill="none" stroke="#F4F6F9" stroke-width="1.1">
  <path d="M36 22 L92 38 L92 82 L36 98 Z" stroke-opacity="0.9" stroke-width="1.5"/>
  <path d="M92 38 L158 28 L158 92 L92 82 Z" stroke-opacity="0.72"/>
  <path d="M54 27v66M73 33v54M36 48h56M36 72h56" stroke-opacity="0.5"/>
  <path d="M108 35v50M124 33v54M141 30v60M92 52h66M92 68h66" stroke-opacity="0.45"/>
  <path d="M162 40 L206 28 M200 26 L207 28 L203 34" stroke-opacity="0.95" stroke-width="1.4"/>
  <path d="M162 60 L212 60 M206 56 L213 60 L206 64" stroke-opacity="0.95" stroke-width="1.4"/>
  <path d="M162 80 L206 92 M203 86 L207 92 L200 94" stroke-opacity="0.95" stroke-width="1.4"/>
</svg>"##,
    ),
    (
        "diagrams/wireframe-xess.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 120" fill="none" stroke="#F4F6F9" stroke-width="1">
  <g stroke-opacity="0.35">
    <path d="M72 28 L120 20 M72 28 L120 46 M72 28 L120 74 M72 60 L120 20 M72 60 L120 46 M72 60 L120 74 M72 60 L120 100 M72 92 L120 46 M72 92 L120 74 M72 92 L120 100"/>
    <path d="M120 20 L168 38 M120 20 L168 60 M120 46 L168 38 M120 46 L168 60 M120 46 L168 82 M120 74 L168 38 M120 74 L168 60 M120 74 L168 82 M120 100 L168 60 M120 100 L168 82"/>
  </g>
  <g fill="#0B0E13" stroke="#F4F6F9" stroke-opacity="0.82" stroke-width="1.3">
    <circle cx="72" cy="28" r="6"/><circle cx="72" cy="60" r="6"/><circle cx="72" cy="92" r="6"/>
    <circle cx="120" cy="20" r="6"/><circle cx="120" cy="46" r="6"/><circle cx="120" cy="74" r="6"/><circle cx="120" cy="100" r="6"/>
    <circle cx="168" cy="38" r="6"/><circle cx="168" cy="60" r="6"/><circle cx="168" cy="82" r="6"/>
  </g>
</svg>"##,
    ),
    // Monochrome vector dual-stick controller outline with orthogonal leader lines (Screen 7)
    (
        "diagrams/gamepad-diagram.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 360" fill="none" font-family="Inter, sans-serif">
  <!-- Gamepad Silhouette (centered at x=380, y=185) -->
  <g stroke="#F4F6F9" stroke-opacity="0.86" stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
    <path d="M278 118 H318 Q332 118 338 128 H422 Q428 118 442 118 H482 Q508 120 520 156 L538 248 Q542 276 516 278 Q498 278 484 256 L454 216 Q446 206 432 206 H328 Q314 206 306 216 L276 256 Q262 278 244 278 Q218 276 222 248 L240 156 Q252 120 278 118 Z"/>
    <rect x="330" y="128" width="100" height="44" rx="10" stroke-opacity="0.45"/>
    <!-- D-pad -->
    <path d="M280 146 h12 v14 h-12 z M280 172 h12 v14 h-12 z M262 160 h14 v12 h-14 z M296 160 h14 v12 h-14 z" stroke-opacity="0.72" stroke-width="1.6"/>
    <!-- Sticks -->
    <circle cx="338" cy="188" r="19" stroke-opacity="0.75"/>
    <circle cx="338" cy="188" r="10" stroke-opacity="0.92"/>
    <circle cx="422" cy="188" r="19" stroke-opacity="0.75"/>
    <circle cx="422" cy="188" r="10" stroke-opacity="0.92"/>
    <!-- Face buttons -->
    <circle cx="474" cy="148" r="8" stroke-opacity="0.82"/>
    <circle cx="474" cy="182" r="8" stroke-opacity="0.82"/>
    <circle cx="456" cy="165" r="8" stroke-opacity="0.82"/>
    <circle cx="492" cy="165" r="8" stroke-opacity="0.82"/>
    <!-- Shoulders -->
    <path d="M268 118 Q296 102 320 116" stroke-width="2.4"/>
    <path d="M440 116 Q464 102 492 118" stroke-width="2.4"/>
  </g>
  <!-- Orthogonal Leader Lines + Anchor Dots -->
  <g stroke="#F4F6F9" stroke-opacity="0.52" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round">
    <!-- LT -> left trigger -->
    <path d="M180 74 H292 V106"/>
    <!-- LB -> left bumper -->
    <path d="M180 128 H258 V116"/>
    <!-- Move -> left stick -->
    <path d="M180 218 H338 V207"/>
    <!-- RT -> right trigger -->
    <path d="M580 74 H468 V106"/>
    <!-- RB -> right bumper -->
    <path d="M580 128 H502 V116"/>
    <!-- Y -> top face button -->
    <path d="M580 182 H474 V156"/>
    <!-- X -> left face button -->
    <path d="M580 232 H456 V173"/>
    <!-- B -> right face button -->
    <path d="M580 282 H492 V173"/>
    <!-- A -> bottom face button -->
    <path d="M580 330 H474 V190"/>
  </g>
  <g fill="#F4F6F9">
    <circle cx="292" cy="106" r="3"/><circle cx="258" cy="116" r="3"/><circle cx="338" cy="207" r="3"/>
    <circle cx="468" cy="106" r="3"/><circle cx="502" cy="116" r="3"/>
    <circle cx="474" cy="156" r="3"/><circle cx="456" cy="173" r="3"/><circle cx="492" cy="173" r="3"/><circle cx="474" cy="190" r="3"/>
  </g>
  <!-- Left Callout Pills -->
  <g>
    <rect x="48" y="56" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="72" cy="74" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="72" y="78" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">LT</text>
    <text x="92" y="79" fill="#F4F6F9" font-size="13" font-weight="500">Aim</text>

    <rect x="48" y="110" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="72" cy="128" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="72" y="132" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">LB</text>
    <text x="92" y="133" fill="#F4F6F9" font-size="13" font-weight="500">Tactical</text>

    <rect x="48" y="200" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="72" cy="218" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="72" y="222" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">L</text>
    <text x="92" y="223" fill="#F4F6F9" font-size="13" font-weight="500">Move</text>
  </g>
  <!-- Right Callout Pills -->
  <g>
    <rect x="580" y="56" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="604" cy="74" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="604" y="78" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">RT</text>
    <text x="624" y="79" fill="#F4F6F9" font-size="13" font-weight="500">Fire</text>

    <rect x="580" y="110" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="604" cy="128" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="604" y="132" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">RB</text>
    <text x="624" y="133" fill="#F4F6F9" font-size="13" font-weight="500">Ping</text>

    <rect x="580" y="164" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="604" cy="182" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="604" y="186" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">Y</text>
    <text x="624" y="187" fill="#F4F6F9" font-size="13" font-weight="500">Weapon</text>

    <rect x="580" y="214" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="604" cy="232" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="604" y="236" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">X</text>
    <text x="624" y="237" fill="#F4F6F9" font-size="13" font-weight="500">Reload</text>

    <rect x="580" y="264" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="604" cy="282" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="604" y="286" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">B</text>
    <text x="624" y="287" fill="#F4F6F9" font-size="13" font-weight="500">Crouch</text>

    <rect x="580" y="312" width="132" height="36" rx="18" fill="#191F28" fill-opacity="0.82" stroke="#FFFFFF" stroke-opacity="0.22"/>
    <circle cx="604" cy="330" r="11" fill="none" stroke="#FFFFFF" stroke-opacity="0.55"/>
    <text x="604" y="334" fill="#F4F6F9" font-size="10" font-weight="600" text-anchor="middle">A</text>
    <text x="624" y="335" fill="#F4F6F9" font-size="13" font-weight="500">Jump</text>
  </g>
</svg>"##,
    ),
    // Monochrome vector dual-stick controller outline + orthogonal leader lines WITHOUT baked-in pills
    // so live interactive GPUI callout pills bind directly to InputPlumber profiles (Phase 9).
    (
        "diagrams/gamepad-outline-lines.svg",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 360" fill="none">
  <g stroke="#F4F6F9" stroke-opacity="0.88" stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
    <path d="M278 118 H318 Q332 118 338 128 H422 Q428 118 442 118 H482 Q508 120 520 156 L538 248 Q542 276 516 278 Q498 278 484 256 L454 216 Q446 206 432 206 H328 Q314 206 306 216 L276 256 Q262 278 244 278 Q218 276 222 248 L240 156 Q252 120 278 118 Z"/>
    <rect x="330" y="128" width="100" height="44" rx="10" stroke-opacity="0.45"/>
    <path d="M280 146 h12 v14 h-12 z M280 172 h12 v14 h-12 z M262 160 h14 v12 h-14 z M296 160 h14 v12 h-14 z" stroke-opacity="0.72" stroke-width="1.6"/>
    <circle cx="338" cy="188" r="19" stroke-opacity="0.75"/>
    <circle cx="338" cy="188" r="10" stroke-opacity="0.92"/>
    <circle cx="422" cy="188" r="19" stroke-opacity="0.75"/>
    <circle cx="422" cy="188" r="10" stroke-opacity="0.92"/>
    <circle cx="474" cy="148" r="8" stroke-opacity="0.82"/>
    <circle cx="474" cy="182" r="8" stroke-opacity="0.82"/>
    <circle cx="456" cy="165" r="8" stroke-opacity="0.82"/>
    <circle cx="492" cy="165" r="8" stroke-opacity="0.82"/>
    <path d="M268 118 Q296 102 320 116" stroke-width="2.4"/>
    <path d="M440 116 Q464 102 492 118" stroke-width="2.4"/>
  </g>
  <g stroke="#F4F6F9" stroke-opacity="0.54" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
    <path d="M196 74 H292 V106"/>
    <path d="M196 128 H258 V116"/>
    <path d="M196 218 H338 V207"/>
    <path d="M564 74 H468 V106"/>
    <path d="M564 128 H502 V116"/>
    <path d="M564 182 H474 V156"/>
    <path d="M564 232 H456 V173"/>
    <path d="M564 282 H492 V173"/>
    <path d="M564 330 H474 V190"/>
  </g>
  <g fill="#F4F6F9">
    <circle cx="292" cy="106" r="3.2"/><circle cx="258" cy="116" r="3.2"/><circle cx="338" cy="207" r="3.2"/>
    <circle cx="468" cy="106" r="3.2"/><circle cx="502" cy="116" r="3.2"/>
    <circle cx="474" cy="156" r="3.2"/><circle cx="456" cy="173" r="3.2"/><circle cx="492" cy="173" r="3.2"/><circle cx="474" cy="190" r="3.2"/>
  </g>
</svg>"##,
    ),
];

/// Embedded WebP artwork (decoded natively by `gpui-ce 0.3.0`).
static BINARY_ASSETS: &[(&str, &[u8])] = &[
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

/// GPUI `AssetSource` serving all embedded monochrome icons, brand mark, diagrams, and art.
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

/// Registers `Inter` (with `Noto Sans` fallback) in GPUI's text system.
pub fn register_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("atrium-shell: failed to register embedded fonts: {err}");
    }
}

#[must_use]
pub fn icon(name: &str) -> SharedString {
    SharedString::from(format!("icons/{name}.svg"))
}

/// Returns cached `Arc<gpui::Image>` for embedded WebP artwork and `resvg`-rendered SVGs.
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
            if *key == "branding/atrium-mark.svg" || key.starts_with("diagrams/") {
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
