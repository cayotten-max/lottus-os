//! **`lottus-shell`** — 165Hz Big Sur Purple Wayland Desktop Shell for **`LottusOS` (*Obsidian Lotus*)**.
//!
//! Features:
//! - Translucent Top Bar (`LottusOS` menu, 2-monitor switcher, workspaces, live GPU/CPU telemetry,
//!   `MPRIS2` mini media control, `4K HDR • 165Hz` indicator, Spotlight, Quick Settings, clock).
//! - 165Hz Spring-Physics Magnetic Dock launching native `LottusOS` binaries or focusing windows.
//! - Centered Spotlight overlay (`Alt+Space` / `Super`) searching native apps, XDG `.desktop`
//!   files, and quick system actions.
//! - Side-by-side 2-monitor interactive stage + strict `GPU Idle (0 redraws)` sleep discipline.
//!
//! Run natively on Windows Dev: `cargo run -p lottus-shell`

#![forbid(unsafe_code)]

mod desktop_stage;
mod dock_view;
mod top_bar;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::keyboard::{self, Key, key::Named};
use iced::widget::{column, container, stack};
use iced::{Element, Event, Length, Padding, Size, Subscription, Task, Theme, event, time, window};
use lottus_control_core::{DisplayPreset, TelemetryCollector, TelemetrySample};
use lottus_core::{OS_NAME, ThemeMode};
use lottus_ipc::{IpcClient, IpcRequest, IpcResponse, default_ipc_endpoint};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringConfig};
use lottus_shell_core::{
    DesktopEntry, DockLaunchOutcome, MagneticDockState, MonitorViewMode, MultiMonitorManager,
    ShellOverlay, SpotlightEngine, SpotlightResult, SpotlightResultKind, SystemQuickAction,
    TelemetryPill, TopBarState, WaylandSessionStatus, activate_dock_app,
    probe_host_wayland_session, scan_host_desktop_entries,
};
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId, wallpaper_backdrop};

use crate::desktop_stage::{view_desktop_stage, view_quick_settings_panel, view_spotlight_overlay};
use crate::dock_view::view_magnetic_dock;
use crate::top_bar::view_top_bar;

const DEFAULT_SHELL_SIZE: Size = Size::new(1360.0, 860.0);

/// Application messages processed by **`lottus-shell`**.
#[derive(Debug, Clone)]
pub enum Message {
    /// 165Hz frame tick (subscribed strictly ONLY while `lottus-motion` springs are active).
    Tick(Instant),
    /// Periodic low-frequency telemetry and clock refresh (runs off UI thread).
    PollTelemetry,
    /// Updated off-thread GPU/CPU/RAM hardware sample.
    TelemetryUpdated(Option<TelemetrySample>),
    /// Global keyboard shortcut listener.
    WindowEvent(Event),
    /// Background XDG `.desktop` application scan completed.
    DesktopEntriesLoaded(Vec<DesktopEntry>),
    /// Async `lottusd` IPC connectivity ping result.
    DaemonPinged(bool),
    /// Re-check `lottusd` availability via IPC.
    CheckDaemonStatus,
    /// Pointer hovered over Dock slot (or left Dock with `None`).
    DockHover(Option<f32>),
    /// Clicked an icon in the magnetic Dock.
    ActivateDockApp(String),
    /// Explicitly request spawning an external binary for `app_id`.
    LaunchExternalApp(String),
    /// Async external binary activation completed.
    AppActivated(DockLaunchOutcome),
    /// Select Monitor 1 (`0`) or Monitor 2 (`1`).
    SelectMonitor(usize),
    /// Toggle single-monitor vs side-by-side 2-monitor desktop stage.
    ToggleDualMonitorView,
    /// Switch monitor `0` to workspace `1`.
    SwitchWorkspace(usize, usize),
    /// Focus a virtual preview window.
    FocusVirtualWindow(usize, u64),
    /// Close a virtual preview window.
    CloseVirtualWindow(usize, u64),
    /// Open/close the centered Spotlight search overlay.
    ToggleSpotlight,
    /// Open/close the top-right Quick Settings drawer.
    ToggleQuickSettings,
    /// Close any open shell overlay (`Esc`).
    CloseOverlay,
    /// Spotlight query input changed.
    SpotlightQueryChanged(String),
    /// Execute currently highlighted Spotlight item (`Enter`).
    SpotlightSubmit,
    /// Execute Spotlight result at explicit index.
    ExecuteSpotlightIndex(usize),
    /// Toggle Dark (**Purple Obsidian**) / Light (**Lotus Mist**) at 165Hz.
    ToggleTheme,
    /// Select one of the 4 official 4K SVG wallpapers.
    SelectWallpaper(WallpaperId),
    /// Apply coordinated 2-monitor display preset (`4K HDR`, `Competitivo 165Hz`, `Dual`).
    ApplyDisplayPreset(DisplayPreset),
    /// Toggle **HDR10** on the focused monitor.
    ToggleFocusedHdr,
    /// Select active CPU scheduler label (`scx_lavd`, `scx_rusty`, `BORE`).
    SelectScheduler(String),
    /// Toggle `MPRIS2`-compatible mini media player play/pause state.
    ToggleMediaPlayPause,
}

