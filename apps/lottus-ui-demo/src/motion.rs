//! Scene-wide spring rig coordinating 165Hz animations, theme crossfades, and idle sleeping.

use std::time::{Duration, Instant};

use lottus_core::{RgbaColor, ThemeMode, palette as core_palette};
use lottus_motion::{
    FrameMetrics, MotionClock, MotionState, RestThresholds, Spring, SpringColor, SpringConfig,
    SpringVec2,
};
use lottus_ui_kit::AnimatedTheme;

/// Height of each Big Sur sidebar item plus vertical gap (`40 + 6 = 46 px`).
pub const SIDEBAR_ITEM_STRIDE: f32 = 46.0;

/// Selectable curve preset inside the Motion Lab view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabPreset {
    /// Crisp, immediate curve (`SpringConfig::snappy()`).
    Snappy,
    /// Exact critical damping (`SpringConfig::critically_damped()`).
    CriticallyDamped,
    /// Smooth, calm curve (`SpringConfig::gentle()`).
    Gentle,
    /// Elastic Big Sur dock bounce (`SpringConfig::dock_bounce()`).
    DockBounce,
}

impl LabPreset {
    /// Returns the human-readable display label for the preset.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Snappy => "Snappy",
            Self::CriticallyDamped => "Critically Damped",
            Self::Gentle => "Gentle",
            Self::DockBounce => "Dock Bounce",
        }
    }

    /// Converts the preset into a [`SpringConfig`].
    pub fn config(self) -> SpringConfig {
        match self {
            Self::Snappy => SpringConfig::snappy(),
            Self::CriticallyDamped => SpringConfig::critically_damped(),
            Self::Gentle => SpringConfig::gentle(),
            Self::DockBounce => SpringConfig::dock_bounce(),
        }
    }
}

/// Animated spring state for a single Big Sur toggle switch.
#[derive(Debug, Clone)]
pub struct ToggleMotion {
    /// Knob progress (`0.0 = off`, `1.0 = on`).
    pub progress: Spring,
    /// Smoothly interpolated track fill color.
    pub track_color: SpringColor,
}

impl ToggleMotion {
    fn new(enabled: bool) -> Self {
        let initial = if enabled { 1.0 } else { 0.0 };
        let initial_color = if enabled {
            core_palette::AMETHYST_PRIMARY
        } else {
            core_palette::OBSIDIAN_DEEP
        };

        Self {
            progress: Spring::new(initial, SpringConfig::snappy()),
            track_color: SpringColor::from_core(initial_color, SpringConfig::snappy()),
        }
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.progress.set_target(if enabled { 1.0 } else { 0.0 });
        self.track_color.set_target_core(if enabled {
            core_palette::AMETHYST_PRIMARY
        } else {
            core_palette::OBSIDIAN_DEEP
        });
    }

    fn step(&mut self, dt: Duration) {
        self.progress.step(dt);
        self.track_color.step(dt);
    }

    fn active_count(&self) -> usize {
        usize::from(self.progress.is_active()) + self.track_color.active_count()
    }
}

/// Animated hover/press state for an interactive glass card.
#[derive(Debug, Clone)]
pub struct InteractiveCardMotion {
    /// 2D motion `[lift_px, glow_intensity]`.
    pub transform: SpringVec2,
    /// Border highlight color animated between subtle surface and orchid accent.
    pub border_color: SpringColor,
    /// Whether the pointer is currently hovering the card.
    pub hovered: bool,
}

impl InteractiveCardMotion {
    fn new() -> Self {
        let config = SpringConfig::gentle().with_rest_thresholds(RestThresholds::new(0.002, 0.02));
        Self {
            transform: SpringVec2::new(0.0, 0.0, config),
            border_color: SpringColor::from_core(core_palette::OBSIDIAN_SURFACE, config),
            hovered: false,
        }
    }

    fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered;
        if hovered {
            self.transform.set_target(8.0, 1.0);
            self.border_color
                .set_target_core(core_palette::ORCHID_ACCENT);
        } else {
            self.transform.set_target(0.0, 0.0);
            self.border_color
                .set_target_core(core_palette::OBSIDIAN_SURFACE);
        }
    }

    fn press_impulse(&mut self) {
        self.transform.impulse(-42.0, 1.8);
    }

    fn step(&mut self, dt: Duration) {
        self.transform.step(dt);
        self.border_color.step(dt);
    }

    fn active_count(&self) -> usize {
        self.transform.active_count() + self.border_color.active_count()
    }
}

/// Static descriptor + animated spring state for a Big Sur mini-dock app icon.
#[derive(Debug, Clone)]
pub struct DockAppMotion {
    /// Short app label displayed on hover.
    pub name: &'static str,
    /// Minimalist geometric glyph.
    pub glyph: &'static str,
    /// Accent color tint for the icon tile.
    pub accent: RgbaColor,
    /// 2D spring `[scale_factor, lift_px]` using `SpringConfig::dock_bounce()`.
    pub motion: SpringVec2,
    /// Indicates whether the app is shown as running (dot indicator below icon).
    pub running: bool,
}

