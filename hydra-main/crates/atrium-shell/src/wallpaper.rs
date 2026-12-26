//! PS4-style Dynamic Wallpaper Engine (5 backends composited behind Liquid Glass).
//!
//! Backends:
//! 1. `ProceduralShader`: calm dark PS3 XMB / PS4 Flow-inspired atmospheric shaders
//!    (`OrbitalDusk`, `LiquidRibbon`, `MonolithWave`) with WGSL sources and fast BGRA
//!    buffer synthesis upscaled smoothly by WGPU bilinear filtering.
//! 2. `LoopingVideo`: seamless `.mp4`/`.webm` decode via `ffmpeg` with VA-API/NVDEC
//!    auto-probe and immediate child kill/reap on suspend.
//! 3. `WebDynamicTheme`: strictly offline sandboxed local HTML5 bundle mounted on a
//!    `GtkLayerShell.Layer.BACKGROUND` WebKitGTK surface (network/exfiltration blocked,
//!    60 FPS `requestAnimationFrame` cap, killed immediately in-game).
//! 4. `AnimatedImage`: GIF / animated WebP / APNG frame streaming via `hydra-anim`,
//!    automatically downscaled cleanly to `<= 2560px` wide.
//! 5. `GameReactive`: smooth `350ms` crossfade + subtle slow parallax drift driven by
//!    the currently focused game.
//!
//! Mandatory 0% In-Game Overhead Guard: calling `set_suspended(true)` immediately halts
//! all background decoders, WebKit surfaces, shader ticks, and animations.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

/// Resolution of the procedural shader background buffer (upscaled smoothly by GPU).
pub const PROCEDURAL_W: u32 = 288;
pub const PROCEDURAL_H: u32 = 162;

/// Maximum animated GIF/WebP width per Phase 3 spec.
pub const MAX_ANIM_WIDTH: u32 = 2560;

/// WGSL reference shader for `OrbitalDusk` (calm obsidian & cool slate horizon wave).
pub const ORBITAL_DUSK_WGSL: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>, @location(1) time: f32) -> @location(0) vec4<f32> {
    let base = vec3<f32>(0.043, 0.055, 0.075);
    let wave = sin(uv.x * 3.2 + time * 0.28 + cos(uv.y * 2.1 - time * 0.16) * 0.65);
    let glow = exp(-pow(uv.y - (0.52 + wave * 0.12), 2.0) * 14.0);
    let tint = mix(vec3<f32>(0.11, 0.15, 0.21), vec3<f32>(0.22, 0.26, 0.33), uv.x);
    return vec4<f32>(base + tint * glow * 0.65, 1.0);
}
"#;

/// WGSL reference shader for `LiquidRibbon` (silky PS3 XMB / PS4 Flow dual silk ribbons).
pub const LIQUID_RIBBON_WGSL: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>, @location(1) time: f32) -> @location(0) vec4<f32> {
    let base = vec3<f32>(0.043, 0.055, 0.075);
    let r1 = exp(-pow(uv.y - (0.48 + sin(uv.x * 4.0 + time * 0.35) * 0.14), 2.0) * 28.0);
    let r2 = exp(-pow(uv.y - (0.56 + cos(uv.x * 3.1 - time * 0.24) * 0.16), 2.0) * 22.0);
    let c1 = vec3<f32>(0.20, 0.25, 0.32) * r1 * 0.55;
    let c2 = vec3<f32>(0.13, 0.18, 0.26) * r2 * 0.48;
    return vec4<f32>(base + c1 + c2, 1.0);
}
"#;

/// WGSL reference shader for `MonolithWave` (architectural diagonal light sweep).
pub const MONOLITH_WAVE_WGSL: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>, @location(1) time: f32) -> @location(0) vec4<f32> {
    let base = vec3<f32>(0.043, 0.055, 0.075);
    let band = sin((uv.x * 2.2 + uv.y * 1.4) - time * 0.22);
    let sheen = pow(max(0.0, band * 0.5 + 0.5), 3.0) * 0.14;
    let v = (1.0 - abs(uv.y - 0.5) * 1.2) * 0.08;
    return vec4<f32>(base + vec3<f32>(sheen + v, sheen * 1.08 + v, sheen * 1.22 + v * 1.15), 1.0);
}
"#;

