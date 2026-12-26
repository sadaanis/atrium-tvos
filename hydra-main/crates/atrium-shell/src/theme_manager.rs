//! Hydra-compatible CSS theme discovery, compilation, import, custom fonts, and sound playback.
//!
//! Leverages the workspace's `hydra-theme` CSS engine (`var()`, `calc()`, `min()`, `max()`,
//! `clamp()`, `!important`, colors, borders, `url()`, `linear-gradient()`, `radial-gradient()`,
//! `filter: blur()`, `backdrop-filter: blur()` clamped to `<= 40px`, custom fonts, and
//! `@keyframes` animations auto-paused when `reduced_motion` is ON).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use hydra_theme::values::Color as CssColor;
use hydra_theme::{State, ThemeStyles};
use serde::{Deserialize, Serialize};

use crate::wallpaper::{ProceduralPreset, WallpaperBackendKind};

/// Hard backdrop blur ceiling matching our patched `gpui-ce 0.3.0` + `gpui_ce_wgpu` pipeline.
pub const MAX_CSS_BLUR_PX: f32 = 40.0;

/// Persisted appearance configuration (`$XDG_CONFIG_HOME/atrium/appearance.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceConfig {
    pub active_theme_id: String,
    pub wallpaper_kind: WallpaperBackendKind,
    pub shader_preset: ProceduralPreset,
    pub video_path: Option<String>,
    pub animated_image_path: Option<String>,
    pub web_theme_id: Option<String>,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            active_theme_id: "atrium-default".to_string(),
            wallpaper_kind: WallpaperBackendKind::ProceduralShader,
            shader_preset: ProceduralPreset::OrbitalDusk,
            video_path: None,
            animated_image_path: None,
            web_theme_id: None,
        }
    }
}

/// Returns `$XDG_DATA_HOME/atrium/themes` (fallback `~/.local/share/atrium/themes`).
#[must_use]
pub fn themes_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("themes");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("atrium")
        .join("themes")
}

/// Returns `$XDG_CONFIG_HOME/atrium/appearance.json`.
#[must_use]
pub fn appearance_config_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("appearance.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join(".config")
        .join("atrium")
        .join("appearance.json")
}

