//! Interactive **Purple Obsidian / Lotus Mist** UI, 165Hz Motion & 4K SVG Wallpaper showcase.
//!
//! Launch locally on Windows (or Linux) with:
//! `cargo run -p lottus-ui-demo`

#![forbid(unsafe_code)]

mod appearance_views;
mod motion;
mod motion_views;
mod views;

use std::time::Instant;

use iced::{Element, Size, Subscription, Theme, window};
use lottus_core::{
    AudioDevice, DisplayInfo, GpuTelemetry, HdrStatus, LottusPaths, OS_CODENAME, OS_NAME,
    PackageInfo, PlatformContext, PlatformKind, SchedulerProfile, SchedulerStatus, ThemeMode,
    active_platform_boxed,
};
use lottus_ui_kit::{WallpaperCatalog, WallpaperId};

use crate::motion::{LabPreset, MotionRig};

/// Active navigation section in the Big Sur sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoPage {
    /// Brand identity, 165Hz frame budget, and active palette swatches.
    Overview,
    /// Dynamic Dark/Light theme switcher and 4K authorial SVG wallpaper picker.
    Appearance,
    /// Interactive 165Hz spring physics lab, interruption tester, and diagnostics.
    MotionLab,
    /// Interactive buttons, glass cards, and status badges gallery.
    Components,
    /// Interactive text inputs and spring-animated Big Sur toggle switches.
    Controls,
    /// Live `lottus-core` telemetry, multi-monitor, audio, and package mock inspection.
    System,
}

impl DemoPage {
    /// Zero-based index matching the fixed-stride Big Sur sidebar layout.
    pub const fn sidebar_index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::Appearance => 1,
            Self::MotionLab => 2,
            Self::Components => 3,
            Self::Controls => 4,
            Self::System => 5,
        }
    }

    /// Human-readable page title shown in the main header.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Overview => "Visão Geral",
            Self::Appearance => "Temas & Wallpapers",
            Self::MotionLab => "Física 165Hz",
            Self::Components => "Botões, Cards & Badges",
            Self::Controls => "Inputs & Switches Big Sur",
            Self::System => "Sistema & RTX 3060",
        }
    }

    /// Short contextual subtitle rendered below the page title.
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::Overview => {
                "Identidade Purple Obsidian / Lotus Mist, 165Hz (6,06 ms) e wallpapers vetoriais 4K."
            }
            Self::Appearance => {
                "Troca de tema Dark/Light animada via SpringColor e pacote inicial de 4 SVGs autorais."
            }
            Self::MotionLab => {
                "Motor lottus-motion com física de molas analítica, interrupção contínua e repouso zero-GPU."
            }
            Self::Components => {
                "Componentes reutilizáveis do lottus-ui-kit acelerados por GPU via wgpu."
            }
            Self::Controls => {
                "Campos translúcidos e toggles com física de mola conectados ao lottus-core."
            }
            Self::System => {
                "Inspeção em memória dos backends Windows Dev / Linux Target isolados via traits."
            }
        }
    }
}

/// Selected frame-pacing target in the interactive Controls view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshTarget {
    /// Target 165Hz rendering (6.06 ms frame budget).
    High165Hz,
    /// Conservative 60Hz preview mode.
    Eco60Hz,
}

/// Active window background mode behind the translucent glassmorphism layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropMode {
    /// Crisp 4K vector SVG wallpaper from `assets/wallpapers/`.
    VectorSvg,
    /// Pure diagonal atmospheric gradient.
    AtmosphereGradient,
}

/// Cached non-blocking snapshot of `lottus-core` platform state displayed in the UI.
#[derive(Debug, Clone)]
pub struct PlatformSnapshot {
    /// Target environment (`WindowsDev` or `LinuxProduction`).
    pub kind: PlatformKind,
    /// Resolved filesystem directories and IPC endpoint.
    pub paths: LottusPaths,
    /// Available audio output devices (if backend is active).
    pub audio_devices: Vec<AudioDevice>,
    /// Detected physical or mock displays.
    pub displays: Vec<DisplayInfo>,
    /// Latest GPU telemetry reading (if backend is active).
    pub gpu: Option<GpuTelemetry>,
    /// Filtered package search results.
    pub packages: Vec<PackageInfo>,
    /// Whether the native package database lock (`db.lck`) is held.
    pub db_locked: bool,
    /// Active CPU scheduler state (if backend is active).
    pub scheduler: Option<SchedulerStatus>,
}

