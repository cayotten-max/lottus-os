//! **Lottus Music** — minimalist 165Hz Big Sur Purple music player with Mini Player mode.
//!
//! Launch with audio files or folders:
//! `cargo run -p lottus-music -- C:\caminho\para\musicas`

#![forbid(unsafe_code)]

mod mini_view;
mod views;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::widget::image::Handle;
use iced::{Element, Event, Subscription, Task, Theme, event, keyboard, window};
use lottus_core::{MediaPlaybackState, OS_NAME, ThemeMode, palette as core_palette};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringColor, SpringConfig};
use lottus_music_core::{
    AudioEngine, AudioSource, EngineSnapshot, PlayQueue, SUPPORTED_AUDIO_EXTENSIONS, TrackMetadata,
    generate_synthetic_wav_bytes, scan_audio_paths_async,
};
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId};

use crate::mini_view::{FULL_PLAYER_SIZE, MINI_PLAYER_SIZE};

const SIDEBAR_ITEM_STRIDE: f32 = 46.0;

/// Active navigation tab in the full-size Big Sur sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicTab {
    /// Active playback queue with track reordering.
    Queue,
    /// Album groups discovered from tags.
    Albums,
    /// Folder groups discovered from directory layout.
    Folders,
}

impl MusicTab {
    /// Zero-based index inside the sidebar navigation stack.
    pub const fn index(self) -> usize {
        match self {
            Self::Queue => 0,
            Self::Albums => 1,
            Self::Folders => 2,
        }
    }

    /// Display heading for the active section.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Queue => "Fila de Reprodução",
            Self::Albums => "Álbuns",
            Self::Folders => "Pastas",
        }
    }
}

/// Active window layout mode (`Full` vs compact `Mini` Player).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerViewMode {
    /// Full library, album/folder navigation, queue, and Now Playing card.
    Full,
    /// Compact floating Mini Player (cover, title/artist, progress bar, 3 controls).
    Mini,
}

/// Root state for the `Lottus Music` application.
pub struct LottusMusicApp {
    pub(crate) engine: AudioEngine,
    pub(crate) engine_snapshot: EngineSnapshot,
    pub(crate) last_finished_seq: u64,
    pub(crate) library: Vec<TrackMetadata>,
    pub(crate) queue: PlayQueue,
    pub(crate) memory_tracks: HashMap<PathBuf, Vec<u8>>,
    pub(crate) active_cover_handle: Option<Handle>,
    pub(crate) active_tab: MusicTab,
    pub(crate) view_mode: PlayerViewMode,
    pub(crate) sidebar_y: Spring,
    pub(crate) progress_visual: Spring,
    pub(crate) cover_reveal: Spring,
    pub(crate) cover_tint: SpringColor,
    pub(crate) theme: AnimatedTheme,
    pub(crate) clock: MotionClock,
    pub(crate) wallpapers: WallpaperCatalog,
    pub(crate) backdrop_wallpaper: WallpaperId,
    pub(crate) status_message: String,
}

