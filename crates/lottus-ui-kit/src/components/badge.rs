//! Pill-shaped translucent status badges adapting to **Purple Obsidian** and **Lotus Mist**.

use iced::widget::{container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Padding, Shadow, Theme};

use crate::tokens::{PurpleObsidianTokens, radius, spacing, with_alpha};

/// Semantic visual tone for a [`status_badge`] or [`status_badge_themed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    /// Brand amethyst/orchid highlight.
    Accent,
    /// Healthy or active capability (e.g., 165Hz, HDR active).
    Success,
    /// Advisory or simulated state (e.g., Windows dev mock).
    Warning,
    /// Error, locked database, or critical alert.
    Danger,
    /// Subtle informational metadata.
    Neutral,
}

/// Resolved foreground, background, and border colors for a badge tone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BadgePalette {
    /// Accent dot and text color.
    pub foreground: Color,
    /// Translucent pill fill color.
    pub background: Color,
    /// Luminous hairline border color.
    pub border: Color,
}

/// Resolves the [`BadgePalette`] for a given [`BadgeTone`] in dark **Purple Obsidian**.
pub fn badge_palette(tone: BadgeTone) -> BadgePalette {
    badge_palette_for_tokens(tone, &PurpleObsidianTokens::canonical())
}

/// Resolves the [`BadgePalette`] calibrated for a dynamic [`PurpleObsidianTokens`] instance.
pub fn badge_palette_for_tokens(tone: BadgeTone, tokens: &PurpleObsidianTokens) -> BadgePalette {
    let accent = match tone {
        BadgeTone::Accent => {
            if tokens.is_light() {
                tokens.amethyst_primary
            } else {
                tokens.orchid_accent
            }
        }
        BadgeTone::Success => tokens.success,
        BadgeTone::Warning => tokens.warning,
        BadgeTone::Danger => tokens.danger,
        BadgeTone::Neutral => tokens.neutral,
    };

    let bg_alpha = if tokens.is_light() { 0.12 } else { 0.15 };
    let border_alpha = if tokens.is_light() { 0.34 } else { 0.40 };

    BadgePalette {
        foreground: accent,
        background: with_alpha(accent, bg_alpha),
        border: with_alpha(accent, border_alpha),
    }
}

/// Renders a translucent glass status badge using canonical **Purple Obsidian** tokens.
pub fn status_badge<'a, Message: 'a>(
    label: impl Into<String>,
    tone: BadgeTone,
) -> Element<'a, Message> {
    status_badge_themed(label, tone, &PurpleObsidianTokens::canonical())
}

/// Renders a translucent glass status badge adapted to dynamic Dark/Light `tokens`.
pub fn status_badge_themed<'a, Message: 'a>(
    label: impl Into<String>,
    tone: BadgeTone,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let colors = badge_palette_for_tokens(tone, tokens);
    let label_text: String = label.into();

    let dot = container(text(""))
        .width(7)
        .height(7)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(colors.foreground)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let content = row![dot, text(label_text).size(12).color(colors.foreground)]
        .spacing(spacing::XS)
        .align_y(Alignment::Center);

    container(content)
        .padding(Padding::from([4, 10]))
        .style(move |_theme: &Theme| container::Style {
            text_color: Some(colors.foreground),
            background: Some(Background::Color(colors.background)),
            border: Border {
                color: colors.border,
                width: 1.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_tones_use_distinct_translucent_palettes() {
        let accent = badge_palette(BadgeTone::Accent);
        let success = badge_palette(BadgeTone::Success);
        let danger = badge_palette(BadgeTone::Danger);

        assert_ne!(accent.foreground, success.foreground);
        assert_ne!(success.foreground, danger.foreground);
        assert!(accent.background.a > 0.0 && accent.background.a < 0.5);
        assert!(accent.border.a > accent.background.a);

        let light_accent =
            badge_palette_for_tokens(BadgeTone::Accent, &PurpleObsidianTokens::lotus_mist());
        assert_ne!(light_accent.foreground, accent.foreground);
    }
}
