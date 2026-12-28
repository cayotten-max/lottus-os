//! Dynamic design tokens for **Purple Obsidian (Dark)** and **Lotus Mist (Light)**.

use iced::{Color, Theme};
use lottus_core::{CoreThemePalette, RgbaColor, ThemeMode, palette as core_palette};

/// Converts an 8-bit [`RgbaColor`] from `lottus-core` into an [`iced::Color`].
pub fn color_from_core(color: RgbaColor) -> Color {
    Color::from_rgba8(color.r, color.g, color.b, f32::from(color.a) / 255.0)
}

/// Converts a `lottus-core` [`RgbaColor`] into an [`iced::Color`] with a custom opacity (`0.0..=1.0`).
pub fn color_from_core_alpha(color: RgbaColor, alpha: f32) -> Color {
    Color::from_rgba8(color.r, color.g, color.b, alpha.clamp(0.0, 1.0))
}

/// Returns `color` with an overridden alpha channel clamped to `0.0..=1.0`.
pub fn with_alpha(color: Color, alpha: f32) -> Color {
    Color {
        a: alpha.clamp(0.0, 1.0),
        ..color
    }
}

/// Linearly interpolates two [`iced::Color`] values in RGBA space.
pub fn lerp_color(from: Color, to: Color, t: f32) -> Color {
    let k = t.clamp(0.0, 1.0);
    Color {
        r: from.r + (to.r - from.r) * k,
        g: from.g + (to.g - from.g) * k,
        b: from.b + (to.b - from.b) * k,
        a: from.a + (to.a - from.a) * k,
    }
}

/// Complete glassmorphism color token set calibrated for Dark (**Purple Obsidian**),
/// Light (**Lotus Mist / Lilac Glass**), or any animated intermediate state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PurpleObsidianTokens {
    /// Continuous theme blend factor (`0.0 = Purple Obsidian Dark`, `1.0 = Lotus Mist Light`).
    pub light_factor: f32,

    /// Base canvas background (`#0F0B1A` dark / `#F4EFFC` light).
    pub obsidian_deep: Color,
    /// Base elevated surface (`#18122B` dark / `#FAF7FF` light).
    pub obsidian_surface: Color,
    /// Primary brand accent (`#9D4EDD` dark / `#7B2CBF` light).
    pub amethyst_primary: Color,
    /// Secondary highlight accent (`#C77DFF` dark / `#9D4EDD` light).
    pub orchid_accent: Color,

    /// Subtle translucent card surface.
    pub glass_subtle: Color,
    /// Elevated translucent card surface.
    pub glass_elevated: Color,
    /// Translucent Big Sur sidebar surface.
    pub glass_sidebar: Color,
    /// Translucent text input surface.
    pub glass_input: Color,

    /// Default delicate hairline border on glass layers.
    pub border_subtle: Color,
    /// Highlighted border for elevated/hovered surfaces.
    pub border_strong: Color,
    /// Luminous focus border.
    pub border_focus: Color,

    /// High-contrast primary typography color.
    pub text_primary: Color,
    /// Secondary descriptive typography color.
    pub text_secondary: Color,
    /// Muted caption and section-label typography color.
    pub text_muted: Color,
    /// Text rendered on solid primary amethyst controls.
    pub text_on_primary: Color,

    /// Semantic emerald success token.
    pub success: Color,
    /// Semantic amber warning token.
    pub warning: Color,
    /// Semantic coral danger token.
    pub danger: Color,
    /// Semantic neutral lavender-slate token.
    pub neutral: Color,

    /// Soft ambient shadow color for floating panels.
    pub shadow_ambient: Color,
    /// Subtle violet glow shadow for primary actions.
    pub shadow_amethyst: Color,
}

impl PurpleObsidianTokens {
    /// Constructs the canonical dark **Purple Obsidian** token set directly from `lottus-core`.
    pub fn canonical() -> Self {
        let core = CoreThemePalette::purple_obsidian();

        Self {
            light_factor: 0.0,
            obsidian_deep: color_from_core(core.canvas),
            obsidian_surface: color_from_core(core.surface),
            amethyst_primary: color_from_core(core.primary),
            orchid_accent: color_from_core(core.accent),

            glass_subtle: color_from_core_alpha(core_palette::OBSIDIAN_SURFACE, 0.58),
            glass_elevated: color_from_core_alpha(core_palette::OBSIDIAN_SURFACE, 0.78),
            glass_sidebar: color_from_core_alpha(core_palette::OBSIDIAN_SURFACE, 0.74),
            glass_input: color_from_core_alpha(core_palette::OBSIDIAN_DEEP, 0.72),

            border_subtle: color_from_core_alpha(core.border_tint, 0.18),
            border_strong: color_from_core_alpha(core.border_tint, 0.36),
            border_focus: color_from_core_alpha(core.border_tint, 0.85),

            text_primary: color_from_core(core.text_primary),
            text_secondary: color_from_core(core.text_secondary),
            text_muted: color_from_core(core.text_muted),
            text_on_primary: Color::from_rgb8(0xFF, 0xFF, 0xFF),

            success: Color::from_rgb8(0x34, 0xD3, 0x99),
            warning: Color::from_rgb8(0xFB, 0xBF, 0x24),
            danger: Color::from_rgb8(0xF8, 0x71, 0x71),
            neutral: Color::from_rgb8(0xB8, 0xA9, 0xD9),

            shadow_ambient: Color::from_rgba8(0x05, 0x03, 0x0C, 0.50),
            shadow_amethyst: color_from_core_alpha(core_palette::AMETHYST_PRIMARY, 0.32),
        }
    }

