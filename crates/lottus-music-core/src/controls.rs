//! OS-isolated media session controls (`Windows` dev mock vs Linux `MPRIS2` stub for Stage 4.2).

use std::sync::RwLock;
use std::time::Duration;

use lottus_core::MediaPlaybackState;

use crate::track::TrackMetadata;

/// Snapshot published to desktop media session controls (`SMTC` / `MPRIS2`).
#[derive(Debug, Clone, Default)]
pub struct MediaControlState {
    /// Active track title, if any.
    pub title: Option<String>,
    /// Active artist name, if any.
    pub artist: Option<String>,
    /// Active album title, if any.
    pub album: Option<String>,
    /// Current playback state.
    pub playback_state: MediaPlaybackState,
    /// Current playback position.
    pub position: Duration,
}

/// OS-isolated contract for desktop media keys and session metadata reporting.
pub trait MediaControlsBackend: Send + Sync {
    /// Returns the backend identifier (`"windows-smtc-dev"` or `"linux-mpris2-stub"`).
    fn backend_name(&self) -> &'static str;

    /// Publishes active track metadata to the desktop environment.
    fn update_track(&self, track: Option<&TrackMetadata>);

    /// Publishes the current playback state (`Stopped`, `Playing`, `Paused`).
    fn update_playback_state(&self, state: MediaPlaybackState);

    /// Publishes the current playback position.
    fn update_position(&self, position: Duration);

    /// Reads back the latest published [`MediaControlState`].
    fn snapshot(&self) -> MediaControlState;
}

/// Windows development implementation of [`MediaControlsBackend`].
#[cfg(target_os = "windows")]
#[derive(Debug, Default)]
pub struct WindowsMediaControls {
    state: RwLock<MediaControlState>,
}

#[cfg(target_os = "windows")]
impl MediaControlsBackend for WindowsMediaControls {
    fn backend_name(&self) -> &'static str {
        "windows-smtc-dev"
    }

    fn update_track(&self, track: Option<&TrackMetadata>) {
        if let Ok(mut guard) = self.state.write() {
            guard.title = track.map(|t| t.title.clone());
            guard.artist = track.map(|t| t.artist.clone());
            guard.album = track.map(|t| t.album.clone());
        }
    }

    fn update_playback_state(&self, state: MediaPlaybackState) {
        if let Ok(mut guard) = self.state.write() {
            guard.playback_state = state;
        }
    }

    fn update_position(&self, position: Duration) {
        if let Ok(mut guard) = self.state.write() {
            guard.position = position;
        }
    }

    fn snapshot(&self) -> MediaControlState {
        self.state
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Linux `MPRIS2` D-Bus stub ready for Stage 4.2 implementation.
#[cfg(target_os = "linux")]
#[derive(Debug, Default)]
pub struct Mpris2MediaControls {
    state: RwLock<MediaControlState>,
}

#[cfg(target_os = "linux")]
impl MediaControlsBackend for Mpris2MediaControls {
    fn backend_name(&self) -> &'static str {
        "linux-mpris2-stub"
    }

    fn update_track(&self, track: Option<&TrackMetadata>) {
        if let Ok(mut guard) = self.state.write() {
            guard.title = track.map(|t| t.title.clone());
            guard.artist = track.map(|t| t.artist.clone());
            guard.album = track.map(|t| t.album.clone());
        }
    }

    fn update_playback_state(&self, state: MediaPlaybackState) {
        if let Ok(mut guard) = self.state.write() {
            guard.playback_state = state;
        }
    }

    fn update_position(&self, position: Duration) {
        if let Ok(mut guard) = self.state.write() {
            guard.position = position;
        }
    }

    fn snapshot(&self) -> MediaControlState {
        self.state
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Instantiates the platform-appropriate [`MediaControlsBackend`].
pub fn default_media_controls() -> Box<dyn MediaControlsBackend> {
    #[cfg(target_os = "windows")]
    {
        Box::new(WindowsMediaControls::default())
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(Mpris2MediaControls::default())
    }
}
