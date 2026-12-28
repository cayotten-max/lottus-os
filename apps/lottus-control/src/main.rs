//! **Lottus Control** — 165Hz Big Sur Purple system control panel with real `NVML` RTX 3060
//! and `sysinfo` Intel Xeon telemetry, 2-monitor 4K HDR profiles, `sched_ext`, Local AI Hub,
//! and dynamic appearance.
//!
//! Run natively on Windows: `cargo run -p lottus-control`

#![forbid(unsafe_code)]

mod charts;
mod tabs_hardware;
mod tabs_system;

use std::time::{Duration, Instant};

use iced::widget::{column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length, Padding, Size, Subscription, Task, Theme, time, window};
use lottus_control_core::{
    AiConfigManager, DisplayController, DisplayPreset, LocalAiServiceKind, SchedulerController,
    SchedulerEngine, TelemetryCollector, TelemetryHistory, TelemetrySample,
};
use lottus_core::{DisplayInfo, GpuUnlockAction, OS_NAME, SchedulerProfile, ThemeMode};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringConfig};
use lottus_ui_kit::{
    AnimatedTheme, BadgeTone, ButtonVariant, DEFAULT_SIDEBAR_WIDTH, WallpaperCatalog, WallpaperId,
    big_sur_sidebar, glass_scrollable_style, lottus_button, sidebar_item_themed,
    sidebar_section_title_themed, spacing, status_badge_themed, wallpaper_backdrop,
    window_traffic_lights,
};

const DEFAULT_WINDOW_SIZE: Size = Size::new(1240.0, 820.0);
const TELEMETRY_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// The 5 main navigation tabs in the **`Lottus Control`** Big Sur sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ControlTab {
    /// Tab 1: Live RTX 3060 (`NVML` / Fallback) & Intel Xeon / RAM telemetry.
    #[default]
    Hardware,
    /// Tab 2: Dual-monitor layout, 165Hz, scaling 100–200%, VRR, HDR & SDR brightness.
    Displays,
    /// Tab 3: `sched_ext` (`scx_lavd`, `scx_rusty`, `BORE`) & performance mode.
    Performance,
    /// Tab 4: Ollama, `llama.cpp`, `ComfyUI` & Phase 7 atomic **`lottus-gpu-unlock`**.
    AiLocal,
    /// Tab 5: 165Hz Dark/Light theme & 4 bundled 4K SVG wallpapers.
    Appearance,
}

impl ControlTab {
    /// All 5 sidebar tabs in canonical order.
    pub const ALL: [Self; 5] = [
        Self::Hardware,
        Self::Displays,
        Self::Performance,
        Self::AiLocal,
        Self::Appearance,
    ];

    /// Sidebar glyph icon.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Hardware => "⚡",
            Self::Displays => "🖥",
            Self::Performance => "⚙",
            Self::AiLocal => "✦",
            Self::Appearance => "🎨",
        }
    }

    /// Sidebar label in Portuguese.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hardware => "Hardware & GPU",
            Self::Displays => "Displays & HDR",
            Self::Performance => "Performance & sched_ext",
            Self::AiLocal => "IA Local & GPU Unlock",
            Self::Appearance => "Aparência",
        }
    }
}