    /// Alias for [`Self::canonical`] representing the dark **Purple Obsidian** theme.
    pub fn dark() -> Self {
        Self::canonical()
    }

    /// Constructs the light **Lotus Mist / Lilac Glass** token set calibrated for bright legibility.
    pub fn lotus_mist() -> Self {
        let core = CoreThemePalette::lotus_mist();

        Self {
            light_factor: 1.0,
            obsidian_deep: color_from_core(core.canvas),
            obsidian_surface: color_from_core(core.surface),
            amethyst_primary: color_from_core(core.primary),
            orchid_accent: color_from_core(core.accent),

            glass_subtle: color_from_core_alpha(core_palette::LOTUS_MIST_SURFACE, 0.68),
            glass_elevated: color_from_core_alpha(core_palette::LOTUS_MIST_SURFACE, 0.84),
            glass_sidebar: color_from_core_alpha(core_palette::LOTUS_MIST_SURFACE, 0.80),
            glass_input: Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.84),

            border_subtle: color_from_core_alpha(core.border_tint, 0.16),
            border_strong: color_from_core_alpha(core.border_tint, 0.30),
            border_focus: color_from_core_alpha(core.primary, 0.85),

            text_primary: color_from_core(core.text_primary),
            text_secondary: color_from_core(core.text_secondary),
            text_muted: color_from_core(core.text_muted),
            text_on_primary: Color::from_rgb8(0xFF, 0xFF, 0xFF),

            success: Color::from_rgb8(0x05, 0x96, 0x69),
            warning: Color::from_rgb8(0xB4, 0x53, 0x09),
            danger: Color::from_rgb8(0xDC, 0x26, 0x26),
            neutral: Color::from_rgb8(0x5B, 0x4B, 0x7A),

            shadow_ambient: Color::from_rgba8(0x3B, 0x1E, 0x6D, 0.14),
            shadow_amethyst: color_from_core_alpha(core_palette::LOTUS_MIST_PRIMARY, 0.24),
        }
    }

    /// Alias for [`Self::lotus_mist`] representing the light **Lotus Mist / Lilac Glass** theme.
    pub fn light() -> Self {
        Self::lotus_mist()
    }

    /// Resolves the canonical token set for a given [`ThemeMode`].
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    /// Smoothly interpolates every visual token between `from` and `to` (`t` in `0.0..=1.0`).
    pub fn lerp(from: &Self, to: &Self, t: f32) -> Self {
        let k = t.clamp(0.0, 1.0);

        Self {
            light_factor: from.light_factor + (to.light_factor - from.light_factor) * k,
            obsidian_deep: lerp_color(from.obsidian_deep, to.obsidian_deep, k),
            obsidian_surface: lerp_color(from.obsidian_surface, to.obsidian_surface, k),
            amethyst_primary: lerp_color(from.amethyst_primary, to.amethyst_primary, k),
            orchid_accent: lerp_color(from.orchid_accent, to.orchid_accent, k),
            glass_subtle: lerp_color(from.glass_subtle, to.glass_subtle, k),
            glass_elevated: lerp_color(from.glass_elevated, to.glass_elevated, k),
            glass_sidebar: lerp_color(from.glass_sidebar, to.glass_sidebar, k),
            glass_input: lerp_color(from.glass_input, to.glass_input, k),
            border_subtle: lerp_color(from.border_subtle, to.border_subtle, k),
            border_strong: lerp_color(from.border_strong, to.border_strong, k),
            border_focus: lerp_color(from.border_focus, to.border_focus, k),
            text_primary: lerp_color(from.text_primary, to.text_primary, k),
            text_secondary: lerp_color(from.text_secondary, to.text_secondary, k),
            text_muted: lerp_color(from.text_muted, to.text_muted, k),
            text_on_primary: lerp_color(from.text_on_primary, to.text_on_primary, k),
            success: lerp_color(from.success, to.success, k),
            warning: lerp_color(from.warning, to.warning, k),
            danger: lerp_color(from.danger, to.danger, k),
            neutral: lerp_color(from.neutral, to.neutral, k),
            shadow_ambient: lerp_color(from.shadow_ambient, to.shadow_ambient, k),
            shadow_amethyst: lerp_color(from.shadow_amethyst, to.shadow_amethyst, k),
        }
    }

    /// Derives dynamic tokens from any active [`iced::Theme`], supporting live 165Hz
    /// crossfades between **Purple Obsidian** and **Lotus Mist**.
    pub fn from_theme(theme: &Theme) -> Self {
        let palette = theme.palette();
        let dark = Self::dark();
        let light = Self::light();

        let dark_luma = relative_luma(dark.obsidian_deep);
        let light_luma = relative_luma(light.obsidian_deep);
        let current_luma = relative_luma(palette.background);

        let span = (light_luma - dark_luma).max(1e-4);
        let factor = ((current_luma - dark_luma) / span).clamp(0.0, 1.0);

        let mut tokens = Self::lerp(&dark, &light, factor);
        tokens.obsidian_deep = palette.background;
        tokens.amethyst_primary = palette.primary;
        tokens.text_primary = palette.text;
        tokens.success = palette.success;
        tokens.warning = palette.warning;
        tokens.danger = palette.danger;
        tokens
    }

    /// Returns `true` when the active token blend is closer to **Lotus Mist** (Light).
    pub fn is_light(&self) -> bool {
        self.light_factor >= 0.5
    }
}

