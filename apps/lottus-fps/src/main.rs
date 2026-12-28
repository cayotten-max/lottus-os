//! **`LottusFPS`** — Minimalist 165Hz performance overlay configurator & live GPU preview window.
//!
//! Reuses `lottus-control-core` via `lottus-fps-core` for real RTX 3060 (`NVML` + fallback) and
//! Intel Xeon/RAM (`sysinfo`) telemetry off the UI thread, draws a real-time 120-sample frametime
//! graph on GPU (`iced::widget::canvas`), supports **AMOLED Black Glass** and **Purple Obsidian
//! Glass** styles, 4 HUD presets, synthetic frame load scenarios, compact floating HUD preview
//! (`O` / `Esc`), and strict **GPU Idle** sleep when paused.
//!
//! Run natively on Windows: `cargo run -p lottus-fps`

#![forbid(unsafe_code)]

mod graph;
mod hud;
mod sidebar;

use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::widget::{container, row};
use iced::{
    Element, Event, Length, Padding, Size, Subscription, Task, Theme, clipboard, event, keyboard,
    time, window,
};
use lottus_core::{OS_NAME, ThemeMode};
use lottus_fps_core::{
    FpsTelemetryBridge, FrameLoadScenario, FrameStats, MetricToggle, OverlayConfig, OverlayCorner,
    OverlayHostBackend, OverlayHostStatus, OverlayLayout, OverlayRuntimePlan, OverlayThemeStyle,
    OverlayWindowMode, TelemetrySample, build_overlay_env_plan, default_overlay_host,
};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringConfig};
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId, spacing, wallpaper_backdrop};

const STUDIO_WINDOW_SIZE: Size = Size::new(1240.0, 820.0);
const HARDWARE_POLL_INTERVAL: Duration = Duration::from_millis(750);

/// Preview stage backdrop selectable behind the live overlay HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageBackdrop {
    /// Deep dark scene simulating a fullscreen game frame.
    #[default]
    DarkGameScene,
    /// One of the 4 bundled 4K authorial `LottusOS` SVG wallpapers.
    Wallpaper(WallpaperId),
}

/// Application messages for **`LottusFPS`**.
#[derive(Debug, Clone)]
pub enum Message {
    /// 165Hz animation / frame pacing tick (active ONLY while monitoring or springs run).
    Tick(Instant),
    /// Lightweight periodic hardware telemetry trigger (active ONLY while monitoring).
    PollHardware,
    /// Off-thread hardware snapshot from `lottus-control-core` (`NVML` + `sysinfo`).
    HardwareReceived(Result<TelemetrySample, String>),
    /// Lightweight keyboard & window events (`O`, `Esc`, `Space`, `P`, `T`).
    WindowEvent(Event),
    /// Switch active HUD layout preset.
    SelectPreset(OverlayLayout),
    /// Switch HUD visual style (`AMOLED Black Glass` vs `Purple Obsidian Glass`).
    SelectStyle(OverlayThemeStyle),
    /// Move HUD anchor corner.
    SelectCorner(OverlayCorner),
    /// Adjust HUD surface opacity (`0.35..=1.0`).
    OpacityChanged(f32),
    /// Adjust HUD typography and padding scale (`0.75..=1.50`).
    ScaleChanged(f32),
    /// Toggle an individual metric inside the overlay.
    ToggleMetric(MetricToggle, bool),
    /// Switch frame load scenario (`Real`, `165Hz Liso`, `60Hz Travado`, `Micro-stutter`).
    SelectScenario(FrameLoadScenario),
    /// Pause or resume live telemetry & frame pacing collection (drops to GPU Idle when paused).
    ToggleMonitoring,
    /// Toggle Compact HUD Preview window (`O`).
    ToggleCompactHud,
    /// Restore full studio configurator from Compact HUD mode (`Esc`).
    ExitCompactHud,
    /// Copy generated Linux / `LottusGame Center` overlay environment variables to clipboard.
    CopyRuntimeEnv,
    /// Toggle studio Dark/Light theme at 165Hz.
    ToggleStudioTheme,
    /// Change the preview stage backdrop.
    SelectBackdrop(StageBackdrop),
}

