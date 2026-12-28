//! Translucent glass text inputs adapting to **Purple Obsidian** and **Lotus Mist**.

use iced::widget::{TextInput, text_input};
use iced::{Background, Border, Padding, Theme};

use crate::tokens::{PurpleObsidianTokens, radius, with_alpha};

/// Creates a styled glass text input that follows the active theme.
pub fn glass_input<'a, Message: Clone + 'a>(
    placeholder: &str,
    value: &str,
) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .padding(Padding::from([10, 14]))
        .size(14)
        .style(glass_input_style)
}

/// Computes the [`text_input::Style`] for the active [`Theme`].
pub fn glass_input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);

    let (background, border_color, border_width, value_color) = match status {
        text_input::Status::Active => (
            tokens.glass_input,
            tokens.border_subtle,
            1.0,
            tokens.text_primary,
        ),
        text_input::Status::Hovered => (
            with_alpha(tokens.obsidian_surface, 0.88),
            tokens.border_strong,
            1.0,
            tokens.text_primary,
        ),
        text_input::Status::Focused { .. } => (
            with_alpha(tokens.obsidian_surface, 0.94),
            tokens.border_focus,
            1.5,
            tokens.text_primary,
        ),
        text_input::Status::Disabled => (
            with_alpha(tokens.obsidian_deep, 0.48),
            with_alpha(tokens.orchid_accent, 0.12),
            1.0,
            with_alpha(tokens.text_muted, 0.65),
        ),
    };

    text_input::Style {
        background: Background::Color(background),
        border: Border {
            color: border_color,
            width: border_width,
            radius: radius::MD.into(),
        },
        icon: tokens.orchid_accent,
        placeholder: tokens.text_muted,
        value: value_color,
        selection: with_alpha(tokens.amethyst_primary, 0.35),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{lotus_mist_theme, purple_obsidian_theme};

    #[test]
    fn focused_input_highlights_border_compared_to_active() {
        let dark = purple_obsidian_theme();
        let light = lotus_mist_theme();

        let active = glass_input_style(&dark, text_input::Status::Active);
        let focused = glass_input_style(&dark, text_input::Status::Focused { is_hovered: false });
        let light_active = glass_input_style(&light, text_input::Status::Active);

        assert!(focused.border.width > active.border.width);
        assert!(focused.border.color.a > active.border.color.a);
        assert_ne!(active.value, light_active.value);
    }
}