impl Default for PurpleObsidianTokens {
    fn default() -> Self {
        Self::canonical()
    }
}

fn relative_luma(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// Corner radii calibrated to macOS Big Sur geometry.
pub mod radius {
    /// Compact controls, sidebar items, and inline badges (`10.0 px`).
    pub const SM: f32 = 10.0;
    /// Buttons and text inputs (`12.0 px`).
    pub const MD: f32 = 12.0;
    /// Glass cards and floating surfaces (`18.0 px`).
    pub const LG: f32 = 18.0;
    /// Fully rounded pills and indicators (`999.0 px`).
    pub const PILL: f32 = 999.0;
}

/// Consistent spacing scale in logical pixels.
pub mod spacing {
    /// Tight inline gap (`6.0 px`).
    pub const XS: f32 = 6.0;
    /// Compact element gap (`10.0 px`).
    pub const SM: f32 = 10.0;
    /// Default component spacing (`16.0 px`).
    pub const MD: f32 = 16.0;
    /// Section spacing (`24.0 px`).
    pub const LG: f32 = 24.0;
    /// Generous page gutter (`32.0 px`).
    pub const XL: f32 = 32.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{lotus_mist_theme, purple_obsidian_theme};

    fn approx_eq(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn canonical_tokens_match_lottus_core_purple_obsidian_palette() {
        let tokens = PurpleObsidianTokens::canonical();

        assert!(approx_eq(tokens.obsidian_deep.r, f32::from(0x0Fu8) / 255.0));
        assert!(approx_eq(tokens.obsidian_deep.g, f32::from(0x0Bu8) / 255.0));
        assert!(approx_eq(tokens.obsidian_deep.b, f32::from(0x1Au8) / 255.0));

        assert!(approx_eq(
            tokens.obsidian_surface.r,
            f32::from(0x18u8) / 255.0
        ));
        assert!(approx_eq(
            tokens.obsidian_surface.g,
            f32::from(0x12u8) / 255.0
        ));
        assert!(approx_eq(
            tokens.obsidian_surface.b,
            f32::from(0x2Bu8) / 255.0
        ));

        assert!(approx_eq(
            tokens.amethyst_primary.r,
            f32::from(0x9Du8) / 255.0
        ));
        assert!(approx_eq(
            tokens.amethyst_primary.g,
            f32::from(0x4Eu8) / 255.0
        ));
        assert!(approx_eq(
            tokens.amethyst_primary.b,
            f32::from(0xDDu8) / 255.0
        ));

        assert!(approx_eq(tokens.orchid_accent.r, f32::from(0xC7u8) / 255.0));
        assert!(approx_eq(tokens.orchid_accent.g, f32::from(0x7Du8) / 255.0));
        assert!(approx_eq(tokens.orchid_accent.b, f32::from(0xFFu8) / 255.0));
    }

    #[test]
    fn light_tokens_provide_high_contrast_lilac_glass_surfaces() {
        let dark = PurpleObsidianTokens::dark();
        let light = PurpleObsidianTokens::lotus_mist();

        assert!(!dark.is_light());
        assert!(light.is_light());
        assert!(relative_luma(light.obsidian_deep) > 0.90);
        assert!(relative_luma(light.text_primary) < 0.15);
        assert!(light.glass_elevated.a > 0.70 && light.glass_elevated.a < 1.0);
    }

    #[test]
    fn from_theme_reconstructs_dark_and_light_modes() {
        let dark_tokens = PurpleObsidianTokens::from_theme(&purple_obsidian_theme());
        let light_tokens = PurpleObsidianTokens::from_theme(&lotus_mist_theme());

        assert!(dark_tokens.light_factor < 0.05);
        assert!(light_tokens.light_factor > 0.95);
        assert!(!dark_tokens.is_light());
        assert!(light_tokens.is_light());
    }

    #[test]
    fn glass_layers_are_translucent_and_clamped() {
        let tokens = PurpleObsidianTokens::canonical();
        assert!(tokens.glass_subtle.a > 0.0 && tokens.glass_subtle.a < 1.0);
        assert!(tokens.glass_elevated.a > tokens.glass_subtle.a);
        assert!(approx_eq(with_alpha(tokens.obsidian_deep, 2.0).a, 1.0));
        assert!(approx_eq(with_alpha(tokens.obsidian_deep, -1.0).a, 0.0));
    }
}
