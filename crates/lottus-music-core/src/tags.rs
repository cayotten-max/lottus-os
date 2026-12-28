//! Fast tag extraction (`lofty`), embedded cover decoding, and async folder/album indexing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lofty::prelude::*;
use lofty::probe::Probe;

use crate::error::{MusicError, MusicResult};
use crate::track::{
    AlbumGroup, CoverArt, FolderGroup, TrackMetadata, extract_cover_accent,
    is_supported_audio_path, parse_replay_gain_db,
};

const MAX_COVER_DIMENSION: u32 = 384;

/// Reads tags, audio properties, `ReplayGain`, and embedded cover art from a file using `lofty`.
///
/// Falls back gracefully to filename heuristics when tags are missing.
pub fn read_track_metadata_sync(path: &Path) -> TrackMetadata {
    let mut track = TrackMetadata::fallback_from_path(path.to_path_buf());

    let Ok(probe) = Probe::open(path) else {
        return track;
    };
    let Ok(tagged_file) = probe.read() else {
        return track;
    };

    let props = tagged_file.properties();
    let dur = props.duration();
    if !dur.is_zero() {
        track.duration = dur;
    }
    track.sample_rate_hz = props.sample_rate();
    track.bit_depth = props.bit_depth();
    track.channels = props.channels();

    if let Some(tag) = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())
    {
        if let Some(title) = tag.title().filter(|s| !s.trim().is_empty()) {
            track.title = title.into_owned();
        }
        if let Some(artist) = tag.artist().filter(|s| !s.trim().is_empty()) {
            track.artist = artist.into_owned();
        }
        if let Some(album) = tag.album().filter(|s| !s.trim().is_empty()) {
            track.album = album.into_owned();
        }
        track.track_number = tag.track();
        track.replay_gain_db = extract_replay_gain(tag);

        if let Some(picture) = tag.pictures().first()
            && let Some(cover) = decode_cover_thumbnail(picture.data())
        {
            track.cover_accent = extract_cover_accent(&cover.rgba);
            track.cover_art = Some(cover);
        }
    }

    track
}

/// Scans one or more file/directory paths asynchronously on a `tokio` blocking pool thread.
pub async fn scan_audio_paths_async(paths: Vec<PathBuf>) -> MusicResult<Vec<TrackMetadata>> {
    tokio::task::spawn_blocking(move || scan_audio_paths_sync(&paths))
        .await
        .map_err(|err| MusicError::WorkerJoin(err.to_string()))?
}

/// Synchronously scans files and directories (up to 3 nested levels) for supported audio tracks.
pub fn scan_audio_paths_sync(paths: &[PathBuf]) -> MusicResult<Vec<TrackMetadata>> {
    let mut audio_files = Vec::new();
    for path in paths {
        collect_audio_files(path, 0, &mut audio_files)?;
    }

    audio_files.sort_by(|a, b| {
        let a_str = a.to_string_lossy().to_ascii_lowercase();
        let b_str = b.to_string_lossy().to_ascii_lowercase();
        a_str.cmp(&b_str)
    });
    audio_files.dedup();

    let mut tracks: Vec<TrackMetadata> = audio_files
        .iter()
        .map(|file| read_track_metadata_sync(file))
        .collect();

    tracks.sort_by(|a, b| {
        a.album
            .to_ascii_lowercase()
            .cmp(&b.album.to_ascii_lowercase())
            .then_with(|| a.track_number.cmp(&b.track_number))
            .then_with(|| {
                a.title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase())
            })
    });

    Ok(tracks)
}

/// Groups a slice of tracks into sorted [`AlbumGroup`] buckets.
pub fn group_by_albums(tracks: &[TrackMetadata]) -> Vec<AlbumGroup> {
    let mut map: BTreeMap<String, AlbumGroup> = BTreeMap::new();

    for (idx, track) in tracks.iter().enumerate() {
        let key = track.album.to_ascii_lowercase();
        map.entry(key)
            .and_modify(|group| group.track_indices.push(idx))
            .or_insert_with(|| AlbumGroup {
                album: track.album.clone(),
                artist: track.artist.clone(),
                track_indices: vec![idx],
                accent: track.cover_accent,
            });
    }

    map.into_values().collect()
}

