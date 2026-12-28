//! # `lottus-music-core`
//!
//! Pure-Rust audio playback, tag extraction, cover art sampling, folder/album indexing,
//! and lock-free ring-buffer streaming engine for **`Lottus Music`**.
//!
//! - Decodes `FLAC`, `WAV`, `MP3`, `OGG/Vorbis`, `AAC/ALAC/M4A`, `AIFF`, and `PCM` via `symphonia 0.6`.
//! - Extracts rich tags, `ReplayGain`, and embedded album covers via `lofty 0.24`.
//! - Isolates audio output behind [`AudioOutputSink`] (extending [`lottus_core::AudioBackend`])
//!   and media controls behind [`MediaControlsBackend`] using `#[cfg(target_os = "windows")]`
//!   (`cpal`/`WASAPI`) and `#[cfg(target_os = "linux")]` (`PipeWire`/`MPRIS2` stubs for Stage 4.2).

#![forbid(unsafe_code)]

pub mod controls;
pub mod decoder;
pub mod engine;
pub mod error;
pub mod output;
pub mod queue;
pub mod tags;
pub mod track;

pub use controls::{
    MPRIS2_BUS_NAME, MPRIS2_OBJECT_PATH, MediaControlState, MediaControlsBackend, MprisCommand,
    MprisMetadata, build_mpris_metadata, default_media_controls, mpris_playback_status,
};
pub use decoder::{SymphoniaTrackDecoder, adapt_pcm_to_output, generate_synthetic_wav_bytes};
pub use engine::{AudioEngine, AudioSource, EngineSnapshot};
pub use error::{MusicError, MusicResult};
pub use output::{
    AudioOutputSink, NullOutputSink, OutputStreamConfig, OutputStreamHandle, StreamAtomics,
    default_output_sink, negotiate_bit_perfect_rate,
};
pub use queue::{PlayQueue, RepeatMode};
pub use tags::{
    group_by_albums, group_by_folders, read_track_metadata_sync, scan_audio_paths_async,
    scan_audio_paths_sync,
};
pub use track::{
    AlbumGroup, CoverArt, FolderGroup, SUPPORTED_AUDIO_EXTENSIONS, TrackMetadata,
    extract_cover_accent, format_duration, is_supported_audio_path, parse_replay_gain_db,
    replay_gain_linear,
};