/// Application events for **`Lottus Control`**.
#[derive(Debug, Clone)]
pub enum Message {
    /// 165Hz spring frame tick (subscribed ONLY while springs are moving).
    Tick(Instant),
    /// Lightweight 1-second timer triggering off-thread `NVML` + `sysinfo` polling.
    PollTelemetry,
    /// Async hardware sample delivered from `tokio::task::spawn_blocking`.
    TelemetryReceived(Result<TelemetrySample, String>),
    /// Switch active sidebar tab.
    SelectTab(ControlTab),
    /// Select active monitor inside Displays & HDR tab.
    SelectDisplay(String),
    /// Toggle HDR per monitor.
    SetDisplayHdr(String, bool),
    /// Toggle VRR / Adaptive Sync per monitor.
    SetDisplayVrr(String, bool),
    /// Change fractional scaling (`100..=200`) per monitor.
    SetDisplayScale(String, u16),
    /// Change SDR brightness reference in HDR (`80..=400` nits).
    SetDisplaySdrNits(String, u32),
    /// Change target refresh rate (Hz) per monitor.
    SetDisplayRefresh(String, u32),
    /// Apply quick multi-monitor display preset (`4K HDR`, `Competitivo 165Hz`, etc.).
    ApplyDisplayPreset(DisplayPreset),
    /// Switch CPU scheduler (`scx_lavd`, `scx_rusty`, `BORE`).
    SelectSchedulerEngine(SchedulerEngine),
    /// Switch scheduling profile.
    SelectSchedulerProfile(SchedulerProfile),
    /// Toggle local AI service enabled state.
    ToggleAiService(LocalAiServiceKind, bool),
    /// Toggle Flash Attention on a local AI service.
    ToggleAiFlashAttention(LocalAiServiceKind, bool),
    /// Toggle quantized KV Cache on a local AI service.
    ToggleAiKvCache(LocalAiServiceKind, bool),
    /// Cycle KV Cache quantization format (`FP16`, `Q8_0`, `Q4_0`).
    CycleAiKvFormat(LocalAiServiceKind),
    /// Toggle safe `--dry-run` simulation mode for atomic `gpu-unlock` actions.
    ToggleGpuUnlockDryRun(bool),
    /// Execute an atomic Phase 7 **`lottus-gpu-unlock`** action (`Enable`, `Disable`, `Rollback`).
    TriggerGpuUnlockAction(GpuUnlockAction),
    /// Toggle Dark (**Purple Obsidian**) / Light (**Lotus Mist**) at 165Hz.
    ToggleTheme,
    /// Select one of the 4 bundled authorial 4K SVG wallpapers.
    SelectWallpaper(WallpaperId),
}

/// Main state container for **`Lottus Control`**.
pub struct LottusControlApp {
    /// Active sidebar tab.
    pub active_tab: ControlTab,
    /// Shareable off-thread `NVML` + `sysinfo` collector.
    collector: TelemetryCollector,
    /// Most recent hardware snapshot.
    pub latest_sample: Option<TelemetrySample>,
    /// Bounded 60-sample circular telemetry history for live charts.
    pub history: TelemetryHistory,
    /// Multi-monitor & HDR controller integrated with `lottus_core::DisplayBackend`.
    pub display_ctrl: DisplayController,
    /// Cached display list for instant rendering.
    pub displays: Vec<DisplayInfo>,
    /// Currently selected display ID in the 2-monitor editor.
    pub selected_display_id: String,
    /// `sched_ext`/`BORE` controller integrated with `lottus_core::SchedulerBackend`.
    pub scheduler_ctrl: SchedulerController,
    /// Local AI services (`Ollama`, `llama.cpp`, `ComfyUI`) & Phase 7 atomic **`lottus-gpu-unlock`**.
    pub ai_hub: AiConfigManager,
    /// When `true`, atomic `gpu-unlock` actions execute in non-destructive `--dry-run` preview mode.
    pub gpu_unlock_dry_run: bool,
    /// 165Hz animated theme.
    pub theme: AnimatedTheme,
    /// Bundled 4K authorial wallpaper catalog.
    pub wallpapers: WallpaperCatalog,
    /// Active backdrop wallpaper.
    pub active_wallpaper: WallpaperId,
    /// 165Hz frame budget clock & GPU sleep tracker.
    pub clock: MotionClock,
    /// Smooth spring-interpolated GPU usage (`0..=100`).
    pub gpu_util_spring: Spring,
    /// Smooth spring-interpolated VRAM usage (`0..=100`).
    pub vram_pct_spring: Spring,
    /// Smooth spring-interpolated GPU temperature (°C).
    pub gpu_temp_spring: Spring,
    /// Smooth spring-interpolated CPU usage (`0..=100`).
    pub cpu_util_spring: Spring,
    /// Smooth spring-interpolated RAM usage (`0..=100`).
    pub ram_pct_spring: Spring,
    /// Bottom/header status note.
    pub status_message: String,
}

