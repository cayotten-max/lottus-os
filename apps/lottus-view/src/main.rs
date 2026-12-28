//! **Lottus View** — instant 165Hz GPU-accelerated photo and animated GIF/WebP viewer.
//!
//! Launch with a file or folder path:
//! `cargo run -p lottus-view -- path/to/photo.png`

#![forbid(unsafe_code)]

mod viewport;
mod views;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::keyboard::key::Named;
use iced::widget::image::{FilterMethod, Handle};
use iced::{Element, Event, Size, Subscription, Task, Theme, event, keyboard, window};
use lottus_core::{OS_NAME, ThemeMode};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringConfig, SpringVec2};
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId};
use lottus_view_core::{
    AnimationPlayer, DecodedMedia, FolderNavigator, MediaLoader, PlaybackSpeed,
    SUPPORTED_EXTENSIONS, decode_bytes_async, generate_demo_animated_gif_bytes,
};

use crate::viewport::ViewportAction;

const MIN_ZOOM: f32 = 0.15;
const MAX_ZOOM: f32 = 24.0;

/// Visibility mode for the surrounding window chrome (`H` shortcut).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiChrome {
    /// Standard translucent Big Sur toolbar, animation bar, and status bar.
    Full,
    /// Distraction-free canvas showing only the media and a subtle restore button.
    Clean,
}

/// Visibility mode for the floating translucent metadata panel (`I` shortcut).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorState {
    /// Metadata panel visible on the right side of the stage.
    Visible,
    /// Metadata panel hidden.
    Hidden,
}

/// Asynchronous loading status displayed without blocking the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadingState {
    /// Idle with no active load error.
    Idle,
    /// Background decode task currently running.
    Loading(String),
    /// Most recent decode or folder scan returned an error.
    Error(String),
}

/// GPU-ready media currently displayed on the viewport.
pub struct LoadedVisual {
    /// Decoded metadata and RGBA8 pixel buffers shared with `lottus-view-core`.
    pub media: Arc<DecodedMedia>,
    /// Pre-built `iced` GPU handles (one per frame) kept ready in VRAM.
    pub handles: Vec<Handle>,
    /// Frame-accurate GIF/WebP animation controller.
    pub player: AnimationPlayer,
}

impl LoadedVisual {
    /// Uploads/wraps all RGBA8 frames into VRAM-ready `iced::widget::image::Handle` instances.
    pub fn from_decoded(media: Arc<DecodedMedia>) -> Self {
        let handles = media
            .frames
            .iter()
            .map(|frame| Handle::from_rgba(frame.width, frame.height, (*frame.rgba).clone()))
            .collect();
        let player = AnimationPlayer::from_frames(&media.frames);
        Self {
            media,
            handles,
            player,
        }
    }

    /// Returns the GPU handle for the currently displayed frame.
    pub fn active_handle(&self) -> Handle {
        self.handles
            .get(self.player.current_frame())
            .or_else(|| self.handles.first())
            .cloned()
            .unwrap_or_else(|| Handle::from_rgba(1, 1, vec![0, 0, 0, 0]))
    }
}

/// Root state for the `Lottus View` application.
pub struct LottusViewApp {
    pub(crate) loader: MediaLoader,
    pub(crate) navigator: FolderNavigator,
    pub(crate) active: Option<LoadedVisual>,
    pub(crate) request_seq: u64,
    pub(crate) zoom: Spring,
    pub(crate) pan: SpringVec2,
    pub(crate) rotation: Spring,
    pub(crate) theme: AnimatedTheme,
    pub(crate) clock: MotionClock,
    pub(crate) wallpapers: WallpaperCatalog,
    pub(crate) backdrop_wallpaper: WallpaperId,
    pub(crate) filter_method: FilterMethod,
    pub(crate) chrome: UiChrome,
    pub(crate) inspector: InspectorState,
    pub(crate) loading: LoadingState,
    pub(crate) status_message: String,
}