/// Messages processed by [`LottusMusicApp::update`].
#[derive(Debug, Clone)]
pub enum Message {
    /// Frame tick emitted only while playing or animating springs.
    Tick(Instant),
    /// Global keyboard or file drag-and-drop event.
    WindowEvent(Event),
    /// Switches active sidebar tab.
    SelectTab(MusicTab),
    /// Opens native OS multi-file picker (`rfd`).
    OpenFilesDialog,
    /// Opens native OS folder picker (`rfd`).
    OpenFolderDialog,
    /// Selected paths returned by file dialog, CLI args, or drag-and-drop.
    ImportPaths(Vec<PathBuf>),
    /// Background `lofty` metadata scan completed.
    LibraryScanned(Result<Vec<TrackMetadata>, String>),
    /// Generates and plays a synthetic demo chord WAV off the UI thread.
    LoadDemoTrack,
    /// Plays the generated synthetic demo WAV track.
    DemoTrackReady {
        /// Synthetic track metadata.
        track: TrackMetadata,
        /// Encoded WAV bytes.
        wav_bytes: Vec<u8>,
    },
    /// Toggles Play / Pause (`Space`).
    TogglePlayPause,
    /// Advances to the next track (`→`).
    NextTrack,
    /// Goes to the previous track (`←`).
    PrevTrack,
    /// Selects and plays a track by queue index.
    PlayQueueIndex(usize),
    /// Removes a track from the queue.
    RemoveQueueIndex(usize),
    /// Reorders a track inside the queue (`from`, `to`).
    MoveQueueItem(usize, usize),
    /// Replaces queue with all tracks from the selected album.
    PlayAlbum(String),
    /// Replaces queue with all tracks from the selected folder.
    PlayFolder(PathBuf),
    /// Seeks playback to a normalized `0.0..=1.0` position.
    SeekFraction(f32),
    /// Adjusts linear output volume (`0.0..=1.0`).
    VolumeChanged(f32),
    /// Toggles mute (`U`).
    ToggleMute,
    /// Toggles shuffle mode (`S`).
    ToggleShuffle,
    /// Cycles repeat mode (`R`).
    CycleRepeat,
    /// Toggles `ReplayGain` loudness normalization.
    ToggleReplayGain,
    /// Toggles compact **Mini Player** mode (`M`).
    ToggleMiniPlayer,
    /// Smoothly toggles Dark (**Purple Obsidian**) / Light (**Lotus Mist**) (`T`).
    ToggleTheme,
}

impl LottusMusicApp {
    /// Boots `Lottus Music` with OS-native audio output (`WASAPI` on Windows) and CLI arguments.
    pub fn boot() -> (Self, Task<Message>) {
        let cli_paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        Self::boot_with_engine(AudioEngine::start_default(), cli_paths)
    }

    /// Boots `Lottus Music` with an explicit [`AudioEngine`] (used by CLI and headless tests).
    pub fn boot_with_engine(
        engine: AudioEngine,
        initial_paths: Vec<PathBuf>,
    ) -> (Self, Task<Message>) {
        let engine_snapshot = engine.snapshot();
        let last_finished_seq = engine_snapshot.finished_seq;

        let mut app = Self {
            engine,
            engine_snapshot,
            last_finished_seq,
            library: Vec::new(),
            queue: PlayQueue::new(),
            memory_tracks: HashMap::new(),
            active_cover_handle: None,
            active_tab: MusicTab::Queue,
            view_mode: PlayerViewMode::Full,
            sidebar_y: Spring::new(
                0.0,
                SpringConfig::critically_damped().with_rest_thresholds(RestThresholds::pixels()),
            ),
            progress_visual: Spring::new(0.0, SpringConfig::snappy()),
            cover_reveal: Spring::new(1.0, SpringConfig::gentle()),
            cover_tint: SpringColor::from_core(
                core_palette::AMETHYST_PRIMARY,
                SpringConfig::gentle(),
            ),
            theme: AnimatedTheme::new(ThemeMode::Dark),
            clock: MotionClock::target_165hz(),
            wallpapers: WallpaperCatalog::bundled(),
            backdrop_wallpaper: WallpaperId::ObsidianLotus,
            status_message: "Pronto. Adicione músicas, uma pasta ou teste a Faixa Demo (WAV)."
                .to_owned(),
        };

        let task = if initial_paths.is_empty() {
            Task::none()
        } else {
            app.start_scan_paths(initial_paths)
        };

        (app, task)
    }

    /// Returns the window title reflecting active track and Mini Player state.
    pub fn title(&self) -> String {
        let prefix = match self.view_mode {
            PlayerViewMode::Full => format!("{OS_NAME} Music"),
            PlayerViewMode::Mini => format!("{OS_NAME} Mini"),
        };

        self.queue.current_track().map_or(prefix.clone(), |track| {
            format!("{} — {} | {prefix}", track.title, track.artist)
        })
    }