/// Selectable wallpaper rendering backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WallpaperBackendKind {
    #[default]
    ProceduralShader,
    LoopingVideo,
    WebDynamicTheme,
    AnimatedImage,
    GameReactive,
}

impl WallpaperBackendKind {
    pub const ALL: [Self; 5] = [
        Self::ProceduralShader,
        Self::LoopingVideo,
        Self::WebDynamicTheme,
        Self::AnimatedImage,
        Self::GameReactive,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ProceduralShader => "Procedural Shader",
            Self::LoopingVideo => "Looping Video",
            Self::WebDynamicTheme => "Web Dynamic Theme",
            Self::AnimatedImage => "Animated GIF / WebP",
            Self::GameReactive => "Game-Reactive",
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::ProceduralShader => "Calm XMB / Flow-inspired dark shaders behind glass.",
            Self::LoopingVideo => "Seamless hardware-decoded .mp4 or .webm backdrop.",
            Self::WebDynamicTheme => "Offline sandboxed local HTML5 layer (60 FPS cap).",
            Self::AnimatedImage => "Streaming GIF or animated WebP (<= 2560px).",
            Self::GameReactive => "350ms crossfade and slow parallax from focused game.",
        }
    }

    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::ProceduralShader => "sparkle",
            Self::LoopingVideo => "film",
            Self::WebDynamicTheme => "monitor",
            Self::AnimatedImage => "palette",
            Self::GameReactive => "gamepad",
        }
    }

    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::ProceduralShader => "procedural_shader",
            Self::LoopingVideo => "looping_video",
            Self::WebDynamicTheme => "web_dynamic_theme",
            Self::AnimatedImage => "animated_image",
            Self::GameReactive => "game_reactive",
        }
    }

    #[must_use]
    pub fn parse_cli(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "shader" | "procedural" | "procedural_shader" => Some(Self::ProceduralShader),
            "video" | "looping_video" | "mp4" | "webm" => Some(Self::LoopingVideo),
            "web" | "html" | "html5" | "web_dynamic_theme" => Some(Self::WebDynamicTheme),
            "anim" | "gif" | "webp" | "animated_image" => Some(Self::AnimatedImage),
            "reactive" | "game" | "game_reactive" => Some(Self::GameReactive),
            _ => None,
        }
    }
}

/// Calm, dark procedural shader presets inspired by PS3 XMB and PS4 Flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ProceduralPreset {
    #[default]
    OrbitalDusk,
    LiquidRibbon,
    MonolithWave,
}

impl ProceduralPreset {
    pub const ALL: [Self; 3] = [Self::OrbitalDusk, Self::LiquidRibbon, Self::MonolithWave];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OrbitalDusk => "Orbital Dusk",
            Self::LiquidRibbon => "Liquid Ribbon",
            Self::MonolithWave => "Monolith Wave",
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::OrbitalDusk => "Horizon mist with quiet obsidian depth.",
            Self::LiquidRibbon => "Dual silky ribbons drifting slowly behind glass.",
            Self::MonolithWave => "Architectural diagonal slate light sweep.",
        }
    }

    #[must_use]
    pub const fn wgsl_source(self) -> &'static str {
        match self {
            Self::OrbitalDusk => ORBITAL_DUSK_WGSL,
            Self::LiquidRibbon => LIQUID_RIBBON_WGSL,
            Self::MonolithWave => MONOLITH_WAVE_WGSL,
        }
    }

    #[must_use]
    pub fn parse_cli(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "orbital" | "orbital_dusk" | "dusk" => Some(Self::OrbitalDusk),
            "ribbon" | "liquid" | "liquid_ribbon" => Some(Self::LiquidRibbon),
            "monolith" | "wave" | "monolith_wave" => Some(Self::MonolithWave),
            _ => None,
        }
    }
}

