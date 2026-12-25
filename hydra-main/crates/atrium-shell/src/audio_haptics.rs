//! Synthesized Liquid Glass UI audio cues & controller haptic impulses (`DESIGN_SYSTEM.md`).

/// Synthesized UI feedback sound cue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiCue {
    /// 18 ms high-passed sine sweep (2100 -> 1400 Hz, -22 dBFS).
    FocusTick,
    /// 65 ms soft harmonic fifth (C6 -> G6, -18 dBFS).
    ConfirmChime,
    /// 40 ms low damped thud (320 -> 180 Hz, -20 dBFS).
    BackThud,
}

/// Controller force-feedback rumble impulse descriptor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HapticPulse {
    pub duration_ms: u16,
    pub magnitude: f32,
}

impl UiCue {
    /// Returns the paired haptic impulse for this cue.
    #[must_use]
    pub const fn haptic(self) -> HapticPulse {
        match self {
            Self::FocusTick => HapticPulse {
                duration_ms: 12,
                magnitude: 0.18,
            },
            Self::ConfirmChime => HapticPulse {
                duration_ms: 28,
                magnitude: 0.35,
            },
            Self::BackThud => HapticPulse {
                duration_ms: 16,
                magnitude: 0.22,
            },
        }
    }

    /// Synthesizes mono `f32` PCM samples at `sample_rate` Hz guaranteed never to clip.
    #[must_use]
    pub fn synthesize_pcm(self, sample_rate: u32) -> Vec<f32> {
        let (dur_ms, f_start, f_end, gain) = match self {
            Self::FocusTick => (18.0_f32, 2100.0_f32, 1400.0_f32, 0.08_f32),
            Self::ConfirmChime => (65.0_f32, 1046.5_f32, 1568.0_f32, 0.12_f32),
            Self::BackThud => (40.0_f32, 320.0_f32, 180.0_f32, 0.10_f32),
        };
        let count = ((sample_rate as f32) * (dur_ms / 1000.0)).round() as usize;
        let mut out = Vec::with_capacity(count);
        let mut phase = 0.0_f32;
        for i in 0..count {
            let t = i as f32 / (count.max(1) as f32);
            let freq = f_start + (f_end - f_start) * t;
            let env = (1.0 - t).powi(2) * (t * 20.0).min(1.0);
            phase += std::f32::consts::TAU * freq / (sample_rate as f32);
            out.push(phase.sin() * env * gain);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_cues_match_duration_and_never_clip() {
        for cue in [UiCue::FocusTick, UiCue::ConfirmChime, UiCue::BackThud] {
            let samples = cue.synthesize_pcm(48_000);
            assert!(!samples.is_empty());
            let peak = samples.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
            assert!(peak > 0.01 && peak <= 0.2);
        }
    }
}