    /// Returns the live `SpringColor`-interpolated [`iced::Theme`].
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Returns the duration of the active track (falling back to engine header estimate).
    pub fn active_duration(&self) -> Duration {
        let engine_dur = self.engine_snapshot.duration;
        if !engine_dur.is_zero() {
            return engine_dur;
        }
        self.queue
            .current_track()
            .map_or(Duration::ZERO, |t| t.duration)
    }

    /// Returns `true` when any UI spring is actively moving.
    pub fn has_active_springs(&self) -> bool {
        self.sidebar_y.is_active()
            || self.progress_visual.is_active()
            || self.cover_reveal.is_active()
            || self.cover_tint.is_active()
            || self.theme.is_active()
    }

    /// Returns `true` when audio playback is actively running.
    pub fn is_playing(&self) -> bool {
        self.engine_snapshot.state == MediaPlaybackState::Playing
    }

    /// Returns `true` iff `iced::window::frames()` must stay active (zero-GPU idle when paused).
    pub fn needs_frame_ticks(&self) -> bool {
        self.is_playing() || self.has_active_springs()
    }

    /// Subscribes to lightweight input events always and to `window::frames()` only when active.
    pub fn subscription(&self) -> Subscription<Message> {
        let input = event::listen().map(Message::WindowEvent);
        if self.needs_frame_ticks() {
            Subscription::batch([input, window::frames().map(Message::Tick)])
        } else {
            input
        }
    }

