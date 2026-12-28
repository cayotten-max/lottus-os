//! Core visual media types: RGBA8 GPU-ready frames, metadata, formats, and playback speeds.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Supported image and animated media container formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaFormat {
    /// JPEG photographic image (`zune-image` SIMD).
    Jpeg,
    /// Portable Network Graphics (`zune-image` SIMD).
    Png,
    /// Graphics Interchange Format (static or animated).
    Gif,
    /// WebP image (static or animated).
    WebP,
    /// Windows Bitmap (`zune-image` SIMD).
    Bmp,
    /// Quite OK Image (`zune-image` SIMD).
    Qoi,
    /// Netpbm PPM/PGM/PBM (`zune-image` SIMD).
    Ppm,
    /// Windows Icon (`image` fallback).
    Ico,
    /// Truevision TGA (`image` fallback).
    Tga,
    /// Tagged Image File Format (`image` fallback).
    Tiff,
    /// Unknown or unrecognized container.
    Unknown,
}

impl MediaFormat {
    /// Returns a concise uppercase format badge string.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::Gif => "GIF",
            Self::WebP => "WebP",
            Self::Bmp => "BMP",
            Self::Qoi => "QOI",
            Self::Ppm => "PPM",
            Self::Ico => "ICO",
            Self::Tga => "TGA",
            Self::Tiff => "TIFF",
            Self::Unknown => "Unknown",
        }
    }

    /// Detects the media format from file header magic bytes, falling back to extension.
    pub fn detect(bytes: &[u8], extension: Option<&str>) -> Self {
        if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
            return Self::Gif;
        }
        if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            return Self::WebP;
        }
        if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
            return Self::Png;
        }
        if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
            return Self::Jpeg;
        }
        if bytes.len() >= 2 && &bytes[..2] == b"BM" {
            return Self::Bmp;
        }
        if bytes.len() >= 4 && &bytes[..4] == b"qoif" {
            return Self::Qoi;
        }
        if bytes.len() >= 4 && ((&bytes[..4] == b"II*\x00") || (&bytes[..4] == b"MM\x00*")) {
            return Self::Tiff;
        }
        if bytes.len() >= 4
            && bytes[0] == 0x00
            && bytes[1] == 0x00
            && bytes[2] == 0x01
            && bytes[3] == 0x00
        {
            return Self::Ico;
        }
        if bytes.len() >= 2 && bytes[0] == b'P' && matches!(bytes[1], b'1'..=b'6') {
            return Self::Ppm;
        }

        extension
            .map(str::to_ascii_lowercase)
            .as_deref()
            .map_or(Self::Unknown, Self::from_extension)
    }

    /// Maps a lowercase file extension (without leading dot) to a [`MediaFormat`].
    pub fn from_extension(ext: &str) -> Self {
        match ext {
            "jpg" | "jpeg" | "jpe" => Self::Jpeg,
            "png" => Self::Png,
            "gif" => Self::Gif,
            "webp" => Self::WebP,
            "bmp" => Self::Bmp,
            "qoi" => Self::Qoi,
            "ppm" | "pgm" | "pbm" => Self::Ppm,
            "ico" => Self::Ico,
            "tga" => Self::Tga,
            "tif" | "tiff" => Self::Tiff,
            _ => Self::Unknown,
        }
    }
}

/// Single decoded RGBA8 frame ready for zero-copy upload to GPU VRAM (`Handle::from_rgba`).
#[derive(Debug, Clone)]
pub struct DecodedFrame {
    /// Frame width in physical pixels.
    pub width: u32,
    /// Frame height in physical pixels.
    pub height: u32,
    /// Tightly packed RGBA8 pixel buffer (`width * height * 4` bytes).
    pub rgba: Arc<Vec<u8>>,
    /// Display duration before advancing to the next frame (relevant for animated GIF/WebP).
    pub delay: Duration,
}

