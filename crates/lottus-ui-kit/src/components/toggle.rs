//! macOS Big Sur-styled glass toggles/switches adapting to Dark and Light themes.

use iced::widget::{Toggler, toggler};
use iced::{Background, Color, Theme};

use crate::tokens::{PurpleObsidianTokens, lerp_color, with_alpha};

/// Creates a styled glass toggle switch adapting to the active theme.
pub fn glass_toggle<'a, Message: 'a>(
    label: impl Into<String>,
    is_checked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Toggler<'a, Message> {
    let label_text: String = label.into();

    toggler(is_checked)
        .label(label_text)
        .on_toggle(on_toggle)
        .size(22)
        .spacing(12)
        .text_size(14)
        .style(glass_toggle_style)
}

/// Computes the [`toggler::Style`] matching macOS Big Sur switch proportions for `theme`.
pub fn glass_toggle_style(theme: &Theme, status: toggler::Status) -> toggler::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);
    let off_track = if tokens.is_light() {
        with_alpha(tokens.amethyst_primary, 0.16)
    } else {
        with_alpha(tokens.obsidian_deep, 0.78)
    };
    let knob_off = if tokens.is_light() {
        Color::WHITE
    } else {
        tokens.text_secondary
    };

    let (track, track_border, knob, text_color) = match status {
        toggler::Status::Active { is_toggled: true } => (
            tokens.amethyst_primary,
            with_alpha(tokens.orchid_accent, 0.65),
            Color::from_rgb8(0xFC, 0xFA, 0xFF),
            tokens.text_primary,
        ),
        toggler::Status::Hovered { is_toggled: true } => (
            lerp_color(tokens.amethyst_primary, tokens.orchid_accent, 0.35),
            tokens.orchid_accent,
            Color::WHITE,
            tokens.text_primary,
        ),
        toggler::Status::Active { is_toggled: false } => (
            off_track,
            with_alpha(tokens.orchid_accent, 0.30),
            knob_off,
            tokens.text_secondary,
        ),
        toggler::Status::Hovered { is_toggled: false } => (
            with_alpha(tokens.obsidian_surface, 0.92),
            with_alpha(tokens.orchid_accent, 0.52),
            Color::WHITE,
            tokens.text_primary,
        ),
        toggler::Status::Disabled { is_toggled } => (
            with_alpha(
                if is_toggled {
                    tokens.amethyst_primary
                } else {
                    tokens.obsidian_deep
                },
                0.30,
            ),
            with_alpha(tokens.orchid_accent, 0.14),
            with_alpha(tokens.text_muted, 0.60),
            with_alpha(tokens.text_muted, 0.65),
        ),
    };

    toggler::Style {
        background: Background::Color(track),
        background_border_width: 1.0,
        background_border_color: track_border,
        foreground: Background::Color(knob),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(text_color),
        border_radius: None,
        padding_ratio: 0.14,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::purple_obsidian_theme;

    #[test]
    fn toggle_switches_to_amethyst_track_when_enabled() {
        let theme = purple_obsidian_theme();
        let tokens = PurpleObsidianTokens::canonical();

        let on = glass_toggle_style(&theme, toggler::Status::Active { is_toggled: true });
        let off = glass_toggle_style(&theme, toggler::Status::Active { is_toggled: false });

        assert_eq!(on.background, Background::Color(tokens.amethyst_primary));
        assert_ne!(on.background, off.background);
    }
}
