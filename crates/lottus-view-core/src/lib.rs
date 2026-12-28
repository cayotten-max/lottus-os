//! # `lottus-view-core`
//!
//! Reusable asynchronous image and animation engine for **`Lottus View`** (Stage 2.1)
//! and **`Lottus Files` `QuickLook`** (Stage 2.3).
//!
//! - Uses `zune-image` (SIMD) for fast static image decoding (JPEG, PNG, BMP, QOI, PPM).
//! - Provides full animated GIF and WebP multi-frame decoding with exact per-frame delays.
//! - Runs all I/O and decoding off the UI thread via `tokio::task::spawn_blocking`.
//! - Exposes a bounded LRU RGBA8 frame cache, natural-sorted folder navigator, and
//!   background neighbor prefetcher.

#![forbid(unsafe_code)]

pub mod cache;
pub mod decoder;
pub mod error;
pub mod media;
pub mod navigator;
pub mod playback;

pub use cache::{DEFAULT_CACHE_MAX_BYTES, DEFAULT_CACHE_MAX_ENTRIES, MediaCache, MediaLoader};
pub use decoder::{
    DEFAULT_ZERO_DELAY_FALLBACK, decode_bytes_async, decode_bytes_sync, decode_file_async,
    decode_file_sync, generate_demo_animated_gif_bytes,
};
pub use error::{ViewError, ViewResult};
pub use media::{
    DecodedFrame, DecodedMedia, MediaFormat, MediaMetadata, PlaybackSpeed, format_byte_size,
};
pub use navigator::{FolderNavigator, SUPPORTED_EXTENSIONS, is_supported_media_path};
pub use playback::AnimationPlayer;