/// Messages handled by [`LottusViewApp::update`].
#[derive(Debug, Clone)]
pub enum Message {
    /// Frame tick emitted by `iced::window::frames()` only while animating.
    Tick(Instant),
    /// Global keyboard or window drag-and-drop event.
    WindowEvent(Event),
    /// Direct pointer gesture from [`crate::viewport::ImageViewport`].
    Viewport(ViewportAction),
    /// Opens the native OS file picker dialog (`rfd`).
    OpenFileDialog,
    /// Opens the native OS folder picker dialog (`rfd`).
    OpenFolderDialog,
    /// Path chosen from a native file/folder dialog or CLI/drag-and-drop.
    OpenTargetPath(Option<PathBuf>),
    /// Generates and opens the built-in 16-frame animated demo GIF off the UI thread.
    LoadDemoGif,
    /// Folder scan completed on a background worker.
    FolderScanned {
        /// Sequence number preventing stale overwrites.
        seq: u64,
        /// Discovered folder navigator or error message.
        result: Result<FolderNavigator, String>,
    },
    /// Media decoding completed on a background worker.
    MediaLoaded {
        /// Sequence number preventing stale overwrites.
        seq: u64,
        /// Decoded media asset or error message.
        result: Result<Arc<DecodedMedia>, String>,
    },
    /// Navigates to the next media item in the active folder (`→`).
    NextMedia,
    /// Navigates to the previous media item in the active folder (`←`).
    PrevMedia,
    /// Smoothly zooms in (`+`).
    ZoomIn,
    /// Smoothly zooms out (`-`).
    ZoomOut,
    /// Smoothly resets zoom to Fit (`1.0`) and centers pan (`0` / `F`).
    ResetView,
    /// Rotates counter-clockwise by 90° (`Shift+R`).
    RotateLeft,
    /// Rotates clockwise by 90° (`R`).
    RotateRight,
    /// Toggles GPU texture sampling between `Linear` and `Nearest` (`N`).
    ToggleFilter,
    /// Toggles GIF/WebP animation play/pause (`Space`).
    TogglePlayPause,
    /// Steps backward one frame (`,`).
    StepPrevFrame,
    /// Steps forward one frame (`.`).
    StepNextFrame,
    /// Selects animated playback speed (`0.25x` .. `2.0x`).
    SetSpeed(PlaybackSpeed),
    /// Toggles the translucent metadata inspector (`I`).
    ToggleInspector,
    /// Toggles clean distraction-free chrome mode (`H`).
    ToggleCleanMode,
    /// Smoothly toggles Dark (**Purple Obsidian**) / Light (**Lotus Mist**) (`T`).
    ToggleTheme,
}

impl LottusViewApp {
    /// Boots `Lottus View`, optionally scheduling an asynchronous load for a CLI path argument.
    pub fn boot() -> (Self, Task<Message>) {
        let initial_path = std::env::args_os().nth(1).map(PathBuf::from);
        Self::boot_with_path(initial_path)
    }

    /// Boots `Lottus View` with an optional initial file or folder path (used by tests and CLI).
    pub fn boot_with_path(initial_path: Option<PathBuf>) -> (Self, Task<Message>) {
        let mut app = Self {
            loader: MediaLoader::default(),
            navigator: FolderNavigator::default(),
            active: None,
            request_seq: 0,
            zoom: Spring::new(
                1.0,
                SpringConfig::snappy().with_rest_thresholds(RestThresholds::new(0.0005, 0.005)),
            ),
            pan: SpringVec2::new(
                0.0,
                0.0,
                SpringConfig::snappy().with_rest_thresholds(RestThresholds::pixels()),
            ),
            rotation: Spring::new(
                0.0,
                SpringConfig::snappy().with_rest_thresholds(RestThresholds::new(0.05, 0.5)),
            ),
            theme: AnimatedTheme::new(ThemeMode::Dark),
            clock: MotionClock::target_165hz(),
            wallpapers: WallpaperCatalog::bundled(),
            backdrop_wallpaper: WallpaperId::ObsidianLotus,
            filter_method: FilterMethod::Linear,
            chrome: UiChrome::Full,
            inspector: InspectorState::Hidden,
            loading: LoadingState::Idle,
            status_message: "Pronto. Abra um arquivo, pasta ou arraste uma imagem.".to_owned(),
        };

        let task = if let Some(path) = initial_path {
            app.start_open_path(path)
        } else {
            Task::none()
        };

        (app, task)
    }