/// Interactive state for the `lottus-ui-demo` application.
pub struct DemoApp {
    platform: Option<Box<dyn PlatformContext>>,
    pub(crate) page: DemoPage,
    pub(crate) snapshot: Option<PlatformSnapshot>,
    pub(crate) motion: MotionRig,
    pub(crate) wallpapers: WallpaperCatalog,
    pub(crate) selected_wallpaper: WallpaperId,
    pub(crate) backdrop_mode: BackdropMode,
    pub(crate) quick_search: String,
    pub(crate) profile_name: String,
    pub(crate) command_draft: String,
    pub(crate) notes_draft: String,
    pub(crate) package_query: String,
    pub(crate) refresh_target: RefreshTarget,
    pub(crate) hdr_primary_enabled: bool,
    pub(crate) gaming_scheduler_enabled: bool,
    pub(crate) disable_secondary_actions: bool,
    pub(crate) primary_clicks: u32,
    pub(crate) secondary_clicks: u32,
    pub(crate) ghost_clicks: u32,
    pub(crate) selected_swatch: &'static str,
    pub(crate) last_event: String,
}

/// Messages processed by [`DemoApp::update`].
#[derive(Debug, Clone)]
pub enum Message {
    /// Frame synchronization tick emitted by `iced::window::frames()` only while animating.
    Tick(Instant),
    /// Switches the active page from the Big Sur sidebar, sliding the spring pill.
    SelectPage(DemoPage),
    /// Smoothly toggles between **Purple Obsidian (Dark)** and **Lotus Mist (Light)**.
    ToggleTheme,
    /// Smoothly transitions the theme toward an explicit [`ThemeMode`].
    SetThemeMode(ThemeMode),
    /// Selects one of the 4 bundled 4K vector SVG wallpapers.
    SelectWallpaper(WallpaperId),
    /// Switches between 4K vector SVG backdrop and pure atmospheric gradient.
    ToggleWallpaperBackdrop(bool),
    /// Updates the top-bar quick filter input.
    QuickSearchChanged(String),
    /// Updates the profile name input in the Controls page.
    ProfileNameChanged(String),
    /// Updates the command input in the Controls page.
    CommandDraftChanged(String),
    /// Updates the notes input in the Controls page.
    NotesDraftChanged(String),
    /// Updates the package search query in the System page.
    PackageQueryChanged(String),
    /// Toggles the 165Hz frame pacing preview switch.
    ToggleTarget165Hz(bool),
    /// Toggles HDR on the primary display via `DisplayBackend`.
    TogglePrimaryHdr(bool),
    /// Switches the CPU scheduler profile via `SchedulerBackend`.
    ToggleGamingScheduler(bool),
    /// Toggles disabled state for interactive demo buttons.
    ToggleDisableActions(bool),
    /// Fires when the Primary demo button is pressed.
    PrimaryActionPressed,
    /// Fires when the Secondary demo button is pressed.
    SecondaryActionPressed,
    /// Fires when the Ghost demo button is pressed.
    GhostActionPressed,
    /// Resets interactive counters and draft inputs.
    ResetDemoState,
    /// Selects a palette swatch for inspection.
    SelectSwatch(&'static str),
    /// Refreshes the in-memory `lottus-core` platform snapshot.
    RefreshSnapshot,
    /// Changes the Motion Lab spring preset.
    LabSelectPreset(LabPreset),
    /// Redirects the Motion Lab target smoothly mid-flight.
    LabSetTarget(f32),
    /// Reverses the Motion Lab target immediately to demonstrate velocity preservation.
    LabInvertTarget,
    /// Applies a physical impulse to the Motion Lab oscillator.
    LabImpulse,
    /// Hover state change for an interactive spring card.
    CardHover(usize, bool),
    /// Click impulse on an interactive spring card.
    CardPress(usize),
    /// Hover state change on the Big Sur mini-dock.
    DockHover(Option<usize>),
    /// Click bounce on a Big Sur mini-dock icon.
    DockClick(usize),
}

impl DemoApp {
    /// Boots the application state in `Idle` motion mode without blocking I/O on the UI thread.
    pub fn boot() -> Self {
        let platform = active_platform_boxed().ok();
        let mut app = Self {
            platform,
            page: DemoPage::Overview,
            snapshot: None,
            motion: MotionRig::new(true, false, false),
            wallpapers: WallpaperCatalog::bundled(),
            selected_wallpaper: WallpaperId::ObsidianLotus,
            backdrop_mode: BackdropMode::VectorSvg,
            quick_search: String::new(),
            profile_name: "Xeon + RTX 3060 Studio".to_owned(),
            command_draft: "lottus status --gpu --displays".to_owned(),
            notes_draft: "Renderização 165Hz · Purple Obsidian".to_owned(),
            package_query: String::new(),
            refresh_target: RefreshTarget::High165Hz,
            hdr_primary_enabled: false,
            gaming_scheduler_enabled: false,
            disable_secondary_actions: false,
            primary_clicks: 0,
            secondary_clicks: 0,
            ghost_clicks: 0,
            selected_swatch: "#9D4EDD",
            last_event: format!("{OS_NAME} ({OS_CODENAME}) pronto em wgpu + 4K SVG (Idle)."),
        };

        app.refresh_snapshot();
        app.motion = MotionRig::new(
            app.refresh_target == RefreshTarget::High165Hz,
            app.hdr_primary_enabled,
            app.gaming_scheduler_enabled,
        );
        app
    }