impl LottusControlApp {
    fn boot() -> (Self, Task<Message>) {
        Self::boot_with_controllers(
            TelemetryCollector::detect(),
            DisplayController::new(),
            SchedulerController::new(),
            AiConfigManager::new(),
        )
    }

    /// Initializes **`Lottus Control`** with an explicit [`TelemetryCollector`] and isolated
    /// simulated display/scheduler/gpu-unlock controllers (used by deterministic headless tests).
    pub fn boot_with_collector(collector: TelemetryCollector) -> (Self, Task<Message>) {
        Self::boot_with_controllers(
            collector,
            DisplayController::simulated(),
            SchedulerController::simulated(),
            AiConfigManager::simulated(),
        )
    }

    /// Initializes **`Lottus Control`** with explicit telemetry, display, scheduler, and AI controllers.
    pub fn boot_with_controllers(
        collector: TelemetryCollector,
        display_ctrl: DisplayController,
        scheduler_ctrl: SchedulerController,
        ai_hub: AiConfigManager,
    ) -> (Self, Task<Message>) {
        let displays = display_ctrl.displays().unwrap_or_default();
        let selected_display_id = displays
            .first()
            .map_or_else(|| "DP-1".to_owned(), |d| d.id.clone());

        let mut meter_cfg = SpringConfig::gentle();
        meter_cfg.rest = RestThresholds::new(0.15, 0.25);

        let app = Self {
            active_tab: ControlTab::Hardware,
            collector,
            latest_sample: None,
            history: TelemetryHistory::default(),
            display_ctrl,
            displays,
            selected_display_id,
            scheduler_ctrl,
            ai_hub,
            gpu_unlock_dry_run: true,
            theme: AnimatedTheme::new(ThemeMode::Dark),
            wallpapers: WallpaperCatalog::bundled(),
            active_wallpaper: WallpaperId::ObsidianLotus,
            clock: MotionClock::target_165hz(),
            gpu_util_spring: Spring::new(0.0, meter_cfg),
            vram_pct_spring: Spring::new(0.0, meter_cfg),
            gpu_temp_spring: Spring::new(0.0, meter_cfg),
            cpu_util_spring: Spring::new(0.0, meter_cfg),
            ram_pct_spring: Spring::new(0.0, meter_cfg),
            status_message: "Telemetria 1Hz ativa • GPU dorme em Idle entre animações.".to_owned(),
        };

        let first_poll = app.spawn_telemetry_poll();
        (app, first_poll)
    }

    /// Window title.
    pub fn title(&self) -> String {
        format!("Lottus Control — {} ({OS_NAME})", self.active_tab.label())
    }

    /// Active dynamic `iced::Theme`.
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Returns `true` ONLY while `lottus-motion` springs are actively moving.
    pub fn needs_frame_ticks(&self) -> bool {
        self.active_spring_count() > 0
    }

    fn active_spring_count(&self) -> usize {
        self.theme.active_spring_count()
            + usize::from(self.gpu_util_spring.is_active())
            + usize::from(self.vram_pct_spring.is_active())
            + usize::from(self.gpu_temp_spring.is_active())
            + usize::from(self.cpu_util_spring.is_active())
            + usize::from(self.ram_pct_spring.is_active())
    }

    /// Combines lightweight 1s hardware polling with strict on-demand 165Hz frame ticks.
    pub fn subscription(&self) -> Subscription<Message> {
        let poll = time::every(TELEMETRY_POLL_INTERVAL).map(|_| Message::PollTelemetry);
        if self.needs_frame_ticks() {
            Subscription::batch([poll, window::frames().map(Message::Tick)])
        } else {
            poll
        }
    }

