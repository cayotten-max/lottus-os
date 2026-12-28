//! OS-isolated media session controls (`Windows` dev mock vs real Linux `MPRIS2` D-Bus via `zbus`).
//!
//! Exports `org.mpris.MediaPlayer2.lottus_music` (`org.mpris.MediaPlayer2` and
//! `org.mpris.MediaPlayer2.Player`) on Linux desktop sessions while degrading silently in
//! headless environments (such as GitHub Actions CI containers) with zero panics.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use lottus_core::MediaPlaybackState;

use crate::track::TrackMetadata;

/// Canonical D-Bus well-known bus name exported by **`Lottus Music`** on Linux.
pub const MPRIS2_BUS_NAME: &str = "org.mpris.MediaPlayer2.lottus_music";

/// Canonical D-Bus object path required by the `FreeDesktop` `MPRIS2` specification.
pub const MPRIS2_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";

/// Inbound media-key / D-Bus control commands received from desktop shells (Wayland bar, KDE/GNOME).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MprisCommand {
    /// Start or resume playback.
    Play,
    /// Pause playback.
    Pause,
    /// Toggle between playing and paused.
    PlayPause,
    /// Skip to next track in queue.
    Next,
    /// Return to previous track in queue.
    Previous,
    /// Stop playback completely.
    Stop,
}

/// Normalized `MPRIS2` track metadata structure validated across both Windows and Linux tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MprisMetadata {
    /// D-Bus object path (`mpris:trackid`, e.g., `/org/lottusos/LottusMusic/track/...`).
    pub track_id: String,
    /// Track duration in microseconds (`mpris:length`).
    pub length_micros: i64,
    /// Track title (`xesam:title`).
    pub title: String,
    /// Track artist list (`xesam:artist`).
    pub artists: Vec<String>,
    /// Track album (`xesam:album`).
    pub album: String,
    /// Source file URI (`xesam:url`).
    pub url: String,
}

/// Converts [`MediaPlaybackState`] to the exact `MPRIS2` `PlaybackStatus` string.
pub const fn mpris_playback_status(state: MediaPlaybackState) -> &'static str {
    match state {
        MediaPlaybackState::Playing => "Playing",
        MediaPlaybackState::Paused => "Paused",
        MediaPlaybackState::Stopped => "Stopped",
    }
}

/// Builds a specification-compliant [`MprisMetadata`] record from [`TrackMetadata`].
pub fn build_mpris_metadata(track: Option<&TrackMetadata>) -> Option<MprisMetadata> {
    let track = track?;
    let slug: String = track
        .title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    let clean_slug = if slug.is_empty() {
        "active".to_owned()
    } else {
        slug
    };
    let length_micros = i64::try_from(track.duration.as_micros()).unwrap_or(i64::MAX);
    let url = format!("file://{}", track.path.to_string_lossy().replace('\\', "/"));

    Some(MprisMetadata {
        track_id: format!("/org/lottusos/LottusMusic/track/{clean_slug}"),
        length_micros,
        title: track.title.clone(),
        artists: vec![track.artist.clone()],
        album: track.album.clone(),
        url,
    })
}

/// Snapshot published to desktop media session controls (`SMTC` / `MPRIS2`).
#[derive(Debug, Clone, Default)]
pub struct MediaControlState {
    /// Active track title, if any.
    pub title: Option<String>,
    /// Active artist name, if any.
    pub artist: Option<String>,
    /// Active album title, if any.
    pub album: Option<String>,
    /// Normalized `MPRIS2` track metadata.
    pub mpris_metadata: Option<MprisMetadata>,
    /// Current playback state.
    pub playback_state: MediaPlaybackState,
    /// Current playback position.
    pub position: Duration,
}

/// OS-isolated contract for desktop media keys and session metadata reporting.
pub trait MediaControlsBackend: Send + Sync {
    /// Returns the backend identifier (`"windows-smtc-dev"` or `"linux-mpris2-zbus"`).
    fn backend_name(&self) -> &'static str;

    /// Publishes active track metadata to the desktop environment.
    fn update_track(&self, track: Option<&TrackMetadata>);

    /// Publishes the current playback state (`Stopped`, `Playing`, `Paused`).
    fn update_playback_state(&self, state: MediaPlaybackState);

    /// Publishes the current playback position.
    fn update_position(&self, position: Duration);

    /// Reads back the latest published [`MediaControlState`].
    fn snapshot(&self) -> MediaControlState;

    /// Drains any inbound media-key / D-Bus control commands queued since the last poll.
    fn drain_commands(&self) -> Vec<MprisCommand> {
        Vec::new()
    }
}

