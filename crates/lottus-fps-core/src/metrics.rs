//! 165Hz frame timing analytics: FPS, average FPS, 1% Low, 0.1% Low, and circular frametime buffer.

use std::collections::VecDeque;
use std::time::Duration;

use lottus_core::FrameBudget;
use serde::{Deserialize, Serialize};

/// Default circular buffer size (`120` frametime samples for real-time GPU sparkline graphs).
pub const DEFAULT_FRAMETIME_CAPACITY: usize = 120;

/// Minimum accepted frametime sample in milliseconds (`10,000 FPS` ceiling to guard division).
const MIN_FRAMETIME_MS: f32 = 0.1;

/// Maximum accepted frametime sample in milliseconds (`1 FPS` floor to avoid stall distortion).
const MAX_FRAMETIME_MS: f32 = 1_000.0;

/// Computed snapshot of frame pacing performance derived from [`FrameStats`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrameMetrics {
    /// Instantaneous FPS derived from the most recent frame (`1000.0 / current_frametime_ms`).
    pub current_fps: f32,
    /// Mean FPS across all buffered frames (`1000.0 / average_frametime_ms`).
    pub average_fps: f32,
    /// 1% Low FPS calculated from the mean frametime of the slowest 1% frames in the buffer.
    pub one_percent_low_fps: f32,
    /// 0.1% Low FPS calculated from the mean frametime of the slowest 0.1% frames in the buffer.
    pub zero_point_one_percent_low_fps: f32,
    /// Most recent frametime in milliseconds.
    pub current_frametime_ms: f32,
    /// Mean frametime across buffered samples in milliseconds.
    pub average_frametime_ms: f32,
    /// Fastest (minimum) frametime in the buffer in milliseconds.
    pub min_frametime_ms: f32,
    /// Slowest (maximum) frametime in the buffer in milliseconds.
    pub max_frametime_ms: f32,
    /// Active target frame budget in milliseconds (default `~6.06 ms` for 165Hz).
    pub target_budget_ms: f32,
    /// Percentage of the target frame budget consumed by the latest frame.
    pub budget_utilization_percent: f32,
    /// `true` when the latest frame stayed within `target_budget_ms`.
    pub within_target_budget: bool,
    /// Number of valid frametime samples currently stored in the ring buffer.
    pub sample_count: usize,
}

impl FrameMetrics {
    /// Returns a zeroed metrics snapshot for an empty buffer against `budget`.
    pub fn empty(budget: FrameBudget) -> Self {
        let target_budget_ms = budget_to_ms(budget);
        Self {
            current_fps: 0.0,
            average_fps: 0.0,
            one_percent_low_fps: 0.0,
            zero_point_one_percent_low_fps: 0.0,
            current_frametime_ms: 0.0,
            average_frametime_ms: 0.0,
            min_frametime_ms: 0.0,
            max_frametime_ms: 0.0,
            target_budget_ms,
            budget_utilization_percent: 0.0,
            within_target_budget: true,
            sample_count: 0,
        }
    }
}

/// Frame load mode selectable in the `LottusFPS` preview stage to inspect 1% Low & graph behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FrameLoadScenario {
    /// Measures real frame pacing of the live preview window.
    #[default]
    RealWindowPacing,
    /// Synthetic smooth 165Hz workload (~6.06 ms with subtle sub-0.2 ms jitter).
    Smooth165Hz,
    /// Synthetic locked 60Hz workload (~16.67 ms).
    Locked60Hz,
    /// Synthetic 165Hz baseline interrupted periodically by realistic micro-stutter spikes.
    SimulatedMicroStutter,
}

impl FrameLoadScenario {
    /// All selectable preview load scenarios in UI display order.
    pub const ALL: [Self; 4] = [
        Self::RealWindowPacing,
        Self::Smooth165Hz,
        Self::Locked60Hz,
        Self::SimulatedMicroStutter,
    ];

    /// Concise Portuguese label for UI controls.
    pub const fn label(self) -> &'static str {
        match self {
            Self::RealWindowPacing => "Frame Pacing Real",
            Self::Smooth165Hz => "165Hz Liso (~6,06ms)",
            Self::Locked60Hz => "60Hz Travado",
            Self::SimulatedMicroStutter => "Micro-stutter Simulado",
        }
    }

    /// Generates a deterministic synthetic frametime (in ms) for non-live scenarios.
    ///
    /// Returns `None` for [`Self::RealWindowPacing`].
    pub fn synthetic_frametime_ms(self, tick: u64) -> Option<f32> {
        let phase = (tick % 16) as u32;
        #[allow(clippy::cast_precision_loss)]
        let ripple = ((phase as f32) - 7.5) * 0.025;

        match self {
            Self::RealWindowPacing => None,
            Self::Smooth165Hz => Some((6.06 + ripple).clamp(5.6, 6.5)),
            Self::Locked60Hz => Some((16.67 + ripple * 0.8).clamp(16.2, 17.2)),
            Self::SimulatedMicroStutter => {
                // Inject periodic shader-compilation / GC micro-stutters every 30 & 89 frames.
                if tick.is_multiple_of(89) {
                    Some(28.4)
                } else if tick.is_multiple_of(30) {
                    Some(18.6)
                } else {
                    Some((6.06 + ripple * 1.4).clamp(5.5, 6.9))
                }
            }
        }
    }
}

