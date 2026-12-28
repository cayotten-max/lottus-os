//! 165Hz frame clock, delta-time clamping, and live frame-budget diagnostics.

use std::time::{Duration, Instant};

use lottus_core::FrameBudget;
use serde::{Deserialize, Serialize};

use crate::config::DEFAULT_MAX_DT;
use crate::spring::MotionState;

/// Instantaneous and smoothed frame telemetry synchronized against the 165Hz budget (~6.06 ms).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrameMetrics {
    /// Smoothed frames per second (`0.0` while idle).
    pub fps: f32,
    /// Smoothed frame interval in milliseconds (`0.0` while idle).
    pub frametime_ms: f32,
    /// Target frame budget in milliseconds (e.g., `6.06 ms` for 165Hz).
    pub target_budget_ms: f32,
    /// Whether the most recent frame stayed within the target [`FrameBudget`].
    pub within_budget: bool,
    /// Count of currently active springs in the scene.
    pub active_springs: usize,
    /// Current engine state (`Idle` vs `Animating`).
    pub state: MotionState,
}

impl FrameMetrics {
    /// Builds an idle telemetry snapshot for the given [`FrameBudget`].
    pub fn idle(budget: FrameBudget) -> Self {
        Self {
            fps: 0.0,
            frametime_ms: 0.0,
            target_budget_ms: duration_to_ms_f32(budget.budget()),
            within_budget: true,
            active_springs: 0,
            state: MotionState::Idle,
        }
    }
}

/// Frame-pacing tracker consuming [`FrameBudget`] from `lottus-core`.
///
/// Automatically sleeps when no springs are active so idle windows consume zero GPU redraws,
/// and smoothly resumes with a nominal 165Hz initial step when woken up.
#[derive(Debug, Clone)]
pub struct MotionClock {
    budget: FrameBudget,
    max_dt: Duration,
    last_tick: Option<Instant>,
    smoothed_dt_secs: Option<f64>,
    metrics: FrameMetrics,
}

impl MotionClock {
    /// Creates a [`MotionClock`] aligned to the official `LottusOS` 165Hz frame budget (~6.06 ms).
    pub fn target_165hz() -> Self {
        Self::new(FrameBudget::target_165hz(), DEFAULT_MAX_DT)
    }

    /// Creates a [`MotionClock`] with a custom [`FrameBudget`] and maximum delta-time clamp.
    pub fn new(budget: FrameBudget, max_dt: Duration) -> Self {
        Self {
            budget,
            max_dt: if max_dt.is_zero() {
                DEFAULT_MAX_DT
            } else {
                max_dt
            },
            last_tick: None,
            smoothed_dt_secs: None,
            metrics: FrameMetrics::idle(budget),
        }
    }

    /// Returns the configured [`FrameBudget`].
    pub const fn budget(&self) -> FrameBudget {
        self.budget
    }

    /// Returns the latest [`FrameMetrics`] snapshot.
    pub const fn metrics(&self) -> FrameMetrics {
        self.metrics
    }

    /// Advances the clock for a frame arriving at `now`, returning the clamped `dt`
    /// that should be fed to every active spring.
    pub fn begin_frame(&mut self, now: Instant) -> Duration {
        let raw_dt = self.last_tick.map_or_else(
            || self.budget.budget(),
            |previous| now.saturating_duration_since(previous),
        );
        self.last_tick = Some(now);

        let clamped_dt = if raw_dt.is_zero() {
            self.budget.budget()
        } else {
            raw_dt.min(self.max_dt)
        };

        let sample_secs = clamped_dt.as_secs_f64();
        let ema = self
            .smoothed_dt_secs
            .map_or(sample_secs, |prev| prev * 0.85 + sample_secs * 0.15);
        self.smoothed_dt_secs = Some(ema);

        let fps = if ema > 1e-6 { 1.0 / ema } else { 0.0 };
        self.metrics.fps = f64_to_f32(fps);
        self.metrics.frametime_ms = f64_to_f32(ema * 1_000.0);
        self.metrics.within_budget = self.budget.is_within_budget(raw_dt.max(clamped_dt));

        clamped_dt
    }

    /// Updates active spring count after stepping all springs and puts the clock to sleep
    /// automatically when `active_springs == 0`.
    pub fn end_frame(&mut self, active_springs: usize) -> MotionState {
        self.metrics.active_springs = active_springs;
        if active_springs == 0 {
            self.last_tick = None;
            self.smoothed_dt_secs = None;
            self.metrics.fps = 0.0;
            self.metrics.frametime_ms = 0.0;
            self.metrics.within_budget = true;
            self.metrics.state = MotionState::Idle;
        } else {
            self.metrics.state = MotionState::Animating;
        }

        self.metrics.state
    }

    /// Marks the clock as animating immediately when a user interaction wakes springs from idle.
    pub fn notify_woke(&mut self, active_springs: usize) {
        self.metrics.active_springs = active_springs;
        if active_springs > 0 {
            self.metrics.state = MotionState::Animating;
        } else {
            self.metrics.state = MotionState::Idle;
        }
    }
}

impl Default for MotionClock {
    fn default() -> Self {
        Self::target_165hz()
    }
}

#[allow(clippy::cast_possible_truncation)]
const fn f64_to_f32(value: f64) -> f32 {
    value as f32
}

fn duration_to_ms_f32(duration: Duration) -> f32 {
    f64_to_f32(duration.as_secs_f64() * 1_000.0)
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;

    use super::*;

    #[test]
    fn motion_clock_tracks_165hz_frames_and_sleeps_on_idle() {
        let mut clock = MotionClock::target_165hz();
        assert_eq!(clock.metrics().state, MotionState::Idle);
        assert_eq!(clock.metrics().active_springs, 0);

        let start = Instant::now();
        let dt1 = clock.begin_frame(start);
        assert_eq!(dt1, FRAME_BUDGET_165HZ);
        assert_eq!(clock.end_frame(3), MotionState::Animating);

        let dt2 = clock.begin_frame(start + FRAME_BUDGET_165HZ);
        assert_eq!(dt2, FRAME_BUDGET_165HZ);
        clock.end_frame(3);

        let metrics = clock.metrics();
        assert_eq!(metrics.state, MotionState::Animating);
        assert_eq!(metrics.active_springs, 3);
        assert!(metrics.within_budget);
        assert!((metrics.fps - 165.0).abs() < 1.0);
        assert!((metrics.frametime_ms - 6.06).abs() < 0.1);

        // Sleep when all springs settle
        assert_eq!(clock.end_frame(0), MotionState::Idle);
        assert_eq!(clock.metrics().state, MotionState::Idle);
        assert!((clock.metrics().fps).abs() <= f32::EPSILON);
    }

    #[test]
    fn motion_clock_clamps_frame_spikes_and_flags_budget_miss() {
        let mut clock = MotionClock::target_165hz();
        let t0 = Instant::now();
        clock.begin_frame(t0);
        clock.end_frame(1);

        let dt = clock.begin_frame(t0 + Duration::from_millis(250));
        assert_eq!(dt, DEFAULT_MAX_DT);
        clock.end_frame(1);
        assert!(!clock.metrics().within_budget);
    }
}