/// Main state container for **`LottusFPS`**.
pub struct LottusFpsApp {
    /// Active overlay HUD configuration.
    pub config: OverlayConfig,
    /// OS-isolated overlay host backend (`WindowsPreviewOverlay` vs `LinuxWaylandOverlay`).
    host: Box<dyn OverlayHostBackend>,
    /// Cached host status snapshot.
    pub host_status: OverlayHostStatus,
    /// Deterministic Linux / `LottusGame Center` environment plan synchronized with `config`.
    pub runtime_plan: OverlayRuntimePlan,
    /// Reused off-thread telemetry bridge (`lottus-control-core`).
    telemetry: FpsTelemetryBridge,
    /// Most recent RTX 3060 + Xeon/RAM snapshot.
    pub latest_sample: Option<TelemetrySample>,
    /// Bounded 120-sample circular frametime analyzer aligned with 165Hz (`6.06 ms`).
    pub frame_stats: FrameStats,
    /// Active preview frame pacing scenario.
    pub scenario: FrameLoadScenario,
    /// Monotonic step counter for synthetic scenarios.
    scenario_tick: u64,
    /// When `false` and springs settle, `LottusFPS` enters strict **GPU Idle** (0 redraws).
    pub monitoring_active: bool,
    /// Full Studio Preview vs Compact HUD-only floating preview mode.
    pub window_mode: OverlayWindowMode,
    /// Stage backdrop behind the HUD widget.
    pub stage_backdrop: StageBackdrop,
    /// 165Hz animated studio theme.
    pub theme: AnimatedTheme,
    /// Bundled 4K authorial wallpaper catalog.
    pub wallpapers: WallpaperCatalog,
    /// 165Hz frame clock.
    pub clock: MotionClock,
    /// Timestamp of previous `Tick` used to measure real window frame pacing.
    last_frame_instant: Option<Instant>,
    /// Smooth 165Hz spring for HUD surface opacity transitions.
    opacity_spring: Spring,
    /// Smooth 165Hz spring for HUD scale transitions.
    scale_spring: Spring,
    /// Concise status strip text.
    pub status_message: String,
}

impl LottusFpsApp {
    fn boot() -> (Self, Task<Message>) {
        Self::boot_with_bridge(FpsTelemetryBridge::detect())
    }

    /// Initializes **`LottusFPS`** with an explicit [`FpsTelemetryBridge`] (used by tests).
    pub fn boot_with_bridge(telemetry: FpsTelemetryBridge) -> (Self, Task<Message>) {
        let config = OverlayConfig::from_preset(OverlayLayout::FullTelemetry);
        let host = default_overlay_host();
        let runtime_plan = host
            .apply_config(&config)
            .or_else(|_| build_overlay_env_plan(&config))
            .expect("default LottusFPS config must build runtime plan");
        let host_status = host.status();

        let smooth_cfg =
            SpringConfig::snappy().with_rest_thresholds(RestThresholds::new(0.002, 0.01));
        let opacity_spring = Spring::new(config.opacity, smooth_cfg);
        let scale_spring = Spring::new(config.scale, smooth_cfg);

        let mut frame_stats = FrameStats::new();
        // Seed a clean initial baseline so the first rendered frame shows crisp 165Hz values.
        for tick in 1..=24 {
            if let Some(ms) = FrameLoadScenario::Smooth165Hz.synthetic_frametime_ms(tick) {
                frame_stats.push_frametime_ms(ms);
            }
        }

        let app = Self {
            config,
            host,
            host_status,
            runtime_plan,
            telemetry,
            latest_sample: None,
            frame_stats,
            scenario: FrameLoadScenario::Smooth165Hz,
            scenario_tick: 24,
            monitoring_active: true,
            window_mode: OverlayWindowMode::StudioPreview,
            stage_backdrop: StageBackdrop::DarkGameScene,
            theme: AnimatedTheme::new(ThemeMode::Dark),
            wallpapers: WallpaperCatalog::bundled(),
            clock: MotionClock::target_165hz(),
            last_frame_instant: None,
            opacity_spring,
            scale_spring,
            status_message: "Monitoramento 165Hz ativo • Pressione O para Modo HUD Compacto."
                .to_owned(),
        };

        let first_poll = app.spawn_hardware_poll();
        (app, first_poll)
    }

