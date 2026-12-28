//! Error types shared across all `LottusOS` platform abstractions.

use thiserror::Error;

/// Standard result alias for `lottus-core` operations.
pub type CoreResult<T> = std::result::Result<T, PlatformError>;

/// Errors returned by OS-isolated backends in `lottus-core`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// Feature is not supported on the current operating system.
    #[error("feature `{feature}` is not supported on platform `{platform}`")]
    Unsupported {
        /// Name of the requested capability.
        feature: &'static str,
        /// Target platform identifier.
        platform: &'static str,
    },

    /// Backend contract exists, but production implementation belongs to a later roadmap phase.
    #[error("feature `{feature}` is not yet implemented (planned for {planned_phase})")]
    NotImplemented {
        /// Name of the requested capability.
        feature: &'static str,
        /// Roadmap phase where the backend will be implemented.
        planned_phase: &'static str,
    },

    /// Required environment variable is missing when resolving OS paths.
    #[error("required environment variable `{var}` is not set")]
    EnvironmentMissing {
        /// Name of the missing environment variable.
        var: &'static str,
    },

    /// Package database lock is active (for example `/var/lib/pacman/db.lck` on Arch Linux).
    #[error("package database is currently locked at `{path}`")]
    DatabaseLocked {
        /// Lock file path.
        path: String,
    },

    /// Requested resource identifier could not be located by a backend.
    #[error("resource `{resource}` with id `{id}` was not found")]
    NotFound {
        /// Kind of resource (e.g., `display`, `package`).
        resource: &'static str,
        /// Identifier searched.
        id: String,
    },

    /// Generic backend failure propagated from an OS layer.
    #[error("backend `{backend}` failed: {message}")]
    Backend {
        /// Name of the failing backend.
        backend: &'static str,
        /// Diagnostic message.
        message: String,
    },
}
