//! Track metadata, album/folder grouping, embedded cover art, and cover palette extraction.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lottus_core::{RgbaColor, palette as core_palette};
use serde::{Deserialize, Serialize};

/// Supported audio file extensions recognized by `Lottus Music`.
pub const SUPPORTED_AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "wav", "mp3", "ogg", "oga", "opus", "m4a", "aac", "alac", "aiff", "aif", "webm", "mka",
    "caf",
];

/// Returns `true` when `path` has a supported audio extension.
pub fn is_supported_audio_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| SUPPORTED_AUDIO_EXTENSIONS.contains(&ext.as_str()))
}

/// Decoded RGBA8 album cover art ready for GPU texture upload.
#[derive(Debug, Clone)]
pub struct CoverArt {
    /// Cover image width in pixels.
    pub width: u32,
    /// Cover image height in pixels.
    pub height: u32,
    /// Tightly packed RGBA8 pixel data (`width * height * 4` bytes).
    pub rgba: Arc<Vec<u8>>,
}

/// Complete track metadata extracted via `lofty` or fallback filename heuristics.
#[derive(Debug, Clone)]
pub struct TrackMetadata {
    /// Filesystem path on disk (or synthetic label path for in-memory test tracks).
    pub path: PathBuf,
    /// Track title.
    pub title: String,
    /// Primary artist name.
    pub artist: String,
    /// Album title.
    pub album: String,
    /// Optional 1-based track number on the album.
    pub track_number: Option<u32>,
    /// Track duration.
    pub duration: Duration,
    /// Nominal sample rate in Hz (e.g., `44_100`, `48_000`, `96_000`).
    pub sample_rate_hz: Option<u32>,
    /// Bit depth per sample when known (e.g., `16`, `24`).
    pub bit_depth: Option<u8>,
    /// Audio channel count (e.g., `2` for stereo).
    pub channels: Option<u8>,
    /// Concise format/codec badge label (e.g., `FLAC`, `WAV`, `MP3`, `OGG`, `M4A`).
    pub format_label: String,
    /// Optional `ReplayGain` adjustment in dB (parsed from track or album tags).
    pub replay_gain_db: Option<f32>,
    /// Optional decoded RGBA8 cover artwork.
    pub cover_art: Option<CoverArt>,
    /// Vibrant accent color sampled from the cover art for subtle Big Sur UI tinting.
    pub cover_accent: RgbaColor,
}

impl TrackMetadata {
    /// Builds minimal metadata from a file path when tags are absent or unreadable.
    pub fn fallback_from_path(path: PathBuf) -> Self {
        let title = path.file_stem().map_or_else(
            || "Faixa Desconhecida".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let album = path.parent().and_then(Path::file_name).map_or_else(
            || "Avulsas".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        let format_label = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or_else(|| "AUDIO".to_owned(), str::to_ascii_uppercase);

        Self {
            path,
            title,
            artist: "Artista Desconhecido".to_owned(),
            album,
            track_number: None,
            duration: Duration::ZERO,
            sample_rate_hz: None,
            bit_depth: None,
            channels: None,
            format_label,
            replay_gain_db: None,
            cover_art: None,
            cover_accent: core_palette::AMETHYST_PRIMARY,
        }
    }

    /// Formats a compact audio quality badge (e.g., `"FLAC · 48.0 kHz · 24-bit"`).
    pub fn quality_label(&self) -> String {
        let mut parts = vec![self.format_label.clone()];
        if let Some(sr) = self.sample_rate_hz {
            let khz = f64::from(sr) / 1_000.0;
            parts.push(format!("{khz:.1} kHz"));
        }
        if let Some(bits) = self.bit_depth {
            parts.push(format!("{bits}-bit"));
        }
        parts.join(" · ")
    }

    /// Returns the parent folder display name for folder-based browsing.
    pub fn folder_name(&self) -> String {
        self.path.parent().and_then(Path::file_name).map_or_else(
            || "Biblioteca".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        )
    }
}

/// Album grouping aggregated from indexed [`TrackMetadata`] entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumGroup {
    /// Album title.
    pub album: String,
    /// Primary artist for the album.
    pub artist: String,
    /// Indices into the master library slice belonging to this album.
    pub track_indices: Vec<usize>,
    /// Representative accent color for the album card.
    pub accent: RgbaColor,
}

/// Folder grouping aggregated from indexed [`TrackMetadata`] entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderGroup {
    /// Directory path.
    pub directory: PathBuf,
    /// Short display label.
    pub name: String,
    /// Indices into the master library slice inside this directory.
    pub track_indices: Vec<usize>,
}