    /// Window title reflecting active preview mode and preset.
    pub fn title(&self) -> String {
        match self.window_mode {
            OverlayWindowMode::StudioPreview => {
                format!("LottusFPS — {} ({OS_NAME})", self.config.layout.label())
            }
            OverlayWindowMode::CompactHud => {
                format!("LottusFPS HUD — {}", self.config.layout.label())
            }
        }
    }

    /// Active dynamic `iced::Theme`.
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Spring-smoothed HUD opacity for glitch-free transitions.
    pub fn visual_opacity(&self) -> f32 {
        self.opacity_spring.value().clamp(0.35, 1.0)
    }

    /// Spring-smoothed HUD scale for fluid resizing.
    pub fn visual_scale(&self) -> f32 {
        self.scale_spring.value().clamp(0.75, 1.50)
    }

    /// Number of currently active `lottus-motion` springs.
    pub fn active_spring_count(&self) -> usize {
        self.theme.active_spring_count()
            + usize::from(self.opacity_spring.is_active())
            + usize::from(self.scale_spring.is_active())
    }

    /// Strict GPU-saving rule: `iced::window::frames()` stays subscribed ONLY while live
    /// monitoring is running or `lottus-motion` springs are actively moving.
    pub fn needs_frame_ticks(&self) -> bool {
        self.monitoring_active || self.active_spring_count() > 0
    }

    /// Combines lightweight keyboard listening with on-demand hardware polling and 165Hz frame ticks.
    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![event::listen().map(Message::WindowEvent)];

        if self.monitoring_active {
            subs.push(time::every(HARDWARE_POLL_INTERVAL).map(|_| Message::PollHardware));
        }

        if self.needs_frame_ticks() {
            subs.push(window::frames().map(Message::Tick));
        }