/// Groups a slice of tracks into sorted [`FolderGroup`] buckets by parent directory.
pub fn group_by_folders(tracks: &[TrackMetadata]) -> Vec<FolderGroup> {
    let mut map: BTreeMap<PathBuf, FolderGroup> = BTreeMap::new();

    for (idx, track) in tracks.iter().enumerate() {
        let dir = track
            .path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let name = track.folder_name();
        map.entry(dir.clone())
            .and_modify(|group| group.track_indices.push(idx))
            .or_insert_with(|| FolderGroup {
                directory: dir,
                name,
                track_indices: vec![idx],
            });
    }

    map.into_values().collect()
}

fn collect_audio_files(path: &Path, depth: u8, out: &mut Vec<PathBuf>) -> MusicResult<()> {
    if path.is_file() {
        if is_supported_audio_path(path) {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }

    if !path.is_dir() || depth > 3 {
        return Ok(());
    }

    let entries = std::fs::read_dir(path).map_err(|source| MusicError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    for entry in entries.flatten() {
        let child = entry.path();
        if child.is_dir() {
            let _ = collect_audio_files(&child, depth + 1, out);
        } else if child.is_file() && is_supported_audio_path(&child) {
            out.push(child);
        }
    }

    Ok(())
}

fn extract_replay_gain(tag: &lofty::tag::Tag) -> Option<f32> {
    let mut album_fallback = None;
    for item in tag.items() {
        let Some(val) = item.value().text() else {
            continue;
        };
        let key_debug = format!("{:?}", item.key()).to_ascii_lowercase();
        if key_debug.contains("replaygain")
            && key_debug.contains("track")
            && key_debug.contains("gain")
        {
            if let Some(parsed) = parse_replay_gain_db(val) {
                return Some(parsed);
            }
        } else if key_debug.contains("replaygain")
            && key_debug.contains("album")
            && key_debug.contains("gain")
            && album_fallback.is_none()
        {
            album_fallback = parse_replay_gain_db(val);
        }
    }
    album_fallback
}

fn decode_cover_thumbnail(bytes: &[u8]) -> Option<CoverArt> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > MAX_COVER_DIMENSION || img.height() > MAX_COVER_DIMENSION {
        img.thumbnail(MAX_COVER_DIMENSION, MAX_COVER_DIMENSION)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(CoverArt {
        width,
        height,
        rgba: Arc::new(rgba.into_raw()),
    })
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::decoder::generate_synthetic_wav_bytes;

    #[test]
    fn folder_scanner_indexes_synthetic_wav_and_groups_albums_and_folders() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lottus_music_scan_{unique}"));
        let sub = dir.join("Obsidian Sessions");
        std::fs::create_dir_all(&sub).expect("create temp music dir");

        let wav = generate_synthetic_wav_bytes(44_100, 2, 440.0, 0.5);
        std::fs::write(sub.join("01 - Lotus Intro.wav"), &wav).expect("write wav 1");
        std::fs::write(sub.join("02 - Midnight Glass.wav"), &wav).expect("write wav 2");
        std::fs::write(sub.join("notes.txt"), b"ignored").expect("write txt");

        let tracks = scan_audio_paths_sync(std::slice::from_ref(&dir)).expect("scan must succeed");
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].sample_rate_hz, Some(44_100));
        assert_eq!(tracks[0].channels, Some(2));
        assert!(tracks[0].duration.as_millis() >= 450);

        let albums = group_by_albums(&tracks);
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].track_indices.len(), 2);

        let folders = group_by_folders(&tracks);
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].name, "Obsidian Sessions");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
