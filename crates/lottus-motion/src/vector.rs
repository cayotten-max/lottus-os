//! Multi-dimensional spring animators for 2D vectors and RGBA colors.

use std::time::Duration;

use lottus_core::RgbaColor;
use serde::{Deserialize, Serialize};

use crate::config::SpringConfig;
use crate::spring::{MotionState, Spring};

/// 2D vector animated by two independent, velocity-preserving [`Spring`] channels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringVec2 {
    x: Spring,
    y: Spring,
}

impl SpringVec2 {
    /// Creates a 2D spring resting at `(x, y)` with the provided [`SpringConfig`].
    pub const fn new(x: f32, y: f32, config: SpringConfig) -> Self {
        Self {
            x: Spring::new(x, config),
            y: Spring::new(y, config),
        }
    }

    /// Returns the current `(x, y)` position.
    pub const fn value(&self) -> [f32; 2] {
        [self.x.value(), self.y.value()]
    }

    /// Returns the target `(x, y)` position.
    pub const fn target(&self) -> [f32; 2] {
        [self.x.target(), self.y.target()]
    }

    /// Returns the current `(vx, vy)` velocity vector.
    pub const fn velocity(&self) -> [f32; 2] {
        [self.x.velocity(), self.y.velocity()]
    }

    /// Returns `true` if either axis is still actively animating.
    pub const fn is_active(&self) -> bool {
        self.x.is_active() || self.y.is_active()
    }

    /// Returns the number of active underlying 1D springs (`0`, `1`, or `2`).
    pub const fn active_count(&self) -> usize {
        (self.x.is_active() as usize) + (self.y.is_active() as usize)
    }

    /// Returns [`MotionState::Animating`] if active or [`MotionState::Idle`] when settled.
    pub const fn motion_state(&self) -> MotionState {
        if self.is_active() {
            MotionState::Animating
        } else {
            MotionState::Idle
        }
    }

    /// Smoothly redirects both axes to `(target_x, target_y)`, preserving existing momentum.
    pub fn set_target(&mut self, target_x: f32, target_y: f32) {
        self.x.set_target(target_x);
        self.y.set_target(target_y);
    }

    /// Injects a 2D velocity impulse `(dvx, dvy)`.
    pub fn impulse(&mut self, dvx: f32, dvy: f32) {
        self.x.impulse(dvx);
        self.y.impulse(dvy);
    }

    /// Snaps both axes immediately to `(x, y)` and enters rest.
    pub fn snap_to(&mut self, x: f32, y: f32) {
        self.x.snap_to(x);
        self.y.snap_to(y);
    }

    /// Advances both axes by `dt`. Returns `true` if either axis remains active.
    pub fn step(&mut self, dt: Duration) -> bool {
        let ax = self.x.step(dt);
        let ay = self.y.step(dt);
        ax || ay
    }
}

/// Normalized RGBA color animated via 4 synchronized [`Spring`] channels (`0.0..=1.0`).
///
/// Interrupting a color transition A -> B -> C mid-flight preserves per-channel velocity
/// for silky visual transitions without color jumps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringColor {
    r: Spring,
    g: Spring,
    b: Spring,
    a: Spring,
}

impl SpringColor {
    /// Creates a [`SpringColor`] resting at a `lottus-core` [`RgbaColor`].
    pub fn from_core(color: RgbaColor, config: SpringConfig) -> Self {
        let rgba = core_to_unit_rgba(color);
        Self::new(rgba, config)
    }

    /// Creates a [`SpringColor`] resting at normalized `[r, g, b, a]` channels (`0.0..=1.0`).
    pub const fn new(rgba: [f32; 4], config: SpringConfig) -> Self {
        Self {
            r: Spring::new(rgba[0], config),
            g: Spring::new(rgba[1], config),
            b: Spring::new(rgba[2], config),
            a: Spring::new(rgba[3], config),
        }
    }

    /// Redirects the color animation toward a `lottus-core` [`RgbaColor`].
    pub fn set_target_core(&mut self, color: RgbaColor) {
        self.set_target(core_to_unit_rgba(color));
    }

    /// Redirects the color animation toward normalized `[r, g, b, a]` channels (`0.0..=1.0`).
    pub fn set_target(&mut self, rgba: [f32; 4]) {
        self.r.set_target(rgba[0].clamp(0.0, 1.0));
        self.g.set_target(rgba[1].clamp(0.0, 1.0));
        self.b.set_target(rgba[2].clamp(0.0, 1.0));
        self.a.set_target(rgba[3].clamp(0.0, 1.0));
    }