impl DockAppMotion {
    fn new(name: &'static str, glyph: &'static str, accent: RgbaColor, running: bool) -> Self {
        let config =
            SpringConfig::dock_bounce().with_rest_thresholds(RestThresholds::new(0.002, 0.02));
        Self {
            name,
            glyph,
            accent,
            motion: SpringVec2::new(1.0, 0.0, config),
            running,
        }
    }
}

/// Centralized animation rig driving every animated widget and theme crossfade in `lottus-ui-demo`.
#[derive(Debug, Clone)]
pub struct MotionRig {
    /// 165Hz `SpringColor`-driven Dark/Light dynamic theme controller.
    pub theme: AnimatedTheme,
    /// Critically damped Y offset of the Big Sur sidebar active pill (`px`).
    pub sidebar_y: Spring,
    /// Interactive Motion Lab 1D spring (`0.0..=1.0`).
    pub lab_spring: Spring,
    /// Interactive Motion Lab RGBA color spring.
    pub lab_color: SpringColor,
    /// Currently selected preset in the Motion Lab.
    pub lab_preset: LabPreset,
    /// Animated switches (`0`: 165Hz, `1`: HDR 4K, `2`: Gaming Scheduler).
    pub toggles: [ToggleMotion; 3],
    /// Interactive elevated cards (`0..3`).
    pub cards: [InteractiveCardMotion; 3],
    /// Six Big Sur mini-dock icons with neighbor magnification physics.
    pub dock: [DockAppMotion; 6],
    /// Currently hovered dock index, if any.
    pub hovered_dock: Option<usize>,
    /// 165Hz frame clock and live diagnostics tracker.
    pub clock: MotionClock,
}

impl MotionRig {
    /// Initializes all springs in their exact resting state (`Idle`, 0 active springs).
    pub fn new(initial_165hz: bool, initial_hdr: bool, initial_gaming: bool) -> Self {
        let sidebar_config =
            SpringConfig::critically_damped().with_rest_thresholds(RestThresholds::pixels());

        Self {
            theme: AnimatedTheme::new(ThemeMode::Dark),
            sidebar_y: Spring::new(0.0, sidebar_config),
            lab_spring: Spring::new(0.25, LabPreset::CriticallyDamped.config()),
            lab_color: SpringColor::from_core(
                core_palette::AMETHYST_PRIMARY,
                SpringConfig::gentle(),
            ),
            lab_preset: LabPreset::CriticallyDamped,
            toggles: [
                ToggleMotion::new(initial_165hz),
                ToggleMotion::new(initial_hdr),
                ToggleMotion::new(initial_gaming),
            ],
            cards: [
                InteractiveCardMotion::new(),
                InteractiveCardMotion::new(),
                InteractiveCardMotion::new(),
            ],
            dock: [
                DockAppMotion::new("View", "◈", RgbaColor::from_rgb(0xC7, 0x7D, 0xFF), true),
                DockAppMotion::new("Music", "♫", RgbaColor::from_rgb(0xE0, 0x6C, 0xFF), true),
                DockAppMotion::new("Files", "◫", RgbaColor::from_rgb(0x9D, 0x4E, 0xDD), true),
                DockAppMotion::new("Control", "◎", RgbaColor::from_rgb(0x7B, 0x61, 0xFF), false),
                DockAppMotion::new("Store", "❖", RgbaColor::from_rgb(0x34, 0xD3, 0x99), false),
                DockAppMotion::new("Games", "▲", RgbaColor::from_rgb(0xF8, 0x71, 0x71), false),
            ],
            hovered_dock: None,
            clock: MotionClock::target_165hz(),
        }
    }

    /// Returns total active scalar springs across the entire window, including theme springs.
    pub fn active_spring_count(&self) -> usize {
        let mut count = self.theme.active_spring_count()
            + usize::from(self.sidebar_y.is_active())
            + usize::from(self.lab_spring.is_active())
            + self.lab_color.active_count();

        for toggle in &self.toggles {
            count += toggle.active_count();
        }
        for card in &self.cards {
            count += card.active_count();
        }
        for item in &self.dock {
            count += item.motion.active_count();
        }

        count
    }

    /// Returns `true` when `iced::window::frames()` should stay subscribed.
    pub fn has_active_springs(&self) -> bool {
        self.active_spring_count() > 0
    }

    /// Returns the latest live frame diagnostics snapshot.
    pub const fn metrics(&self) -> FrameMetrics {
        self.clock.metrics()
    }