/// Loads `AppearanceConfig`, falling back gracefully to defaults on missing/corrupt files.
#[must_use]
pub fn load_appearance_config(path: &Path) -> AppearanceConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Atomically persists `AppearanceConfig` via `.tmp` + `rename`.
pub fn save_appearance_config(path: &Path, cfg: &AppearanceConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create config dir: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(cfg)
        .map_err(|e| format!("failed to serialize appearance config: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("failed to write temp appearance config: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("failed to commit appearance config: {e}"))
}

/// Discovered built-in or user-installed theme bundle.
#[derive(Debug, Clone)]
pub struct DiscoveredTheme {
    pub id: String,
    pub name: String,
    pub is_builtin: bool,
    pub dir: Option<PathBuf>,
    pub css_path: Option<PathBuf>,
    pub html_path: Option<PathBuf>,
    pub preview_image: Option<PathBuf>,
    pub achievement_sound: Option<PathBuf>,
    pub font_files: Vec<PathBuf>,
    pub css_code: String,
    pub swatch_bg: u32,
    pub swatch_card: u32,
    pub swatch_accent: u32,
}

/// Typed RGBA value extracted from CSS (alpha in `0..=255`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaU8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaU8 {
    #[must_use]
    pub fn from_css(c: CssColor) -> Self {
        Self {
            r: (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            a: (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }

    #[must_use]
    pub const fn to_argb_u32_rgba(self) -> u32 {
        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | (self.a as u32)
    }
}

/// Compiled visual overrides produced by running a theme's CSS through `hydra-theme`.
#[derive(Debug, Clone, Default)]
pub struct CompiledThemeCss {
    pub surface_bg: Option<RgbaU8>,
    pub surface_card: Option<RgbaU8>,
    pub surface_chrome: Option<RgbaU8>,
    pub border_card: Option<RgbaU8>,
    pub text_primary: Option<RgbaU8>,
    pub text_secondary: Option<RgbaU8>,
    pub backdrop_blur_px: Option<f32>,
    pub filter_blur_px: Option<f32>,
    pub font_family: Option<String>,
    pub bg_image_url: Option<String>,
    pub css_rule_count: usize,
    pub has_animations: bool,
    pub keyframes_active: bool,
}

/// Built-in `Obsidian Frost` Hydra CSS theme showcasing `var()`, `calc()`, `clamp()`,
/// `linear-gradient()`, and clamped `backdrop-filter: blur(32px)`.
pub const OBSIDIAN_FROST_CSS: &str = r#"
:root {
  --atrium-base-blur: 24px;
  --atrium-card-alpha: 0.72;
  --atrium-bg: rgba(9, 12, 17, 0.96);
  --atrium-card: rgba(20, 26, 36, var(--atrium-card-alpha));
  --atrium-chrome: rgba(11, 15, 22, 0.84);
  --atrium-border: rgba(226, 234, 248, 0.16);
  --atrium-text: #f7f9fc;
  --atrium-blur: clamp(18px, calc(var(--atrium-base-blur) + 8px), 40px);
}
body {
  background-color: var(--atrium-bg);
  color: var(--atrium-text);
}
.sidebar {
  background: linear-gradient(155deg, rgba(24, 32, 46, 0.78), rgba(14, 19, 27, 0.74));
  border: 1px solid var(--atrium-border);
  backdrop-filter: blur(32px);
}
.header {
  background-color: var(--atrium-chrome);
  border-color: var(--atrium-border);
  backdrop-filter: blur(28px);
}
"#;

/// Built-in `Midnight Slate` Hydra CSS theme featuring `radial-gradient()` and subtle `@keyframes`.
pub const MIDNIGHT_SLATE_CSS: &str = r#"
:root {
  --atrium-bg: rgba(10, 14, 22, 0.95);
  --atrium-card: rgba(22, 30, 44, 0.66);
  --atrium-chrome: rgba(13, 18, 28, 0.80);
  --atrium-border: rgba(198, 214, 238, 0.18);
  --atrium-text: #eef3fa;
  --atrium-blur: 28px;
}
@keyframes atrium-breathe {
  0% { opacity: 0.96; }
  50% { opacity: 1.0; }
  100% { opacity: 0.96; }
}
body {
  background-color: var(--atrium-bg);
  color: var(--atrium-text);
}
.sidebar {
  background: radial-gradient(circle at top left, rgba(36, 48, 68, 0.72), rgba(15, 22, 34, 0.68));
  border: 1px solid var(--atrium-border);
  backdrop-filter: blur(28px);
  animation: atrium-breathe 6s ease-in-out infinite;
}
.header {
  background-color: var(--atrium-chrome);
  backdrop-filter: blur(24px);
}
"#;

/// Returns the 3 always-available built-in Atrium themes.
#[must_use]
pub fn builtin_themes() -> Vec<DiscoveredTheme> {
    vec![
        DiscoveredTheme {
            id: "atrium-default".to_string(),
            name: "Atrium Smoked Glass".to_string(),
            is_builtin: true,
            dir: None,
            css_path: None,
            html_path: None,
            preview_image: None,
            achievement_sound: None,
            font_files: Vec::new(),
            css_code: String::new(),
            swatch_bg: 0x0b0e13,
            swatch_card: 0x1d2532,
            swatch_accent: 0xf4f6f9,
        },
        DiscoveredTheme {
            id: "obsidian-frost".to_string(),
            name: "Obsidian Frost".to_string(),
            is_builtin: true,
            dir: None,
            css_path: None,
            html_path: None,
            preview_image: None,
            achievement_sound: None,
            font_files: Vec::new(),
            css_code: OBSIDIAN_FROST_CSS.to_string(),
            swatch_bg: 0x090c11,
            swatch_card: 0x141a24,
            swatch_accent: 0xe2eaf8,
        },
        DiscoveredTheme {
            id: "midnight-slate".to_string(),
            name: "Midnight Slate".to_string(),
            is_builtin: true,
            dir: None,
            css_path: None,
            html_path: None,
            preview_image: None,
            achievement_sound: None,
            font_files: Vec::new(),
            css_code: MIDNIGHT_SLATE_CSS.to_string(),
            swatch_bg: 0x0a0e16,
            swatch_card: 0x161e2c,
            swatch_accent: 0xc6d6ee,
        },
    ]
}

/// Discovers built-in themes plus user themes installed under `root` (`theme.css` / `index.html`).
#[must_use]
pub fn discover_themes(root: &Path) -> Vec<DiscoveredTheme> {
    let mut themes = builtin_themes();
    let Ok(entries) = fs::read_dir(root) else {
        return themes;
    };
    let mut user_themes: Vec<DiscoveredTheme> = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let css_path = {
            let p = dir.join("theme.css");
            p.is_file().then_some(p)
        };
        let html_path = {
            let p = dir.join("index.html");
            p.is_file().then_some(p)
        };
        if css_path.is_none() && html_path.is_none() {
            continue;
        }
        let slug = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("custom-theme")
            .to_string();
        let display_name = slug
            .split(['-', '_'])
            .filter(|p| !p.is_empty())
            .map(|word| {
                let mut ch = word.chars();
                match ch.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), ch.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let preview_image = [
            "screenshot.webp",
            "screenshot.png",
            "preview.webp",
            "preview.png",
        ]
        .into_iter()
        .map(|f| dir.join(f))
        .find(|p| p.is_file());
        let achievement_sound = [
            "achievement.mp3",
            "achievement.ogg",
            "achievement.wav",
            "achievement.m4a",
        ]
        .into_iter()
        .map(|f| dir.join(f))
        .find(|p| p.is_file());
        let font_files = collect_font_files(&dir);
        let css_code = css_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();
        let compiled = compile_hydra_css(&css_code, false);
        let swatch_bg = compiled.surface_bg.map_or(0x0b0e13, |c| {
            ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
        });
        let swatch_card = compiled.surface_card.map_or(0x1b222e, |c| {
            ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
        });
        let swatch_accent = compiled.text_primary.map_or(0xf4f6f9, |c| {
            ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
        });
        user_themes.push(DiscoveredTheme {
            id: slug,
            name: if display_name.is_empty() {
                "Custom Theme".to_string()
            } else {
                display_name
            },
            is_builtin: false,
            dir: Some(dir),
            css_path,
            html_path,
            preview_image,
            achievement_sound,
            font_files,
            css_code,
            swatch_bg,
            swatch_card,
            swatch_accent,
        });
    }
    user_themes.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    themes.extend(user_themes);
    themes
}

fn collect_font_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for base in [dir.to_path_buf(), dir.join("fonts")] {
        let Ok(entries) = fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                    matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "woff")
                })
            {
                out.push(p);
            }
        }
    }
    out
}

