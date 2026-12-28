//! Error types for `lottus-view-core` decoding, I/O, and folder navigation.

use std::path::PathBuf;

use thiserror::Error;

/// Result alias for `lottus-view-core` operations.
pub type ViewResult<T> = std::result::Result<T, ViewError>;

/// Errors returned while inspecting, loading, or decoding visual media.
#[derive(Debug, Error)]
pub enum ViewError {
    /// Filesystem read failed for a target media file or directory.
    #[error("failed to read `{path}`: {source}")]
    Io {
        /// Path that failed to open or read.
        path: PathBuf,
        /// Underlying OS I/O error.
        #[source]
        source: std::io::Error,
    },

    /// The input bytes or file format could not be decoded.
    #[error("failed to decode media ({format}): {message}")]
    Decode {
        /// Detected or attempted format label.
        format: &'static str,
        /// Diagnostic failure description.
        message: String,
    },

    /// The file has an unsupported format or zero decodable frames.
    #[error("unsupported or empty visual media: {reason}")]
    Unsupported {
        /// Reason the media could not be handled.
        reason: String,
    },

    /// Background `tokio::task::spawn_blocking` worker failed to join.
    #[error("background decode worker failed: {0}")]
    WorkerJoin(String),
}
