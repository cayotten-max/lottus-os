//! Dynamic **Purple Obsidian (Dark)** and **Lotus Mist (Light)** `iced::Theme` definitions
//! with 165Hz `lottus-motion` (`SpringColor`) smooth transitions.

use std::time::Duration;

use iced::gradient::Linear;
use iced::theme::Palette;
use iced::widget::{container, rule, scrollable};
use iced::{Background, Border, Color, Degrees, Gradient, Shadow, Theme};
use lottus_core::{CoreThemePalette, ThemeMode};
use lottus_motion::{Spring, SpringColor, SpringConfig};

use crate::tokens::{PurpleObsidianTokens, color_from_core, lerp_color, radius, with_alpha};

/// Official dark theme display name used inside `iced::Theme::custom`.
pub const PURPLE_OBSIDIAN_THEME_NAME: &str = "LottusOS Purple Obsidian";

/// Official light theme display name used inside `iced::Theme::custom`.
pub const LOTUS_MIST_THEME_NAME: &str = "LottusOS Lotus Mist";

/// Builds the official dark **Purple Obsidian** [`iced::Theme`].
pub fn purple_obsidian_theme() -> Theme {
    theme_from_tokens(&PurpleObsidianTokens::dark())
}

/// Builds the official light **Lotus Mist / Lilac Glass** [`iced::Theme`].
pub fn lotus_mist_theme() -> Theme {
    theme_from_tokens(&PurpleObsidianTokens::light())
}

/// Builds an [`iced::Theme`] for the requested [`ThemeMode`].
pub fn theme_for_mode(mode: ThemeMode) -> Theme {
    match mode {
        ThemeMode::Dark => purple_obsidian_theme(),
        ThemeMode::Light => lotus_mist_theme(),
    }
}

/// Builds an [`iced::Theme`] directly from an interpolated or static [`PurpleObsidianTokens`].
pub fn theme_from_tokens(tokens: &PurpleObsidianTokens) -> Theme {
    let name = if tokens.is_light() {
        LOTUS_MIST_THEME_NAME
    } else {
        PURPLE_OBSIDIAN_THEME_NAME
    };

    Theme::custom(
        name,
        Palette {
            background: tokens.obsidian_deep,
            text: tokens.text_primary,
            primary: tokens.amethyst_primary,
            success: tokens.success,
            warning: tokens.warning,
            danger: tokens.danger,
        },
    )
}

/// Spring-driven theme controller animating smoothly at 165Hz between **Purple Obsidian (Dark)**
/// and **Lotus Mist (Light)** using [`SpringColor`] and [`Spring`] from `lottus-motion`.
#[derive(Debug, Clone)]
pub struct AnimatedTheme {
    target_mode: ThemeMode,
    light_factor: Spring,
    canvas: SpringColor,
    surface: SpringColor,
    primary: SpringColor,
    accent: SpringColor,
    text_primary: SpringColor,
    text_secondary: SpringColor,
    text_muted: SpringColor,
}

impl AnimatedTheme {
    /// Initializes an [`AnimatedTheme`] resting immediately at `mode` (`0` active springs).
    pub fn new(mode: ThemeMode) -> Self {
        let config = SpringConfig::gentle();
        let palette = CoreThemePalette::for_mode(mode);
        let initial_factor = if mode.is_light() { 1.0 } else { 0.0 };

        Self {
            target_mode: mode,
            light_factor: Spring::new(initial_factor, config),
            canvas: SpringColor::from_core(palette.canvas, config),
            surface: SpringColor::from_core(palette.surface, config),
            primary: SpringColor::from_core(palette.primary, config),
            accent: SpringColor::from_core(palette.accent, config),
            text_primary: SpringColor::from_core(palette.text_primary, config),
            text_secondary: SpringColor::from_core(palette.text_secondary, config),
            text_muted: SpringColor::from_core(palette.text_muted, config),
        }
    }

    /// Returns the target [`ThemeMode`].
    pub const fn mode(&self) -> ThemeMode {
        self.target_mode
    }

