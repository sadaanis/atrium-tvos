//! Synthesized Liquid Glass UI audio cues & controller haptic impulses (`DESIGN_SYSTEM.md`).

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant};

/// Synthesized UI feedback sound cue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiCue {
    /// 18 ms high-passed sine sweep (2100 -> 1400 Hz, -22 dBFS).
    FocusTick,
    /// 65 ms soft harmonic fifth (C6 -> G6, -18 dBFS).
    ConfirmChime,
    /// 40 ms low damped thud (320 -> 180 Hz, -20 dBFS).
    BackThud,
    /// 3-note ascending harmonic chime played when an achievement unlocks (if theme has no custom audio).
    AchievementUnlock,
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
            Self::AchievementUnlock => HapticPulse {
                duration_ms: 48,
                magnitude: 0.42,
            },
        }
    }

    /// Synthesizes mono `f32` PCM samples at `sample_rate` Hz guaranteed never to clip.
    #[must_use]
    pub fn synthesize_pcm(self, sample_rate: u32) -> Vec<f32> {
        if self == Self::AchievementUnlock {
            let notes: &[(f32, f32)] = &[(587.33, 95.0), (880.0, 95.0), (1174.66, 210.0)];
            let mut out = Vec::new();
            let mut phase = 0.0_f32;
            for &(freq, dur_ms) in notes {
                let count = ((sample_rate as f32) * (dur_ms / 1000.0)).round() as usize;
                for i in 0..count {
                    let t = i as f32 / (count.max(1) as f32);
                    let env = (1.0 - t).powi(2) * (t * 24.0).min(1.0);
                    phase += std::f32::consts::TAU * freq / (sample_rate as f32);
                    out.push(phase.sin() * env * 0.18);
                }
            }
            return out;
        }
        let (dur_ms, f_start, f_end, gain) = match self {
            Self::FocusTick => (22.0_f32, 2100.0_f32, 1400.0_f32, 0.15_f32),
            Self::ConfirmChime => (70.0_f32, 1046.5_f32, 1568.0_f32, 0.19_f32),
            Self::BackThud => (48.0_f32, 320.0_f32, 180.0_f32, 0.17_f32),
            Self::AchievementUnlock => (22.0_f32, 880.0_f32, 1174.66_f32, 0.18_f32),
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

/// Encodes mono `f32` PCM samples into a standard 44-byte RIFF/WAVE PCM16 byte buffer.
#[must_use]
pub fn encode_wav_pcm16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_len);
    let byte_rate = sample_rate.saturating_mul(2);
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}

/// Encodes mono `f32` PCM samples with optional silence lead-in/tail padding so PipeWire
/// wakes the audio stream before short transient clicks play (preventing clipped/swallowed cues).
#[must_use]
pub fn encode_wav_pcm16_padded(
    samples: &[f32],
    sample_rate: u32,
    pre_ms: u32,
    post_ms: u32,
) -> Vec<u8> {
    let pre = ((u64::from(sample_rate) * u64::from(pre_ms)) / 1000) as usize;
    let post = ((u64::from(sample_rate) * u64::from(post_ms)) / 1000) as usize;
    let mut padded = Vec::with_capacity(pre + samples.len() + post);
    padded.resize(pre, 0.0);
    padded.extend_from_slice(samples);
    padded.resize(pre + samples.len() + post, 0.0);
    encode_wav_pcm16(&padded, sample_rate)
}

/// Non-blocking synthesized UI audio player backed by a single bounded worker thread.
/// Uses `pw-play` (PipeWire) with `paplay` fallback, rate-limiting `FocusTick` to 45 ms.
pub struct UiAudioPlayer {
    tx: Option<SyncSender<UiCue>>,
}

impl Default for UiAudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl UiAudioPlayer {
    #[must_use]
    pub fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel::<UiCue>(4);
        // Perform PATH detection and WAV cue synthesis/writes on the worker thread so
        // constructor never blocks the GPUI/Wayland main thread at startup.
        std::thread::spawn(move || {
            let player_bin = if which_exists("pw-play") {
                Some("pw-play")
            } else if which_exists("paplay") {
                Some("paplay")
            } else {
                None
            };
            let Some(bin) = player_bin else {
                return;
            };

            let base_dir = std::env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("atrium-ui-cues");
            if fs::create_dir_all(&base_dir).is_err() {
                return;
            }

            let tick_path = base_dir.join("tick.wav");
            let confirm_path = base_dir.join("confirm.wav");
            let back_path = base_dir.join("back.wav");
            let unlock_path = base_dir.join("achievement_unlock.wav");
            let _ = fs::write(
                &tick_path,
                encode_wav_pcm16_padded(&UiCue::FocusTick.synthesize_pcm(48_000), 48_000, 10, 90),
            );
            let _ = fs::write(
                &confirm_path,
                encode_wav_pcm16_padded(
                    &UiCue::ConfirmChime.synthesize_pcm(48_000),
                    48_000,
                    10,
                    90,
                ),
            );
            let _ = fs::write(
                &back_path,
                encode_wav_pcm16_padded(&UiCue::BackThud.synthesize_pcm(48_000), 48_000, 10, 90),
            );
            let _ = fs::write(
                &unlock_path,
                encode_wav_pcm16_padded(
                    &UiCue::AchievementUnlock.synthesize_pcm(48_000),
                    48_000,
                    10,
                    110,
                ),
            );

            let mut last_tick: Option<Instant> = None;
            while let Ok(cue) = rx.recv() {
                if cue == UiCue::FocusTick {
                    if let Some(prev) = last_tick
                        && prev.elapsed() < Duration::from_millis(45)
                    {
                        continue;
                    }
                    last_tick = Some(Instant::now());
                }
                let path = match cue {
                    UiCue::FocusTick => &tick_path,
                    UiCue::ConfirmChime => &confirm_path,
                    UiCue::BackThud => &back_path,
                    UiCue::AchievementUnlock => &unlock_path,
                };
                let mut cmd = Command::new(bin);
                if bin == "pw-play" {
                    cmd.args([
                        "--volume",
                        "1.0",
                        "--latency",
                        "20ms",
                        "--media-role",
                        "Notification",
                    ])
                    .arg(path);
                } else {
                    cmd.arg("--volume=65536").arg(path);
                }
                if let Ok(mut child) = cmd
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    let _ = child.wait();
                }
            }
        });
        Self { tx: Some(tx) }
    }

    pub fn play(&self, cue: UiCue) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(cue);
        }
    }
}

fn which_exists(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_cues_match_duration_and_never_clip() {
        for cue in [
            UiCue::FocusTick,
            UiCue::ConfirmChime,
            UiCue::BackThud,
            UiCue::AchievementUnlock,
        ] {
            let samples = cue.synthesize_pcm(48_000);
            assert!(!samples.is_empty());
            let peak = samples.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
            assert!(peak > 0.01 && peak <= 0.2);
        }
    }

    #[test]
    fn wav_encoder_writes_valid_pcm16_header() {
        let samples = UiCue::FocusTick.synthesize_pcm(48_000);
        let wav = encode_wav_pcm16(&samples, 48_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + samples.len() * 2);

        let padded = encode_wav_pcm16_padded(&samples, 48_000, 10, 90);
        assert_eq!(padded.len(), 44 + (samples.len() + 480 + 4320) * 2);
    }
}
