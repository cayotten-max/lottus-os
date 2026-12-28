//! Error types for `lottus-ipc`.

use thiserror::Error;

/// Unified error type for `LottusOS` local IPC framing, transport, and daemon calls.
#[derive(Debug, Error)]
pub enum IpcError {
    /// Local daemon (`lottusd`) is not reachable at the configured Named Pipe or Unix Socket.
    #[error("lottusd is not running at `{endpoint}` ({detail})")]
    DaemonUnavailable {
        /// Target Named Pipe or Unix Socket path.
        endpoint: String,
        /// Underlying OS transport error detail.
        detail: String,
    },

    /// Timed out waiting for `lottusd` to accept or respond.
    #[error("IPC request timed out against `{endpoint}`")]
    Timeout {
        /// Target Named Pipe or Unix Socket path.
        endpoint: String,
    },

    /// Underlying OS I/O error during bind, read, or write.
    #[error("IPC I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Malformed NDJSON line, oversized frame, or incompatible protocol version.
    #[error("IPC protocol error: {0}")]
    Protocol(String),

    /// JSON serialization or deserialization failure.
    #[error("IPC JSON error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Structured application error returned by `lottusd`.
    #[error("daemon error [{code}]: {message}")]
    Remote {
        /// Machine-readable error code.
        code: String,
        /// Human-readable error message.
        message: String,
    },
}

/// Result alias used across `lottus-ipc`.
pub type IpcResult<T> = Result<T, IpcError>;