    /// Returns the window title dynamically including active section and theme name.
    pub fn title(&self) -> String {
        format!(
            "{OS_NAME} · {} — {} 165Hz",
            self.page.title(),
            self.motion.theme.mode().display_name()
        )
    }

    /// Returns the live `SpringColor`-interpolated [`iced::Theme`].
    pub fn theme(&self) -> Theme {
        self.motion.theme.iced_theme()
    }

    /// Subscribes to `iced::window::frames()` **only** while springs are active (zero-GPU idle).
    pub fn subscription(&self) -> Subscription<Message> {
        if self.motion.has_active_springs() {
            window::frames().map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    /// Processes UI, theme, wallpaper, and motion messages cleanly without blocking the UI thread.
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Tick(now) => {
                self.motion.tick(now);
            }
            Message::SelectPage(page) => {
                self.page = page;
                self.motion.set_sidebar_index(page.sidebar_index());
                self.last_event = format!("Seção ativa: {}", page.title());
            }
            Message::ToggleTheme => {
                let next = self.motion.toggle_theme();
                self.last_event = format!("Tema em transição 165Hz -> {}.", next.display_name());
            }
            Message::SetThemeMode(mode) => {
                self.motion.set_theme_mode(mode);
                self.last_event = format!("Tema selecionado: {}.", mode.display_name());
            }
            Message::SelectWallpaper(id) => {
                self.selected_wallpaper = id;
                self.backdrop_mode = BackdropMode::VectorSvg;
                self.last_event = format!("Wallpaper 4K SVG aplicado: {}.", id.metadata().name);
            }
            Message::ToggleWallpaperBackdrop(use_svg) => {
                self.backdrop_mode = if use_svg {
                    BackdropMode::VectorSvg
                } else {
                    BackdropMode::AtmosphereGradient
                };
                self.set_event(if use_svg {
                    "Fundo vetorial SVG 4K habilitado."
                } else {
                    "Fundo gradiente atmosférico habilitado."
                });
            }
            Message::QuickSearchChanged(value) => self.quick_search = value,
            Message::ProfileNameChanged(value) => self.profile_name = value,
            Message::CommandDraftChanged(value) => self.command_draft = value,
            Message::NotesDraftChanged(value) => self.notes_draft = value,
            Message::PackageQueryChanged(value) => {
                self.package_query = value;
                self.refresh_snapshot();
            }
            Message::ToggleTarget165Hz(enabled) => self.apply_refresh_target(enabled),
            Message::TogglePrimaryHdr(enabled) => self.apply_primary_hdr(enabled),
            Message::ToggleGamingScheduler(enabled) => self.apply_scheduler_profile(enabled),
            Message::ToggleDisableActions(disabled) => {
                self.disable_secondary_actions = disabled;
                self.set_event(if disabled {
                    "Botões de demonstração colocados em estado Disabled."
                } else {
                    "Botões de demonstração reativados."
                });
            }
            Message::PrimaryActionPressed => {
                self.primary_clicks = self.primary_clicks.saturating_add(1);
                self.last_event = format!("Botão Primário acionado ({}x).", self.primary_clicks);
            }
            Message::SecondaryActionPressed => {
                self.secondary_clicks = self.secondary_clicks.saturating_add(1);
                self.last_event =
                    format!("Botão Secundário acionado ({}x).", self.secondary_clicks);
            }
            Message::GhostActionPressed => {
                self.ghost_clicks = self.ghost_clicks.saturating_add(1);
                self.last_event = format!("Botão Ghost acionado ({}x).", self.ghost_clicks);
            }
            Message::ResetDemoState => self.reset_demo_state(),
            Message::SelectSwatch(hex) => {
                self.selected_swatch = hex;
                self.last_event = format!("Token de cor selecionado: {hex}");
            }
            Message::RefreshSnapshot => {
                self.refresh_snapshot();
                self.set_event("Snapshot de plataforma lottus-core atualizado.");
            }
            Message::LabSelectPreset(preset) => {
                self.motion.set_lab_preset(preset);
                self.last_event = format!("Curva selecionada: {}", preset.label());
            }
            Message::LabSetTarget(target) => {
                self.motion.set_lab_target(target);
                self.last_event = format!(
                    "Novo alvo físico: {:.0}% (velocidade preservada).",
                    target * 100.0
                );
            }
            Message::LabInvertTarget => self.invert_lab_target(),
            Message::LabImpulse => self.impulse_lab(),
            Message::CardHover(index, hovered) => self.motion.hover_card(index, hovered),
            Message::CardPress(index) => {
                self.motion.press_card(index);
                self.last_event = format!("Impulso tátil no card interativo #{}.", index + 1);
            }
            Message::DockHover(hovered) => self.motion.hover_dock(hovered),
            Message::DockClick(index) => {
                if let Some(name) = self.motion.bounce_dock(index) {
                    self.last_event = format!("Mini-Dock: Lottus {name} acionado com dock_bounce.");
                }
            }
        }
    }

