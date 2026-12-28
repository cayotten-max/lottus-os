//! Spring configuration parameters, damping regimes, and canonical presets.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Default upper clamp for frame delta time (`50 ms` = 20 FPS floor).
///
/// Prevents visual jumps after window dragging, OS scheduling spikes, or hibernation
/// while keeping the analytical integrator unconditionally stable.
pub const DEFAULT_MAX_DT: Duration = Duration::from_millis(50);

/// Default position threshold below which a spring is eligible to settle.
pub const DEFAULT_POSITION_THRESHOLD: f32 = 0.001;

/// Default velocity threshold (units/sec) below which a spring is eligible to settle.
pub const DEFAULT_VELOCITY_THRESHOLD: f32 = 0.005;

/// Damping regime classified by the dimensionless damping ratio (`zeta`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpringRegime {
    /// Oscillatory response with lively overshoot (`zeta < 1.0`).
    Underdamped,
    /// Fastest non-oscillatory convergence (`zeta == 1.0`).
    CriticallyDamped,
    /// Heavy, sluggish convergence without overshoot (`zeta > 1.0`).
    Overdamped,
}

/// Convergence thresholds determining when a spring transitions to [`crate::MotionState::Idle`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RestThresholds {
    /// Maximum distance `|value - target|` allowed to snap to rest.
    pub position: f32,
    /// Maximum speed `|velocity|` (units/s) allowed to snap to rest.
    pub velocity: f32,
}

impl RestThresholds {
    /// Creates custom rest thresholds clamped to strictly positive finite values.
    pub fn new(position: f32, velocity: f32) -> Self {
        Self {
            position: sanitize_positive(position, DEFAULT_POSITION_THRESHOLD),
            velocity: sanitize_positive(velocity, DEFAULT_VELOCITY_THRESHOLD),
        }
    }

    /// Thresholds tuned for pixel-space coordinates (e.g., `0.05 px` and `0.5 px/s`).
    pub const fn pixels() -> Self {
        Self {
            position: 0.05,
            velocity: 0.5,
        }
    }

    /// Thresholds tuned for normalized `0.0..=1.0` progress, opacity, and color channels.
    pub const fn normalized() -> Self {
        Self {
            position: DEFAULT_POSITION_THRESHOLD,
            velocity: DEFAULT_VELOCITY_THRESHOLD,
        }
    }
}

impl Default for RestThresholds {
    fn default() -> Self {
        Self::normalized()
    }
}

/// Physical parameters for a damped harmonic oscillator (`m * x'' + c * x' + k * x = 0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringConfig {
    /// Spring stiffness `k` (higher values feel tighter and faster).
    pub stiffness: f32,
    /// Viscous damping coefficient `c`.
    pub damping: f32,
    /// Oscillator mass `m`.
    pub mass: f32,
    /// Maximum delta time accepted per integration step.
    pub max_dt: Duration,
    /// Rest thresholds used to stop redraws when the spring settles.
    pub rest: RestThresholds,
}

impl SpringConfig {
    /// Creates a spring configuration from explicit `stiffness`, `damping`, and `mass`.
    pub fn new(stiffness: f32, damping: f32, mass: f32) -> Self {
        Self {
            stiffness: sanitize_positive(stiffness, 300.0),
            damping: if damping.is_finite() && damping >= 0.0 {
                damping
            } else {
                0.0
            },
            mass: sanitize_positive(mass, 1.0),
            max_dt: DEFAULT_MAX_DT,
            rest: RestThresholds::default(),
        }
    }

    /// Creates a spring configuration from `stiffness`, dimensionless `damping_ratio` (`zeta`),
    /// and `mass`, computing `damping = 2 * zeta * sqrt(stiffness * mass)`.
    pub fn from_damping_ratio(stiffness: f32, damping_ratio: f32, mass: f32) -> Self {
        let k = sanitize_positive(stiffness, 300.0);
        let m = sanitize_positive(mass, 1.0);
        let zeta = if damping_ratio.is_finite() && damping_ratio >= 0.0 {
            damping_ratio
        } else {
            1.0
        };
        let damping = 2.0 * zeta * (k * m).sqrt();
        Self::new(k, damping, m)
    }

    /// Crisp, immediate response suited for buttons, focus rings, and toggles.
    pub fn snappy() -> Self {
        Self::from_damping_ratio(460.0, 0.90, 1.0)
    }

    /// Exact critical damping (`zeta = 1.0`) with zero overshoot, ideal for Big Sur sidebars
    /// and precision panels.
    pub fn critically_damped() -> Self {
        Self::from_damping_ratio(340.0, 1.0, 1.0)
    }

    /// Calm, fluid curve suited for larger surfaces, glass cards, and color transitions.
    pub fn gentle() -> Self {
        Self::from_damping_ratio(180.0, 1.0, 1.0)
    }

    /// Playful, elastic bounce tuned for macOS Big Sur-style dock magnification and lift.
    pub fn dock_bounce() -> Self {
        Self::from_damping_ratio(380.0, 0.62, 1.0)
    }

    /// Overrides the rest thresholds for this spring configuration.
    #[must_use]
    pub const fn with_rest_thresholds(mut self, rest: RestThresholds) -> Self {
        self.rest = rest;
        self
    }

    /// Overrides the maximum clamped step duration (`max_dt`).
    #[must_use]
    pub fn with_max_dt(mut self, max_dt: Duration) -> Self {
        self.max_dt = if max_dt.is_zero() {
            DEFAULT_MAX_DT
        } else {
            max_dt
        };
        self
    }

    /// Computes the natural angular frequency `omega_0 = sqrt(stiffness / mass)`.
    pub fn natural_frequency(&self) -> f64 {
        (f64::from(self.stiffness) / f64::from(self.mass)).sqrt()
    }

    /// Computes the dimensionless damping ratio `zeta = damping / (2 * sqrt(stiffness * mass))`.
    pub fn damping_ratio(&self) -> f64 {
        let denom = 2.0 * (f64::from(self.stiffness) * f64::from(self.mass)).sqrt();
        f64::from(self.damping) / denom
    }

    /// Classifies the spring's physical damping regime.
    pub fn regime(&self) -> SpringRegime {
        let zeta = self.damping_ratio();
        if (zeta - 1.0).abs() <= 1e-5 {
            SpringRegime::CriticallyDamped
        } else if zeta < 1.0 {
            SpringRegime::Underdamped
        } else {
            SpringRegime::Overdamped
        }
    }
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self::critically_damped()
    }
}

fn sanitize_positive(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 1e-4 {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_classify_into_expected_regimes() {
        assert_eq!(SpringConfig::snappy().regime(), SpringRegime::Underdamped);
        assert_eq!(
            SpringConfig::critically_damped().regime(),
            SpringRegime::CriticallyDamped
        );
        assert_eq!(
            SpringConfig::gentle().regime(),
            SpringRegime::CriticallyDamped
        );
        assert_eq!(
            SpringConfig::dock_bounce().regime(),
            SpringRegime::Underdamped
        );

        let overdamped = SpringConfig::from_damping_ratio(200.0, 1.5, 1.0);
        assert_eq!(overdamped.regime(), SpringRegime::Overdamped);
    }
}