    /// Processes application messages cleanly without blocking the UI thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::WindowEvent(evt) => return self.handle_window_event(&evt),
            Message::SelectTab(tab) => self.select_tab(tab),
            Message::OpenFilesDialog => {
                return Task::perform(pick_audio_files_async(), Message::ImportPaths);
            }
            Message::OpenFolderDialog => {
                return Task::perform(pick_audio_folder_async(), Message::ImportPaths);
            }
            Message::ImportPaths(paths) => return self.start_scan_paths(paths),
            Message::LibraryScanned(res) => self.handle_library_scanned(res),
            Message::LoadDemoTrack => return self.start_load_demo_track(),
            Message::DemoTrackReady { track, wav_bytes } => {
                self.handle_demo_ready(track, wav_bytes);
            }
            Message::TogglePlayPause => self.toggle_play_pause(),
            Message::NextTrack => self.advance_track(true, true),
            Message::PrevTrack => self.advance_track(false, true),
            Message::PlayQueueIndex(idx) => {
                if self.queue.select(idx).is_some() {
                    self.start_current_queue_track(true);
                }
            }
            Message::RemoveQueueIndex(idx) => self.handle_remove_queue_index(idx),
            Message::MoveQueueItem(from, to) => {
                if self.queue.reorder(from, to) {
                    self.set_status("Fila reordenada.");
                }
            }
            Message::PlayAlbum(album) => self.play_filtered_album(&album),
            Message::PlayFolder(dir) => self.play_filtered_folder(&dir),
            Message::SeekFraction(fraction) => self.handle_seek_fraction(fraction),
            Message::VolumeChanged(vol) => {
                self.engine.set_volume(vol);
                self.engine_snapshot = self.engine.snapshot();
            }
            Message::ToggleMute => {
                self.engine.toggle_mute();
                self.engine_snapshot = self.engine.snapshot();
            }
            Message::ToggleShuffle => {
                let on = self.queue.toggle_shuffle();
                self.set_status(if on {
                    "Ordem aleatória (Shuffle) ativada."
                } else {
                    "Ordem sequencial restaurada."
                });
            }
            Message::CycleRepeat => {
                let mode = self.queue.cycle_repeat();
                self.set_status(mode.label());
            }
            Message::ToggleReplayGain => self.toggle_replay_gain(),
            Message::ToggleMiniPlayer => return self.toggle_mini_player(),
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.status_message =
                    format!("Tema em transição 165Hz -> {}.", next.display_name());
                self.notify_woke();
            }
        }
        Task::none()
    }

    fn set_status(&mut self, msg: &str) {
        msg.clone_into(&mut self.status_message);
    }

    fn select_tab(&mut self, tab: MusicTab) {
        self.active_tab = tab;
        let idx_f32 = f32::from(u16::try_from(tab.index()).unwrap_or(0));
        self.sidebar_y.set_target(idx_f32 * SIDEBAR_ITEM_STRIDE);
        self.notify_woke();
    }

    fn toggle_replay_gain(&mut self) {
        let next = !self.engine_snapshot.normalize_replay_gain;
        self.engine.set_normalize_replay_gain(next);
        self.engine_snapshot = self.engine.snapshot();
        self.set_status(if next {
            "Normalização ReplayGain habilitada."
        } else {
            "Normalização ReplayGain desativada."
        });
    }

    /// Renders the active `Lottus Music` layout (`Full` or `Mini Player`).
    pub fn view(&self) -> Element<'_, Message> {
        views::view_app(self)
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);
        self.engine_snapshot = self.engine.snapshot();

        // Detect natural end-of-track and auto-advance gaplessly.
        if self.engine_snapshot.finished_seq > self.last_finished_seq {
            self.last_finished_seq = self.engine_snapshot.finished_seq;
            self.advance_track(true, false);
        }

        let dur = self.active_duration();
        if !dur.is_zero() {
            #[allow(clippy::cast_possible_truncation)]
            let frac = (self.engine_snapshot.position.as_secs_f64() / dur.as_secs_f64())
                .clamp(0.0, 1.0) as f32;
            self.progress_visual.set_target(frac);
        }

        self.sidebar_y.step(dt);
        self.progress_visual.step(dt);
        self.cover_reveal.step(dt);
        self.cover_tint.step(dt);
        self.theme.step(dt);

        self.clock.end_frame(self.active_tick_units());
    }

    fn active_tick_units(&self) -> usize {
        usize::from(self.is_playing())
            + usize::from(self.sidebar_y.is_active())
            + usize::from(self.progress_visual.is_active())
            + usize::from(self.cover_reveal.is_active())
            + self.cover_tint.active_count()
            + self.theme.active_spring_count()
    }

    fn notify_woke(&mut self) {
        self.clock.notify_woke(self.active_tick_units());
    }

    fn handle_window_event(&mut self, evt: &Event) -> Task<Message> {
        match evt {
            Event::Window(window::Event::FileDropped(path)) => {
                self.start_scan_paths(vec![path.clone()])
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => self.handle_key(key),
            _ => Task::none(),
        }
    }

    fn handle_key(&mut self, key: &keyboard::Key) -> Task<Message> {
        match key {
            keyboard::Key::Named(Named::Space) => self.update(Message::TogglePlayPause),
            keyboard::Key::Named(Named::ArrowRight) => self.update(Message::NextTrack),
            keyboard::Key::Named(Named::ArrowLeft) => self.update(Message::PrevTrack),
            keyboard::Key::Character(ch) => match ch.as_str() {
                "m" | "M" => self.update(Message::ToggleMiniPlayer),
                "s" | "S" => self.update(Message::ToggleShuffle),
                "r" | "R" => self.update(Message::CycleRepeat),
                "t" | "T" => self.update(Message::ToggleTheme),
                "u" | "U" => self.update(Message::ToggleMute),
                _ => Task::none(),
            },
            _ => Task::none(),
        }
    }

    fn start_scan_paths(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        if paths.is_empty() {
            return Task::none();
        }
        self.set_status("Indexando tags e capas com lofty em background...");
        Task::perform(
            async move {
                scan_audio_paths_async(paths)
                    .await
                    .map_err(|err| err.to_string())
            },
            Message::LibraryScanned,
        )
    }

    fn handle_library_scanned(&mut self, result: Result<Vec<TrackMetadata>, String>) {
        match result {
            Ok(tracks) if tracks.is_empty() => {
                self.set_status("Nenhum arquivo de áudio suportado encontrado na seleção.");
            }
            Ok(tracks) => {
                let count = tracks.len();
                let was_empty = self.queue.is_empty();
                self.library.extend(tracks.clone());
                self.queue.append_tracks(tracks);
                self.status_message = format!("{count} faixa(s) adicionada(s) à fila.");
                if was_empty {
                    self.start_current_queue_track(true);
                }
            }
            Err(err) => {
                self.status_message = format!("Erro ao escanear músicas: {err}");
            }
        }
    }

    fn start_load_demo_track(&mut self) -> Task<Message> {
        self.set_status("Gerando faixa demo WAV em memória...");
        Task::perform(
            async {
                tokio::task::spawn_blocking(|| {
                    let wav_bytes = generate_synthetic_wav_bytes(48_000, 2, 329.63, 4.0);
                    let mut track =
                        TrackMetadata::fallback_from_path(PathBuf::from("obsidian-lotus-demo.wav"));
                    "Obsidian Lotus Ambient Chord".clone_into(&mut track.title);
                    "LottusOS Synth Engine".clone_into(&mut track.artist);
                    "Obsidian Lotus Demo".clone_into(&mut track.album);
                    track.duration = Duration::from_secs(4);
                    track.sample_rate_hz = Some(48_000);
                    track.bit_depth = Some(16);
                    track.channels = Some(2);
                    "WAV".clone_into(&mut track.format_label);
                    track.replay_gain_db = Some(-3.0);
                    track.cover_accent = core_palette::ORCHID_ACCENT;
                    (track, wav_bytes)
                })
                .await
                .unwrap_or_else(|_| {
                    (
                        TrackMetadata::fallback_from_path(PathBuf::from("demo.wav")),
                        Vec::new(),
                    )
                })
            },
            |(track, wav_bytes)| Message::DemoTrackReady { track, wav_bytes },
        )
    }

    fn handle_demo_ready(&mut self, track: TrackMetadata, wav_bytes: Vec<u8>) {
        if wav_bytes.is_empty() {
            return;
        }
        self.memory_tracks.insert(track.path.clone(), wav_bytes);
        let target_idx = self.queue.len();
        self.library.push(track.clone());
        self.queue.append_tracks(vec![track]);
        self.queue.select(target_idx);
        self.start_current_queue_track(true);
    }

    fn toggle_play_pause(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        match self.engine_snapshot.state {
            MediaPlaybackState::Playing => {
                self.engine.pause();
                self.engine_snapshot.state = MediaPlaybackState::Paused;
            }
            MediaPlaybackState::Paused => {
                self.engine.play();
                self.engine_snapshot.state = MediaPlaybackState::Playing;
            }
            MediaPlaybackState::Stopped => {
                self.start_current_queue_track(true);
            }
        }
        self.notify_woke();
    }

    fn advance_track(&mut self, forward: bool, manual: bool) {
        let next = if forward {
            self.queue.advance_next(manual).is_some()
        } else {
            self.queue.advance_prev().is_some()
        };

        if next {
            self.start_current_queue_track(true);
        } else {
            self.engine.stop();
            self.engine_snapshot = self.engine.snapshot();
            self.progress_visual.set_target(0.0);
            self.set_status("Fim da fila de reprodução.");
        }
    }

    fn start_current_queue_track(&mut self, autoplay: bool) {
        let Some(track) = self.queue.current_track().cloned() else {
            return;
        };

        let source = if let Some(bytes) = self.memory_tracks.get(&track.path) {
            AudioSource::Memory {
                bytes: bytes.clone(),
                extension_hint: Some("wav".to_owned()),
            }
        } else {
            AudioSource::File(track.path.clone())
        };

        self.active_cover_handle = track
            .cover_art
            .as_ref()
            .map(|art| Handle::from_rgba(art.width, art.height, (*art.rgba).clone()));

        self.cover_reveal.snap_to(0.45);
        self.cover_reveal.set_target(1.0);
        self.cover_tint.set_target_core(track.cover_accent);
        self.progress_visual.snap_to(0.0);

        self.engine.load_track(&track, source, autoplay);
        self.engine_snapshot.state = if autoplay {
            MediaPlaybackState::Playing
        } else {
            MediaPlaybackState::Paused
        };
        self.engine_snapshot.position = Duration::ZERO;
        self.engine_snapshot.duration = track.duration;
        self.status_message = format!("Tocando: {} — {}", track.title, track.artist);
        self.notify_woke();
    }

    fn handle_remove_queue_index(&mut self, idx: usize) {
        let was_current = self.queue.current_index() == Some(idx);
        let _ = self.queue.remove(idx);
        if self.queue.is_empty() {
            self.engine.stop();
            self.active_cover_handle = None;
            self.engine_snapshot = self.engine.snapshot();
            self.progress_visual.set_target(0.0);
        } else if was_current {
            self.start_current_queue_track(self.is_playing());
        }
    }

    fn play_filtered_album(&mut self, album: &str) {
        let tracks: Vec<TrackMetadata> = self
            .library
            .iter()
            .filter(|t| t.album.eq_ignore_ascii_case(album))
            .cloned()
            .collect();
        if !tracks.is_empty() {
            self.queue.replace_tracks(tracks, Some(0));
            self.active_tab = MusicTab::Queue;
            self.sidebar_y.set_target(0.0);
            self.start_current_queue_track(true);
        }
    }

    fn play_filtered_folder(&mut self, dir: &Path) {
        let tracks: Vec<TrackMetadata> = self
            .library
            .iter()
            .filter(|t| t.path.parent().is_some_and(|p| p == dir))
            .cloned()
            .collect();
        if !tracks.is_empty() {
            self.queue.replace_tracks(tracks, Some(0));
            self.active_tab = MusicTab::Queue;
            self.sidebar_y.set_target(0.0);
            self.start_current_queue_track(true);
        }
    }

    fn handle_seek_fraction(&mut self, fraction: f32) {
        let dur = self.active_duration();
        if dur.is_zero() {
            return;
        }
        let clamped = fraction.clamp(0.0, 1.0);
        let target = Duration::from_secs_f64(dur.as_secs_f64() * f64::from(clamped));
        self.engine.seek(target);
        self.engine_snapshot.position = target;
        self.progress_visual.set_target(clamped);
        self.notify_woke();
    }

    fn toggle_mini_player(&mut self) -> Task<Message> {
        let (next_mode, target_size) = match self.view_mode {
            PlayerViewMode::Full => (PlayerViewMode::Mini, MINI_PLAYER_SIZE),
            PlayerViewMode::Mini => (PlayerViewMode::Full, FULL_PLAYER_SIZE),
        };
        self.view_mode = next_mode;
        self.status_message = match next_mode {
            PlayerViewMode::Mini => "Modo Mini Player ativado (M para expandir).".to_owned(),
            PlayerViewMode::Full => "Modo Biblioteca completa restaurado.".to_owned(),
        };

        window::latest().and_then(move |id| window::resize(id, target_size))
    }
}