    /// Returns the current clamped normalized `[r, g, b, a]` channels (`0.0..=1.0`).
    pub const fn value_rgba(&self) -> [f32; 4] {
        [
            self.r.value().clamp(0.0, 1.0),
            self.g.value().clamp(0.0, 1.0),
            self.b.value().clamp(0.0, 1.0),
            self.a.value().clamp(0.0, 1.0),
        ]
    }

    /// Converts the current animated color back to a `lottus-core` [`RgbaColor`].
    pub fn value_core(&self) -> RgbaColor {
        let [r, g, b, a] = self.value_rgba();
        RgbaColor::from_rgba(unit_to_u8(r), unit_to_u8(g), unit_to_u8(b), unit_to_u8(a))
    }

    /// Returns `true` if any color channel is actively animating.
    pub const fn is_active(&self) -> bool {
        self.r.is_active() || self.g.is_active() || self.b.is_active() || self.a.is_active()
    }

    /// Returns the number of active RGBA spring channels (`0..=4`).
    pub const fn active_count(&self) -> usize {
        (self.r.is_active() as usize)
            + (self.g.is_active() as usize)
            + (self.b.is_active() as usize)
            + (self.a.is_active() as usize)
    }

    /// Advances all four RGBA channels by `dt`. Returns `true` if any channel remains active.
    pub fn step(&mut self, dt: Duration) -> bool {
        let ar = self.r.step(dt);
        let ag = self.g.step(dt);
        let ab = self.b.step(dt);
        let aa = self.a.step(dt);
        ar || ag || ab || aa
    }
}

/// Performs clamped linear interpolation between two `lottus-core` [`RgbaColor`] values.
pub fn lerp_core_color(from: RgbaColor, to: RgbaColor, t: f32) -> RgbaColor {
    let k = t.clamp(0.0, 1.0);
    let a = core_to_unit_rgba(from);
    let b = core_to_unit_rgba(to);
    RgbaColor::from_rgba(
        unit_to_u8(a[0] + (b[0] - a[0]) * k),
        unit_to_u8(a[1] + (b[1] - a[1]) * k),
        unit_to_u8(a[2] + (b[2] - a[2]) * k),
        unit_to_u8(a[3] + (b[3] - a[3]) * k),
    )
}

fn core_to_unit_rgba(color: RgbaColor) -> [f32; 4] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        f32::from(color.a) / 255.0,
    ]
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn unit_to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use lottus_core::{FRAME_BUDGET_165HZ, palette};

    use super::*;

    #[test]
    fn spring_vec2_tracks_both_axes_and_reports_active_count() {
        let mut vec = SpringVec2::new(1.0, 0.0, SpringConfig::dock_bounce());
        assert_eq!(vec.active_count(), 0);
        assert_eq!(vec.motion_state(), MotionState::Idle);

        vec.set_target(1.35, -10.0);
        assert_eq!(vec.active_count(), 2);
        assert_eq!(vec.motion_state(), MotionState::Animating);

        for _ in 0..600 {
            vec.step(FRAME_BUDGET_165HZ);
        }

        assert_eq!(vec.active_count(), 0);
        assert!((vec.value()[0] - 1.35).abs() <= f32::EPSILON);
        assert!((vec.value()[1] - (-10.0)).abs() <= f32::EPSILON);
    }

    #[test]
    fn spring_color_converges_between_purple_obsidian_tokens() {
        let mut color = SpringColor::from_core(palette::OBSIDIAN_SURFACE, SpringConfig::gentle());
        assert!(!color.is_active());

        color.set_target_core(palette::AMETHYST_PRIMARY);
        assert!(color.is_active());

        // Mid-transition check
        for _ in 0..20 {
            color.step(FRAME_BUDGET_165HZ);
        }
        let mid = color.value_core();
        assert_ne!(mid, palette::OBSIDIAN_SURFACE);
        assert_ne!(mid, palette::AMETHYST_PRIMARY);

        for _ in 0..800 {
            color.step(FRAME_BUDGET_165HZ);
        }
        assert!(!color.is_active());
        assert_eq!(color.value_core(), palette::AMETHYST_PRIMARY);
    }

    #[test]
    fn lerp_core_color_clamps_endpoints() {
        assert_eq!(
            lerp_core_color(palette::OBSIDIAN_DEEP, palette::ORCHID_ACCENT, -0.5),
            palette::OBSIDIAN_DEEP
        );
        assert_eq!(
            lerp_core_color(palette::OBSIDIAN_DEEP, palette::ORCHID_ACCENT, 1.5),
            palette::ORCHID_ACCENT
        );
    }
}
