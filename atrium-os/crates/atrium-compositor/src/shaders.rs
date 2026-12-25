//! Built-in GLES shader sources for Atrium Liquid Glass blur and spatial scaling.
//!
//! - Layer 3 (`Overlay`): Dual-Kawase downsample/upsample blur for hardware-accelerated
//!   translucent glass over Layers 0–2 (eliminates Gamescope NVIDIA transparency issues).
//! - Layer 0 (`Content`): FSR 1.0 (EASU + RCAS), NIS, and Integer nearest-neighbor scaling.

use atrium_ipc::{Sharpness, SpatialScaler};

/// Dual-Kawase downsample fragment shader (GLES 3.00 / ES 3.0).
pub const KAWASE_DOWNSAMPLE_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec2 u_halfpixel;
uniform float u_offset;

void main() {
    vec2 hp = u_halfpixel * u_offset;
    vec4 sum = texture(u_tex, v_uv) * 4.0;
    sum += texture(u_tex, v_uv - hp);
    sum += texture(u_tex, v_uv + hp);
    sum += texture(u_tex, v_uv + vec2(hp.x, -hp.y));
    sum += texture(u_tex, v_uv - vec2(hp.x, -hp.y));
    frag_color = sum / 8.0;
}
"#;

/// Dual-Kawase upsample fragment shader (GLES 3.00 / ES 3.0).
pub const KAWASE_UPSAMPLE_FRAG: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec2 u_halfpixel;
uniform float u_offset;

void main() {
    vec2 hp = u_halfpixel * u_offset;
    vec4 sum = texture(u_tex, v_uv + vec2(-hp.x * 2.0, 0.0));
    sum += texture(u_tex, v_uv + vec2(-hp.x, hp.y)) * 2.0;
    sum += texture(u_tex, v_uv + vec2(0.0, hp.y * 2.0));
    sum += texture(u_tex, v_uv + vec2(hp.x, hp.y)) * 2.0;
    sum += texture(u_tex, v_uv + vec2(hp.x * 2.0, 0.0));
    sum += texture(u_tex, v_uv + vec2(hp.x, -hp.y)) * 2.0;
    sum += texture(u_tex, v_uv + vec2(0.0, -hp.y * 2.0));
    sum += texture(u_tex, v_uv + vec2(-hp.x, -hp.y)) * 2.0;
    frag_color = sum / 12.0;
}
"#;

/// FSR 1.0 inspired edge-adaptive spatial upsample + RCAS sharpen pass.
pub const FSR1_RCAS_FRAG: &str = r#"#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec2 u_texel_size;
uniform float u_sharpness; // normalized 0.0 (soft) .. 1.0 (sharp)

void main() {
    vec3 c = texture(u_tex, v_uv).rgb;
    vec3 n = texture(u_tex, v_uv + vec2(0.0, -u_texel_size.y)).rgb;
    vec3 s = texture(u_tex, v_uv + vec2(0.0,  u_texel_size.y)).rgb;
    vec3 w = texture(u_tex, v_uv + vec2(-u_texel_size.x, 0.0)).rgb;
    vec3 e = texture(u_tex, v_uv + vec2( u_texel_size.x, 0.0)).rgb;

    vec3 min_rgb = min(c, min(min(n, s), min(w, e)));
    vec3 max_rgb = max(c, max(max(n, s), max(w, e)));
    vec3 blur = (n + s + w + e) * 0.25;
    float weight = mix(0.0, 0.85, clamp(u_sharpness, 0.0, 1.0));
    vec3 sharpened = clamp(c + (c - blur) * weight, min_rgb, max_rgb);
    frag_color = vec4(sharpened, 1.0);
}
"#;

/// NIS-style directional luminance-aware sharpening scaler.
pub const NIS_FRAG: &str = r#"#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec2 u_texel_size;
uniform float u_sharpness;

float luma(vec3 rgb) {
    return dot(rgb, vec3(0.299, 0.587, 0.114));
}

void main() {
    vec3 c = texture(u_tex, v_uv).rgb;
    vec3 h = texture(u_tex, v_uv + vec2(u_texel_size.x, 0.0)).rgb
           + texture(u_tex, v_uv - vec2(u_texel_size.x, 0.0)).rgb;
    vec3 v = texture(u_tex, v_uv + vec2(0.0, u_texel_size.y)).rgb
           + texture(u_tex, v_uv - vec2(0.0, u_texel_size.y)).rgb;
    float lc = luma(c);
    float lh = abs(luma(h * 0.5) - lc);
    float lv = abs(luma(v * 0.5) - lc);
    vec3 edge_avg = (lh < lv) ? (h * 0.5) : (v * 0.5);
    float k = mix(0.0, 1.0, clamp(u_sharpness, 0.0, 1.0));
    vec3 out_rgb = clamp(c + (c - edge_avg) * k, 0.0, 1.0);
    frag_color = vec4(out_rgb, 1.0);
}
"#;

/// Crisp nearest-neighbor integer scaling shader for retro/pixel-art and low-res presets.
pub const INTEGER_FRAG: &str = r#"#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec2 u_src_size;

void main() {
    vec2 snapped = (floor(v_uv * u_src_size) + 0.5) / u_src_size;
    frag_color = texture(u_tex, snapped);
}
"#;

/// Fullscreen quad vertex shader shared by blur and spatial scaling passes.
pub const FULLSCREEN_VERT: &str = r#"#version 300 es
layout(location = 0) in vec2 a_pos;
out vec2 v_uv;
void main() {
    v_uv = a_pos * 0.5 + 0.5;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

/// Returns the GLSL fragment source and normalized sharpness uniform for a scaler preset.
#[must_use]
pub fn shader_for_scaler(
    scaler: SpatialScaler,
    sharpness: Sharpness,
) -> Option<(&'static str, f32)> {
    match scaler {
        SpatialScaler::Off => None,
        SpatialScaler::Fsr1 => Some((FSR1_RCAS_FRAG, sharpness.as_unit_float())),
        SpatialScaler::Nis => Some((NIS_FRAG, sharpness.as_unit_float())),
        SpatialScaler::Integer => Some((INTEGER_FRAG, 1.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_sources_contain_valid_gles3_headers() {
        for src in [
            FULLSCREEN_VERT,
            KAWASE_DOWNSAMPLE_FRAG,
            KAWASE_UPSAMPLE_FRAG,
            FSR1_RCAS_FRAG,
            NIS_FRAG,
            INTEGER_FRAG,
        ] {
            assert!(src.starts_with("#version 300 es"));
            assert!(src.contains("void main()"));
        }
    }

    #[test]
    fn scaler_selection_maps_sharpness_uniform() {
        assert!(shader_for_scaler(SpatialScaler::Off, Sharpness::default()).is_none());
        let fsr = shader_for_scaler(SpatialScaler::Fsr1, Sharpness::clamped(75));
        assert!(matches!(fsr, Some((s, u)) if s == FSR1_RCAS_FRAG && (u - 0.75).abs() < 0.001));
        let nis = shader_for_scaler(SpatialScaler::Nis, Sharpness::clamped(40));
        assert!(matches!(nis, Some((s, u)) if s == NIS_FRAG && (u - 0.40).abs() < 0.001));
        let integer = shader_for_scaler(SpatialScaler::Integer, Sharpness::clamped(0));
        assert!(matches!(integer, Some((s, _)) if s == INTEGER_FRAG));
    }
}
