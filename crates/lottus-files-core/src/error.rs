//! Error types for asynchronous filesystem operations, search, and `QuickLook` previews.

use std::path::PathBuf;

use lottus_view_core::ViewError;
use thiserror::Error;

/// Result alias for `lottus-files-core` operations.
pub type FilesResult<T> = Result<T, FilesError>;

/// Structured filesystem and preview errors returned without panicking.
#[derive(Debug, Error)]
pub enum FilesError {
    /// Filesystem I/O failure tied to a specific path.
    #[error("I/O error on '{path}': {source}")]
    Io {
        /// Affected filesystem path.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Invalid user-supplied file or folder name (empty, separator, or reserved).
    #[error("invalid entry name '{name}': {reason}")]
    InvalidName {
        /// Supplied name.
        name: String,
        /// Human-readable validation explanation.
        reason: &'static str,
    },

    /// Target destination already exists when an operation forbids silent overwrite.
    #[error("destination already exists: '{0}'")]
    AlreadyExists(PathBuf),

    /// Target path is not a directory when a directory was required.
    #[error("path is not a directory: '{0}'")]
    NotADirectory(PathBuf),

    /// Moving an entry to OS Trash / Recycle Bin failed.
    #[error("failed to send '{path}' to trash: {message}")]
    TrashFailed {
        /// Target path.
        path: PathBuf,
        /// Underlying OS trash error description.
        message: String,
    },

    /// Launching a file with the OS default handler failed.
    #[error("failed to open '{path}' with system default app: {message}")]
    OpenFailed {
        /// Target path.
        path: PathBuf,
        /// Underlying OS launch error description.
        message: String,
    },

    /// Image or animated GIF/WebP decoding error from `lottus-view-core`.
    #[error("media preview error: {0}")]
    MediaPreview(#[from] ViewError),
}