    /// Processes application events cleanly without blocking the UI thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::PollTelemetry => return self.spawn_telemetry_poll(),
            Message::TelemetryReceived(res) => self.apply_telemetry_result(res),
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                self.status_message = format!("Aba ativa: {}.", tab.label());
            }
            Message::SelectDisplay(id) => {
                self.selected_display_id = id;
            }
            Message::SetDisplayHdr(id, enabled) => self.update_display_hdr(&id, enabled),
            Message::SetDisplayVrr(id, enabled) => self.update_display_vrr(&id, enabled),
            Message::SetDisplayScale(id, scale) => self.update_display_scale(&id, scale),
            Message::SetDisplaySdrNits(id, nits) => self.update_display_nits(&id, nits),
            Message::SetDisplayRefresh(id, hz) => self.update_display_refresh(&id, hz),
            Message::ApplyDisplayPreset(preset) => self.apply_display_preset(preset),
            Message::SelectSchedulerEngine(engine) => self.select_scheduler_engine(engine),
            Message::SelectSchedulerProfile(profile) => self.select_scheduler_profile(profile),
            Message::ToggleAiService(kind, on) => {
                self.ai_hub.set_enabled(kind, on);
                self.status_message = format!(
                    "Serviço IA local {}.",
                    if on { "habilitado" } else { "desativado" }
                );
            }
            Message::ToggleAiFlashAttention(kind, on) => {
                self.ai_hub.set_flash_attention(kind, on);
            }
            Message::ToggleAiKvCache(kind, on) => {
                self.ai_hub.set_kv_cache_quantized(kind, on);
            }
            Message::CycleAiKvFormat(kind) => {
                self.ai_hub.cycle_kv_format(kind);
            }
            Message::ToggleGpuUnlockDryRun(on) => {
                self.gpu_unlock_dry_run = on;
                self.status_message = if on {
                    "GPU Unlock em modo Simulação Segura (--dry-run).".to_owned()
                } else {
                    "GPU Unlock em modo Transação Atômica Real (com backup automático).".to_owned()
                };
            }
            Message::TriggerGpuUnlockAction(action) => {
                let gpu_model = self.latest_sample.as_ref().map(|s| s.gpu.name.as_str());
                match self.ai_hub.apply_gpu_unlock_action(
                    action,
                    self.gpu_unlock_dry_run,
                    gpu_model,
                ) {
                    Ok(report) => {
                        self.status_message = report.summary;
                    }
                    Err(err) => {
                        self.status_message = format!("GPU Unlock bloqueado: {err}");
                    }
                }
            }
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.status_message =
                    format!("Tema em transição 165Hz -> {}.", next.display_name());
                self.notify_woke();
            }
            Message::SelectWallpaper(id) => {
                self.active_wallpaper = id;
                self.status_message = format!("Wallpaper aplicado: {}.", id.metadata().name);
            }
        }
        Task::none()
    }

    /// Renders **`Lottus Control`** with translucent Big Sur sidebar and live wallpaper backdrop.
    pub fn view(&self) -> Element<'_, Message> {
        let tokens = self.theme.tokens();
        let sidebar = self.view_sidebar(&tokens);

        let tab_content: Element<'_, Message> = match self.active_tab {
            ControlTab::Hardware => tabs_hardware::view_hardware_tab(self, &tokens),
            ControlTab::Displays => tabs_system::view_displays_tab(self, &tokens),
            ControlTab::Performance => tabs_system::view_performance_tab(self, &tokens),
            ControlTab::AiLocal => tabs_system::view_ai_tab(self, &tokens),
            ControlTab::Appearance => tabs_system::view_appearance_tab(self, &tokens),
        };

        let main_area = container(
            column![
                row![
                    text(self.active_tab.label())
                        .size(22)
                        .color(tokens.text_primary),
                    space::horizontal(),
                    text(&self.status_message)
                        .size(12)
                        .color(tokens.text_secondary),
                ]
                .align_y(Alignment::Center),
                scrollable(tab_content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(glass_scrollable_style),
            ]
            .spacing(spacing::MD)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::new(spacing::LG));

        let shell = row![sidebar, main_area]
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill);

        wallpaper_backdrop(
            &self.wallpapers,
            self.active_wallpaper,
            self.theme.light_factor(),
            shell,
        )
    }

    fn view_sidebar<'a>(
        &'a self,
        tokens: &lottus_ui_kit::PurpleObsidianTokens,
    ) -> Element<'a, Message> {
        let header = column![
            row![
                window_traffic_lights(),
                space::horizontal(),
                status_badge_themed("Control", BadgeTone::Accent, tokens),
            ]
            .align_y(Alignment::Center),
            text("Lottus Control").size(18).color(tokens.text_primary),
        ]
        .spacing(6);

        let mut nav = column![sidebar_section_title_themed("SISTEMA", tokens)].spacing(6);
        for tab in ControlTab::ALL {
            nav = nav.push(sidebar_item_themed(
                tab.glyph(),
                tab.label(),
                None,
                self.active_tab == tab,
                Message::SelectTab(tab),
                tokens,
            ));
        }

        let gpu_mode_badge = self.latest_sample.as_ref().map_or_else(
            || status_badge_themed("Detectando GPU...", BadgeTone::Neutral, tokens),
            |s| {
                status_badge_themed(
                    s.gpu_source.badge_label(),
                    if s.gpu_source.is_real_nvml() {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Warning
                    },
                    tokens,
                )
            },
        );

        let metrics = self.clock.metrics();
        let fps_badge = if self.needs_frame_ticks() {
            status_badge_themed(
                format!("165Hz • {:.0} FPS", metrics.fps),
                BadgeTone::Accent,
                tokens,
            )
        } else {
            status_badge_themed("GPU Idle (0% redraw)", BadgeTone::Success, tokens)
        };

        let footer = column![
            gpu_mode_badge,
            fps_badge,
            lottus_button(
                format!("Tema: {}", self.theme.mode().display_name()),
                ButtonVariant::Ghost,
            )
            .on_press(Message::ToggleTheme)
            .width(Length::Fill),
            text(format!("{OS_NAME} • Fase 7"))
                .size(11)
                .color(tokens.text_muted),
        ]
        .spacing(6);

        big_sur_sidebar(header, nav, footer)
            .width(Length::Fixed(DEFAULT_SIDEBAR_WIDTH))
            .into()
    }

    fn spawn_telemetry_poll(&self) -> Task<Message> {
        let collector = self.collector.clone();
        Task::perform(
            async move { collector.sample_async().await.map_err(|e| e.to_string()) },
            Message::TelemetryReceived,
        )
    }

    fn apply_telemetry_result(&mut self, result: Result<TelemetrySample, String>) {
        match result {
            Ok(sample) => {
                #[allow(clippy::cast_precision_loss)]
                {
                    self.gpu_util_spring
                        .set_target(sample.gpu.utilization_percent as f32);
                    self.vram_pct_spring
                        .set_target(sample.gpu.vram_usage_percent() as f32);
                    self.gpu_temp_spring
                        .set_target(sample.gpu.temperature_celsius as f32);
                    self.cpu_util_spring
                        .set_target(sample.system.cpu_usage_percent);
                    self.ram_pct_spring
                        .set_target(sample.system.ram_usage_percent() as f32);
                }
                self.history.push(&sample);
                self.latest_sample = Some(sample);
                self.notify_woke();
            }
            Err(err) => {
                self.status_message = format!("Aviso na telemetria: {err}");
            }
        }
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);
        self.theme.step(dt);
        self.gpu_util_spring.step(dt);
        self.vram_pct_spring.step(dt);
        self.gpu_temp_spring.step(dt);
        self.cpu_util_spring.step(dt);
        self.ram_pct_spring.step(dt);
        self.clock.end_frame(self.active_spring_count());
    }

    fn notify_woke(&mut self) {
        self.clock.notify_woke(self.active_spring_count());
    }

    fn refresh_displays(&mut self) {
        if let Ok(list) = self.display_ctrl.displays() {
            self.displays = list;
        }
    }

    fn update_display_hdr(&mut self, id: &str, enabled: bool) {
        match self.display_ctrl.set_hdr_enabled(id, enabled) {
            Ok(()) => {
                self.refresh_displays();
                self.status_message = format!(
                    "HDR {} em {id}.",
                    if enabled { "ativado" } else { "desativado" }
                );
            }
            Err(err) => self.status_message = format!("Erro HDR: {err}"),
        }
    }

    fn update_display_vrr(&mut self, id: &str, enabled: bool) {
        match self.display_ctrl.set_vrr_enabled(id, enabled) {
            Ok(()) => {
                self.refresh_displays();
                self.status_message = format!(
                    "VRR {} em {id}.",
                    if enabled { "ativado" } else { "desativado" }
                );
            }
            Err(err) => self.status_message = format!("Erro VRR: {err}"),
        }
    }

    fn update_display_scale(&mut self, id: &str, scale: u16) {
        match self.display_ctrl.set_scale_percent(id, scale) {
            Ok(()) => {
                self.refresh_displays();
                self.status_message = format!("Escala {scale}% aplicada em {id}.");
            }
            Err(err) => self.status_message = format!("Erro Escala: {err}"),
        }
    }

    fn update_display_nits(&mut self, id: &str, nits: u32) {
        match self.display_ctrl.set_sdr_brightness_nits(id, nits) {
            Ok(()) => {
                self.refresh_displays();
                self.status_message = format!("Brilho SDR no HDR: {nits} nits em {id}.");
            }
            Err(err) => self.status_message = format!("Erro Brilho SDR: {err}"),
        }
    }

    fn update_display_refresh(&mut self, id: &str, hz: u32) {
        match self.display_ctrl.set_refresh_rate(id, hz) {
            Ok(()) => {
                self.refresh_displays();
                self.status_message = format!("Taxa de atualização {hz}Hz aplicada em {id}.");
            }
            Err(err) => self.status_message = format!("Erro Hz: {err}"),
        }
    }

    fn apply_display_preset(&mut self, preset: DisplayPreset) {
        match self.display_ctrl.apply_preset(preset) {
            Ok(updated) => {
                self.displays = updated;
                self.status_message = format!("Perfil aplicado: {}.", preset.label());
            }
            Err(err) => self.status_message = format!("Erro ao aplicar perfil: {err}"),
        }
    }

    fn select_scheduler_engine(&mut self, engine: SchedulerEngine) {
        match self.scheduler_ctrl.select_engine(engine) {
            Ok(st) => {
                self.status_message = format!("Escalonador selecionado: {}.", st.active_scheduler);
            }
            Err(err) => self.status_message = format!("Erro escalonador: {err}"),
        }
    }

    fn select_scheduler_profile(&mut self, profile: SchedulerProfile) {
        match self.scheduler_ctrl.select_profile(profile) {
            Ok(_) => {
                self.status_message = format!(
                    "Modo de desempenho: {}.",
                    lottus_control_core::profile_label(profile)
                );
            }
            Err(err) => self.status_message = format!("Erro modo desempenho: {err}"),
        }
    }
}

