//! Error types for `lottus-music-core` decoding, tag reading, and audio output.

use std::path::PathBuf;

use thiserror::Error;

/// Standard result alias for `lottus-music-core`.
pub type MusicResult<T> = std::result::Result<T, MusicError>;

/// Errors returned by the `Lottus Music` audio engine and library scanner.
#[derive(Debug, Error)]
pub enum MusicError {
    /// Reading an audio file or directory failed.
    #[error("failed to read `{path}`: {source}")]
    Io {
        /// Path that failed to open.
        path: PathBuf,
        /// Underlying OS I/O error.
        #[source]
        source: std::io::Error,
    },

    /// Audio container probing or codec decoding failed.
    #[error("audio decode error: {0}")]
    Decode(String),

    /// Metadata or cover-art parsing failed.
    #[error("metadata parse error: {0}")]
    Metadata(String),

    /// Operating system audio output device is unavailable or not yet implemented.
    #[error("audio output unavailable ({backend}): {message}")]
    OutputUnavailable {
        /// Audio backend identifier (e.g., `WASAPI`, `PipeWire`).
        backend: &'static str,
        /// Diagnostic message.
        message: String,
    },

    /// Background `tokio::task::spawn_blocking` worker failed to join.
    #[error("background audio task failed: {0}")]
    WorkerJoin(String),
}
