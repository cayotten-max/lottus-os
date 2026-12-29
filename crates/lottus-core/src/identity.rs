//! Visual identity, frame budget constants, and metadata for `LottusOS`.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Official operating system name.
pub const OS_NAME: &str = "LottusOS";

/// Official semantic release version (`1.0.0`).
pub const OS_VERSION: &str = "1.0.0";

/// Official release codename.
pub const OS_CODENAME: &str = "Obsidian Lotus";

/// Official full 1.0 release banner (`LottusOS 1.0 Obsidian`).
pub const OS_RELEASE_TITLE: &str = "LottusOS 1.0 Obsidian";

/// Target refresh rate in Hertz for all native animations and UI rendering.
pub const TARGET_REFRESH_RATE_HZ: u32 = 165;

/// Frame budget for 165Hz rendering (~6.06 ms per frame).
pub const FRAME_BUDGET_165HZ: Duration = Duration::from_nanos(6_060_606);

/// Frame timing budget derived from a display refresh rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameBudget {
    refresh_rate_hz: u32,
    budget: Duration,
}

impl FrameBudget {
    /// Creates a [`FrameBudget`] from a non-zero refresh rate in Hertz.
    pub const fn from_refresh_rate_hz(refresh_rate_hz: u32) -> Option<Self> {
        if refresh_rate_hz == 0 {
            return None;
        }

        let nanos = 1_000_000_000u64 / (refresh_rate_hz as u64);
        Some(Self {
            refresh_rate_hz,
            budget: Duration::from_nanos(nanos),
        })
    }

    /// Returns the official 165Hz frame budget (~6.06 ms).
    pub const fn target_165hz() -> Self {
        Self {
            refresh_rate_hz: TARGET_REFRESH_RATE_HZ,
            budget: FRAME_BUDGET_165HZ,
        }
    }

    /// Returns the configured refresh rate in Hertz.
    pub const fn refresh_rate_hz(&self) -> u32 {
        self.refresh_rate_hz
    }

    /// Returns the maximum duration allowed per frame.
    pub const fn budget(&self) -> Duration {
        self.budget
    }

    /// Checks whether a measured frame duration stays within the target budget.
    pub fn is_within_budget(&self, elapsed: Duration) -> bool {
        elapsed <= self.budget
    }

    /// Returns the remaining time inside the frame budget, saturating at zero.
    pub fn remaining(&self, elapsed: Duration) -> Duration {
        self.budget.saturating_sub(elapsed)
    }
}

/// 8-bit RGBA color representation shared across `LottusOS` crates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbaColor {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
    /// Alpha channel (`0..=255`).
    pub a: u8,
}

impl RgbaColor {
    /// Constructs an opaque color from RGB channels.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Constructs a color with explicit RGBA channels.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Official **Purple Obsidian** color tokens defined by the `LottusOS` specification.
pub mod palette {
    use super::RgbaColor;

    /// Deep background canvas (`#0F0B1A`).
    pub const OBSIDIAN_DEEP_HEX: &str = "#0F0B1A";
    /// Elevated frosted surface base (`#18122B`).
    pub const OBSIDIAN_SURFACE_HEX: &str = "#18122B";
    /// Primary brand accent (`#9D4EDD`).
    pub const AMETHYST_PRIMARY_HEX: &str = "#9D4EDD";
    /// Secondary highlight accent (`#C77DFF`).
    pub const ORCHID_ACCENT_HEX: &str = "#C77DFF";

    /// Deep background canvas as [`RgbaColor`].
    pub const OBSIDIAN_DEEP: RgbaColor = RgbaColor::from_rgb(0x0F, 0x0B, 0x1A);
    /// Elevated frosted surface base as [`RgbaColor`].
    pub const OBSIDIAN_SURFACE: RgbaColor = RgbaColor::from_rgb(0x18, 0x12, 0x2B);
    /// Primary brand accent as [`RgbaColor`].
    pub const AMETHYST_PRIMARY: RgbaColor = RgbaColor::from_rgb(0x9D, 0x4E, 0xDD);
    /// Secondary highlight accent as [`RgbaColor`].
    pub const ORCHID_ACCENT: RgbaColor = RgbaColor::from_rgb(0xC7, 0x7D, 0xFF);

    /// Light theme soft lavender canvas (`#F4EFFC`).
    pub const LOTUS_MIST_CANVAS_HEX: &str = "#F4EFFC";
    /// Light theme frosted lilac surface (`#FAF7FF`).
    pub const LOTUS_MIST_SURFACE_HEX: &str = "#FAF7FF";
    /// Light theme high-contrast amethyst primary (`#7B2CBF`).
    pub const LOTUS_MIST_PRIMARY_HEX: &str = "#7B2CBF";
    /// Light theme vibrant purple accent (`#9D4EDD`).
    pub const LOTUS_MIST_ACCENT_HEX: &str = "#9D4EDD";

    /// Light theme soft lavender canvas as [`RgbaColor`].
    pub const LOTUS_MIST_CANVAS: RgbaColor = RgbaColor::from_rgb(0xF4, 0xEF, 0xFC);
    /// Light theme frosted lilac surface as [`RgbaColor`].
    pub const LOTUS_MIST_SURFACE: RgbaColor = RgbaColor::from_rgb(0xFA, 0xF7, 0xFF);
    /// Light theme high-contrast amethyst primary as [`RgbaColor`].
    pub const LOTUS_MIST_PRIMARY: RgbaColor = RgbaColor::from_rgb(0x7B, 0x2C, 0xBF);
    /// Light theme vibrant purple accent as [`RgbaColor`].
    pub const LOTUS_MIST_ACCENT: RgbaColor = RgbaColor::from_rgb(0x9D, 0x4E, 0xDD);
}

/// Official appearance mode supported by `LottusOS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    /// **Purple Obsidian** dark glass theme (default).
    #[default]
    Dark,
    /// **Lotus Mist / Lilac Glass** light translucent theme.
    Light,
}

