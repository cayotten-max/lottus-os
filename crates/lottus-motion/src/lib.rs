//! # `lottus-motion`
//!
//! 165Hz spring physics motion engine for **`LottusOS` (*Obsidian Lotus*)**.
//!
//! Built on the exact closed-form analytical solution for damped harmonic oscillators
//! with automatic `dt` clamping, velocity-preserving target interruptions, automatic
//! rest detection for zero-GPU idle damage tracking, and frame-budget diagnostics aligned
//! to `lottus_core::FRAME_BUDGET_165HZ` (~6.06 ms).

#![forbid(unsafe_code)]

pub mod clock;
pub mod config;
pub mod spring;
pub mod vector;

pub use clock::{FrameMetrics, MotionClock};
pub use config::{
    DEFAULT_MAX_DT, DEFAULT_POSITION_THRESHOLD, DEFAULT_VELOCITY_THRESHOLD, RestThresholds,
    SpringConfig, SpringRegime,
};
pub use spring::{MotionState, Spring};
pub use vector::{SpringColor, SpringVec2, lerp_core_color};