    /// Smoothly redirects all theme color springs toward `mode`, preserving in-flight velocity.
    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.target_mode = mode;
        let palette = CoreThemePalette::for_mode(mode);
        self.light_factor
            .set_target(if mode.is_light() { 1.0 } else { 0.0 });
        self.canvas.set_target_core(palette.canvas);
        self.surface.set_target_core(palette.surface);
        self.primary.set_target_core(palette.primary);
        self.accent.set_target_core(palette.accent);
        self.text_primary.set_target_core(palette.text_primary);
        self.text_secondary.set_target_core(palette.text_secondary);
        self.text_muted.set_target_core(palette.text_muted);
    }

    /// Toggles between **Purple Obsidian** and **Lotus Mist** and returns the new target mode.
    pub fn toggle(&mut self) -> ThemeMode {
        let next = self.target_mode.toggle();
        self.set_mode(next);
        next
    }

    /// Advances all underlying `SpringColor` channels by `dt`.
    /// Returns `true` while the transition is still active.
    pub fn step(&mut self, dt: Duration) -> bool {
        let a0 = self.light_factor.step(dt);
        let a1 = self.canvas.step(dt);
        let a2 = self.surface.step(dt);
        let a3 = self.primary.step(dt);
        let a4 = self.accent.step(dt);
        let a5 = self.text_primary.step(dt);
        let a6 = self.text_secondary.step(dt);
        let a7 = self.text_muted.step(dt);
        a0 || a1 || a2 || a3 || a4 || a5 || a6 || a7
    }

    /// Returns `true` if any theme transition spring is actively animating.
    pub const fn is_active(&self) -> bool {
        self.light_factor.is_active()
            || self.canvas.is_active()
            || self.surface.is_active()
            || self.primary.is_active()
            || self.accent.is_active()
            || self.text_primary.is_active()
            || self.text_secondary.is_active()
            || self.text_muted.is_active()
    }

    /// Returns the number of active scalar spring channels animating the theme transition.
    pub const fn active_spring_count(&self) -> usize {
        (self.light_factor.is_active() as usize)
            + self.canvas.active_count()
            + self.surface.active_count()
            + self.primary.active_count()
            + self.accent.active_count()
            + self.text_primary.active_count()
            + self.text_secondary.active_count()
            + self.text_muted.active_count()
    }

    /// Returns the clamped smooth light-mode blend factor (`0.0 = Dark`, `1.0 = Light`).
    pub const fn light_factor(&self) -> f32 {
        self.light_factor.value().clamp(0.0, 1.0)
    }

    /// Builds the live [`PurpleObsidianTokens`] directly from the animated `SpringColor` state.
    pub fn tokens(&self) -> PurpleObsidianTokens {
        let factor = self.light_factor();
        let mut tokens = PurpleObsidianTokens::lerp(
            &PurpleObsidianTokens::dark(),
            &PurpleObsidianTokens::light(),
            factor,
        );

        let canvas = color_from_core(self.canvas.value_core());
        let surface = color_from_core(self.surface.value_core());
        let primary = color_from_core(self.primary.value_core());
        let accent = color_from_core(self.accent.value_core());

        tokens.light_factor = factor;
        tokens.obsidian_deep = canvas;
        tokens.obsidian_surface = surface;
        tokens.amethyst_primary = primary;
        tokens.orchid_accent = accent;
        tokens.text_primary = color_from_core(self.text_primary.value_core());
        tokens.text_secondary = color_from_core(self.text_secondary.value_core());
        tokens.text_muted = color_from_core(self.text_muted.value_core());
        tokens.glass_subtle = with_alpha(surface, 0.58 + 0.10 * factor);
        tokens.glass_elevated = with_alpha(surface, 0.78 + 0.06 * factor);
        tokens.glass_sidebar = with_alpha(surface, 0.74 + 0.06 * factor);
        tokens
    }

    /// Builds an [`iced::Theme`] representing the exact current frame of the transition.
    pub fn iced_theme(&self) -> Theme {
        theme_from_tokens(&self.tokens())
    }
}

