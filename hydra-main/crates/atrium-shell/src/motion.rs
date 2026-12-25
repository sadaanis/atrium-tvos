//! Atrium Liquid Glass motion primitives (`docs/DESIGN_SYSTEM.md`).
//!
//! - Interruptible velocity-preserving analytical springs (`FOCUS_SNAP` ~120 ms, `PANEL_TRANSITION` ~260 ms).
//! - 350 ms ambient backdrop cubic ease-out.
//! - Zero `width`/`height` hot-path reflow; `reduced_motion` substitutes fast opacity crossfades.

use std::time::Instant;

/// Analytical damped spring that preserves position AND velocity on mid-flight retarget.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
    from: f32,
    to: f32,
    velocity: f32,
    start: Option<Instant>,
    initialized: bool,
}

impl Spring {
    #[must_use]
    pub const fn new(stiffness: f32, damping: f32, mass: f32) -> Self {
        Self {
            stiffness,
            damping,
            mass,
            from: 0.0,
            to: 0.0,
            velocity: 0.0,
            start: None,
            initialized: false,
        }
    }

    /// `FOCUS_SNAP` preset (~120 ms crisp spring).
    #[must_use]
    pub const fn focus_snap() -> Self {
        Self::new(520.0, 36.0, 1.0)
    }

    /// `PANEL_TRANSITION` preset (~260 ms damped spring).
    #[must_use]
    pub const fn panel_transition() -> Self {
        Self::new(260.0, 28.0, 1.0)
    }

    fn sample_at(&self, t: f32) -> (f32, f32) {
        let w0 = (self.stiffness / self.mass).sqrt();
        let zeta = self.damping / (2.0 * (self.stiffness * self.mass).sqrt());
        let x0 = self.from - self.to;
        let v0 = self.velocity;

        if zeta < 1.0 {
            let wd = w0 * (1.0 - zeta * zeta).sqrt();
            let a = x0;
            let b = (v0 + zeta * w0 * x0) / wd;
            let e = (-zeta * w0 * t).exp();
            let (s, c) = (wd * t).sin_cos();
            let x = e * (a * c + b * s);
            let v = e * ((-zeta * w0) * (a * c + b * s) + (-a * wd * s + b * wd * c));
            (self.to + x, v)
        } else {
            let e = (-w0 * t).exp();
            let x = e * (x0 + (v0 + w0 * x0) * t);
            let v = e * (v0 - w0 * (v0 + w0 * x0) * t);
            (self.to + x, v)
        }
    }

    /// Sets a new target without resetting mid-flight velocity.
    pub fn set_target(&mut self, to: f32, now: Instant) {
        if !self.initialized {
            self.from = to;
            self.to = to;
            self.velocity = 0.0;
            self.start = None;
            self.initialized = true;
            return;
        }
        if (to - self.to).abs() < f32::EPSILON {
            return;
        }
        let (x, v) = match self.start {
            Some(s) => self.sample_at(now.saturating_duration_since(s).as_secs_f32()),
            None => (self.to, 0.0),
        };
        self.from = x;
        self.to = to;
        self.velocity = v;
        self.start = Some(now);
    }

    /// Returns `(position, velocity, settled)` at `now`.
    #[must_use]
    pub fn sample(&self, now: Instant) -> (f32, f32, bool) {
        let Some(start) = self.start else {
            return (self.to, 0.0, true);
        };
        let (x, v) = self.sample_at(now.saturating_duration_since(start).as_secs_f32());
        let settled = (x - self.to).abs() < 0.005 && v.abs() < 0.01;
        if settled {
            (self.to, 0.0, true)
        } else {
            (x, v, false)
        }
    }
}

/// 350 ms ambient backdrop cubic ease-out (`AMBIENT_BACKDROP`).
#[must_use]
pub fn ambient_ease_out(elapsed_ms: f32) -> f32 {
    let t = (elapsed_ms / 350.0).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Reduced-motion policy converting spatial slides/zooms into fast 120 ms opacity fades.
#[derive(Debug, Clone, Copy, Default)]
pub struct MotionPolicy {
    pub reduced_motion: bool,
}

impl MotionPolicy {
    /// Returns `(opacity, spatial_offset_px)` given transition progress `0.0..=1.0`.
    #[must_use]
    pub fn panel_transform(&self, progress: f32, full_offset_px: f32) -> (f32, f32) {
        let p = progress.clamp(0.0, 1.0);
        if self.reduced_motion {
            (p, 0.0)
        } else {
            (p, (1.0 - p) * full_offset_px)
        }
    }
}

/// Smooth shimmer skeleton alpha (`0.06..=0.16`) for async art / Flathub fetches.
#[must_use]
pub fn shimmer_alpha(clock_ms: f32) -> f32 {
    let wave = ((clock_ms / 1400.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    0.06 + wave * 0.10
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn spring_preserves_velocity_on_mid_flight_retarget() {
        let t0 = Instant::now();
        let mut s = Spring::focus_snap();
        s.set_target(0.0, t0);
        s.set_target(100.0, t0);
        let t_mid = t0 + Duration::from_millis(35);
        let (pos_before, vel_before, settled) = s.sample(t_mid);
        assert!(!settled);
        assert!(pos_before > 0.0 && pos_before < 100.0);
        assert!(vel_before > 0.0);

        // Rapid D-pad retarget mid-flight preserves exact instantaneous position & velocity.
        s.set_target(200.0, t_mid);
        let (pos_after, vel_after, _) = s.sample(t_mid);
        assert!((pos_after - pos_before).abs() < 0.001);
        assert!((vel_after - vel_before).abs() < 0.001);

        let (end_pos, _, end_settled) = s.sample(t0 + Duration::from_secs(2));
        assert!(end_settled);
        assert!((end_pos - 200.0).abs() < 0.01);
    }

    #[test]
    fn reduced_motion_eliminates_spatial_offset() {
        let normal = MotionPolicy {
            reduced_motion: false,
        };
        let reduced = MotionPolicy {
            reduced_motion: true,
        };
        assert!(normal.panel_transform(0.5, 48.0).1 > 0.0);
        assert!((reduced.panel_transform(0.5, 48.0).1).abs() < f32::EPSILON);
    }
}