/// Complete state of the **`lottus-shell`** 165Hz desktop environment.
pub struct LottusShellApp {
    /// 165Hz spring-driven magnetic Dock state.
    pub dock: MagneticDockState,
    /// 2-monitor heterogeneous display & workspace manager.
    pub workspaces: MultiMonitorManager,
    /// Instant Spotlight index (native apps + system actions + XDG `.desktop`).
    pub spotlight: SpotlightEngine,
    /// Top Bar & Quick Settings state.
    pub top_bar: TopBarState,
    /// Probed Wayland compositor & session readiness status.
    pub session_status: WaylandSessionStatus,
    /// Current Spotlight search query text.
    pub spotlight_query: String,
    /// Currently highlighted Spotlight result index.
    pub spotlight_selected: usize,
    /// 165Hz spring animating Spotlight / Quick Settings open & close (`0.0..=1.0`).
    pub overlay_spring: Spring,
    /// Dynamic 165Hz animated theme (**Purple Obsidian** ↔ **Lotus Mist**).
    pub theme: AnimatedTheme,
    /// Bundled 4K authorial SVG wallpaper catalog.
    pub wallpapers: WallpaperCatalog,
    /// Active desktop wallpaper ID.
    pub active_wallpaper: WallpaperId,
    /// Shared off-thread RTX 3060 `NVML` + `sysinfo` telemetry collector.
    telemetry: TelemetryCollector,
    /// 165Hz frame budget clock & GPU sleep tracker.
    pub clock: MotionClock,
    /// Concise status line rendered at the bottom of the desktop stage.
    pub status_message: String,
}

impl LottusShellApp {
    fn boot() -> (Self, Task<Message>) {
        let open_spotlight = std::env::args().any(|arg| arg == "--spotlight");
        Self::boot_with_options(TelemetryCollector::detect(), open_spotlight)
    }

    /// Deterministic constructor used by both production boot and automated offline tests.
    pub fn boot_with_options(
        telemetry: TelemetryCollector,
        open_spotlight_on_start: bool,
    ) -> (Self, Task<Message>) {
        let dock = MagneticDockState::default_lottus_dock();
        let workspaces = MultiMonitorManager::default_dual_monitor();
        let spotlight = SpotlightEngine::new(dock.apps().to_vec(), Vec::new());
        let session_status = probe_host_wayland_session(&workspaces.displays());
        let mut top_bar = TopBarState {
            clock_label: current_utc_clock_label(),
            ..TopBarState::default()
        };

        let mut overlay_cfg = SpringConfig::snappy();
        overlay_cfg.rest = RestThresholds::new(0.005, 0.01);
        let initial_overlay_val = if open_spotlight_on_start {
            top_bar.active_overlay = ShellOverlay::Spotlight;
            1.0
        } else {
            0.0
        };

        let app = Self {
            dock,
            workspaces,
            spotlight,
            top_bar,
            session_status,
            spotlight_query: String::new(),
            spotlight_selected: 0,
            overlay_spring: Spring::new(initial_overlay_val, overlay_cfg),
            theme: AnimatedTheme::new(ThemeMode::Dark),
            wallpapers: WallpaperCatalog::bundled(),
            active_wallpaper: WallpaperId::ObsidianLotus,
            telemetry,
            clock: MotionClock::target_165hz(),
            status_message: "LottusOS Desktop Shell pronto • Alt+Space abre o Spotlight."
                .to_owned(),
        };

        let init_tasks = Task::batch([
            app.spawn_telemetry_sample(),
            Self::spawn_desktop_entry_scan(),
            Self::spawn_daemon_ping(),
        ]);
        (app, init_tasks)
    }

