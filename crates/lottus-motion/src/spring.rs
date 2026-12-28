//! Numerically stable 1D damped harmonic spring with analytical integration.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::SpringConfig;

/// High-level motion activity state used for damage tracking and zero-GPU idle sleeping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionState {
    /// All tracked springs have converged within rest thresholds; no redraw needed.
    Idle,
    /// At least one spring is actively integrating and requires frame ticks.
    Animating,
}

/// 1D spring animator preserving continuous position and velocity across interruptions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spring {
    config: SpringConfig,
    value: f32,
    target: f32,
    velocity: f32,
    active: bool,
}

impl Spring {
    /// Creates a spring resting at `initial` with zero velocity.
    pub const fn new(initial: f32, config: SpringConfig) -> Self {
        Self {
            config,
            value: initial,
            target: initial,
            velocity: 0.0,
            active: false,
        }
    }

    /// Returns the active [`SpringConfig`].
    pub const fn config(&self) -> SpringConfig {
        self.config
    }

    /// Updates the [`SpringConfig`] without disturbing current position or velocity.
    pub fn set_config(&mut self, config: SpringConfig) {
        self.config = config;
        self.refresh_activity();
    }

    /// Returns the current simulated value.
    pub const fn value(&self) -> f32 {
        self.value
    }

    /// Returns the target equilibrium value.
    pub const fn target(&self) -> f32 {
        self.target
    }

    /// Returns the current instantaneous velocity (units per second).
    pub const fn velocity(&self) -> f32 {
        self.velocity
    }

    /// Returns `true` while the spring has not yet settled to rest.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns [`MotionState::Animating`] when active or [`MotionState::Idle`] at rest.
    pub const fn motion_state(&self) -> MotionState {
        if self.active {
            MotionState::Animating
        } else {
            MotionState::Idle
        }
    }

    /// Smoothly redirects the spring toward `target` while preserving current value and velocity.
    pub fn set_target(&mut self, target: f32) {
        if !target.is_finite() {
            return;
        }

        self.target = target;
        self.refresh_activity();
    }

    /// Injects an instantaneous velocity impulse (units/s), waking the spring smoothly.
    pub fn impulse(&mut self, delta_velocity: f32) {
        if !delta_velocity.is_finite() {
            return;
        }

        self.velocity += delta_velocity;
        self.refresh_activity();
    }

    /// Immediately jumps to `value` with zero velocity and enters [`MotionState::Idle`].
    pub fn snap_to(&mut self, value: f32) {
        if !value.is_finite() {
            return;
        }

        self.value = value;
        self.target = value;
        self.velocity = 0.0;
        self.active = false;
    }

    /// Advances the spring by `dt` using the exact analytical solution for damped oscillators.
    ///
    /// `dt` is clamped to `config.max_dt` so frame-time spikes never destabilize motion.
    /// Returns `true` if the spring remains active after this step.
    pub fn step(&mut self, dt: Duration) -> bool {
        if !self.active || dt.is_zero() {
            return self.active;
        }

        let clamped_dt = dt.min(self.config.max_dt).as_secs_f64();
        if clamped_dt <= 0.0 {
            return self.active;
        }

        let d0 = f64::from(self.value) - f64::from(self.target);
        let v0 = f64::from(self.velocity);
        let omega0 = self.config.natural_frequency();
        let zeta = self.config.damping_ratio();

        let (displacement, new_velocity) = if (zeta - 1.0).abs() <= 1e-6 {
            // Critically damped closed-form solution.
            let decay = (-omega0 * clamped_dt).exp();
            let b = v0 + omega0 * d0;
            let d = decay * (d0 + b * clamped_dt);
            let v = decay * (v0 - omega0 * b * clamped_dt);
            (d, v)
        } else if zeta < 1.0 {
            // Underdamped closed-form solution.
            let omega_d = omega0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * omega0 * clamped_dt).exp();
            let cos = (omega_d * clamped_dt).cos();
            let sin = (omega_d * clamped_dt).sin();
            let b = (v0 + zeta * omega0 * d0) / omega_d;
            let d = decay * (d0 * cos + b * sin);
            let v = decay
                * ((b * omega_d - zeta * omega0 * d0) * cos
                    - (d0 * omega_d + zeta * omega0 * b) * sin);
            (d, v)
        } else {
            // Overdamped closed-form solution.
            let omega_h = omega0 * (zeta * zeta - 1.0).sqrt();
            let r1 = -zeta * omega0 + omega_h;
            let r2 = -zeta * omega0 - omega_h;
            let c1 = (v0 - r2 * d0) / (r1 - r2);
            let c2 = d0 - c1;
            let e1 = (r1 * clamped_dt).exp();
            let e2 = (r2 * clamped_dt).exp();
            let d = c1 * e1 + c2 * e2;
            let v = c1 * r1 * e1 + c2 * r2 * e2;
            (d, v)
        };

        let pos_eps = f64::from(self.config.rest.position);
        let vel_eps = f64::from(self.config.rest.velocity);

        if !displacement.is_finite() || !new_velocity.is_finite() {
            self.value = self.target;
            self.velocity = 0.0;
            self.active = false;
            return false;
        }