/// Parses `:root { --var: val; }` custom properties as a clean supplement for `--atrium-*` tokens.
fn extract_root_custom_props(css_code: &str) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    let lower = css_code.to_ascii_lowercase();
    let mut search = 0usize;
    while let Some(pos) = lower[search..].find(":root") {
        let abs = search + pos;
        let Some(open_rel) = css_code[abs..].find('{') else {
            break;
        };
        let body_start = abs + open_rel + 1;
        let Some(close_rel) = css_code[body_start..].find('}') else {
            break;
        };
        let body = &css_code[body_start..body_start + close_rel];
        for decl in body.split(';') {
            if let Some((k, v)) = decl.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                if key.starts_with("--") && !val.is_empty() {
                    let clean = val.replace("!important", "").trim().to_string();
                    vars.insert(key.to_string(), clean);
                }
            }
        }
        search = body_start + close_rel + 1;
    }
    vars
}

fn resolve_var_value(raw: &str, vars: &HashMap<String, String>, depth: usize) -> String {
    if depth >= 6 {
        return raw.to_string();
    }
    let mut out = raw.to_string();
    while let Some(start) = out.find("var(") {
        let rest = &out[start + 4..];
        let mut parens = 1i32;
        let mut end_rel = None;
        for (idx, ch) in rest.char_indices() {
            match ch {
                '(' => parens += 1,
                ')' => {
                    parens -= 1;
                    if parens == 0 {
                        end_rel = Some(idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end_rel else {
            break;
        };
        let inner = &rest[..end];
        let (name, fallback) = inner
            .split_once(',')
            .map_or((inner.trim(), ""), |(a, b)| (a.trim(), b.trim()));
        let replacement = vars
            .get(name)
            .map(|v| resolve_var_value(v, vars, depth + 1))
            .unwrap_or_else(|| resolve_var_value(fallback, vars, depth + 1));
        out.replace_range(start..start + 4 + end + 1, &replacement);
    }
    out
}

/// Compiles Hydra-compatible CSS via `hydra-theme` into typed Atrium surface overrides.
#[must_use]
pub fn compile_hydra_css(css_code: &str, reduced_motion: bool) -> CompiledThemeCss {
    if css_code.trim().is_empty() {
        return CompiledThemeCss::default();
    }
    hydra_theme::css::set_reduced_motion(reduced_motion);
    let sheet = hydra_theme::css::parse(css_code);
    let styles = ThemeStyles::compute(&sheet);
    let has_animations = !sheet.keyframes.is_empty() || css_code.contains("@keyframes");
    let css_rule_count = sheet.rules.len();

    let body_style = styles.get("body", State::Normal);
    let sidebar_style = styles.get("sidebar", State::Normal);
    let header_style = styles.get("header", State::Normal);

    let root_vars = extract_root_custom_props(css_code);
    let parse_var_color = |name: &str| -> Option<RgbaU8> {
        let raw = root_vars.get(name)?;
        let resolved = resolve_var_value(raw, &root_vars, 0);
        hydra_theme::values::parse_color(&resolved).map(RgbaU8::from_css)
    };
    let parse_var_blur = |name: &str| -> Option<f32> {
        let raw = root_vars.get(name)?;
        let resolved = resolve_var_value(raw, &root_vars, 0);
        // Extract numeric px inside `clamp(...)` or plain `<n>px`.
        if let Some(val) = hydra_theme::values::parse_length_px(&resolved, 16.0) {
            return Some(val.clamp(0.0, MAX_CSS_BLUR_PX));
        }
        resolved
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .filter_map(|t| t.parse::<f32>().ok())
            .next_back()
            .map(|v| v.clamp(0.0, MAX_CSS_BLUR_PX))
    };

    let surface_bg = parse_var_color("--atrium-bg").or_else(|| {
        body_style
            .and_then(|s| s.background.as_ref())
            .and_then(|b| b.color)
            .map(RgbaU8::from_css)
    });
    let surface_card = parse_var_color("--atrium-card").or_else(|| {
        sidebar_style
            .and_then(|s| s.background.as_ref())
            .and_then(|b| b.color)
            .map(RgbaU8::from_css)
    });
    let surface_chrome = parse_var_color("--atrium-chrome").or_else(|| {
        header_style
            .and_then(|s| s.background.as_ref())
            .and_then(|b| b.color)
            .map(RgbaU8::from_css)
    });
    let border_card = parse_var_color("--atrium-border").or_else(|| {
        sidebar_style
            .and_then(|s| s.border_color[0])
            .map(RgbaU8::from_css)
    });
    let text_primary = parse_var_color("--atrium-text")
        .or_else(|| body_style.and_then(|s| s.color).map(RgbaU8::from_css));
    let text_secondary = parse_var_color("--atrium-text-secondary");
    let backdrop_blur_px = parse_var_blur("--atrium-blur")
        .or_else(|| sidebar_style.and_then(|s| s.backdrop_blur))
        .or_else(|| header_style.and_then(|s| s.backdrop_blur))
        .map(|b| b.clamp(0.0, MAX_CSS_BLUR_PX));
    let filter_blur_px = body_style
        .and_then(|s| s.filter_blur)
        .map(|b| b.clamp(0.0, MAX_CSS_BLUR_PX));
    let font_family = body_style
        .and_then(|s| s.font_family.as_ref())
        .and_then(|list| list.first().cloned());
    let bg_image_url = body_style
        .and_then(|s| s.background.as_ref())
        .and_then(|b| {
            b.layers.iter().find_map(|layer| match &layer.image {
                hydra_theme::values::Image::Url(url) => Some(url.clone()),
                _ => None,
            })
        });

    CompiledThemeCss {
        surface_bg,
        surface_card,
        surface_chrome,
        border_card,
        text_primary,
        text_secondary,
        backdrop_blur_px,
        filter_blur_px,
        font_family,
        bg_image_url,
        css_rule_count,
        has_animations,
        keyframes_active: has_animations && !reduced_motion,
    }
}

fn sanitize_slug(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "imported-theme".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Imports a theme from a local folder path OR an `http(s)://` `.css` URL into `themes_root`.
pub async fn import_theme_from_source(
    source: &str,
    themes_root: &Path,
) -> Result<DiscoveredTheme, String> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err("Enter a local theme folder path or CSS URL".to_string());
    }
    fs::create_dir_all(themes_root).map_err(|e| format!("cannot create themes folder: {e}"))?;

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        let resp = client
            .get(trimmed)
            .send()
            .await
            .map_err(|e| format!("download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("theme download returned HTTP {}", resp.status()));
        }
        let body = resp
            .text()
            .await
            .map_err(|e| format!("invalid UTF-8 CSS payload: {e}"))?;
        let stem = trimmed
            .rsplit('/')
            .next()
            .unwrap_or("imported-theme")
            .trim_end_matches(".css");
        let slug = sanitize_slug(stem);
        let dest = themes_root.join(&slug);
        fs::create_dir_all(&dest).map_err(|e| format!("cannot create theme dir: {e}"))?;
        fs::write(dest.join("theme.css"), body)
            .map_err(|e| format!("failed to save theme.css: {e}"))?;
        return discover_themes(themes_root)
            .into_iter()
            .find(|t| t.id == slug)
            .ok_or_else(|| "theme imported but not detected on rescan".to_string());
    }

    let src_path = PathBuf::from(trimmed);
    if !src_path.exists() {
        return Err(format!("Path does not exist: {trimmed}"));
    }
    if src_path.is_file() {
        let slug = sanitize_slug(
            src_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imported-theme"),
        );
        let dest = themes_root.join(&slug);
        fs::create_dir_all(&dest).map_err(|e| format!("cannot create theme dir: {e}"))?;
        fs::copy(&src_path, dest.join("theme.css"))
            .map_err(|e| format!("failed to copy CSS file: {e}"))?;
        return discover_themes(themes_root)
            .into_iter()
            .find(|t| t.id == slug)
            .ok_or_else(|| "theme imported but not detected on rescan".to_string());
    }

    let slug = sanitize_slug(
        src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("imported-theme"),
    );
    let dest = themes_root.join(&slug);
    copy_dir_recursive(&src_path, &dest, 3)?;
    discover_themes(themes_root)
        .into_iter()
        .find(|t| t.id == slug)
        .ok_or_else(|| "Folder contains neither theme.css nor index.html".to_string())
}

fn copy_dir_recursive(src: &Path, dst: &Path, depth: usize) -> Result<(), String> {
    if depth == 0 {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| format!("create dir {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read dir {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to, depth - 1)?;
        } else if from.is_file() {
            fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
        }
    }
    Ok(())
}

/// Plays a theme's optional custom achievement unlock sound cleanly off the UI thread.
pub fn play_achievement_sound(path: Option<&Path>) -> bool {
    let Some(sound_path) = path.filter(|p| p.is_file()).map(Path::to_path_buf) else {
        return false;
    };
    std::thread::spawn(move || {
        let ok_pw = Command::new("pw-play")
            .arg(&sound_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ok_pw {
            let _ = Command::new("ffplay")
                .args(["-nodisp", "-autoexit", "-loglevel", "quiet"])
                .arg(&sound_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_hydra_css_vars_clamp_blur_and_keyframes() {
        let sample = r#"
        :root {
            --atrium-bg: rgba(12, 16, 24, 0.92);
            --atrium-card: rgba(24, 30, 42, 0.70);
            --atrium-blur: clamp(16px, calc(40px + 20px), 60px);
        }
        @keyframes pulse {
            0% { opacity: 0.9; }
            100% { opacity: 1.0; }
        }
        body { color: #f4f6f9 !important; }
        .sidebar { backdrop-filter: blur(64px); }
        "#;
        let compiled = compile_hydra_css(sample, false);
        assert!(compiled.surface_bg.is_some());
        assert!(compiled.surface_card.is_some());
        assert_eq!(compiled.backdrop_blur_px, Some(MAX_CSS_BLUR_PX));
        assert!(compiled.has_animations);
        assert!(compiled.keyframes_active);

        let reduced = compile_hydra_css(sample, true);
        assert!(reduced.has_animations);
        assert!(!reduced.keyframes_active);
    }

    #[test]
    fn discovers_user_theme_bundle_assets_and_roundtrips_config() {
        let base = std::env::temp_dir().join(format!("atrium-theme-test-{}", std::process::id()));
        let tdir = base.join("themes").join("aurora-slate");
        let _ = fs::remove_dir_all(&base);
        let _ = fs::create_dir_all(tdir.join("fonts"));
        let _ = fs::write(tdir.join("theme.css"), OBSIDIAN_FROST_CSS);
        let _ = fs::write(tdir.join("index.html"), "<html></html>");
        let _ = fs::write(tdir.join("screenshot.webp"), b"stub");
        let _ = fs::write(tdir.join("achievement.ogg"), b"stub");
        let _ = fs::write(tdir.join("fonts/Custom.ttf"), b"stub");

        let found = discover_themes(&base.join("themes"));
        assert!(found.iter().any(|t| t.id == "atrium-default"));
        let custom = found.iter().find(|t| t.id == "aurora-slate");
        assert!(custom.is_some());
        if let Some(c) = custom {
            assert_eq!(c.name, "Aurora Slate");
            assert!(c.css_path.is_some());
            assert!(c.html_path.is_some());
            assert!(c.preview_image.is_some());
            assert!(c.achievement_sound.is_some());
            assert_eq!(c.font_files.len(), 1);
        }

        let cfg_path = base.join("appearance.json");
        let cfg = AppearanceConfig {
            active_theme_id: "obsidian-frost".to_string(),
            wallpaper_kind: WallpaperBackendKind::GameReactive,
            shader_preset: ProceduralPreset::LiquidRibbon,
            video_path: None,
            animated_image_path: None,
            web_theme_id: Some("aurora-slate".to_string()),
        };
        assert!(save_appearance_config(&cfg_path, &cfg).is_ok());
        assert_eq!(load_appearance_config(&cfg_path), cfg);
        let _ = fs::remove_dir_all(&base);
    }
}