async fn pick_audio_files_async() -> Vec<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Adicionar músicas — Lottus Music")
        .add_filter(
            "Áudio (FLAC, WAV, MP3, OGG, M4A)",
            SUPPORTED_AUDIO_EXTENSIONS,
        )
        .pick_files()
        .await
        .map(|handles| {
            handles
                .into_iter()
                .map(|h| h.path().to_path_buf())
                .collect()
        })
        .unwrap_or_default()
}

async fn pick_audio_folder_async() -> Vec<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Abrir pasta de músicas — Lottus Music")
        .pick_folder()
        .await
        .map(|handle| vec![handle.path().to_path_buf()])
        .unwrap_or_default()
}

fn main() -> iced::Result {
    iced::application(
        LottusMusicApp::boot,
        LottusMusicApp::update,
        LottusMusicApp::view,
    )
    .title(LottusMusicApp::title)
    .theme(LottusMusicApp::theme)
    .subscription(LottusMusicApp::subscription)
    .window_size(FULL_PLAYER_SIZE)
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_music_core::RepeatMode;

    use super::*;

    #[test]
    fn music_app_state_handles_mini_player_queue_and_idle_gpu_saving() {
        let (mut app, _task) =
            LottusMusicApp::boot_with_engine(AudioEngine::start_headless(), Vec::new());

        assert_eq!(app.view_mode, PlayerViewMode::Full);
        assert!(!app.needs_frame_ticks());

        // Toggle Mini Player mode and verify state transition.
        let _ = app.update(Message::ToggleMiniPlayer);
        assert_eq!(app.view_mode, PlayerViewMode::Mini);
        let _ = app.update(Message::ToggleMiniPlayer);
        assert_eq!(app.view_mode, PlayerViewMode::Full);

        // Load synthetic demo WAV track into queue.
        let wav = generate_synthetic_wav_bytes(48_000, 2, 440.0, 1.0);
        let mut track = TrackMetadata::fallback_from_path(PathBuf::from("demo_test.wav"));
        track.duration = Duration::from_secs(1);
        let _ = app.update(Message::DemoTrackReady {
            track,
            wav_bytes: wav,
        });

        assert_eq!(app.queue.len(), 1);
        assert!(app.is_playing());
        assert!(app.needs_frame_ticks());

        // Pause -> once springs finish settling, frame ticks must turn off!
        let _ = app.update(Message::TogglePlayPause);
        assert!(!app.is_playing());

        let mut now = Instant::now();
        for _ in 0..900 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
        assert!(!app.needs_frame_ticks());

        // Shuffle, repeat, replaygain, mute, and theme switches.
        let _ = app.update(Message::ToggleShuffle);
        assert!(app.queue.is_shuffle());
        let _ = app.update(Message::CycleRepeat);
        assert_eq!(app.queue.repeat_mode(), RepeatMode::All);
        let _ = app.update(Message::ToggleMute);
        assert!(app.engine_snapshot.muted);
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.mode(), ThemeMode::Light);
        assert!(app.has_active_springs());
    }

    #[test]
    fn library_tabs_album_folder_playback_and_replay_gain_state() {
        let (mut app, _task) =
            LottusMusicApp::boot_with_engine(AudioEngine::start_headless(), Vec::new());

        let mut t1 = TrackMetadata::fallback_from_path(PathBuf::from("music/album_a/track1.wav"));
        "Album A".clone_into(&mut t1.album);
        let mut t2 = TrackMetadata::fallback_from_path(PathBuf::from("music/album_b/track2.wav"));
        "Album B".clone_into(&mut t2.album);

        let _ = app.update(Message::LibraryScanned(Ok(vec![t1, t2])));
        assert_eq!(app.library.len(), 2);
        assert_eq!(app.queue.len(), 2);

        // Switch tabs via spring sidebar.
        let _ = app.update(Message::SelectTab(MusicTab::Albums));
        assert_eq!(app.active_tab, MusicTab::Albums);
        assert!(app.sidebar_y.is_active());

        // Play specific album replaces queue with that album and returns to Queue tab.
        let _ = app.update(Message::PlayAlbum("Album B".to_owned()));
        assert_eq!(app.active_tab, MusicTab::Queue);
        assert_eq!(app.queue.len(), 1);
        assert_eq!(
            app.queue.current_track().map(|t| t.album.as_str()),
            Some("Album B")
        );

        // Play specific folder filters by directory.
        let _ = app.update(Message::PlayFolder(PathBuf::from("music/album_a")));
        assert_eq!(app.queue.len(), 1);
        assert_eq!(
            app.queue.current_track().map(|t| t.album.as_str()),
            Some("Album A")
        );

        // ReplayGain toggle flips normalization flag cleanly.
        assert!(app.engine_snapshot.normalize_replay_gain);
        let _ = app.update(Message::ToggleReplayGain);
        assert!(!app.engine_snapshot.normalize_replay_gain);
    }
}