        Subscription::batch(subs)
    }

    /// Processes all UI, telemetry, and keyboard events without blocking the 165Hz thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::PollHardware => {
                if self.monitoring_active {
                    return self.spawn_hardware_poll();
                }
            }
            Message::HardwareReceived(res) => self.handle_hardware_result(res),
            Message::WindowEvent(evt) => return self.handle_window_event(&evt),
            Message::SelectPreset(layout) => return self.select_preset(layout),
            Message::SelectStyle(style) => self.select_style(style),
            Message::SelectCorner(corner) => self.select_corner(corner),
            Message::OpacityChanged(opacity) => self.set_opacity(opacity),
            Message::ScaleChanged(scale) => return self.set_scale(scale),
            Message::ToggleMetric(metric, enabled) => self.toggle_metric(metric, enabled),
            Message::SelectScenario(scenario) => self.select_scenario(scenario),
            Message::ToggleMonitoring => return self.toggle_monitoring(),
            Message::ToggleCompactHud => return self.set_window_mode(self.window_mode.toggle()),
            Message::ExitCompactHud => {
                if self.window_mode.is_compact() {
                    return self.set_window_mode(OverlayWindowMode::StudioPreview);
                }
            }
            Message::CopyRuntimeEnv => {
                let text = self.runtime_plan.shell_env_prefix();
                "Variáveis LOTTUS_FPS_OVERLAY copiadas para a área de transferência."
                    .clone_into(&mut self.status_message);
                return clipboard::write(text);
            }
            Message::ToggleStudioTheme => {
                let next = self.theme.toggle();
                self.status_message = format!(
                    "Tema do estúdio em transição 165Hz -> {}.",
                    next.display_name()
                );
                self.notify_woke();
            }
            Message::SelectBackdrop(backdrop) => {
                self.stage_backdrop = backdrop;
                self.status_message = match backdrop {
                    StageBackdrop::DarkGameScene => "Fundo do palco: Cena Escura.".to_owned(),
                    StageBackdrop::Wallpaper(id) => {
                        format!("Fundo do palco: {}.", id.metadata().name)
                    }
                };
            }
        }
        Task::none()
    }

    /// Renders either the full Studio Configurator + Preview Stage or the Compact HUD window.
    pub fn view(&self) -> Element<'_, Message> {
        let tokens = self.theme.tokens();
        if self.window_mode.is_compact() {
            return hud::view_compact_hud_window(self, &tokens);
        }

        let sidebar_view = sidebar::view_config_sidebar(self, &tokens);
        let stage_view = hud::view_preview_stage(self, &tokens);

        let foreground = container(
            row![sidebar_view, stage_view]
                .spacing(spacing::MD)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(Padding::new(spacing::MD))
        .width(Length::Fill)
        .height(Length::Fill);

        wallpaper_backdrop(
            &self.wallpapers,
            WallpaperId::ObsidianLotus,
            self.theme.light_factor(),
            foreground,
        )
    }

    fn spawn_hardware_poll(&self) -> Task<Message> {
        let bridge = self.telemetry.clone();
        Task::perform(
            async move { bridge.sample_async().await.map_err(|e| e.to_string()) },
            Message::HardwareReceived,
        )
    }

    fn handle_hardware_result(&mut self, result: Result<TelemetrySample, String>) {
        match result {
            Ok(sample) => {
                self.latest_sample = Some(sample);
            }
            Err(err) => {
                self.status_message = format!("Aviso na leitura de telemetria: {err}");
            }
        }
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);

        if self.monitoring_active {
            match self.scenario {
                FrameLoadScenario::RealWindowPacing => {
                    if let Some(prev) = self.last_frame_instant {
                        let elapsed = now.saturating_duration_since(prev);
                        if !elapsed.is_zero() && elapsed <= Duration::from_millis(250) {
                            self.frame_stats.push_duration(elapsed);
                        }
                    }
                    self.last_frame_instant = Some(now);
                }
                synthetic => {
                    self.scenario_tick = self.scenario_tick.wrapping_add(1);
                    if let Some(ms) = synthetic.synthetic_frametime_ms(self.scenario_tick) {
                        self.frame_stats.push_frametime_ms(ms);
                    }
                }
            }
        }

        self.theme.step(dt);
        self.opacity_spring.step(dt);
        self.scale_spring.step(dt);

        let active_units = self.active_spring_count() + usize::from(self.monitoring_active);
        self.clock.end_frame(active_units);
    }

    /// Advances all active springs by `dt_secs` deterministically (helper for offline UI tests).
    #[cfg(test)]
    pub fn step_springs_for_test(&mut self, dt_secs: f32) {
        let dt = Duration::from_secs_f32(dt_secs);
        self.theme.step(dt);
        self.opacity_spring.step(dt);
        self.scale_spring.step(dt);
    }

    fn handle_window_event(&mut self, evt: &Event) -> Task<Message> {
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) = evt {
            return match key {
                keyboard::Key::Named(Named::Escape) => self.update(Message::ExitCompactHud),
                keyboard::Key::Named(Named::Space) => self.update(Message::ToggleMonitoring),
                keyboard::Key::Character(ch) => match ch.as_str() {
                    "o" | "O" => self.update(Message::ToggleCompactHud),
                    "p" | "P" => self.update(Message::ToggleMonitoring),
                    "t" | "T" => self.update(Message::ToggleStudioTheme),
                    _ => Task::none(),
                },
                _ => Task::none(),
            };
        }
        Task::none()
    }

    fn select_preset(&mut self, layout: OverlayLayout) -> Task<Message> {
        self.config.apply_preset(layout);
        self.sync_host_config();
        self.status_message = format!("Preset aplicado: {}.", layout.label());
        self.maybe_resize_compact_window()
    }

    fn select_style(&mut self, style: OverlayThemeStyle) {
        self.config.style = style;
        self.sync_host_config();
        self.status_message = format!("Estilo do overlay: {}.", style.label());
    }

    fn select_corner(&mut self, corner: OverlayCorner) {
        self.config.corner = corner;
        self.sync_host_config();
        self.status_message = format!("Overlay ancorado em: {}.", corner.label());
    }

    fn set_opacity(&mut self, opacity: f32) {
        self.config.opacity = opacity;
        self.config = self.config.sanitized();
        self.opacity_spring.set_target(self.config.opacity);
        self.sync_host_config();
        self.notify_woke();
    }

    fn set_scale(&mut self, scale: f32) -> Task<Message> {
        self.config.scale = scale;
        self.config = self.config.sanitized();
        self.scale_spring.set_target(self.config.scale);
        self.sync_host_config();
        self.notify_woke();
        self.maybe_resize_compact_window()
    }

    fn toggle_metric(&mut self, metric: MetricToggle, enabled: bool) {
        self.config.metrics.set(metric, enabled);
        if self.config.metrics.any_enabled() {
            "Métricas do HUD atualizadas.".clone_into(&mut self.status_message);
        } else {
            // Keep FPS visible so the HUD is never left blank.
            self.config.metrics.frame.fps = true;
            "Pelo menos uma métrica precisa ficar ativa (FPS mantido)."
                .clone_into(&mut self.status_message);
        }
        self.sync_host_config();
    }

    fn select_scenario(&mut self, scenario: FrameLoadScenario) {
        self.scenario = scenario;
        self.frame_stats.clear();
        self.scenario_tick = 0;
        self.last_frame_instant = None;

        // Seed synthetic curve immediately so the user sees instant graph feedback.
        if scenario != FrameLoadScenario::RealWindowPacing {
            for tick in 1..=48 {
                self.scenario_tick = tick;
                if let Some(ms) = scenario.synthetic_frametime_ms(tick) {
                    self.frame_stats.push_frametime_ms(ms);
                }
            }
        }
        self.status_message = format!("Modo de carga ativo: {}.", scenario.label());
    }

    fn toggle_monitoring(&mut self) -> Task<Message> {
        self.monitoring_active = !self.monitoring_active;
        self.last_frame_instant = None;
        if self.monitoring_active {
            "Coleta ao vivo 165Hz retomada.".clone_into(&mut self.status_message);
            self.notify_woke();
            return self.spawn_hardware_poll();
        }
        "Coleta pausada • Janela entrará em GPU Idle (0 redraws) ao estabilizar."
            .clone_into(&mut self.status_message);
        Task::none()
    }

    fn set_window_mode(&mut self, mode: OverlayWindowMode) -> Task<Message> {
        self.window_mode = mode;
        if let Ok(status) = self.host.set_window_mode(mode) {
            self.host_status = status;
        }
        self.status_message = self.host_status.note.clone();

        let target_size = match mode {
            OverlayWindowMode::StudioPreview => STUDIO_WINDOW_SIZE,
            OverlayWindowMode::CompactHud => {
                let (w, h) = self.host.recommended_compact_size(&self.config);
                Size::new(w.max(300.0), h.max(120.0))
            }
        };
        window::latest().and_then(move |id| window::resize(id, target_size))
    }

    fn maybe_resize_compact_window(&self) -> Task<Message> {
        if !self.window_mode.is_compact() {
            return Task::none();
        }
        let (w, h) = self.host.recommended_compact_size(&self.config);
        let target_size = Size::new(w.max(300.0), h.max(120.0));
        window::latest().and_then(move |id| window::resize(id, target_size))
    }

    fn sync_host_config(&mut self) {
        if let Ok(plan) = self.host.apply_config(&self.config) {
            self.runtime_plan = plan;
            self.host_status = self.host.status();
        }
    }

    fn notify_woke(&mut self) {
        self.clock
            .notify_woke(self.active_spring_count() + usize::from(self.monitoring_active));
    }
}

