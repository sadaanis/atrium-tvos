//! "Finish on Phone" QR code SVG generator for Epic checkout modal headers.

use qrcode::QrCode;
use qrcode::render::svg;

/// Renders a crisp cyan-on-obsidian SVG QR code encoding `url`.
pub fn render_phone_qr_svg(url: &str, size_px: u32) -> Result<String, String> {
    let code = QrCode::new(url.as_bytes()).map_err(|e| format!("QR encode failed: {e}"))?;
    let svg = code
        .render::<svg::Color>()
        .min_dimensions(size_px, size_px)
        .dark_color(svg::Color("#00E5FF"))
        .light_color(svg::Color("#07080D"))
        .build();
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_svg_qr_for_epic_url() {
        let svg = render_phone_qr_svg("https://store.epicgames.com/en-US/p/test-game", 160);
        assert!(svg.is_ok());
        if let Ok(text) = svg {
            assert!(text.contains("<svg"));
            assert!(text.contains("#00E5FF"));
        }
    }
}