    /// Window title.
    pub fn title(&self) -> String {
        format!(
            "LottusOS Shell — {} ({OS_NAME} 165Hz)",
            self.workspaces.view_mode().label()
        )
    }

    /// Active dynamic `iced::Theme`.
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Total number of `lottus-motion` springs currently in motion.
    pub fn active_spring_count(&self) -> usize {
        self.theme.active_spring_count()
            + self.dock.active_spring_count()
            + usize::from(self.overlay_spring.is_active())
    }

    /// Returns `true` strictly ONLY while animations are moving (otherwise GPU sleeps in `Idle`).
    pub fn needs_frame_ticks(&self) -> bool {
        self.active_spring_count() > 0
    }

    /// Subscribes to 165Hz frame ticks strictly on demand, plus lightweight 1.5s telemetry polling.
    pub fn subscription(&self) -> Subscription<Message> {
        let keys = event::listen().map(Message::WindowEvent);
        let poll = time::every(Duration::from_millis(1500)).map(|_| Message::PollTelemetry);
        if self.needs_frame_ticks() {
            Subscription::batch([keys, poll, window::frames().map(Message::Tick)])
        } else {
            Subscription::batch([keys, poll])
        }
    }

    /// Computes ranked Spotlight results for the current query.
    pub fn spotlight_results(&self) -> Vec<SpotlightResult> {
        self.spotlight.search(&self.spotlight_query)
    }