    /// Returns the window title reflecting the active file name.
    pub fn title(&self) -> String {
        self.active.as_ref().map_or_else(
            || format!("{OS_NAME} View — Fotos & GIFs 165Hz"),
            |loaded| format!("{} — {OS_NAME} View", loaded.media.metadata.file_name),
        )
    }

    /// Returns the live `SpringColor`-animated [`iced::Theme`].
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Returns `true` when any spring is moving.
    pub fn has_active_springs(&self) -> bool {
        self.zoom.is_active()
            || self.pan.is_active()
            || self.rotation.is_active()
            || self.theme.is_active()
    }

    /// Returns `true` when an animated GIF/WebP is currently playing.
    pub fn is_animation_playing(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|loaded| loaded.player.is_playing())
    }

    /// Returns `true` iff `iced::window::frames()` should stay subscribed (GPU power saving).
    pub fn needs_frame_ticks(&self) -> bool {
        self.has_active_springs() || self.is_animation_playing()
    }

    /// Subscribes to lightweight keyboard/file-drop events always, and to `window::frames()`
    /// **only** while springs are animating or an animated GIF/WebP is playing.
    pub fn subscription(&self) -> Subscription<Message> {
        let input_events = event::listen().map(Message::WindowEvent);

        if self.needs_frame_ticks() {
            Subscription::batch([input_events, window::frames().map(Message::Tick)])
        } else {
            input_events
        }
    }

    /// Processes application messages asynchronously without blocking the UI thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => {
                self.handle_tick(now);
                Task::none()
            }
            Message::WindowEvent(evt) => self.handle_window_event(&evt),
            Message::Viewport(action) => {
                self.handle_viewport_action(action);
                Task::none()
            }
            Message::OpenFileDialog => {
                Task::perform(pick_media_file_async(), Message::OpenTargetPath)
            }
            Message::OpenFolderDialog => {
                Task::perform(pick_media_folder_async(), Message::OpenTargetPath)
            }
            Message::OpenTargetPath(Some(path)) => self.start_open_path(path),
            Message::OpenTargetPath(None) => Task::none(),
            Message::LoadDemoGif => self.start_load_demo_gif(),
            Message::FolderScanned { seq, result } => self.handle_folder_scanned(seq, result),
            Message::MediaLoaded { seq, result } => {
                self.handle_media_loaded(seq, result);
                Task::none()
            }
            Message::NextMedia => self.step_folder(true),
            Message::PrevMedia => self.step_folder(false),
            Message::ZoomIn => {
                self.set_zoom_target(self.zoom.target() * 1.25);
                Task::none()
            }
            Message::ZoomOut => {
                self.set_zoom_target(self.zoom.target() / 1.25);
                Task::none()
            }
            Message::ResetView => {
                self.reset_camera_smooth();
                Task::none()
            }
            Message::RotateLeft => {
                self.rotation.set_target(self.rotation.target() - 90.0);
                self.notify_motion_woke();
                Task::none()
            }
            Message::RotateRight => {
                self.rotation.set_target(self.rotation.target() + 90.0);
                self.notify_motion_woke();
                Task::none()
            }
            Message::ToggleFilter => {
                self.toggle_filter_method();
                Task::none()
            }
            Message::TogglePlayPause => {
                if let Some(loaded) = self.active.as_mut() {
                    loaded.player.toggle_play();
                    self.notify_motion_woke();
                }
                Task::none()
            }
            Message::StepPrevFrame => {
                if let Some(loaded) = self.active.as_mut() {
                    loaded.player.step_prev_frame();
                }
                Task::none()
            }
            Message::StepNextFrame => {
                if let Some(loaded) = self.active.as_mut() {
                    loaded.player.step_next_frame();
                }
                Task::none()
            }
            Message::SetSpeed(speed) => {
                self.set_playback_speed(speed);
                Task::none()
            }
            Message::ToggleInspector => {
                self.toggle_inspector();
                Task::none()
            }
            Message::ToggleCleanMode => {
                self.toggle_clean_mode();
                Task::none()
            }
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.status_message =
                    format!("Tema em transição 165Hz -> {}.", next.display_name());
                self.notify_motion_woke();
                Task::none()
            }
        }
    }

    /// Renders the `Lottus View` UI.
    pub fn view(&self) -> Element<'_, Message> {
        views::view_app(self)
    }

    fn toggle_filter_method(&mut self) {
        self.filter_method = match self.filter_method {
            FilterMethod::Linear => FilterMethod::Nearest,
            FilterMethod::Nearest => FilterMethod::Linear,
        };
        self.status_message = match self.filter_method {
            FilterMethod::Linear => "Filtro GPU: Linear (suave).".to_owned(),
            FilterMethod::Nearest => {
                "Filtro GPU: Nearest Neighbor (nítido para pixel art).".to_owned()
            }
        };
    }

    fn set_playback_speed(&mut self, speed: PlaybackSpeed) {
        if let Some(loaded) = self.active.as_mut() {
            loaded.player.set_speed(speed);
            self.status_message = format!("Velocidade de animação: {}", speed.label());
        }
    }

    fn toggle_inspector(&mut self) {
        self.inspector = match self.inspector {
            InspectorState::Visible => InspectorState::Hidden,
            InspectorState::Hidden => InspectorState::Visible,
        };
    }

    fn toggle_clean_mode(&mut self) {
        self.chrome = match self.chrome {
            UiChrome::Full => UiChrome::Clean,
            UiChrome::Clean => UiChrome::Full,
        };
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);

        self.zoom.step(dt);
        self.pan.step(dt);
        self.rotation.step(dt);
        self.theme.step(dt);

        if let Some(loaded) = self.active.as_mut() {
            loaded.player.advance(dt);
        }

        let active_units = self.active_tick_units();
        self.clock.end_frame(active_units);
    }

    fn active_tick_units(&self) -> usize {
        usize::from(self.zoom.is_active())
            + self.pan.active_count()
            + usize::from(self.rotation.is_active())
            + self.theme.active_spring_count()
            + usize::from(self.is_animation_playing())
    }

    fn notify_motion_woke(&mut self) {
        self.clock.notify_woke(self.active_tick_units());
    }

    fn handle_window_event(&mut self, evt: &Event) -> Task<Message> {
        match evt {
            Event::Window(window::Event::FileDropped(path)) => self.start_open_path(path.clone()),
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                self.handle_key_pressed(key, *modifiers)
            }
            _ => Task::none(),
        }
    }

    fn handle_key_pressed(
        &mut self,
        key: &keyboard::Key,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        match key {
            keyboard::Key::Named(Named::ArrowRight) => self.step_folder(true),
            keyboard::Key::Named(Named::ArrowLeft) => self.step_folder(false),
            keyboard::Key::Named(Named::Space) => self.update(Message::TogglePlayPause),
            keyboard::Key::Character(ch) => match ch.as_str() {
                "," => self.update(Message::StepPrevFrame),
                "." => self.update(Message::StepNextFrame),
                "i" | "I" => self.update(Message::ToggleInspector),
                "h" | "H" => self.update(Message::ToggleCleanMode),
                "f" | "F" | "0" => self.update(Message::ResetView),
                "r" | "R" => {
                    if modifiers.shift() {
                        self.update(Message::RotateLeft)
                    } else {
                        self.update(Message::RotateRight)
                    }
                }
                "+" | "=" => self.update(Message::ZoomIn),
                "-" | "_" => self.update(Message::ZoomOut),
                "n" | "N" => self.update(Message::ToggleFilter),
                "t" | "T" => self.update(Message::ToggleTheme),
                _ => Task::none(),
            },
            _ => Task::none(),
        }
    }

    fn handle_viewport_action(&mut self, action: ViewportAction) {
        match action {
            ViewportAction::WheelZoom {
                delta_lines,
                cursor_offset_x,
                cursor_offset_y,
            } => {
                let old_zoom = self.zoom.target();
                let factor = 1.16_f32.powf(delta_lines.clamp(-4.0, 4.0));
                let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
                let ratio = new_zoom / old_zoom.max(0.01);

                // Keep the point under the mouse cursor anchored during smooth zoom.
                let [pan_x, pan_y] = self.pan.target();
                let next_pan_x = cursor_offset_x - (cursor_offset_x - pan_x) * ratio;
                let next_pan_y = cursor_offset_y - (cursor_offset_y - pan_y) * ratio;

                self.zoom.set_target(new_zoom);
                if new_zoom <= 1.01 {
                    self.pan.set_target(0.0, 0.0);
                } else {
                    self.pan.set_target(next_pan_x, next_pan_y);
                }
                self.notify_motion_woke();
            }
            ViewportAction::DragPan { dx, dy } => {
                let [pan_x, pan_y] = self.pan.target();
                self.pan.set_target(pan_x + dx, pan_y + dy);
                self.notify_motion_woke();
            }
            ViewportAction::DoubleClick => {
                if (self.zoom.target() - 1.0).abs() < 0.05 {
                    self.zoom.set_target(2.2);
                } else {
                    self.zoom.set_target(1.0);
                    self.pan.set_target(0.0, 0.0);
                }
                self.notify_motion_woke();
            }
        }
    }

    fn set_zoom_target(&mut self, target: f32) {
        let clamped = target.clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom.set_target(clamped);
        if clamped <= 1.01 {
            self.pan.set_target(0.0, 0.0);
        }
        self.notify_motion_woke();
    }

    fn reset_camera_smooth(&mut self) {
        self.zoom.set_target(1.0);
        self.pan.set_target(0.0, 0.0);
        self.notify_motion_woke();
    }

    fn reset_camera_immediate(&mut self) {
        self.zoom.snap_to(1.0);
        self.pan.snap_to(0.0, 0.0);
        self.rotation.snap_to(0.0);
    }

    fn start_open_path(&mut self, path: PathBuf) -> Task<Message> {
        self.request_seq = self.request_seq.wrapping_add(1);
        let seq = self.request_seq;
        let label = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        self.loading = LoadingState::Loading(label);

        Task::perform(
            async move {
                FolderNavigator::scan_around_async(path)
                    .await
                    .map_err(|err| err.to_string())
            },
            move |result| Message::FolderScanned { seq, result },
        )
    }

    fn handle_folder_scanned(
        &mut self,
        seq: u64,
        result: Result<FolderNavigator, String>,
    ) -> Task<Message> {
        if seq != self.request_seq {
            return Task::none();
        }

        match result {
            Ok(nav) => {
                if nav.is_empty() {
                    self.loading = LoadingState::Error(
                        "Nenhuma imagem suportada encontrada nesta pasta.".to_owned(),
                    );
                    return Task::none();
                }

                self.navigator = nav;
                self.load_current_nav_item()
            }
            Err(err) => {
                self.loading = LoadingState::Error(err);
                Task::none()
            }
        }
    }

    fn step_folder(&mut self, forward: bool) -> Task<Message> {
        if self.navigator.is_empty() {
            return Task::none();
        }
        if forward {
            self.navigator.step_next();
        } else {
            self.navigator.step_prev();
        }
        self.load_current_nav_item()
    }

    fn load_current_nav_item(&mut self) -> Task<Message> {
        let Some(target) = self.navigator.current().map(PathBuf::from) else {
            return Task::none();
        };

        self.request_seq = self.request_seq.wrapping_add(1);
        let seq = self.request_seq;
        let label = target
            .file_name()
            .map_or_else(|| "imagem".to_owned(), |n| n.to_string_lossy().into_owned());
        self.loading = LoadingState::Loading(label);

        let loader = self.loader.clone();
        let neighbors = self.navigator.neighbor_paths();

        Task::perform(
            async move {
                let res = loader.load(target).await.map_err(|err| err.to_string());
                loader.prefetch_neighbors(neighbors);
                res
            },
            move |result| Message::MediaLoaded { seq, result },
        )
    }

    fn start_load_demo_gif(&mut self) -> Task<Message> {
        self.request_seq = self.request_seq.wrapping_add(1);
        let seq = self.request_seq;
        self.loading = LoadingState::Loading("obsidian-lotus-demo.gif".to_owned());

        Task::perform(
            async move {
                let bytes = tokio::task::spawn_blocking(generate_demo_animated_gif_bytes)
                    .await
                    .map_err(|err| err.to_string())?
                    .map_err(|err| err.to_string())?;
                decode_bytes_async(bytes, "obsidian-lotus-demo.gif".to_owned(), None)
                    .await
                    .map_err(|err| err.to_string())
            },
            move |result| Message::MediaLoaded { seq, result },
        )
    }

    fn handle_media_loaded(&mut self, seq: u64, result: Result<Arc<DecodedMedia>, String>) {
        if seq != self.request_seq {
            return;
        }

        match result {
            Ok(media) => {
                let decode_ms = media.metadata.decode_time.as_secs_f64() * 1_000.0;
                self.status_message = format!(
                    "{} · {} · {} ({decode_ms:.1} ms)",
                    media.metadata.file_name,
                    media.metadata.resolution_label(),
                    media.metadata.decoder_backend,
                );
                self.active = Some(LoadedVisual::from_decoded(media));
                self.loading = LoadingState::Idle;
                self.reset_camera_immediate();
                self.notify_motion_woke();
            }
            Err(err) => {
                self.loading = LoadingState::Error(err);
            }
        }
    }
}