/// Formats a [`Duration`] into `MM:SS` (or `H:MM:SS` when >= 1 hour).
pub fn format_duration(duration: Duration) -> String {
    let total_secs = duration.as_secs();
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Converts a `ReplayGain` offset in dB to a safe linear gain multiplier (clamped to `0.1..=2.5`).
pub fn replay_gain_linear(gain_db: Option<f32>, enabled: bool) -> f32 {
    if !enabled {
        return 1.0;
    }
    let Some(db) = gain_db.filter(|v| v.is_finite()) else {
        return 1.0;
    };
    10.0_f32.powf(db / 20.0).clamp(0.1, 2.5)
}

/// Parses a `ReplayGain` tag string such as `"-6.42 dB"` or `"+1.25 dB"` into `f32`.
pub fn parse_replay_gain_db(raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim_end_matches("DB")
        .trim();
    cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Extracts a vibrant representative [`RgbaColor`] from decoded cover artwork for subtle UI tinting.
///
/// Falls back to `lottus_core::palette::AMETHYST_PRIMARY` when artwork is dark or monochrome.
pub fn extract_cover_accent(rgba: &[u8]) -> RgbaColor {
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut weight_total = 0u64;

    // Sample every 8th pixel for sub-millisecond performance.
    for chunk in rgba.as_chunks::<4>().0.iter().step_by(8) {
        let (r, g, b, a) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        if a < 128 {
            continue;
        }
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let saturation = u64::from(max_c - min_c);
        let luma = (u64::from(r) * 3 + u64::from(g) * 6 + u64::from(b)) / 10;

        if !(24..=240).contains(&luma) {
            continue;
        }
        let weight = 1 + saturation * 3;
        sum_r += u64::from(r) * weight;
        sum_g += u64::from(g) * weight;
        sum_b += u64::from(b) * weight;
        weight_total += weight;
    }

    if weight_total == 0 {
        return core_palette::AMETHYST_PRIMARY;
    }

    let r = u8::try_from((sum_r / weight_total).min(255)).unwrap_or(0x9D);
    let g = u8::try_from((sum_g / weight_total).min(255)).unwrap_or(0x4E);
    let b = u8::try_from((sum_b / weight_total).min(255)).unwrap_or(0xDD);
    RgbaColor::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_gain_parsing_and_linear_conversion_work_accurately() {
        assert_eq!(parse_replay_gain_db("-6.02 dB"), Some(-6.02));
        assert_eq!(parse_replay_gain_db("+2.5 dB"), Some(2.5));
        assert_eq!(parse_replay_gain_db("invalid"), None);

        let half = replay_gain_linear(Some(-6.0206), true);
        assert!((half - 0.5).abs() < 0.01);
        assert!((replay_gain_linear(Some(-6.0), false) - 1.0).abs() <= f32::EPSILON);
    }

    #[test]
    fn duration_formatting_handles_minutes_and_hours() {
        assert_eq!(format_duration(Duration::from_secs(65)), "01:05");
        assert_eq!(format_duration(Duration::from_secs(3661)), "1:01:01");
    }

    #[test]
    fn cover_accent_prefers_vibrant_pixels_and_falls_back_cleanly() {
        let empty = extract_cover_accent(&[]);
        assert_eq!(empty, core_palette::AMETHYST_PRIMARY);

        let mut pixels = Vec::with_capacity(4 * 64);
        for _ in 0..64 {
            pixels.extend_from_slice(&[0xC7, 0x7D, 0xFF, 0xFF]);
        }
        assert_eq!(
            extract_cover_accent(&pixels),
            RgbaColor::from_rgb(0xC7, 0x7D, 0xFF)
        );
    }
}