fn main() -> iced::Result {
    iced::application(
        LottusControlApp::boot,
        LottusControlApp::update,
        LottusControlApp::view,
    )
    .title(LottusControlApp::title)
    .theme(LottusControlApp::theme)
    .subscription(LottusControlApp::subscription)
    .window_size(DEFAULT_WINDOW_SIZE)
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::{FRAME_BUDGET_165HZ, HdrStatus};

    use super::*;

    #[test]
    fn control_app_navigates_five_tabs_updates_telemetry_and_returns_to_idle() {
        let collector = TelemetryCollector::simulated("UI state test");
        let sample = collector.sample_sync().expect("sync sample must work");
        let (mut app, _task) = LottusControlApp::boot_with_collector(collector);

        // Starts idle before any spring targets move.
        assert_eq!(app.active_tab, ControlTab::Hardware);
        assert!(!app.needs_frame_ticks());

        // Navigate across all 5 tabs cleanly.
        for tab in ControlTab::ALL {
            let _ = app.update(Message::SelectTab(tab));
            assert_eq!(app.active_tab, tab);
        }

        // Apply telemetry snapshot -> wakes smooth meter springs -> settles back to Idle!
        let _ = app.update(Message::TelemetryReceived(Ok(sample)));
        assert_eq!(app.history.len(), 1);
        assert!(app.latest_sample.is_some());
        assert!(app.needs_frame_ticks());

        let mut now = Instant::now();
        for _ in 0..900 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
        assert!(!app.needs_frame_ticks());

        // Switch display preset, scheduler engine, AI toggles, wallpaper, and theme.
        let _ = app.update(Message::ApplyDisplayPreset(DisplayPreset::FourKHdr));
        assert!(matches!(app.displays[0].hdr, HdrStatus::Enabled { .. }));

        let _ = app.update(Message::SelectSchedulerEngine(SchedulerEngine::ScxRusty));
        assert_eq!(
            app.scheduler_ctrl.active_engine(),
            SchedulerEngine::ScxRusty
        );

        let _ = app.update(Message::ToggleAiFlashAttention(
            LocalAiServiceKind::Ollama,
            false,
        ));
        assert!(!app.ai_hub.services()[0].flash_attention);

        let _ = app.update(Message::SelectWallpaper(WallpaperId::VioletAurora));
        assert_eq!(app.active_wallpaper, WallpaperId::VioletAurora);

        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.mode(), ThemeMode::Light);
        assert!(app.needs_frame_ticks());
    }

    #[test]
    fn control_app_updates_individual_monitor_settings_ai_kv_and_atomic_gpu_unlock() {
        let (mut app, _task) =
            LottusControlApp::boot_with_collector(TelemetryCollector::simulated("test"));

        // Select secondary 4K display and tweak scale, VRR, HDR, refresh rate, and SDR nits.
        let _ = app.update(Message::SelectDisplay("HDMI-A-1".to_owned()));
        assert_eq!(app.selected_display_id, "HDMI-A-1");

        let _ = app.update(Message::SetDisplayScale("HDMI-A-1".to_owned(), 175));
        let _ = app.update(Message::SetDisplaySdrNits("HDMI-A-1".to_owned(), 300));
        let _ = app.update(Message::SetDisplayVrr("HDMI-A-1".to_owned(), false));
        let _ = app.update(Message::SetDisplayRefresh("DP-1".to_owned(), 165));

        let secondary = app
            .displays
            .iter()
            .find(|d| d.id == "HDMI-A-1")
            .expect("secondary display");
        assert_eq!(secondary.scale_percent, 175);
        assert_eq!(secondary.sdr_brightness_nits, 300);
        assert!(!secondary.vrr_enabled);

        // AI Hub toggles & Phase 7 Atomic GPU Unlock (starts strictly disabled opt-in + dry-run ON).
        let _ = app.update(Message::ToggleAiService(LocalAiServiceKind::ComfyUi, true));
        let _ = app.update(Message::CycleAiKvFormat(LocalAiServiceKind::Ollama));
        assert!(app.ai_hub.services()[2].enabled);
        assert!(app.gpu_unlock_dry_run);
        assert!(!app.ai_hub.gpu_unlock_preflight(None).state.is_active());

        // Dry-run enable previews plan without activating
        let _ = app.update(Message::TriggerGpuUnlockAction(GpuUnlockAction::Enable));
        assert!(!app.ai_hub.gpu_unlock_preflight(None).state.is_active());
        assert!(
            app.ai_hub
                .gpu_unlock_last_transaction()
                .is_some_and(|tx| tx.dry_run && !tx.applied)
        );

        // Explicit live opt-in enable -> emergency rollback back to safe disabled state -> GPU Idle
        let _ = app.update(Message::ToggleGpuUnlockDryRun(false));
        let _ = app.update(Message::TriggerGpuUnlockAction(GpuUnlockAction::Enable));
        assert!(app.ai_hub.gpu_unlock_preflight(None).state.is_active());

        let _ = app.update(Message::TriggerGpuUnlockAction(GpuUnlockAction::Rollback));
        assert!(!app.ai_hub.gpu_unlock_preflight(None).state.is_active());
        assert!(!app.needs_frame_ticks());
    }
}
