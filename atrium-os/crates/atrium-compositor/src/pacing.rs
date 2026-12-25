//! Display frame pacing, VRR, HDR10 metadata, tearing control, and automatic DPI scaling.

use std::time::{Duration, Instant};

use atrium_ipc::RefreshPreset;
use serde::{Deserialize, Serialize};

/// Static HDR10 mastering display metadata attached to DRM `HDR_OUTPUT_METADATA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Hdr10Metadata {
    pub enabled: bool,
    pub max_luminance_nits: u16,
    pub min_luminance_milli_nits: u16,
    pub max_cll_nits: u16,
    pub max_fall_nits: u16,
}

/// Active output presentation configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationConfig {
    pub refresh: RefreshPreset,
    pub vrr_enabled: bool,
    pub tearing_allowed: bool,
    pub hdr10: Hdr10Metadata,
}

impl Default for PresentationConfig {
    fn default() -> Self {
        Self {
            refresh: RefreshPreset::Hz60,
            vrr_enabled: true,
            tearing_allowed: false,
            hdr10: Hdr10Metadata::default(),
        }
    }
}

/// Simple deadline-based compositor frame pacer for `30 / 40 / 60 / 90 / 120` Hz targets.
#[derive(Debug)]
pub struct FramePacer {
    config: PresentationConfig,
    last_commit: Option<Instant>,
}

impl FramePacer {
    #[must_use]
    pub fn new(config: PresentationConfig) -> Self {
        Self {
            config,
            last_commit: None,
        }
    }

    pub fn set_config(&mut self, config: PresentationConfig) {
        self.config = config;
    }

    #[must_use]
    pub fn config(&self) -> PresentationConfig {
        self.config
    }

    /// Returns the target frame interval for the current refresh preset.
    #[must_use]
    pub fn frame_interval(&self) -> Duration {
        Duration::from_micros(self.config.refresh.frame_budget_us())
    }

    /// Returns how long to wait before submitting the next frame.
    #[must_use]
    pub fn time_until_next_frame(&self, now: Instant) -> Duration {
        if self.config.tearing_allowed {
            return Duration::ZERO;
        }
        let Some(last) = self.last_commit else {
            return Duration::ZERO;
        };
        let target = self.frame_interval();
        let elapsed = now.saturating_duration_since(last);
        target.saturating_sub(elapsed)
    }

    pub fn mark_committed(&mut self, now: Instant) {
        self.last_commit = Some(now);
    }
}

/// Calculates the recommended logical DPI scale for TVs, desktop monitors, and handhelds.
///
/// - 4K TV (e.g. 3840×2160) -> `2.0` (1920×1080 logical 10-foot canvas).
/// - 1440p monitor (2560×1440) -> `1.25`.
/// - 7–8" 1080p handheld (physical diagonal <= 230 mm) -> `1.25`.
/// - 7–8" 800p/720p handheld or standard 1080p display -> `1.0`.
#[must_use]
pub fn auto_scale_for_output(width_px: u32, height_px: u32, width_mm: u32, height_mm: u32) -> f64 {
    let diag_mm = if width_mm > 0 && height_mm > 0 {
        ((f64::from(width_mm)).powi(2) + (f64::from(height_mm)).powi(2)).sqrt()
    } else {
        0.0
    };

    if width_px >= 3840 || height_px >= 2160 {
        2.0
    } else if (width_px >= 2560 && height_px >= 1440)
        || (width_px >= 1920 && diag_mm > 0.0 && diag_mm <= 230.0)
    {
        1.25
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_scale_handles_tv_desktop_and_handheld() {
        // 55" 4K TV (~1218x685 mm)
        assert!((auto_scale_for_output(3840, 2160, 1218, 685) - 2.0).abs() < f64::EPSILON);
        // 27" 1440p monitor
        assert!((auto_scale_for_output(2560, 1440, 597, 336) - 1.25).abs() < f64::EPSILON);
        // 7" 1080p handheld (~155x87 mm -> diag ~178 mm)
        assert!((auto_scale_for_output(1920, 1080, 155, 87) - 1.25).abs() < f64::EPSILON);
        // 7" 800p handheld
        assert!((auto_scale_for_output(1280, 800, 151, 94) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn frame_pacer_respects_budget_and_tearing() {
        let mut pacer = FramePacer::new(PresentationConfig {
            refresh: RefreshPreset::Hz40,
            tearing_allowed: false,
            ..PresentationConfig::default()
        });
        let start = Instant::now();
        assert_eq!(pacer.time_until_next_frame(start), Duration::ZERO);
        pacer.mark_committed(start);
        assert!(pacer.time_until_next_frame(start + Duration::from_millis(5)) > Duration::ZERO);
        assert_eq!(
            pacer.time_until_next_frame(start + Duration::from_millis(30)),
            Duration::ZERO
        );

        pacer.set_config(PresentationConfig {
            tearing_allowed: true,
            ..pacer.config()
        });
        assert_eq!(pacer.time_until_next_frame(start), Duration::ZERO);
    }
}