    /// Handles all shell state transitions without blocking the 165Hz UI thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::PollTelemetry => {
                self.top_bar.clock_label = current_utc_clock_label();
                return self.spawn_telemetry_sample();
            }
            Message::TelemetryUpdated(sample) => {
                if let Some(sample) = sample {
                    self.top_bar.telemetry = TelemetryPill::from_sample(&sample);
                }
            }
            Message::WindowEvent(evt) => return self.handle_window_event(&evt),
            Message::DesktopEntriesLoaded(entries) => {
                self.spotlight.set_desktop_entries(entries);
            }
            Message::DaemonPinged(online) => {
                self.top_bar.daemon_online = online;
            }
            Message::CheckDaemonStatus => {
                "Verificando conexão IPC com lottusd...".clone_into(&mut self.status_message);
                return Self::spawn_daemon_ping();
            }
            Message::DockHover(slot) => {
                self.dock.set_hover_slot(slot);
                self.notify_woke();
            }
            Message::ActivateDockApp(id) => return self.activate_app(&id, false),
            Message::LaunchExternalApp(id) => return self.activate_app(&id, true),
            Message::AppActivated(outcome) => {
                self.dock.set_running(&outcome.app_id, true);
                self.status_message = outcome.message;
            }
            Message::SelectMonitor(idx) => {
                self.workspaces.select_monitor(idx);
                if self.workspaces.view_mode() == MonitorViewMode::SideBySideDual {
                    let _ = self.workspaces.toggle_view_mode();
                }
                self.status_message = format!("Foco alternado para Monitor {}.", idx + 1);
            }
            Message::ToggleDualMonitorView => {
                let mode = self.workspaces.toggle_view_mode();
                self.status_message = format!("Modo de visualização: {}.", mode.label());
            }
            Message::SwitchWorkspace(mon_idx, ws_idx) => {
                self.workspaces.switch_workspace(mon_idx, ws_idx);
                self.status_message =
                    format!("Monitor {} -> Workspace {} ativo.", mon_idx + 1, ws_idx + 1);
            }
            Message::FocusVirtualWindow(mon_idx, win_id) => {
                self.workspaces.focus_window(mon_idx, win_id);
            }
            Message::CloseVirtualWindow(mon_idx, win_id) => {
                if let Some(app_id) = self.workspaces.close_window(mon_idx, win_id)
                    && !self.workspaces.is_app_open_anywhere(&app_id)
                {
                    self.dock.set_running(&app_id, false);
                }
            }
            Message::ToggleSpotlight => self.toggle_overlay(ShellOverlay::Spotlight),
            Message::ToggleQuickSettings => self.toggle_overlay(ShellOverlay::QuickSettings),
            Message::CloseOverlay => self.close_overlay(),
            Message::SpotlightQueryChanged(query) => {
                self.spotlight_query = query;
                self.spotlight_selected = 0;
            }
            Message::SpotlightSubmit => return self.execute_spotlight_at(self.spotlight_selected),
            Message::ExecuteSpotlightIndex(idx) => return self.execute_spotlight_at(idx),
            Message::ToggleTheme
            | Message::SelectWallpaper(_)
            | Message::ApplyDisplayPreset(_)
            | Message::ToggleFocusedHdr
            | Message::SelectScheduler(_)
            | Message::ToggleMediaPlayPause => self.handle_system_setting(message),
        }
        Task::none()
    }

    fn handle_system_setting(&mut self, message: Message) {
        match message {
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.top_bar.theme_mode = next;
                self.status_message = format!("Tema 165Hz -> {}.", next.display_name());
                self.notify_woke();
            }
            Message::SelectWallpaper(wp) => {
                self.active_wallpaper = wp;
                self.status_message = format!("Wallpaper 4K ativo: {}.", wp.metadata().name);
            }
            Message::ApplyDisplayPreset(preset) => {
                self.workspaces.apply_preset(preset);
                self.session_status = probe_host_wayland_session(&self.workspaces.displays());
                self.status_message = format!("Perfil de display aplicado: {}.", preset.label());
            }
            Message::ToggleFocusedHdr => {
                let on = self.workspaces.toggle_focused_hdr();
                self.session_status = probe_host_wayland_session(&self.workspaces.displays());
                self.status_message = if on {
                    "HDR10 (BT.2020 PQ • ENABLE_HDR_WSI) ativado no monitor focado.".to_owned()
                } else {
                    "HDR10 desativado no monitor focado (SDR).".to_owned()
                };
            }
            Message::SelectScheduler(sched) => {
                self.status_message = format!("Escalonador CPU selecionado: {sched}.");
                self.top_bar.scheduler_label = sched;
            }
            Message::ToggleMediaPlayPause => {
                let playing = self.top_bar.media.toggle_play_pause();
                self.status_message = if playing {
                    format!("MPRIS2 Reproduzindo: {}", self.top_bar.media.track_title)
                } else {
                    "MPRIS2 Pausado.".to_owned()
                };
            }
            _ => {}
        }
    }

    /// Renders the complete **`lottus-shell`** desktop layered over the 4K vector SVG wallpaper.
    pub fn view(&self) -> Element<'_, Message> {
        let tokens = self.theme.tokens();
        let base_desktop = column![
            view_top_bar(self, &tokens),
            container(view_desktop_stage(self, &tokens))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding::from([12.0, 16.0])),
            view_magnetic_dock(self, &tokens),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let layered: Element<'_, Message> = match self.top_bar.active_overlay {
            ShellOverlay::None => base_desktop.into(),
            ShellOverlay::Spotlight => {
                stack![base_desktop, view_spotlight_overlay(self, &tokens)].into()
            }
            ShellOverlay::QuickSettings => {
                stack![base_desktop, view_quick_settings_panel(self, &tokens)].into()
            }
        };

        wallpaper_backdrop(
            &self.wallpapers,
            self.active_wallpaper,
            self.theme.light_factor(),
            layered,
        )
    }

    fn toggle_overlay(&mut self, target: ShellOverlay) {
        self.top_bar.toggle_overlay(target);
        if self.top_bar.active_overlay == ShellOverlay::Spotlight {
            self.spotlight_query.clear();
            self.spotlight_selected = 0;
        }
        let open = self.top_bar.active_overlay != ShellOverlay::None;
        self.overlay_spring.set_target(if open { 1.0 } else { 0.0 });
        self.notify_woke();
    }

    fn close_overlay(&mut self) {
        if self.top_bar.active_overlay != ShellOverlay::None {
            self.top_bar.close_overlay();
            self.overlay_spring.set_target(0.0);
            self.notify_woke();
        }
    }

    fn handle_window_event(&mut self, evt: &Event) -> Task<Message> {
        let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = evt else {
            return Task::none();
        };

        if matches!(key, Key::Named(Named::Escape)) {
            self.close_overlay();
            return Task::none();
        }

        if (modifiers.alt() && matches!(key, Key::Named(Named::Space)))
            || matches!(key, Key::Named(Named::Super))
        {
            self.toggle_overlay(ShellOverlay::Spotlight);
            return Task::none();
        }

        if self.top_bar.active_overlay == ShellOverlay::Spotlight {
            let count = self.spotlight_results().len();
            match key {
                Key::Named(Named::ArrowDown) if count > 0 => {
                    self.spotlight_selected = (self.spotlight_selected + 1) % count;
                }
                Key::Named(Named::ArrowUp) if count > 0 => {
                    self.spotlight_selected = (self.spotlight_selected + count - 1) % count;
                }
                Key::Named(Named::Enter) => {
                    return self.execute_spotlight_at(self.spotlight_selected);
                }
                _ => {}
            }
            return Task::none();
        }

        if modifiers.control()
            && let Key::Character(ch) = key
        {
            let focused_mon = self.workspaces.focused_monitor_index();
            match ch.as_str() {
                "1" => self.workspaces.switch_workspace(focused_mon, 0),
                "2" => self.workspaces.switch_workspace(focused_mon, 1),
                "3" => self.workspaces.switch_workspace(focused_mon, 2),
                "4" => self.workspaces.switch_workspace(focused_mon, 3),
                "m" | "M" => {
                    let _ = self.workspaces.toggle_view_mode();
                }
                "q" | "Q" if modifiers.shift() => {
                    self.toggle_overlay(ShellOverlay::QuickSettings);
                }
                _ => {}
            }
        }
        Task::none()
    }

    fn execute_spotlight_at(&mut self, index: usize) -> Task<Message> {
        let results = self.spotlight_results();
        let Some(chosen) = results.get(index).cloned() else {
            return Task::none();
        };
        self.close_overlay();

        match chosen.kind {
            SpotlightResultKind::NativeApp { app_id, .. } => self.activate_app(&app_id, false),
            SpotlightResultKind::DesktopApp(entry) => {
                self.workspaces.open_or_focus_app(
                    &entry.id,
                    &entry.name,
                    [0x9D, 0x4E, 0xDD],
                    "XDG Wayland",
                );
                self.status_message =
                    format!("Aplicativo XDG aberto: {} ({})", entry.name, entry.exec);
                Task::none()
            }
            SpotlightResultKind::SystemAction(action) => self.run_quick_action(action),
        }
    }

    fn run_quick_action(&mut self, action: SystemQuickAction) -> Task<Message> {
        match action {
            SystemQuickAction::DisplayPresetFourKHdr => {
                self.update(Message::ApplyDisplayPreset(DisplayPreset::FourKHdr))
            }
            SystemQuickAction::DisplayPresetCompetitive => {
                self.update(Message::ApplyDisplayPreset(DisplayPreset::Competitive165Hz))
            }
            SystemQuickAction::DisplayPresetDual => {
                self.update(Message::ApplyDisplayPreset(DisplayPreset::BalancedDual))
            }
            SystemQuickAction::SchedulerScxLavd => {
                self.update(Message::SelectScheduler("scx_lavd".to_owned()))
            }
            SystemQuickAction::SchedulerScxRusty => {
                self.update(Message::SelectScheduler("scx_rusty".to_owned()))
            }
            SystemQuickAction::SchedulerBore => {
                self.update(Message::SelectScheduler("BORE".to_owned()))
            }
            SystemQuickAction::ToggleTheme => self.update(Message::ToggleTheme),
            SystemQuickAction::CycleWallpaper => {
                let next_idx = (self.active_wallpaper.index() + 1) % WallpaperId::ALL.len();
                self.update(Message::SelectWallpaper(WallpaperId::ALL[next_idx]))
            }
            SystemQuickAction::ToggleDualMonitorView => self.update(Message::ToggleDualMonitorView),
            SystemQuickAction::ToggleQuickSettings => {
                self.toggle_overlay(ShellOverlay::QuickSettings);
                Task::none()
            }
        }
    }

    fn activate_app(&mut self, app_id: &str, spawn_external: bool) -> Task<Message> {
        let Some(entry) = self.dock.find(app_id).cloned() else {
            return Task::none();
        };
        self.dock.set_running(&entry.id, true);
        self.workspaces
            .open_or_focus_app(&entry.id, &entry.name, entry.accent_rgb, "165Hz • wgpu");

        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || activate_dock_app(&entry, spawn_external))
                    .await
                    .unwrap_or_else(|err| DockLaunchOutcome {
                        app_id: String::new(),
                        spawned_binary: None,
                        pid: None,
                        message: format!("Erro ao ativar aplicativo: {err}"),
                    })
            },
            Message::AppActivated,
        )
    }

    fn spawn_telemetry_sample(&self) -> Task<Message> {
        let collector = self.telemetry.clone();
        Task::perform(
            async move { collector.sample_async().await.ok() },
            Message::TelemetryUpdated,
        )
    }

    fn spawn_desktop_entry_scan() -> Task<Message> {
        Task::perform(
            async {
                tokio::task::spawn_blocking(scan_host_desktop_entries)
                    .await
                    .unwrap_or_default()
            },
            Message::DesktopEntriesLoaded,
        )
    }

    fn spawn_daemon_ping() -> Task<Message> {
        Task::perform(
            async {
                let client = IpcClient::new(default_ipc_endpoint());
                matches!(
                    client.send(IpcRequest::Ping).await,
                    Ok(IpcResponse::Pong { .. })
                )
            },
            Message::DaemonPinged,
        )
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);
        self.theme.step(dt);
        self.dock.step(dt);
        self.overlay_spring.step(dt);
        self.clock.end_frame(self.active_spring_count());
    }

    fn notify_woke(&mut self) {
        self.clock.notify_woke(self.active_spring_count());
    }
}