/// Windows development implementation of [`MediaControlsBackend`].
#[cfg(target_os = "windows")]
#[derive(Debug, Default)]
pub struct WindowsMediaControls {
    state: Arc<RwLock<MediaControlState>>,
    commands: Arc<Mutex<VecDeque<MprisCommand>>>,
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
            guard.mpris_metadata = build_mpris_metadata(track);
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

    fn drain_commands(&self) -> Vec<MprisCommand> {
        self.commands
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
}

/// Real Linux `MPRIS2` D-Bus service powered by pure-Rust async `zbus 5`.
///
/// Serves `org.mpris.MediaPlayer2` and `org.mpris.MediaPlayer2.Player` under
/// `org.mpris.MediaPlayer2.lottus_music` when a D-Bus session bus is active, and degrades
/// silently in headless environments without a session bus.
#[cfg(target_os = "linux")]
pub struct Mpris2MediaControls {
    state: Arc<RwLock<MediaControlState>>,
    commands: Arc<Mutex<VecDeque<MprisCommand>>>,
    dbus_connected: Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(target_os = "linux")]
impl std::fmt::Debug for Mpris2MediaControls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mpris2MediaControls")
            .field(
                "dbus_connected",
                &self
                    .dbus_connected
                    .load(std::sync::atomic::Ordering::Relaxed),
            )
            .finish_non_exhaustive()
    }
}

#[cfg(target_os = "linux")]
impl Default for Mpris2MediaControls {
    fn default() -> Self {
        Self::start()
    }
}

