//! Error types for `lottus-fps-core`.

use lottus_control_core::ControlError;
use thiserror::Error;

/// Unified error type returned by `lottus-fps-core` operations.
#[derive(Debug, Error)]
pub enum FpsError {
    /// Hardware telemetry failure forwarded from `lottus-control-core`.
    #[error("telemetry error: {0}")]
    Telemetry(#[from] ControlError),

    /// Invalid overlay configuration (opacity, scale, or empty metric set).
    #[error("invalid overlay configuration: {0}")]
    InvalidConfig(String),

    /// JSON serialization or deserialization failure.
    #[error("overlay config serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Platform overlay host backend error.
    #[error("overlay backend `{backend}` failed: {message}")]
    Backend {
        /// Platform backend identifier.
        backend: &'static str,
        /// Diagnostic error detail.
        message: String,
    },

    /// Feature intentionally stubbed until a later Linux roadmap phase.
    #[error("feature `{feature}` is planned for {planned_phase}")]
    NotImplemented {
        /// Stubbed capability name.
        feature: &'static str,
        /// Target roadmap phase.
        planned_phase: &'static str,
    },
}

/// Convenient result alias for `lottus-fps-core`.
pub type FpsResult<T> = Result<T, FpsError>;