    /// Renders the root Purple Obsidian / Lotus Mist Big Sur interface.
    pub fn view(&self) -> Element<'_, Message> {
        views::view_app(self)
    }

    fn set_event(&mut self, message: &str) {
        self.last_event.clear();
        self.last_event.push_str(message);
    }

    fn invert_lab_target(&mut self) {
        let next = if self.motion.lab_spring.target() >= 0.5 {
            0.0
        } else {
            1.0
        };
        self.motion.set_lab_target(next);
        self.last_event = format!(
            "Interrupção em voo -> {:.0}% mantendo inércia.",
            next * 100.0
        );
    }

    fn impulse_lab(&mut self) {
        let dir = if self.motion.lab_spring.value() >= 0.5 {
            -5.5
        } else {
            5.5
        };
        self.motion.impulse_lab(dir);
        self.set_event("Impulso físico aplicado ao oscilador.");
    }

    fn apply_refresh_target(&mut self, enabled: bool) {
        self.refresh_target = if enabled {
            RefreshTarget::High165Hz
        } else {
            RefreshTarget::Eco60Hz
        };
        self.motion.set_toggle(0, enabled);
        self.set_event(if enabled {
            "Alvo 165Hz (6,06 ms) habilitado."
        } else {
            "Modo de economia de quadros (60Hz) selecionado."
        });
    }

    fn reset_demo_state(&mut self) {
        self.primary_clicks = 0;
        self.secondary_clicks = 0;
        self.ghost_clicks = 0;
        self.quick_search.clear();
        self.package_query.clear();
        self.disable_secondary_actions = false;
        self.refresh_snapshot();
        self.set_event("Estado interativo restaurado para os valores padrão.");
    }