fn current_utc_clock_label() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mins_today = (secs / 60) % (24 * 60);
    let hour = mins_today / 60;
    let minute = mins_today % 60;
    format!("{hour:02}:{minute:02} UTC")
}

fn main() -> iced::Result {
    iced::application(
        LottusShellApp::boot,
        LottusShellApp::update,
        LottusShellApp::view,
    )
    .title(LottusShellApp::title)
    .theme(LottusShellApp::theme)
    .subscription(LottusShellApp::subscription)
    .window_size(DEFAULT_SHELL_SIZE)
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_shell_core::MonitorViewMode;

    use super::*;

    fn settle_springs(app: &mut LottusShellApp) {
        let mut now = Instant::now();
        for _ in 0..700 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
    }

    #[test]
    fn shell_app_handles_spotlight_quick_settings_dual_monitors_and_gpu_idle() {
        let (mut app, _task) =
            LottusShellApp::boot_with_options(TelemetryCollector::simulated("shell test"), false);
        assert!(!app.needs_frame_ticks());
        assert_eq!(app.top_bar.active_overlay, ShellOverlay::None);

        // 1. Open Spotlight -> wakes 165Hz overlay spring -> search & submit quick action -> settles GPU Idle.
        let _ = app.update(Message::ToggleSpotlight);
        assert_eq!(app.top_bar.active_overlay, ShellOverlay::Spotlight);
        assert!(app.needs_frame_ticks());
        let _ = app.update(Message::SpotlightQueryChanged("scx_rusty".to_owned()));
        let _ = app.update(Message::SpotlightSubmit);
        assert_eq!(app.top_bar.active_overlay, ShellOverlay::None);
        assert_eq!(app.top_bar.scheduler_label, "scx_rusty");

        // 2. Open Quick Settings, toggle HDR & Dual Monitor view, switch workspace independently.
        let _ = app.update(Message::ToggleQuickSettings);
        assert_eq!(app.top_bar.active_overlay, ShellOverlay::QuickSettings);
        let _ = app.update(Message::ApplyDisplayPreset(DisplayPreset::Competitive165Hz));
        assert!(!app.workspaces.any_hdr_enabled());
        let _ = app.update(Message::ToggleFocusedHdr);
        assert!(app.workspaces.focused_hdr_enabled());
        let _ = app.update(Message::ToggleDualMonitorView);
        assert_eq!(app.workspaces.view_mode(), MonitorViewMode::SideBySideDual);
        let _ = app.update(Message::SwitchWorkspace(1, 3));
        assert_eq!(app.workspaces.monitors()[1].active_workspace, 3);
        let _ = app.update(Message::CloseOverlay);

        // 3. Magnetic Dock hover wakes 165Hz springs, then unhovering returns cleanly to GPU Idle.
        let _ = app.update(Message::DockHover(Some(2.0)));
        assert!(app.needs_frame_ticks());
        settle_springs(&mut app);
        assert!(!app.needs_frame_ticks());
        assert!(app.dock.icon_scale(2) > 1.35);

        let _ = app.update(Message::DockHover(None));
        assert!(app.needs_frame_ticks());
        settle_springs(&mut app);
        assert!(!app.needs_frame_ticks());
        assert!((app.dock.icon_scale(2) - 1.0).abs() < 0.02);

        // 4. Dynamic Dark/Light theme transition also returns cleanly to GPU Idle.
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.mode(), ThemeMode::Light);
        assert!(app.needs_frame_ticks());
        settle_springs(&mut app);
        assert!(!app.needs_frame_ticks());
    }
}
