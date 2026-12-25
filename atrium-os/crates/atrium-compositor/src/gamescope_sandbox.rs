//! Micro-`gamescope` sandbox command builder for Layer 0 titles requiring
//! resolution spoofing or Anti-Cheat Safe Mode spatial scaling fallback.

use atrium_ipc::{RefreshPreset, Sharpness, SpatialScaler};

/// Parameters describing a Layer 0 micro-`gamescope` sandbox launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamescopeSandboxConfig {
    pub output_width: u32,
    pub output_height: u32,
    pub render_width: u32,
    pub render_height: u32,
    pub scaler: SpatialScaler,
    pub sharpness: Sharpness,
    pub refresh: RefreshPreset,
    pub vrr: bool,
    pub hdr: bool,
}

impl Default for GamescopeSandboxConfig {
    fn default() -> Self {
        Self {
            output_width: 1920,
            output_height: 1080,
            render_width: 1632,
            render_height: 918,
            scaler: SpatialScaler::Fsr1,
            sharpness: Sharpness::clamped(60),
            refresh: RefreshPreset::Hz60,
            vrr: true,
            hdr: false,
        }
    }
}

/// Builds deterministic CLI arguments for `gamescope` before `-- <game cmd>`.
#[must_use]
pub fn build_gamescope_args(cfg: &GamescopeSandboxConfig) -> Vec<String> {
    let mut args = vec![
        "-W".to_string(),
        cfg.output_width.to_string(),
        "-H".to_string(),
        cfg.output_height.to_string(),
        "-w".to_string(),
        cfg.render_width.to_string(),
        "-h".to_string(),
        cfg.render_height.to_string(),
        "-r".to_string(),
        cfg.refresh.hz().to_string(),
        "-f".to_string(),
    ];

    if let Some(flag) = cfg.scaler.gamescope_flag() {
        args.push("-F".to_string());
        args.push(flag.to_string());
        if matches!(cfg.scaler, SpatialScaler::Fsr1) {
            args.push("--fsr-sharpness".to_string());
            args.push(cfg.sharpness.to_gamescope_fsr_sharpness().to_string());
        }
    }

    if cfg.vrr {
        args.push("--adaptive-sync".to_string());
    }
    if cfg.hdr {
        args.push("--hdr-enabled".to_string());
    }

    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_fsr_args_with_inverted_sharpness() {
        let cfg = GamescopeSandboxConfig {
            output_width: 3840,
            output_height: 2160,
            render_width: 3264,
            render_height: 1836,
            scaler: SpatialScaler::Fsr1,
            sharpness: Sharpness::clamped(75),
            refresh: RefreshPreset::Hz60,
            vrr: true,
            hdr: true,
        };
        let args = build_gamescope_args(&cfg);
        assert!(args.windows(2).any(|w| w == ["-F", "fsr"]));
        assert!(args.windows(2).any(|w| w == ["--fsr-sharpness", "5"]));
        assert!(args.contains(&"--adaptive-sync".to_string()));
        assert!(args.contains(&"--hdr-enabled".to_string()));
    }
}