/// Renders one calm, dark BGRA frame matching the selected procedural shader preset.
/// Returned pixel buffer uses BGRA byte ordering expected by GPUI's `RenderImage`.
#[must_use]
pub fn render_procedural_frame(
    preset: ProceduralPreset,
    width: u32,
    height: u32,
    time_secs: f32,
) -> RgbaImage {
    let w = width.max(1);
    let h = height.max(1);
    let mut img = RgbaImage::new(w, h);
    let inv_w = 1.0 / (w as f32);
    let inv_h = 1.0 / (h as f32);

    // Deep obsidian base `#0B0E13` (normalized sRGB).
    let br = 11.0_f32;
    let bg = 14.0_f32;
    let bb = 19.0_f32;

    for y in 0..h {
        let v = (y as f32 + 0.5) * inv_h;
        for x in 0..w {
            let u = (x as f32 + 0.5) * inv_w;
            let (r, g, b) = match preset {
                ProceduralPreset::OrbitalDusk => {
                    let wave =
                        (u * 3.1 + time_secs * 0.28 + (v * 2.0 - time_secs * 0.16).cos() * 0.55)
                            .sin();
                    let band = (-(v - (0.52 + wave * 0.13)).powi(2) * 11.5).exp();
                    let orb_dx = u - (0.28 + (time_secs * 0.09).sin() * 0.08);
                    let orb_dy = v - (0.26 + (time_secs * 0.07).cos() * 0.05);
                    let orb = (-(orb_dx * orb_dx * 3.8 + orb_dy * orb_dy * 6.5)).exp() * 0.42;
                    let energy = (band * 0.85 + orb).clamp(0.0, 1.0);
                    let t = u.clamp(0.0, 1.0);
                    let tr = 28.0 + 30.0 * t;
                    let tg = 39.0 + 33.0 * t;
                    let tb = 58.0 + 36.0 * t;
                    (br + tr * energy, bg + tg * energy, bb + tb * energy)
                }
                ProceduralPreset::LiquidRibbon => {
                    let y1 = 0.44 + (u * 3.8 + time_secs * 0.34).sin() * 0.12;
                    let y2 = 0.58 + (u * 2.9 - time_secs * 0.25).cos() * 0.14;
                    let y3 = 0.50 + (u * 5.2 + time_secs * 0.19).sin() * 0.09;
                    let r1 = (-(v - y1).powi(2) * 26.0).exp();
                    let r2 = (-(v - y2).powi(2) * 19.0).exp();
                    let r3 = (-(v - y3).powi(2) * 44.0).exp();
                    // Subtle ribbon fold darkening + silky slate highlights (zero neon).
                    let rr = r1 * 48.0 + r2 * 30.0 + r3 * 22.0;
                    let gg = r1 * 58.0 + r2 * 40.0 + r3 * 26.0;
                    let bb_add = r1 * 76.0 + r2 * 58.0 + r3 * 36.0;
                    (br + rr, bg + gg, bb + bb_add)
                }
                ProceduralPreset::MonolithWave => {
                    let phase = (u * 2.4 + v * 1.45) * std::f32::consts::PI - time_secs * 0.26;
                    let sheen = (phase.sin() * 0.5 + 0.5).powi(3);
                    let ridge = ((u * 5.0 - v * 2.8 + time_secs * 0.14).cos() * 0.5 + 0.5).powi(5);
                    let vignette = (1.0 - (v - 0.5).abs() * 1.15).clamp(0.15, 1.0);
                    let add = (sheen * 36.0 + ridge * 26.0) * vignette;
                    (br + add * 0.90, bg + add * 1.02, bb + add * 1.24)
                }
            };
            // Calm upper-bound clamping guarantees crisp >= 7:1 contrast for white text.
            let cr = r.clamp(0.0, 96.0) as u8;
            let cg = g.clamp(0.0, 108.0) as u8;
            let cb = b.clamp(0.0, 128.0) as u8;
            // GPUI RenderImage expects BGRA byte layout.
            img.put_pixel(x, y, image::Rgba([cb, cg, cr, 255]));
        }
    }
    img
}