impl Default for AnimatedTheme {
    fn default() -> Self {
        Self::new(ThemeMode::Dark)
    }
}

/// Atmospheric diagonal backdrop adapting smoothly between **Purple Obsidian** and **Lotus Mist**.
pub fn window_backdrop_style(theme: &Theme) -> container::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);
    let factor = tokens.light_factor;

    let corner_a = lerp_color(
        Color::from_rgb8(0x0B, 0x07, 0x14),
        Color::from_rgb8(0xFC, 0xF9, 0xFF),
        factor,
    );
    let corner_b = lerp_color(
        Color::from_rgb8(0x28, 0x16, 0x4B),
        Color::from_rgb8(0xDC, 0xC4, 0xFF),
        factor,
    );

    let gradient = Linear::new(Degrees(135.0))
        .add_stop(0.0, corner_a)
        .add_stop(0.45, tokens.obsidian_deep)
        .add_stop(0.82, tokens.obsidian_surface)
        .add_stop(1.0, corner_b);

    container::Style {
        text_color: Some(tokens.text_primary),
        background: Some(Background::Gradient(Gradient::Linear(gradient))),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Delicate translucent hairline divider adapting to the active theme.
pub fn divider_style(theme: &Theme) -> rule::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);

    rule::Style {
        color: tokens.border_subtle,
        radius: 1.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

/// Subtle translucent scrollbar styling matching macOS Big Sur proportions.
pub fn glass_scrollable_style(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);
    let base = scrollable::default(theme, status);

    let scroller_color = match status {
        scrollable::Status::Active { .. } => with_alpha(tokens.orchid_accent, 0.26),
        scrollable::Status::Hovered { .. } => with_alpha(tokens.orchid_accent, 0.48),
        scrollable::Status::Dragged { .. } => with_alpha(tokens.amethyst_primary, 0.78),
    };

    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(scroller_color),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        ..base
    }
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;

    use super::*;

    #[test]
    fn custom_theme_carries_purple_obsidian_palette() {
        let theme = purple_obsidian_theme();
        let tokens = PurpleObsidianTokens::canonical();
        let palette = theme.palette();

        assert_eq!(theme.to_string(), PURPLE_OBSIDIAN_THEME_NAME);
        assert_eq!(palette.background, tokens.obsidian_deep);
        assert_eq!(palette.primary, tokens.amethyst_primary);
        assert_eq!(palette.text, tokens.text_primary);
    }

    #[test]
    fn lotus_mist_theme_carries_light_palette() {
        let theme = lotus_mist_theme();
        let tokens = PurpleObsidianTokens::lotus_mist();
        let palette = theme.palette();

        assert_eq!(theme.to_string(), LOTUS_MIST_THEME_NAME);
        assert_eq!(palette.background, tokens.obsidian_deep);
        assert_eq!(palette.primary, tokens.amethyst_primary);
        assert_eq!(palette.text, tokens.text_primary);
    }

    #[test]
    fn animated_theme_transitions_smoothly_at_165hz_and_settles_idle() {
        let mut animated = AnimatedTheme::new(ThemeMode::Dark);
        assert!(!animated.is_active());
        assert_eq!(animated.active_spring_count(), 0);

        animated.toggle();
        assert_eq!(animated.mode(), ThemeMode::Light);
        assert!(animated.is_active());
        assert!(animated.active_spring_count() > 0);

        // Mid-flight check: smoothly interpolating without instantaneous jump
        for _ in 0..15 {
            animated.step(FRAME_BUDGET_165HZ);
        }
        let mid_factor = animated.light_factor();
        assert!(mid_factor > 0.05 && mid_factor < 0.95);

        for _ in 0..800 {
            if !animated.is_active() {
                break;
            }
            animated.step(FRAME_BUDGET_165HZ);
        }

        assert!(!animated.is_active());
        assert_eq!(animated.active_spring_count(), 0);
        assert!((animated.light_factor() - 1.0).abs() <= f32::EPSILON);
        assert!(animated.tokens().is_light());
    }
}