#[cfg(target_os = "linux")]
impl Mpris2MediaControls {
    /// Initializes `MPRIS2` state and attempts async registration on the user D-Bus session bus.
    ///
    /// Never blocks or panics when `DBUS_SESSION_BUS_ADDRESS` is absent (headless CI safe).
    pub fn start() -> Self {
        let state = Arc::new(RwLock::new(MediaControlState::default()));
        let commands = Arc::new(Mutex::new(VecDeque::new()));
        let dbus_connected = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let has_session_bus =
            std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some_and(|v| !v.is_empty());

        if has_session_bus {
            let st = Arc::clone(&state);
            let cmd = Arc::clone(&commands);
            let flag = Arc::clone(&dbus_connected);

            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    serve_mpris2_dbus(st, cmd, flag).await;
                });
            } else {
                let _ = std::thread::Builder::new()
                    .name("lottus-mpris2-dbus".to_owned())
                    .spawn(move || {
                        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                        {
                            rt.block_on(serve_mpris2_dbus(st, cmd, flag));
                        }
                    });
            }
        }

        Self {
            state,
            commands,
            dbus_connected,
        }
    }

    /// Returns `true` when the `org.mpris.MediaPlayer2.lottus_music` D-Bus service is registered.
    pub fn is_dbus_connected(&self) -> bool {
        self.dbus_connected
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[cfg(target_os = "linux")]
impl MediaControlsBackend for Mpris2MediaControls {
    fn backend_name(&self) -> &'static str {
        "linux-mpris2-zbus"
    }

    fn update_track(&self, track: Option<&TrackMetadata>) {
        if let Ok(mut guard) = self.state.write() {
            guard.title = track.map(|t| t.title.clone());
            guard.artist = track.map(|t| t.artist.clone());
            guard.album = track.map(|t| t.album.clone());
            guard.mpris_metadata = build_mpris_metadata(track);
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

    fn drain_commands(&self) -> Vec<MprisCommand> {
        self.commands
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
}

#[cfg(target_os = "linux")]
struct MprisRootInterface;

#[cfg(target_os = "linux")]
#[allow(clippy::pedantic)]
#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl MprisRootInterface {
    fn raise(&self) {}

    fn quit(&self) {}

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &'static str {
        "Lottus Music"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &'static str {
        "lottus-music"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec!["file".to_owned()]
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![
            "audio/flac".to_owned(),
            "audio/mpeg".to_owned(),
            "audio/ogg".to_owned(),
            "audio/wav".to_owned(),
            "audio/mp4".to_owned(),
        ]
    }
}

#[cfg(target_os = "linux")]
struct MprisPlayerInterface {
    state: Arc<RwLock<MediaControlState>>,
    commands: Arc<Mutex<VecDeque<MprisCommand>>>,
}

#[cfg(target_os = "linux")]
impl MprisPlayerInterface {
    fn push_command(&self, cmd: MprisCommand) {
        if let Ok(mut queue) = self.commands.lock() {
            queue.push_back(cmd);
        }
    }
}

#[cfg(target_os = "linux")]
#[allow(clippy::pedantic)]
#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayerInterface {
    fn play(&self) {
        self.push_command(MprisCommand::Play);
    }

    fn pause(&self) {
        self.push_command(MprisCommand::Pause);
    }

    fn play_pause(&self) {
        self.push_command(MprisCommand::PlayPause);
    }

    fn next(&self) {
        self.push_command(MprisCommand::Next);
    }

    fn previous(&self) {
        self.push_command(MprisCommand::Previous);
    }

    fn stop(&self) {
        self.push_command(MprisCommand::Stop);
    }

    #[zbus(property)]
    fn playback_status(&self) -> String {
        let state = self
            .state
            .read()
            .map_or(MediaPlaybackState::Stopped, |g| g.playback_state);
        mpris_playback_status(state).to_owned()
    }

    #[zbus(property)]
    fn metadata(&self) -> std::collections::HashMap<String, zbus::zvariant::OwnedValue> {
        use std::collections::HashMap;
        use zbus::zvariant::{Array, ObjectPath, OwnedValue, Str};

        let mut map: HashMap<String, OwnedValue> = HashMap::new();
        let meta = self
            .state
            .read()
            .ok()
            .and_then(|g| g.mpris_metadata.clone());

        if let Some(meta) = meta {
            if let Ok(path) = ObjectPath::try_from(meta.track_id.as_str()) {
                map.insert("mpris:trackid".to_owned(), OwnedValue::from(path));
            }
            map.insert(
                "mpris:length".to_owned(),
                OwnedValue::from(meta.length_micros),
            );
            map.insert(
                "xesam:title".to_owned(),
                OwnedValue::from(Str::from(meta.title)),
            );
            if let Ok(val) = OwnedValue::try_from(Array::from(meta.artists)) {
                map.insert("xesam:artist".to_owned(), val);
            }
            map.insert(
                "xesam:album".to_owned(),
                OwnedValue::from(Str::from(meta.album)),
            );
            map.insert(
                "xesam:url".to_owned(),
                OwnedValue::from(Str::from(meta.url)),
            );
        }
        map
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        self.state.read().map_or(0, |g| {
            i64::try_from(g.position.as_micros()).unwrap_or(i64::MAX)
        })
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

#[cfg(target_os = "linux")]
async fn serve_mpris2_dbus(
    state: Arc<RwLock<MediaControlState>>,
    commands: Arc<Mutex<VecDeque<MprisCommand>>>,
    connected_flag: Arc<std::sync::atomic::AtomicBool>,
) {
    let Ok(builder) = zbus::connection::Builder::session() else {
        return;
    };
    let Ok(builder) = builder.name(MPRIS2_BUS_NAME) else {
        return;
    };
    let Ok(builder) = builder.serve_at(MPRIS2_OBJECT_PATH, MprisRootInterface) else {
        return;
    };
    let Ok(builder) =
        builder.serve_at(MPRIS2_OBJECT_PATH, MprisPlayerInterface { state, commands })
    else {
        return;
    };

    if let Ok(_conn) = builder.build().await {
        connected_flag.store(true, std::sync::atomic::Ordering::Relaxed);
        std::future::pending::<()>().await;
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
        Box::new(Mpris2MediaControls::start())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn mpris2_metadata_builder_and_graceful_backend_work_without_dbus() {
        let mut track =
            TrackMetadata::fallback_from_path(PathBuf::from("/music/Obsidian Lotus.flac"));
        "Obsidian Lotus".clone_into(&mut track.title);
        "Lottus Synth".clone_into(&mut track.artist);
        "Phase Four".clone_into(&mut track.album);
        track.duration = Duration::from_secs(215);

        let meta = build_mpris_metadata(Some(&track)).expect("metadata must build");
        assert!(
            meta.track_id
                .starts_with("/org/lottusos/LottusMusic/track/")
        );
        assert_eq!(meta.length_micros, 215_000_000);
        assert_eq!(meta.title, "Obsidian Lotus");
        assert_eq!(meta.artists, vec!["Lottus Synth"]);
        assert_eq!(meta.album, "Phase Four");
        assert_eq!(meta.url, "file:///music/Obsidian Lotus.flac");
        assert_eq!(
            mpris_playback_status(MediaPlaybackState::Playing),
            "Playing"
        );
        assert_eq!(mpris_playback_status(MediaPlaybackState::Paused), "Paused");
        assert_eq!(
            mpris_playback_status(MediaPlaybackState::Stopped),
            "Stopped"
        );

        let controls = default_media_controls();
        controls.update_track(Some(&track));
        controls.update_playback_state(MediaPlaybackState::Playing);
        controls.update_position(Duration::from_secs(42));

        let snap = controls.snapshot();
        assert_eq!(snap.title.as_deref(), Some("Obsidian Lotus"));
        assert_eq!(snap.playback_state, MediaPlaybackState::Playing);
        assert_eq!(snap.position, Duration::from_secs(42));
        assert!(snap.mpris_metadata.is_some());
        assert_eq!(controls.drain_commands(), Vec::new());
    }
}