        if displacement.abs() <= pos_eps && new_velocity.abs() <= vel_eps {
            self.value = self.target;
            self.velocity = 0.0;
            self.active = false;
        } else {
            self.value = f64_to_f32(f64::from(self.target) + displacement);
            self.velocity = f64_to_f32(new_velocity);
            self.active = true;
        }

        self.active
    }

    fn refresh_activity(&mut self) {
        let within_pos = (self.value - self.target).abs() <= self.config.rest.position;
        let within_vel = self.velocity.abs() <= self.config.rest.velocity;

        if within_pos && within_vel {
            self.value = self.target;
            self.velocity = 0.0;
            self.active = false;
        } else {
            self.active = true;
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
const fn f64_to_f32(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;

    use super::*;
    use crate::config::RestThresholds;

    #[test]
    fn all_presets_converge_to_target_and_enter_idle_at_165hz() {
        let presets = [
            SpringConfig::snappy(),
            SpringConfig::critically_damped(),
            SpringConfig::gentle(),
            SpringConfig::dock_bounce(),
            SpringConfig::from_damping_ratio(240.0, 1.4, 1.0),
        ];

        for preset in presets {
            let mut spring = Spring::new(0.0, preset);
            spring.set_target(1.0);
            assert!(spring.is_active());

            let mut steps = 0u32;
            while spring.is_active() && steps < 1_000 {
                spring.step(FRAME_BUDGET_165HZ);
                steps += 1;
            }

            assert!(
                !spring.is_active(),
                "preset {preset:?} failed to settle within 1000 frames"
            );
            assert_eq!(spring.motion_state(), MotionState::Idle);
            assert!((spring.value() - 1.0).abs() <= f32::EPSILON);
            assert!((spring.velocity()).abs() <= f32::EPSILON);
        }
    }

    #[test]
    fn critically_damped_preset_never_overshoots() {
        let mut spring = Spring::new(0.0, SpringConfig::critically_damped());
        spring.set_target(100.0);

        for _ in 0..400 {
            spring.step(FRAME_BUDGET_165HZ);
            assert!(
                spring.value() <= 100.001,
                "critically damped spring overshot: {}",
                spring.value()
            );
        }
        assert!(!spring.is_active());
    }

    #[test]
    fn dock_bounce_exhibits_lively_overshoot_then_settles() {
        let mut spring = Spring::new(1.0, SpringConfig::dock_bounce());
        spring.set_target(1.35);

        let mut peak = 1.0_f32;
        for _ in 0..500 {
            spring.step(FRAME_BUDGET_165HZ);
            peak = peak.max(spring.value());
        }

        assert!(
            peak > 1.36,
            "dock_bounce should overshoot target; peak={peak}"
        );
        assert!(!spring.is_active());
        assert!((spring.value() - 1.35).abs() <= f32::EPSILON);
    }

    #[test]
    fn interruption_preserves_exact_position_and_velocity() {
        let mut spring = Spring::new(
            0.0,
            SpringConfig::critically_damped().with_rest_thresholds(RestThresholds::pixels()),
        );
        spring.set_target(200.0);

        for _ in 0..10 {
            spring.step(FRAME_BUDGET_165HZ);
        }

        let pos_before = spring.value();
        let vel_before = spring.velocity();
        assert!(vel_before > 100.0, "spring should carry forward momentum");

        // Redirect mid-flight back to 0.0 without snapping or zeroing velocity.
        spring.set_target(0.0);
        assert!((spring.value() - pos_before).abs() <= f32::EPSILON);
        assert!((spring.velocity() - vel_before).abs() <= f32::EPSILON);
        assert!(spring.is_active());

        // Immediately after reversal, inertia carries position briefly forward before turning.
        spring.step(Duration::from_millis(2));
        assert!(
            spring.value() > pos_before,
            "momentum should prevent an instantaneous teleport backward"
        );

        for _ in 0..600 {
            spring.step(FRAME_BUDGET_165HZ);
        }
        assert!(!spring.is_active());
        assert!((spring.value()).abs() <= f32::EPSILON);
    }

    #[test]
    fn large_dt_spikes_remain_clamped_and_numerically_stable() {
        let mut spring = Spring::new(0.0, SpringConfig::dock_bounce());
        spring.set_target(1.0);

        // Simulate extreme frame hitch (5 seconds). Clamping to max_dt prevents instability.
        for _ in 0..40 {
            spring.step(Duration::from_secs(5));
            assert!(spring.value().is_finite());
            assert!(spring.velocity().is_finite());
            assert!(
                spring.value() > -0.5 && spring.value() < 2.0,
                "spring diverged under high dt: {}",
                spring.value()
            );
        }

        assert!(!spring.is_active());
        assert!((spring.value() - 1.0).abs() <= f32::EPSILON);
    }

    #[test]
    fn impulse_wakes_resting_spring_and_returns_to_rest() {
        let mut spring = Spring::new(0.0, SpringConfig::dock_bounce());
        assert!(!spring.is_active());

        spring.impulse(12.0);
        assert!(spring.is_active());

        spring.step(FRAME_BUDGET_165HZ);
        assert!(spring.value() > 0.0);

        for _ in 0..500 {
            spring.step(FRAME_BUDGET_165HZ);
        }
        assert!(!spring.is_active());
        assert!((spring.value()).abs() <= f32::EPSILON);
    }
}