async fn pick_media_file_async() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Abrir imagem ou GIF — Lottus View")
        .add_filter("Imagens & Animações", SUPPORTED_EXTENSIONS)
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn pick_media_folder_async() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Abrir pasta de fotos — Lottus View")
        .pick_folder()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn main() -> iced::Result {
    iced::application(
        LottusViewApp::boot,
        LottusViewApp::update,
        LottusViewApp::view,
    )
    .title(LottusViewApp::title)
    .theme(LottusViewApp::theme)
    .subscription(LottusViewApp::subscription)
    .window_size(Size::new(1280.0, 820.0))
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_view_core::{decode_bytes_sync, generate_demo_animated_gif_bytes};

    use super::*;

    #[test]
    fn app_state_handles_zoom_rotation_filter_chrome_and_animation_controls() {
        let (mut app, _task) = LottusViewApp::boot_with_path(None);
        assert!(!app.needs_frame_ticks());
        assert_eq!(app.chrome, UiChrome::Full);
        assert_eq!(app.inspector, InspectorState::Hidden);

        // Load synthetic animated GIF directly into state.
        let bytes = generate_demo_animated_gif_bytes().expect("demo GIF bytes");
        let decoded =
            Arc::new(decode_bytes_sync(&bytes, "lotus.gif", None).expect("demo GIF must decode"));
        app.request_seq = 1;
        let _ = app.update(Message::MediaLoaded {
            seq: 1,
            result: Ok(decoded),
        });

        assert!(app.active.is_some());
        assert!(app.is_animation_playing());
        assert!(app.needs_frame_ticks());

        // Pause animation -> frame ticks should turn off once springs are resting.
        let _ = app.update(Message::TogglePlayPause);
        assert!(!app.is_animation_playing());
        assert!(!app.needs_frame_ticks());

        // Manual frame stepping & speed changes.
        let _ = app.update(Message::StepNextFrame);
        assert_eq!(
            app.active
                .as_ref()
                .expect("active media")
                .player
                .current_frame(),
            1
        );
        let _ = app.update(Message::StepPrevFrame);
        assert_eq!(
            app.active
                .as_ref()
                .expect("active media")
                .player
                .current_frame(),
            0
        );
        let _ = app.update(Message::SetSpeed(PlaybackSpeed::Double));
        assert_eq!(
            app.active.as_ref().expect("active media").player.speed(),
            PlaybackSpeed::Double
        );

        // Zoom, rotation, filter, inspector, clean chrome, and theme toggles.
        let _ = app.update(Message::ZoomIn);
        let _ = app.update(Message::RotateRight);
        let _ = app.update(Message::ToggleFilter);
        let _ = app.update(Message::ToggleInspector);
        let _ = app.update(Message::ToggleCleanMode);
        let _ = app.update(Message::ToggleTheme);

        assert!(app.has_active_springs());
        assert!(app.needs_frame_ticks());
        assert_eq!(app.filter_method, FilterMethod::Nearest);
        assert_eq!(app.inspector, InspectorState::Visible);
        assert_eq!(app.chrome, UiChrome::Clean);

        // Settle all springs at 165Hz back to zero-GPU Idle.
        let mut now = Instant::now();
        for _ in 0..900 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }

        assert!(!app.has_active_springs());
        assert!(!app.needs_frame_ticks());
        assert!((app.rotation.value() - 90.0).abs() <= f32::EPSILON);
    }
}