    /// Animates the dynamic theme smoothly toward `mode` via `SpringColor`.
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme.set_mode(mode);
        self.sync_woke();
    }

    /// Toggles between **Purple Obsidian (Dark)** and **Lotus Mist (Light)** smoothly.
    pub fn toggle_theme(&mut self) -> ThemeMode {
        let next = self.theme.toggle();
        self.sync_woke();
        next
    }

    /// Redirects the Big Sur sidebar active pill toward `page_index` with velocity preserved.
    pub fn set_sidebar_index(&mut self, page_index: usize) {
        let index_f32 = f32::from(u16::try_from(page_index).unwrap_or(0));
        self.sidebar_y.set_target(index_f32 * SIDEBAR_ITEM_STRIDE);
        self.sync_woke();
    }

    /// Switches the Motion Lab spring curve preset while preserving live velocity.
    pub fn set_lab_preset(&mut self, preset: LabPreset) {
        self.lab_preset = preset;
        self.lab_spring.set_config(preset.config());
        self.sync_woke();
    }

    /// Redirects the Motion Lab position and color targets smoothly mid-flight.
    pub fn set_lab_target(&mut self, target: f32) {
        let clamped = target.clamp(0.0, 1.0);
        self.lab_spring.set_target(clamped);
        let color = if clamped < 0.34 {
            core_palette::OBSIDIAN_SURFACE
        } else if clamped < 0.72 {
            core_palette::AMETHYST_PRIMARY
        } else {
            core_palette::ORCHID_ACCENT
        };
        self.lab_color.set_target_core(color);
        self.sync_woke();
    }

    /// Injects a physical impulse into the Motion Lab oscillator.
    pub fn impulse_lab(&mut self, delta_velocity: f32) {
        self.lab_spring.impulse(delta_velocity);
        self.sync_woke();
    }

    /// Animates one of the Big Sur toggles (`0 = 165Hz`, `1 = HDR`, `2 = Gaming Scheduler`).
    pub fn set_toggle(&mut self, index: usize, enabled: bool) {
        if let Some(toggle) = self.toggles.get_mut(index) {
            toggle.set_enabled(enabled);
            self.sync_woke();
        }
    }

    /// Updates hover state for one of the interactive glass cards.
    pub fn hover_card(&mut self, index: usize, hovered: bool) {
        if let Some(card) = self.cards.get_mut(index) {
            card.set_hovered(hovered);
            self.sync_woke();
        }
    }

    /// Applies a subtle tactile spring press impulse on an interactive glass card.
    pub fn press_card(&mut self, index: usize) {
        if let Some(card) = self.cards.get_mut(index) {
            card.press_impulse();
            self.sync_woke();
        }
    }

    /// Applies macOS Big Sur neighbor magnification targets across the 6 mini-dock icons.
    pub fn hover_dock(&mut self, hovered: Option<usize>) {
        self.hovered_dock = hovered;
        for (idx, item) in self.dock.iter_mut().enumerate() {
            let (target_scale, target_lift) = match hovered {
                Some(center) => match idx.abs_diff(center) {
                    0 => (1.36, 12.0),
                    1 => (1.16, 5.0),
                    2 => (1.06, 1.5),
                    _ => (1.0, 0.0),
                },
                None => (1.0, 0.0),
            };
            item.motion.set_target(target_scale, target_lift);
        }
        self.sync_woke();
    }

    /// Triggers an elastic launch bounce on a mini-dock icon and toggles its running dot.
    pub fn bounce_dock(&mut self, index: usize) -> Option<&'static str> {
        let item = self.dock.get_mut(index)?;
        item.running = !item.running;
        item.motion.impulse(1.6, 130.0);
        let name = item.name;
        self.sync_woke();
        Some(name)
    }

    /// Advances every spring using the frame timestamp provided by `iced::window::frames()`.
    pub fn tick(&mut self, now: Instant) -> MotionState {
        let dt = self.clock.begin_frame(now);
        self.step_with_dt(dt);
        let active = self.active_spring_count();
        self.clock.end_frame(active)
    }

    /// Advances every spring by a deterministic `dt` (useful for unit tests).
    pub fn step_with_dt(&mut self, dt: Duration) {
        self.theme.step(dt);
        self.sidebar_y.step(dt);
        self.lab_spring.step(dt);
        self.lab_color.step(dt);

        for toggle in &mut self.toggles {
            toggle.step(dt);
        }
        for card in &mut self.cards {
            card.step(dt);
        }
        for item in &mut self.dock {
            item.motion.step(dt);
        }
    }

    fn sync_woke(&mut self) {
        let active = self.active_spring_count();
        self.clock.notify_woke(active);
    }
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;

    use super::*;

    #[test]
    fn motion_rig_starts_idle_animates_theme_and_returns_to_idle() {
        let mut rig = MotionRig::new(true, false, false);
        assert!(!rig.has_active_springs());
        assert_eq!(rig.metrics().state, MotionState::Idle);

        rig.toggle_theme();
        rig.set_sidebar_index(3);
        rig.hover_dock(Some(2));
        rig.set_toggle(1, true);
        assert!(rig.has_active_springs());
        assert_eq!(rig.metrics().state, MotionState::Animating);

        let mut now = Instant::now();
        for _ in 0..900 {
            if !rig.has_active_springs() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            rig.tick(now);
        }

        assert!(!rig.has_active_springs());
        assert_eq!(rig.metrics().state, MotionState::Idle);
        assert_eq!(rig.theme.mode(), ThemeMode::Light);
        assert!(rig.theme.tokens().is_light());
        assert!((rig.sidebar_y.value() - 3.0 * SIDEBAR_ITEM_STRIDE).abs() <= f32::EPSILON);
    }
}