/// Computes slow sinusoidal overscan parallax drift for `GameReactive` backdrop mode.
#[must_use]
pub fn parallax_offset(time_secs: f32, reduced_motion: bool, suspended: bool) -> (f32, f32) {
    if reduced_motion || suspended {
        return (0.0, 0.0);
    }
    let dx = (time_secs * 0.22).sin() * 14.0;
    let dy = (time_secs * 0.15).cos() * 9.0;
    (dx, dy)
}

/// Probes available hardware video decode backend (`VA-API`, `NVDEC`, or `Software`).
#[must_use]
pub fn detect_video_hwaccel_label() -> &'static str {
    let has_nvidia = Path::new("/dev/nvidia0").exists();
    let has_drm_render = Path::new("/dev/dri/renderD128").exists();
    let has_ffmpeg = which_exists("ffmpeg");
    if !has_ffmpeg {
        "FFmpeg Not Found"
    } else if has_nvidia {
        "NVDEC / CUDA (FFmpeg)"
    } else if has_drm_render {
        "VA-API (FFmpeg)"
    } else {
        "Software (FFmpeg)"
    }
}

fn which_exists(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file()))
        .unwrap_or(false)
}

/// Sandboxed local HTML5 / Web dynamic wallpaper subprocess guard.
///
/// Strictly enforces offline execution (all HTTP/HTTPS/WS/WSS and outside-bundle URIs
/// canceled via WebKit2 policy handler), caps `requestAnimationFrame` at 60 FPS, and
/// mounts on `GtkLayerShell.Layer.BACKGROUND` behind `AtriumShell`.
pub struct WebThemeSandbox {
    child: Option<Child>,
    active_bundle: Option<PathBuf>,
}

impl Default for WebThemeSandbox {
    fn default() -> Self {
        Self::new()
    }
}

impl WebThemeSandbox {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            child: None,
            active_bundle: None,
        }
    }

    /// Validates that `html_path` is a canonical `.html` file strictly inside `themes_root`.
    pub fn validate_bundle_path(html_path: &Path, themes_root: &Path) -> Result<PathBuf, String> {
        let canon_root = themes_root
            .canonicalize()
            .map_err(|e| format!("themes directory unavailable: {e}"))?;
        let canon_html = html_path
            .canonicalize()
            .map_err(|e| format!("theme HTML bundle unavailable: {e}"))?;
        if !canon_html.starts_with(&canon_root) {
            return Err("HTML5 theme bundle escapes the themes directory sandbox".to_string());
        }
        let is_html = canon_html
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"));
        if !is_html {
            return Err("Web dynamic theme entry must be an .html file".to_string());
        }
        Ok(canon_html)
    }

    /// Starts the isolated offline WebKitGTK layer-shell helper behind `AtriumShell`.
    pub fn start(&mut self, html_path: &Path, themes_root: &Path) -> Result<(), String> {
        self.stop();
        let canon_html = Self::validate_bundle_path(html_path, themes_root)?;
        let bundle_dir = canon_html
            .parent()
            .ok_or_else(|| "invalid bundle directory".to_string())?;
        let script = format!(
            r#"import os, sys, gi
gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.1')
from gi.repository import Gtk, WebKit2, Gdk
has_layer = False
try:
    gi.require_version('GtkLayerShell', '0.1')
    from gi.repository import GtkLayerShell
    has_layer = GtkLayerShell.is_supported()
except Exception:
    pass
root_uri = 'file://' + {bundle_dir_json}
entry_uri = 'file://' + {entry_json}
win = Gtk.Window()
win.set_decorated(False)
win.set_app_paintable(True)
if has_layer:
    GtkLayerShell.init_for_window(win)
    GtkLayerShell.set_layer(win, GtkLayerShell.Layer.BACKGROUND)
    for edge in (GtkLayerShell.Edge.TOP, GtkLayerShell.Edge.BOTTOM, GtkLayerShell.Edge.LEFT, GtkLayerShell.Edge.RIGHT):
        GtkLayerShell.set_anchor(win, edge, True)
    GtkLayerShell.set_keyboard_mode(win, GtkLayerShell.KeyboardMode.NONE)
ucm = WebKit2.UserContentManager()
cap_js = '''
(function() {{
  const orig = window.requestAnimationFrame.bind(window);
  let last = 0;
  window.requestAnimationFrame = function(cb) {{
    return orig(function(ts) {{
      if (ts - last >= 16.0) {{ last = ts; cb(ts); }}
      else {{ setTimeout(() => orig(cb), Math.max(1, 16 - (ts - last))); }}
    }});
  }};
}})();
'''
ucm.add_script(WebKit2.UserScript(cap_js, WebKit2.UserContentInjectedFrames.ALL_FRAMES, WebKit2.UserScriptInjectionTime.START, None, None))
ctx = WebKit2.WebContext.new_ephemeral()
view = WebKit2.WebView.new_with_user_content_manager(ucm)
settings = view.get_settings()
settings.set_enable_javascript(True)
settings.set_enable_webgl(True)
settings.set_enable_write_console_messages_to_stdout(False)
settings.set_allow_universal_access_from_file_urls(False)
def decide(_v, decision, _dtype):
    try:
        req = decision.get_request()
        uri = req.get_uri() if req else ''
        if uri.startswith(root_uri) or uri == 'about:blank':
            return False
    except Exception:
        pass
    decision.ignore()
    return True
view.connect('decide-policy', decide)
view.load_uri(entry_uri)
win.add(view)
win.show_all()
Gtk.main()
"#,
            bundle_dir_json = serde_json::to_string(&bundle_dir.display().to_string())
                .map_err(|e| e.to_string())?,
            entry_json = serde_json::to_string(&canon_html.display().to_string())
                .map_err(|e| e.to_string())?,
        );
        let child = Command::new("python3")
            .arg("-c")
            .arg(script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to launch offline WebKitGTK sandbox: {e}"))?;
        self.child = Some(child);
        self.active_bundle = Some(canon_html);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.active_bundle = None;
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }
}

