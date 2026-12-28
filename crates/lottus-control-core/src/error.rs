//! Error types for `Lottus Control` hardware telemetry, display profiles, and scheduler controls.

use lottus_core::PlatformError;
use thiserror::Error;

/// Result alias for `lottus-control-core`.
pub type ControlResult<T> = Result<T, ControlError>;

/// Structured errors returned by `Lottus Control` backends without panicking.
#[derive(Debug, Error)]
pub enum ControlError {
    /// Underlying platform abstraction error from `lottus-core`.
    #[error("platform error: {0}")]
    Platform(#[from] PlatformError),

    /// Background telemetry sampling task failed to join.
    #[error("telemetry worker error: {0}")]
    Worker(String),

    /// Invalid user-requested display or scheduler setting.
    #[error("invalid configuration value: {0}")]
    InvalidSetting(String),
}
