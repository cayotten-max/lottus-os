//! Error types for **`LottusGame Center`** SQLite library, artwork downloads, and game launches.

use std::path::PathBuf;

use thiserror::Error;

/// Result alias for `lottus-games-core`.
pub type GamesResult<T> = Result<T, GamesError>;

/// Structured errors returned by `lottus-games-core` without panicking.
#[derive(Debug, Error)]
pub enum GamesError {
    /// Local SQLite storage or schema error.
    #[error("SQLite library error: {0}")]
    Database(#[from] rusqlite::Error),

    /// JSON serialization/deserialization error (profiles or `SteamGridDB` payloads).
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    /// Filesystem I/O failure (artwork cache or executable check).
    #[error("I/O error on '{path}': {source}")]
    Io {
        /// Affected filesystem path.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// `SteamGridDB` API key is not configured by the user yet.
    #[error("SteamGridDB API key not configured")]
    MissingApiKey,

    /// Network error querying `SteamGridDB` API v2 or downloading artwork.
    #[error("SteamGridDB network error: {0}")]
    Network(String),

    /// Executable file does not exist on disk or failed to spawn.
    #[error("launch error for '{path}': {message}")]
    LaunchFailed {
        /// Target executable path.
        path: PathBuf,
        /// Diagnostic message.
        message: String,
    },

    /// Native Linux `umu-launcher` execution intentionally deferred to Stage 4.3.
    #[error("'{feature}' is scheduled for {planned_phase}")]
    NotImplemented {
        /// Deferred feature identifier.
        feature: &'static str,
        /// Target roadmap stage.
        planned_phase: &'static str,
    },

    /// Background `tokio::task::spawn_blocking` worker failed.
    #[error("games worker error: {0}")]
    Worker(String),
}