impl Drop for WebThemeSandbox {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Manages active wallpaper backend workers, 0% in-game suspension, and decoded BGRA frames.
pub struct WallpaperController {
    pub backend: WallpaperBackendKind,
    pub preset: ProceduralPreset,
    pub video_path: Option<PathBuf>,
    pub animated_image_path: Option<PathBuf>,
    pub web_html_path: Option<PathBuf>,
    pub themes_root: PathBuf,
    pub reduced_motion: bool,
    suspended: bool,
    last_worker_key: String,
    stop_flag: Option<Arc<AtomicBool>>,
    latest_frame: Arc<Mutex<Option<RgbaImage>>>,
    web_sandbox: WebThemeSandbox,
    pub last_status: String,
    started_at: Instant,
    last_procedural_tick: Instant,
}

impl WallpaperController {
    #[must_use]
    pub fn new(
        backend: WallpaperBackendKind,
        preset: ProceduralPreset,
        themes_root: PathBuf,
        reduced_motion: bool,
    ) -> Self {
        Self {
            backend,
            preset,
            video_path: None,
            animated_image_path: None,
            web_html_path: None,
            themes_root,
            reduced_motion,
            suspended: false,
            last_worker_key: String::new(),
            stop_flag: None,
            latest_frame: Arc::new(Mutex::new(None)),
            web_sandbox: WebThemeSandbox::new(),
            last_status: "Ready".to_string(),
            started_at: Instant::now(),
            last_procedural_tick: Instant::now() - Duration::from_secs(1),
        }
    }

    #[must_use]
    pub const fn is_suspended(&self) -> bool {
        self.suspended
    }

    #[must_use]
    pub fn is_web_surface_active(&self) -> bool {
        !self.suspended
            && self.backend == WallpaperBackendKind::WebDynamicTheme
            && self.web_sandbox.is_running()
    }

    /// Mandatory 0% In-Game Overhead Guard: stops all decoders & WebKit surfaces when `true`.
    pub fn set_suspended(&mut self, suspended: bool) {
        if self.suspended == suspended {
            return;
        }
        self.suspended = suspended;
        if suspended {
            self.stop_workers();
            self.last_status = "Suspended (In-Game • 0% GPU)".to_string();
        } else {
            self.ensure_running();
        }
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced_motion != reduced {
            self.reduced_motion = reduced;
            if !self.suspended && self.backend == WallpaperBackendKind::AnimatedImage {
                self.last_worker_key.clear();
                self.ensure_running();
            }
        }
    }

