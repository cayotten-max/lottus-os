//! Error types for **`LottusStore`** SQLite indexing, online APIs, and package transactions.

use lottus_core::PlatformError;
use thiserror::Error;

/// Result alias for `lottus-store-core`.
pub type StoreResult<T> = Result<T, StoreError>;

/// Structured store errors enabling graceful offline fallback and safe lock reporting.
#[derive(Debug, Error)]
pub enum StoreError {
    /// Local SQLite storage or query failure.
    #[error("SQLite catalog error: {0}")]
    Database(#[from] rusqlite::Error),

    /// Online API request failed (timeout, DNS, offline, or non-200 status).
    #[error("online catalog '{source_name}' unavailable: {message}")]
    Network {
        /// Upstream provider (`"Flathub"` or `"AUR RPC v5"`).
        source_name: &'static str,
        /// Human-readable error details.
        message: String,
    },

    /// JSON response from an upstream API could not be parsed.
    #[error("failed to parse '{source_name}' response: {message}")]
    Parse {
        /// Upstream provider name.
        source_name: &'static str,
        /// Deserialization failure detail.
        message: String,
    },

    /// Native Arch package database lock (`/var/lib/pacman/db.lck`) is currently held.
    #[error("package database is locked: {path}")]
    DatabaseLocked {
        /// Active lockfile path.
        path: String,
    },

    /// Feature intentionally deferred to a future stage (e.g., Linux `libalpm` in Stage 4.2).
    #[error("'{feature}' is scheduled for {planned_phase}")]
    NotImplemented {
        /// Deferred capability identifier.
        feature: &'static str,
        /// Roadmap stage where native binding will land.
        planned_phase: &'static str,
    },

    /// Native Linux/Windows package transaction backend failure.
    #[error("package backend error: {0}")]
    Backend(String),

    /// Background `tokio::task::spawn_blocking` worker failed.
    #[error("store worker error: {0}")]
    Worker(String),

    /// Underlying `lottus-core` platform error.
    #[error("platform error: {0}")]
    Platform(#[from] PlatformError),
}