impl DecodedFrame {
    /// Returns the memory footprint of the RGBA8 pixel buffer in bytes.
    pub fn byte_len(&self) -> usize {
        self.rgba.len()
    }
}

/// Extracted technical metadata displayed in the translucent Inspector panel (`I`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaMetadata {
    /// Source file path on disk, if opened from the filesystem.
    pub path: Option<PathBuf>,
    /// Display file name.
    pub file_name: String,
    /// Detected media container format.
    pub format: MediaFormat,
    /// Decoder engine used (`zune-image SIMD`, `image GIF`, `image WebP`, etc.).
    pub decoder_backend: String,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Compressed file size in bytes.
    pub file_size_bytes: u64,
    /// Color space and bit depth description (e.g., `sRGB · 8-bit`, `RGBA · 8-bit`).
    pub color_profile: String,
    /// Total number of decoded frames (`1` for static images, `>= 2` for animated GIF/WebP).
    pub frame_count: usize,
    /// Whether this media contains multiple animated frames.
    pub is_animated: bool,
    /// Total loop duration across all frames (zero for static images).
    pub total_duration: Duration,
    /// Average animation frame rate in FPS (`None` for static images).
    pub nominal_fps: Option<f32>,
    /// Wall-clock time spent decoding off the UI thread.
    pub decode_time: Duration,
}

impl MediaMetadata {
    /// Formats the resolution string (`"1920 × 1080 px"`).
    pub fn resolution_label(&self) -> String {
        format!("{} × {} px", self.width, self.height)
    }

    /// Formats the compressed file size into human-readable units (`B`, `KB`, `MB`).
    pub fn file_size_label(&self) -> String {
        format_byte_size(self.file_size_bytes)
    }
}

/// Complete decoded media asset containing metadata and one or more RGBA8 GPU-ready frames.
#[derive(Debug, Clone)]
pub struct DecodedMedia {
    /// Technical metadata extracted during decoding.
    pub metadata: MediaMetadata,
    /// Ordered sequence of RGBA8 frames.
    pub frames: Vec<DecodedFrame>,
}

impl DecodedMedia {
    /// Returns total uncompressed RGBA8 memory footprint across all frames in bytes.
    pub fn total_rgba_bytes(&self) -> usize {
        self.frames.iter().map(DecodedFrame::byte_len).sum()
    }

    /// Returns `true` when the media contains more than one frame.
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Returns a reference to the frame at `index`, clamping safely to the first frame.
    pub fn frame(&self, index: usize) -> Option<&DecodedFrame> {
        self.frames.get(index).or_else(|| self.frames.first())
    }
}

/// Supported playback speed multipliers for animated GIF and WebP playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlaybackSpeed {
    /// Quarter speed (`0.25x`).
    Quarter,
    /// Half speed (`0.5x`).
    Half,
    /// Native timing (`1.0x`).
    #[default]
    Normal,
    /// Fast preview (`1.5x`).
    Fast,
    /// Double speed (`2.0x`).
    Double,
}

impl PlaybackSpeed {
    /// Ordered list of selectable speed multipliers.
    pub const ALL: [Self; 5] = [
        Self::Quarter,
        Self::Half,
        Self::Normal,
        Self::Fast,
        Self::Double,
    ];

    /// Numeric speed factor.
    pub const fn factor(self) -> f32 {
        match self {
            Self::Quarter => 0.25,
            Self::Half => 0.5,
            Self::Normal => 1.0,
            Self::Fast => 1.5,
            Self::Double => 2.0,
        }
    }

    /// Concise display label (`"0.25x"` .. `"2.0x"`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "0.25x",
            Self::Half => "0.5x",
            Self::Normal => "1.0x",
            Self::Fast => "1.5x",
            Self::Double => "2.0x",
        }
    }
}

/// Formats a byte count into a concise human-readable string (`B`, `KB`, `MB`, `GB`).
pub fn format_byte_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    #[allow(clippy::cast_precision_loss)]
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.2} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}