    fn apply_primary_hdr(&mut self, enabled: bool) {
        self.hdr_primary_enabled = enabled;
        self.motion.set_toggle(1, enabled);
        if let Some(platform) = self.platform.as_ref() {
            let primary_id = self
                .snapshot
                .as_ref()
                .and_then(|snap| snap.displays.iter().find(|d| d.is_primary))
                .map_or_else(|| "DP-1".to_owned(), |d| d.id.clone());

            match platform.display().set_hdr_enabled(&primary_id, enabled) {
                Ok(()) => {
                    self.refresh_snapshot();
                    self.last_event = format!(
                        "HDR em {primary_id} {}.",
                        if enabled { "ativado" } else { "desativado" }
                    );
                }
                Err(err) => {
                    self.last_event = format!("HDR ({primary_id}): {err}");
                }
            }
        }
    }

    fn apply_scheduler_profile(&mut self, gaming: bool) {
        self.gaming_scheduler_enabled = gaming;
        self.motion.set_toggle(2, gaming);
        let profile = if gaming {
            SchedulerProfile::GamingLowLatency
        } else {
            SchedulerProfile::Balanced
        };

        if let Some(platform) = self.platform.as_ref() {
            match platform.scheduler().set_profile(profile) {
                Ok(()) => {
                    self.refresh_snapshot();
                    self.last_event = format!("Perfil do escalonador alterado para {profile:?}.");
                }
                Err(err) => {
                    self.last_event = format!("Escalonador: {err}");
                }
            }
        }
    }

    fn refresh_snapshot(&mut self) {
        let Some(platform) = self.platform.as_ref() else {
            self.snapshot = None;
            return;
        };

        let displays = platform.display().list_displays().unwrap_or_default();
        if let Some(primary) = displays.iter().find(|d| d.is_primary) {
            self.hdr_primary_enabled = matches!(primary.hdr, HdrStatus::Enabled { .. });
        }

        let scheduler = platform.scheduler().status().ok();
        if let Some(status) = scheduler.as_ref() {
            self.gaming_scheduler_enabled = status.profile == SchedulerProfile::GamingLowLatency;
        }

        self.snapshot = Some(PlatformSnapshot {
            kind: platform.platform_kind(),
            paths: platform.paths().clone(),
            audio_devices: platform.audio().list_output_devices().unwrap_or_default(),
            displays,
            gpu: platform.gpu().read_telemetry().ok(),
            packages: platform
                .packages()
                .search(&self.package_query)
                .unwrap_or_default(),
            db_locked: platform.packages().is_database_locked().unwrap_or(false),
            scheduler,
        });
    }
}

fn main() -> iced::Result {
    iced::application(DemoApp::boot, DemoApp::update, DemoApp::view)
        .title(DemoApp::title)
        .theme(DemoApp::theme)
        .subscription(DemoApp::subscription)
        .window_size(Size::new(1280.0, 840.0))
        .centered()
        .antialiasing(true)
        .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_motion::MotionState;

    use super::*;

    #[test]
    fn demo_app_boots_idle_switches_theme_and_wallpapers_and_returns_to_idle() {
        let mut app = DemoApp::boot();
        assert_eq!(app.page, DemoPage::Overview);
        assert_eq!(app.motion.theme.mode(), ThemeMode::Dark);
        assert_eq!(app.selected_wallpaper, WallpaperId::ObsidianLotus);
        assert!(app.snapshot.is_some());
        assert!(!app.motion.has_active_springs());
        assert_eq!(app.motion.metrics().state, MotionState::Idle);

        app.update(Message::SelectPage(DemoPage::Appearance));
        app.update(Message::ToggleTheme);
        app.update(Message::SelectWallpaper(WallpaperId::CrystalLilac));
        app.update(Message::DockHover(Some(1)));
        app.update(Message::DockClick(1));
        app.update(Message::TogglePrimaryHdr(true));
        app.update(Message::ToggleGamingScheduler(true));

        assert_eq!(app.motion.theme.mode(), ThemeMode::Light);
        assert_eq!(app.selected_wallpaper, WallpaperId::CrystalLilac);
        assert!(app.motion.has_active_springs());

        let mut now = Instant::now();
        for _ in 0..900 {
            if !app.motion.has_active_springs() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            app.update(Message::Tick(now));
        }

        assert!(!app.motion.has_active_springs());
        assert_eq!(app.motion.metrics().state, MotionState::Idle);
        assert!(app.motion.theme.tokens().is_light());
    }
}