/// Bounded circular frametime analyzer aligned with `lottus_core::FrameBudget` (165Hz / 6.06 ms).
#[derive(Debug, Clone)]
pub struct FrameStats {
    capacity: usize,
    budget: FrameBudget,
    samples_ms: VecDeque<f32>,
}

impl Default for FrameStats {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameStats {
    /// Creates a new [`FrameStats`] ring buffer holding `120` samples against the 165Hz target.
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_FRAMETIME_CAPACITY, FrameBudget::target_165hz())
    }

    /// Creates a [`FrameStats`] ring buffer with custom capacity (`>= 1`) and [`FrameBudget`].
    pub fn with_capacity(capacity: usize, budget: FrameBudget) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            budget,
            samples_ms: VecDeque::with_capacity(cap),
        }
    }

    /// Returns the maximum number of frametime samples retained.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the configured [`FrameBudget`] (default 165Hz).
    pub const fn budget(&self) -> FrameBudget {
        self.budget
    }

    /// Returns the current number of stored frametime samples.
    pub fn len(&self) -> usize {
        self.samples_ms.len()
    }

    /// Returns `true` when no samples have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.samples_ms.is_empty()
    }

    /// Clears all recorded frametime samples.
    pub fn clear(&mut self) {
        self.samples_ms.clear();
    }

    /// Pushes one frametime measurement in milliseconds into the circular buffer.
    ///
    /// Non-finite or non-positive values are ignored safely so corrupt OS timers never produce `NaN`.
    pub fn push_frametime_ms(&mut self, frametime_ms: f32) {
        if !frametime_ms.is_finite() || frametime_ms <= 0.0 {
            return;
        }
        let clamped = frametime_ms.clamp(MIN_FRAMETIME_MS, MAX_FRAMETIME_MS);
        if self.samples_ms.len() >= self.capacity {
            let _ = self.samples_ms.pop_front();
        }
        self.samples_ms.push_back(clamped);
    }

    /// Pushes one frame duration measured via `std::time::Duration`.
    pub fn push_duration(&mut self, elapsed: Duration) {
        #[allow(clippy::cast_possible_truncation)]
        let ms = (elapsed.as_secs_f64() * 1_000.0) as f32;
        self.push_frametime_ms(ms);
    }

    /// Returns a chronological slice copy (oldest to newest) of frametimes in milliseconds.
    pub fn frametime_series(&self) -> Vec<f32> {
        self.samples_ms.iter().copied().collect()
    }

    /// Computes exact current FPS, average FPS, 1% Low, 0.1% Low, and 165Hz budget metrics.
    ///
    /// 1% Low and 0.1% Low follow the standard game-benchmarking definition: average frametime
    /// of the slowest `ceil(N * p)` frames in the sample window, converted to FPS (`1000 / ms`).
    pub fn snapshot(&self) -> FrameMetrics {
        let count = self.samples_ms.len();
        if count == 0 {
            return FrameMetrics::empty(self.budget);
        }

        let current_frametime_ms = self.samples_ms.back().copied().unwrap_or(0.0);
        let sum_ms: f64 = self.samples_ms.iter().map(|&v| f64::from(v)).sum();
        #[allow(clippy::cast_precision_loss)]
        let avg_ms_f64 = sum_ms / (count as f64);

        let mut sorted_desc: Vec<f32> = self.samples_ms.iter().copied().collect();
        sorted_desc.sort_by(|a, b| b.total_cmp(a));

        let max_frametime_ms = sorted_desc[0];
        let min_frametime_ms = sorted_desc[count - 1];

        let one_pct_count = percentile_tail_count(count, 0.01);
        let zero_point_one_pct_count = percentile_tail_count(count, 0.001);

        let one_pct_avg_ms = mean_f64(&sorted_desc[..one_pct_count]);
        let zero_point_one_pct_avg_ms = mean_f64(&sorted_desc[..zero_point_one_pct_count]);

        let target_budget_ms = budget_to_ms(self.budget);
        let budget_utilization_percent = if target_budget_ms > 0.0 {
            (current_frametime_ms / target_budget_ms) * 100.0
        } else {
            0.0
        };

        #[allow(clippy::cast_possible_truncation)]
        FrameMetrics {
            current_fps: fps_from_ms(f64::from(current_frametime_ms)),
            average_fps: fps_from_ms(avg_ms_f64),
            one_percent_low_fps: fps_from_ms(one_pct_avg_ms),
            zero_point_one_percent_low_fps: fps_from_ms(zero_point_one_pct_avg_ms),
            current_frametime_ms,
            average_frametime_ms: avg_ms_f64 as f32,
            min_frametime_ms,
            max_frametime_ms,
            target_budget_ms,
            budget_utilization_percent,
            within_target_budget: current_frametime_ms <= target_budget_ms,
            sample_count: count,
        }
    }
}