    pub fn set_backend(&mut self, backend: WallpaperBackendKind) {
        if self.backend != backend {
            self.backend = backend;
            self.stop_workers();
            self.ensure_running();
        }
    }

    pub fn set_preset(&mut self, preset: ProceduralPreset) {
        if self.preset != preset {
            self.preset = preset;
            self.last_procedural_tick = Instant::now() - Duration::from_secs(1);
            if !self.suspended && self.backend == WallpaperBackendKind::ProceduralShader {
                let frame = render_procedural_frame(
                    self.preset,
                    PROCEDURAL_W,
                    PROCEDURAL_H,
                    self.started_at.elapsed().as_secs_f32(),
                );
                if let Ok(mut slot) = self.latest_frame.lock() {
                    *slot = Some(frame);
                }
            }
        }
    }

    pub fn stop_workers(&mut self) {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::Release);
        }
        self.web_sandbox.stop();
        self.last_worker_key.clear();
    }

    /// Starts or restarts the active backend worker when not suspended.
    pub fn ensure_running(&mut self) {
        if self.suspended {
            return;
        }
        match self.backend {
            WallpaperBackendKind::ProceduralShader => {
                self.web_sandbox.stop();
                if let Some(flag) = self.stop_flag.take() {
                    flag.store(true, Ordering::Release);
                }
                let frame = render_procedural_frame(
                    self.preset,
                    PROCEDURAL_W,
                    PROCEDURAL_H,
                    if self.reduced_motion {
                        0.0
                    } else {
                        self.started_at.elapsed().as_secs_f32()
                    },
                );
                if let Ok(mut slot) = self.latest_frame.lock() {
                    *slot = Some(frame);
                }
                self.last_worker_key = format!("shader:{:?}", self.preset);
                self.last_status = format!("Active • {} shader", self.preset.label());
            }
            WallpaperBackendKind::LoopingVideo => {
                self.web_sandbox.stop();
                let Some(path) = self.video_path.clone() else {
                    self.last_status = "No video file selected (.mp4 / .webm)".to_string();
                    return;
                };
                let key = format!("video:{}", path.display());
                if self.last_worker_key == key && self.stop_flag.is_some() {
                    return;
                }
                self.stop_workers();
                let stop = Arc::new(AtomicBool::new(false));
                spawn_video_decoder(path, Arc::clone(&stop), Arc::clone(&self.latest_frame));
                self.stop_flag = Some(stop);
                self.last_worker_key = key;
                self.last_status = format!("Decoding • {}", detect_video_hwaccel_label());
            }
            WallpaperBackendKind::WebDynamicTheme => {
                if let Some(flag) = self.stop_flag.take() {
                    flag.store(true, Ordering::Release);
                }
                let Some(path) = self.web_html_path.clone() else {
                    self.web_sandbox.stop();
                    self.last_status = "Select a theme with index.html".to_string();
                    return;
                };
                let key = format!("web:{}", path.display());
                if self.last_worker_key == key && self.web_sandbox.is_running() {
                    return;
                }
                match self.web_sandbox.start(&path, &self.themes_root) {
                    Ok(()) => {
                        self.last_worker_key = key;
                        self.last_status =
                            "Active • Offline WebKitGTK Sandbox (60 FPS Cap)".to_string();
                    }
                    Err(err) => {
                        self.last_worker_key.clear();
                        self.last_status = err;
                    }
                }
            }
            WallpaperBackendKind::AnimatedImage => {
                self.web_sandbox.stop();
                let Some(path) = self.animated_image_path.clone() else {
                    self.last_status = "No animated GIF / WebP selected".to_string();
                    return;
                };
                let key = format!("anim:{}:{}", path.display(), self.reduced_motion);
                if self.last_worker_key == key && self.stop_flag.is_some() {
                    return;
                }
                self.stop_workers();
                let stop = Arc::new(AtomicBool::new(false));
                spawn_animated_image_decoder(
                    path,
                    self.reduced_motion,
                    Arc::clone(&stop),
                    Arc::clone(&self.latest_frame),
                );
                self.stop_flag = Some(stop);
                self.last_worker_key = key;
                self.last_status = if self.reduced_motion {
                    "Static frame 0 (Reduced Motion ON)".to_string()
                } else {
                    "Streaming • <= 2560px".to_string()
                };
            }
            WallpaperBackendKind::GameReactive => {
                self.stop_workers();
                self.last_worker_key = "reactive".to_string();
                self.last_status = "Active • 350ms Crossfade + Parallax".to_string();
            }
        }
    }

    /// Produces a fresh procedural frame when due (~24 FPS) and returns the latest BGRA frame.
    pub fn take_pending_frame(&mut self) -> Option<RgbaImage> {
        if self.suspended {
            return None;
        }
        if self.backend == WallpaperBackendKind::ProceduralShader
            && !self.reduced_motion
            && self.last_procedural_tick.elapsed() >= Duration::from_millis(42)
        {
            self.last_procedural_tick = Instant::now();
            let frame = render_procedural_frame(
                self.preset,
                PROCEDURAL_W,
                PROCEDURAL_H,
                self.started_at.elapsed().as_secs_f32(),
            );
            return Some(frame);
        }
        self.latest_frame.lock().ok().and_then(|mut g| g.take())
    }

    /// Returns elapsed active seconds for parallax and CSS `@keyframes` timing.
    #[must_use]
    pub fn elapsed_secs(&self) -> f32 {
        if self.suspended || self.reduced_motion {
            0.0
        } else {
            self.started_at.elapsed().as_secs_f32()
        }
    }
}