fn main() -> iced::Result {
    iced::application(LottusFpsApp::boot, LottusFpsApp::update, LottusFpsApp::view)
        .title(LottusFpsApp::title)
        .theme(LottusFpsApp::theme)
        .subscription(LottusFpsApp::subscription)
        .window_size(STUDIO_WINDOW_SIZE)
        .antialiasing(true)
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_corners_styles_and_compact_hud_mode_update_state_and_env_plan() {
        let bridge = FpsTelemetryBridge::simulated("UI state unit test");
        let (mut app, _) = LottusFpsApp::boot_with_bridge(bridge);

        assert_eq!(app.config.layout, OverlayLayout::FullTelemetry);
        assert_eq!(app.config.style, OverlayThemeStyle::AmoledBlackGlass);
        assert_eq!(app.config.corner, OverlayCorner::TopLeft);
        assert_eq!(app.window_mode, OverlayWindowMode::StudioPreview);

        // Switch preset -> CompactPill
        let _ = app.update(Message::SelectPreset(OverlayLayout::CompactPill));
        assert_eq!(app.config.layout, OverlayLayout::CompactPill);
        assert_eq!(
            app.runtime_plan.env_value("LOTTUS_FPS_PRESET"),
            Some("compact")
        );
        assert!(!app.config.metrics.frame.frametime_graph);

        // Switch preset -> HorizontalBar -> Standard
        let _ = app.update(Message::SelectPreset(OverlayLayout::HorizontalBar));
        assert_eq!(app.runtime_plan.env_value("LOTTUS_FPS_PRESET"), Some("bar"));
        let _ = app.update(Message::SelectPreset(OverlayLayout::Standard));
        assert_eq!(
            app.runtime_plan.env_value("LOTTUS_FPS_PRESET"),
            Some("standard")
        );

        // Change screen corner -> BottomRight
        let _ = app.update(Message::SelectCorner(OverlayCorner::BottomRight));
        assert_eq!(app.config.corner, OverlayCorner::BottomRight);
        assert_eq!(
            app.runtime_plan.env_value("LOTTUS_FPS_CORNER"),
            Some("bottom-right")
        );

        // Toggle visual style AMOLED Black <-> Purple Obsidian
        let _ = app.update(Message::SelectStyle(OverlayThemeStyle::PurpleObsidianGlass));
        assert_eq!(app.config.style, OverlayThemeStyle::PurpleObsidianGlass);
        assert_eq!(
            app.runtime_plan.env_value("LOTTUS_FPS_STYLE"),
            Some("obsidian")
        );

        let _ = app.update(Message::SelectStyle(OverlayThemeStyle::AmoledBlackGlass));
        assert_eq!(app.config.style, OverlayThemeStyle::AmoledBlackGlass);
        assert_eq!(
            app.runtime_plan.env_value("LOTTUS_FPS_STYLE"),
            Some("amoled")
        );

        // Toggle Compact HUD Preview mode (O / Esc)
        let _ = app.update(Message::ToggleCompactHud);
        assert_eq!(app.window_mode, OverlayWindowMode::CompactHud);
        assert_eq!(app.host_status.mode, OverlayWindowMode::CompactHud);

        let _ = app.update(Message::ExitCompactHud);
        assert_eq!(app.window_mode, OverlayWindowMode::StudioPreview);
    }

    #[test]
    fn micro_stutter_scenario_updates_lows_and_pause_returns_to_gpu_idle() {
        let bridge = FpsTelemetryBridge::simulated("UI GPU idle test");
        let sample = bridge
            .sample_sync()
            .expect("simulated hardware telemetry sample must succeed");
        let (mut app, _) = LottusFpsApp::boot_with_bridge(bridge);

        let _ = app.update(Message::HardwareReceived(Ok(sample)));
        assert!(app.latest_sample.is_some());
        assert!(app.needs_frame_ticks());

        // Trigger simulated micro-stutter scenario and feed extra frames.
        let _ = app.update(Message::SelectScenario(
            FrameLoadScenario::SimulatedMicroStutter,
        ));
        let now = Instant::now();
        for i in 1..=90_u64 {
            let _ = app.update(Message::Tick(now + Duration::from_millis(i * 6)));
        }
        let metrics = app.frame_stats.snapshot();
        assert!(metrics.sample_count >= 90);
        assert!(metrics.one_percent_low_fps < metrics.average_fps);

        // Animate a slider change, then pause monitoring and let springs settle to strict GPU Idle.
        let _ = app.update(Message::OpacityChanged(0.76));
        let _ = app.update(Message::ToggleMonitoring);
        assert!(!app.monitoring_active);
        assert!(app.needs_frame_ticks()); // opacity spring still moving

        for _ in 0..300 {
            app.step_springs_for_test(1.0 / 165.0);
        }

        assert_eq!(app.active_spring_count(), 0);
        assert!(!app.needs_frame_ticks());
    }
}