fn budget_to_ms(budget: FrameBudget) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let ms = (budget.budget().as_secs_f64() * 1_000.0) as f32;
    ms
}

fn percentile_tail_count(sample_count: usize, fraction: f64) -> usize {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let tail = ((sample_count as f64) * fraction).ceil() as usize;
    tail.clamp(1, sample_count)
}

fn mean_f64(slice: &[f32]) -> f64 {
    if slice.is_empty() {
        return 0.0;
    }
    let sum: f64 = slice.iter().map(|&v| f64::from(v)).sum();
    #[allow(clippy::cast_precision_loss)]
    let denom = slice.len() as f64;
    sum / denom
}

fn fps_from_ms(ms: f64) -> f32 {
    if ms <= 0.0 || !ms.is_finite() {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let fps = (1_000.0 / ms) as f32;
    fps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_buffer_returns_zeroed_metrics_with_165hz_budget() {
        let stats = FrameStats::new();
        assert!(stats.is_empty());
        assert_eq!(stats.capacity(), DEFAULT_FRAMETIME_CAPACITY);

        let snap = stats.snapshot();
        assert_eq!(snap.sample_count, 0);
        assert!(snap.current_fps.abs() < f32::EPSILON);
        assert!(snap.average_fps.abs() < f32::EPSILON);
        assert!(snap.one_percent_low_fps.abs() < f32::EPSILON);
        assert!(snap.zero_point_one_percent_low_fps.abs() < f32::EPSILON);
        assert!((snap.target_budget_ms - 6.060_606).abs() < 0.01);
        assert!(snap.within_target_budget);
    }

    #[test]
    fn exact_average_1_percent_low_and_0_1_percent_low_with_stutter_spikes() {
        // 1000-sample window: 990 smooth frames (6.0 ms), 9 moderate hiccups (16.0 ms), 1 heavy stutter (40.0 ms).
        let mut stats = FrameStats::with_capacity(1_000, FrameBudget::target_165hz());
        for _ in 0..990 {
            stats.push_frametime_ms(6.0);
        }
        for _ in 0..9 {
            stats.push_frametime_ms(16.0);
        }
        stats.push_frametime_ms(40.0);

        let snap = stats.snapshot();
        assert_eq!(snap.sample_count, 1_000);

        // Average frametime: (990*6 + 9*16 + 40) / 1000 = 6124 / 1000 = 6.124 ms -> 163.29196 FPS.
        assert!((snap.average_frametime_ms - 6.124).abs() < 0.002);
        assert!((snap.average_fps - (1_000.0 / 6.124)).abs() < 0.05);

        // Slowest 1% (10 frames): 1 * 40.0 + 9 * 16.0 = 184.0 / 10 = 18.4 ms -> 54.3478 FPS.
        assert!((snap.one_percent_low_fps - (1_000.0 / 18.4)).abs() < 0.05);

        // Slowest 0.1% (1 frame): 40.0 ms -> 25.0 FPS.
        assert!((snap.zero_point_one_percent_low_fps - 25.0).abs() < 0.02);

        // Current frame is the last pushed sample (40.0 ms -> 25.0 FPS, exceeds 6.06 ms budget).
        assert!((snap.current_fps - 25.0).abs() < 0.02);
        assert!(!snap.within_target_budget);
        assert!(snap.zero_point_one_percent_low_fps <= snap.one_percent_low_fps);
        assert!(snap.one_percent_low_fps <= snap.average_fps);
    }

    #[test]
    fn ring_buffer_evicts_oldest_samples_and_ignores_invalid_values() {
        let mut stats = FrameStats::with_capacity(4, FrameBudget::target_165hz());
        stats.push_frametime_ms(f32::NAN);
        stats.push_frametime_ms(-5.0);
        stats.push_frametime_ms(0.0);
        assert!(stats.is_empty());

        for ms in [20.0, 10.0, 6.0, 6.0, 6.0, 6.0] {
            stats.push_frametime_ms(ms);
        }
        assert_eq!(stats.len(), 4);
        assert_eq!(stats.frametime_series(), vec![6.0, 6.0, 6.0, 6.0]);

        let snap = stats.snapshot();
        assert!((snap.average_fps - (1_000.0 / 6.0)).abs() < 0.05);
        assert!(snap.within_target_budget);
    }

    #[test]
    fn synthetic_scenarios_produce_expected_frame_distributions() {
        assert_eq!(
            FrameLoadScenario::RealWindowPacing.synthetic_frametime_ms(1),
            None
        );

        let mut stutter = FrameStats::new();
        for tick in 1..=120 {
            let ms = FrameLoadScenario::SimulatedMicroStutter
                .synthetic_frametime_ms(tick)
                .expect("synthetic stutter must yield frametime");
            stutter.push_frametime_ms(ms);
        }
        let snap = stutter.snapshot();
        assert!(snap.average_fps > 130.0);
        assert!(snap.one_percent_low_fps < 65.0);
        assert!(snap.zero_point_one_percent_low_fps < 40.0);
    }
}