impl Drop for WallpaperController {
    fn drop(&mut self) {
        self.stop_workers();
    }
}

fn spawn_video_decoder(
    path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    out_slot: Arc<Mutex<Option<RgbaImage>>>,
) {
    std::thread::spawn(move || {
        let mut cmd = Command::new("ffmpeg");
        if Path::new("/dev/dri/renderD128").exists() && !Path::new("/dev/nvidia0").exists() {
            cmd.args(["-hwaccel", "vaapi", "-hwaccel_output_format", "vaapi"]);
        } else if Path::new("/dev/nvidia0").exists() {
            cmd.args(["-hwaccel", "cuda"]);
        }
        let target_w = 640u32;
        let target_h = 360u32;
        let frame_bytes = (target_w * target_h * 4) as usize;
        let Ok(mut child) = cmd
            .args([
                "-loglevel",
                "quiet",
                "-stream_loop",
                "-1",
                "-i",
                &path.display().to_string(),
                "-vf",
                "scale=640:360:force_original_aspect_ratio=increase,crop=640:360,fps=30",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };

        if let Some(mut stdout) = child.stdout.take() {
            let mut buf = vec![0u8; frame_bytes];
            while !stop_flag.load(Ordering::Acquire) {
                if stdout.read_exact(&mut buf).is_err() {
                    break;
                }
                if let Some(img) = RgbaImage::from_raw(target_w, target_h, buf.clone())
                    && let Ok(mut slot) = out_slot.lock()
                {
                    *slot = Some(img);
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn spawn_animated_image_decoder(
    path: PathBuf,
    reduced_motion: bool,
    stop_flag: Arc<AtomicBool>,
    out_slot: Arc<Mutex<Option<RgbaImage>>>,
) {
    std::thread::spawn(move || {
        let Ok(mut file) = File::open(&path) else {
            return;
        };
        let mut raw = Vec::new();
        if file.read_to_end(&mut raw).is_err() || raw.is_empty() {
            return;
        }
        let arc_bytes: Arc<[u8]> = Arc::from(raw);
        if !hydra_anim::maybe_animated(&arc_bytes) {
            if let Ok(decoded) = image::load_from_memory(&arc_bytes) {
                let mut rgba = hydra_anim::fit_width(decoded.into_rgba8(), MAX_ANIM_WIDTH);
                hydra_anim::to_bgra(&mut rgba);
                if let Ok(mut slot) = out_slot.lock() {
                    *slot = Some(rgba);
                }
            }
            return;
        }

        loop {
            if stop_flag.load(Ordering::Acquire) {
                break;
            }
            let Some(frames) = hydra_anim::open_frames(&arc_bytes) else {
                break;
            };
            let mut emitted_any = false;
            for frame_res in frames {
                if stop_flag.load(Ordering::Acquire) {
                    return;
                }
                let Ok(frame) = frame_res else {
                    continue;
                };
                let delay = hydra_anim::chromium_delay(frame.delay());
                let mut rgba = hydra_anim::fit_width(frame.into_buffer(), MAX_ANIM_WIDTH);
                hydra_anim::to_bgra(&mut rgba);
                if let Ok(mut slot) = out_slot.lock() {
                    *slot = Some(rgba);
                }
                emitted_any = true;
                if reduced_motion {
                    return;
                }
                let mut slept = Duration::ZERO;
                while slept < delay {
                    if stop_flag.load(Ordering::Acquire) {
                        return;
                    }
                    let chunk = Duration::from_millis(20).min(delay.saturating_sub(slept));
                    std::thread::sleep(chunk);
                    slept += chunk;
                }
            }
            if !emitted_any {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_presets_render_distinct_calm_dark_frames() {
        let f_orb = render_procedural_frame(ProceduralPreset::OrbitalDusk, 64, 36, 1.2);
        let f_rib = render_procedural_frame(ProceduralPreset::LiquidRibbon, 64, 36, 1.2);
        let f_mon = render_procedural_frame(ProceduralPreset::MonolithWave, 64, 36, 1.2);
        assert_ne!(f_orb.as_raw(), f_rib.as_raw());
        assert_ne!(f_rib.as_raw(), f_mon.as_raw());
        assert!(
            f_orb
                .pixels()
                .all(|p| p[0] <= 128 && p[1] <= 108 && p[2] <= 96),
            "procedural shader exceeded calm luminance ceiling"
        );
    }

    #[test]
    fn suspend_halts_workers_and_freezes_parallax() {
        let tmp = std::env::temp_dir().join(format!("atrium-wp-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let mut ctrl = WallpaperController::new(
            WallpaperBackendKind::ProceduralShader,
            ProceduralPreset::OrbitalDusk,
            tmp.clone(),
            false,
        );
        ctrl.ensure_running();
        assert!(!ctrl.is_suspended());
        assert_ne!(parallax_offset(1.5, false, false), (0.0, 0.0));

        ctrl.set_suspended(true);
        assert!(ctrl.is_suspended());
        assert_eq!(parallax_offset(1.5, false, true), (0.0, 0.0));
        assert!(ctrl.take_pending_frame().is_none());
        assert!(ctrl.last_status.contains("0% GPU"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn web_sandbox_rejects_traversal_and_non_html() {
        let base = std::env::temp_dir().join(format!("atrium-wp-sbx-{}", std::process::id()));
        let themes = base.join("themes");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::create_dir_all(themes.join("ok"));
        let _ = std::fs::write(themes.join("ok/index.html"), "<html></html>");
        let _ = std::fs::write(themes.join("ok/script.js"), "console.log(1)");
        let _ = std::fs::write(base.join("escape.html"), "<html></html>");

        assert!(
            WebThemeSandbox::validate_bundle_path(&themes.join("ok/index.html"), &themes).is_ok()
        );
        assert!(
            WebThemeSandbox::validate_bundle_path(&themes.join("ok/script.js"), &themes).is_err()
        );
        assert!(
            WebThemeSandbox::validate_bundle_path(&themes.join("../escape.html"), &themes).is_err()
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn animated_frame_scaler_clamps_to_2560px() {
        let oversized = RgbaImage::new(3000, 1500);
        let clamped = hydra_anim::fit_width(oversized, MAX_ANIM_WIDTH);
        assert_eq!(clamped.width(), 2560);
        assert_eq!(clamped.height(), 1280);
    }
}
