//! Big Sur-inspired buttons (`Primary`, `Secondary`, `Ghost`) adapting to Dark and Light themes.

use iced::gradient::Linear;
use iced::widget::{Button, button, text};
use iced::{Background, Border, Color, Degrees, Gradient, Padding, Shadow, Theme, Vector};

use crate::tokens::{PurpleObsidianTokens, lerp_color, radius, with_alpha};

/// Visual hierarchy variants for [`lottus_button`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Solid amethyst accent button for primary actions.
    Primary,
    /// Translucent glass button with orchid hairline border.
    Secondary,
    /// Minimal transparent button that reveals glass tint on hover.
    Ghost,
}

/// Creates a styled `LottusOS` button with crisp label typography and comfortable hit area.
pub fn lottus_button<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    variant: ButtonVariant,
) -> Button<'a, Message> {
    let label_text: String = label.into();

    button(text(label_text).size(14))
        .padding(Padding::from([10, 18]))
        .style(move |theme, status| button_style(theme, status, variant))
}

/// Computes the [`button::Style`] for a given [`ButtonVariant`] and active [`Theme`].
pub fn button_style(
    theme: &Theme,
    status: button::Status,
    variant: ButtonVariant,
) -> button::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);

    match variant {
        ButtonVariant::Primary => primary_style(status, &tokens),
        ButtonVariant::Secondary => secondary_style(status, &tokens),
        ButtonVariant::Ghost => ghost_style(status, &tokens),
    }
}

fn primary_style(status: button::Status, tokens: &PurpleObsidianTokens) -> button::Style {
    let top_active = lerp_color(tokens.amethyst_primary, Color::WHITE, 0.14);
    let bottom_active = tokens.amethyst_primary;
    let top_hover = lerp_color(tokens.orchid_accent, Color::WHITE, 0.08);
    let bottom_hover = lerp_color(tokens.amethyst_primary, tokens.orchid_accent, 0.35);
    let pressed_fill = lerp_color(tokens.amethyst_primary, Color::BLACK, 0.18);

    let (background, border_color, text_color, shadow) = match status {
        button::Status::Active => (
            Some(Background::Gradient(Gradient::Linear(
                Linear::new(Degrees(180.0))
                    .add_stop(0.0, top_active)
                    .add_stop(1.0, bottom_active),
            ))),
            with_alpha(tokens.orchid_accent, 0.55),
            tokens.text_on_primary,
            Shadow {
                color: tokens.shadow_amethyst,
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
        ),
        button::Status::Hovered => (
            Some(Background::Gradient(Gradient::Linear(
                Linear::new(Degrees(180.0))
                    .add_stop(0.0, top_hover)
                    .add_stop(1.0, bottom_hover),
            ))),
            with_alpha(tokens.orchid_accent, 0.85),
            tokens.text_on_primary,
            Shadow {
                color: with_alpha(tokens.amethyst_primary, 0.38),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
        ),
        button::Status::Pressed => (
            Some(Background::Color(pressed_fill)),
            with_alpha(tokens.orchid_accent, 0.45),
            tokens.text_on_primary,
            Shadow::default(),
        ),
        button::Status::Disabled => (
            Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.28))),
            with_alpha(tokens.orchid_accent, 0.16),
            with_alpha(tokens.text_on_primary, 0.55),
            Shadow::default(),
        ),
    };

    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius::MD.into(),
        },
        shadow,
        snap: true,
    }
}

fn secondary_style(status: button::Status, tokens: &PurpleObsidianTokens) -> button::Style {
    let (bg_color, border_color, text_color, shadow) = match status {
        button::Status::Active => (
            tokens.glass_elevated,
            tokens.border_strong,
            tokens.text_primary,
            Shadow {
                color: with_alpha(tokens.shadow_ambient, 0.25),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
        ),
        button::Status::Hovered => (
            with_alpha(
                tokens.amethyst_primary,
                if tokens.is_light() { 0.14 } else { 0.22 },
            ),
            with_alpha(tokens.orchid_accent, 0.58),
            tokens.text_primary,
            Shadow {
                color: with_alpha(tokens.amethyst_primary, 0.20),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
        ),
        button::Status::Pressed => (
            with_alpha(
                tokens.amethyst_primary,
                if tokens.is_light() { 0.22 } else { 0.32 },
            ),
            with_alpha(tokens.orchid_accent, 0.72),
            tokens.text_primary,
            Shadow::default(),
        ),
        button::Status::Disabled => (
            with_alpha(tokens.obsidian_surface, 0.40),
            with_alpha(tokens.orchid_accent, 0.12),
            with_alpha(tokens.text_muted, 0.62),
            Shadow::default(),
        ),
    };

    button::Style {
        background: Some(Background::Color(bg_color)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius::MD.into(),
        },
        shadow,
        snap: true,
    }
}

fn ghost_style(status: button::Status, tokens: &PurpleObsidianTokens) -> button::Style {
    let idle_text = if tokens.is_light() {
        tokens.amethyst_primary
    } else {
        tokens.orchid_accent
    };

    let (background, border_color, text_color) = match status {
        button::Status::Active => (None, Color::TRANSPARENT, idle_text),
        button::Status::Hovered => (
            Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.13))),
            with_alpha(tokens.orchid_accent, 0.28),
            tokens.text_primary,
        ),
        button::Status::Pressed => (
            Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.22))),
            with_alpha(tokens.orchid_accent, 0.45),
            tokens.text_primary,
        ),
        button::Status::Disabled => (
            None,
            Color::TRANSPARENT,
            with_alpha(tokens.text_muted, 0.55),
        ),
    };

    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius::MD.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{lotus_mist_theme, purple_obsidian_theme};

    #[test]
    fn button_variants_produce_distinct_active_and_hover_styles() {
        let dark = purple_obsidian_theme();
        let light = lotus_mist_theme();

        let primary_active = button_style(&dark, button::Status::Active, ButtonVariant::Primary);
        let primary_disabled =
            button_style(&dark, button::Status::Disabled, ButtonVariant::Primary);
        let secondary_dark = button_style(&dark, button::Status::Active, ButtonVariant::Secondary);
        let secondary_light =
            button_style(&light, button::Status::Active, ButtonVariant::Secondary);
        let ghost_active = button_style(&dark, button::Status::Active, ButtonVariant::Ghost);
        let ghost_hover = button_style(&dark, button::Status::Hovered, ButtonVariant::Ghost);

        assert!(primary_active.background.is_some());
        assert_ne!(primary_active.text_color, primary_disabled.text_color);
        assert_ne!(secondary_dark.text_color, secondary_light.text_color);
        assert!(ghost_active.background.is_none());
        assert!(ghost_hover.background.is_some());
    }
}