impl ThemeMode {
    /// Returns `true` when using the dark **Purple Obsidian** theme.
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    /// Returns `true` when using the light **Lotus Mist** theme.
    pub const fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }

    /// Returns the opposite appearance mode.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    /// Returns the canonical human-readable theme title.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Dark => "Purple Obsidian",
            Self::Light => "Lotus Mist",
        }
    }
}

/// Framework-agnostic core color palette for a [`ThemeMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreThemePalette {
    /// Associated appearance mode.
    pub mode: ThemeMode,
    /// Primary background canvas color.
    pub canvas: RgbaColor,
    /// Elevated frosted surface base color.
    pub surface: RgbaColor,
    /// Brand primary interactive accent.
    pub primary: RgbaColor,
    /// Secondary highlight and focus accent.
    pub accent: RgbaColor,
    /// Primary high-contrast text color.
    pub text_primary: RgbaColor,
    /// Secondary descriptive text color.
    pub text_secondary: RgbaColor,
    /// Muted caption and section header text color.
    pub text_muted: RgbaColor,
    /// Tint used for hairline glass borders.
    pub border_tint: RgbaColor,
}

impl CoreThemePalette {
    /// Canonical dark **Purple Obsidian** palette.
    pub const fn purple_obsidian() -> Self {
        Self {
            mode: ThemeMode::Dark,
            canvas: palette::OBSIDIAN_DEEP,
            surface: palette::OBSIDIAN_SURFACE,
            primary: palette::AMETHYST_PRIMARY,
            accent: palette::ORCHID_ACCENT,
            text_primary: RgbaColor::from_rgb(0xF6, 0xF2, 0xFF),
            text_secondary: RgbaColor::from_rgb(0xC6, 0xB9, 0xE3),
            text_muted: RgbaColor::from_rgb(0x92, 0x82, 0xB8),
            border_tint: palette::ORCHID_ACCENT,
        }
    }

    /// Canonical light **Lotus Mist / Lilac Glass** palette.
    pub const fn lotus_mist() -> Self {
        Self {
            mode: ThemeMode::Light,
            canvas: palette::LOTUS_MIST_CANVAS,
            surface: palette::LOTUS_MIST_SURFACE,
            primary: palette::LOTUS_MIST_PRIMARY,
            accent: palette::LOTUS_MIST_ACCENT,
            text_primary: RgbaColor::from_rgb(0x1A, 0x11, 0x2B),
            text_secondary: RgbaColor::from_rgb(0x49, 0x38, 0x6B),
            text_muted: RgbaColor::from_rgb(0x6E, 0x5E, 0x91),
            border_tint: palette::LOTUS_MIST_PRIMARY,
        }
    }

    /// Resolves the canonical [`CoreThemePalette`] for a given [`ThemeMode`].
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::purple_obsidian(),
            ThemeMode::Light => Self::lotus_mist(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_budget_165hz_matches_6_06_ms_target() {
        let budget = FrameBudget::target_165hz();
        assert_eq!(budget.refresh_rate_hz(), 165);
        assert_eq!(budget.budget(), Duration::from_nanos(6_060_606));
        assert!(budget.is_within_budget(Duration::from_millis(6)));
        assert!(!budget.is_within_budget(Duration::from_millis(7)));
        assert_eq!(
            budget.remaining(Duration::from_millis(5)),
            Duration::from_nanos(1_060_606)
        );
        assert_eq!(budget.remaining(Duration::from_millis(8)), Duration::ZERO);
    }

    #[test]
    fn frame_budget_rejects_zero_hz() {
        assert_eq!(FrameBudget::from_refresh_rate_hz(0), None);
        let sixty = FrameBudget::from_refresh_rate_hz(60).expect("60Hz must be valid");
        assert_eq!(sixty.budget(), Duration::from_nanos(16_666_666));
    }

    #[test]
    fn purple_obsidian_tokens_match_roadmap() {
        assert_eq!(palette::OBSIDIAN_DEEP_HEX, "#0F0B1A");
        assert_eq!(palette::OBSIDIAN_SURFACE_HEX, "#18122B");
        assert_eq!(palette::AMETHYST_PRIMARY_HEX, "#9D4EDD");
        assert_eq!(palette::ORCHID_ACCENT_HEX, "#C77DFF");
        assert_eq!(palette::AMETHYST_PRIMARY, RgbaColor::from_rgb(157, 78, 221));
    }

    #[test]
    fn theme_modes_and_palettes_support_dark_and_light() {
        assert_eq!(ThemeMode::default(), ThemeMode::Dark);
        assert!(ThemeMode::Dark.is_dark());
        assert!(ThemeMode::Light.is_light());
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);

        let dark = CoreThemePalette::for_mode(ThemeMode::Dark);
        let light = CoreThemePalette::for_mode(ThemeMode::Light);
        assert_eq!(dark.canvas, palette::OBSIDIAN_DEEP);
        assert_eq!(light.canvas, palette::LOTUS_MIST_CANVAS);
        assert_ne!(dark.text_primary, light.text_primary);
        assert_ne!(dark.primary, light.primary);
    }
}
