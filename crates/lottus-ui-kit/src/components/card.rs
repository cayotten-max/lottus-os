//! Translucent glassmorphism cards and window backdrops adapting to Dark and Light themes.

use iced::gradient::Linear;
use iced::widget::{Container, container};
use iced::{
    Background, Border, Degrees, Element, Gradient, Length, Padding, Shadow, Theme, Vector,
};

use crate::theme::window_backdrop_style;
use crate::tokens::{PurpleObsidianTokens, radius, spacing, with_alpha};

/// Visual depth level for a [`glass_card`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardElevation {
    /// Quiet translucent layer for grouped secondary content.
    Subtle,
    /// Primary elevated frosted card with soft Big Sur drop shadow.
    Elevated,
    /// Featured amethyst-tinted hero glass card.
    Accent,
}

/// Wraps content inside a translucent glass card adapting to the active theme.
pub fn glass_card<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    elevation: CardElevation,
) -> Container<'a, Message> {
    container(content)
        .padding(Padding::new(spacing::MD))
        .style(move |theme| card_style(theme, elevation))
}

/// Wraps a root application view with the signature diagonal atmospheric window backdrop.
pub fn window_backdrop<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Container<'a, Message> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(window_backdrop_style)
}

/// Computes the [`container::Style`] for a [`CardElevation`] under the active [`Theme`].
pub fn card_style(theme: &Theme, elevation: CardElevation) -> container::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);

    match elevation {
        CardElevation::Subtle => container::Style {
            text_color: Some(tokens.text_primary),
            background: Some(Background::Color(tokens.glass_subtle)),
            border: Border {
                color: tokens.border_subtle,
                width: 1.0,
                radius: radius::LG.into(),
            },
            shadow: Shadow {
                color: with_alpha(tokens.shadow_ambient, 0.24),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            snap: true,
        },
        CardElevation::Elevated => container::Style {
            text_color: Some(tokens.text_primary),
            background: Some(Background::Color(tokens.glass_elevated)),
            border: Border {
                color: tokens.border_strong,
                width: 1.0,
                radius: radius::LG.into(),
            },
            shadow: Shadow {
                color: tokens.shadow_ambient,
                offset: Vector::new(0.0, 10.0),
                blur_radius: 28.0,
            },
            snap: true,
        },
        CardElevation::Accent => {
            let tint_alpha = if tokens.is_light() { 0.16 } else { 0.28 };
            let gradient = Linear::new(Degrees(135.0))
                .add_stop(0.0, with_alpha(tokens.amethyst_primary, tint_alpha))
                .add_stop(0.55, with_alpha(tokens.obsidian_surface, 0.86))
                .add_stop(1.0, with_alpha(tokens.obsidian_deep, 0.90));

            container::Style {
                text_color: Some(tokens.text_primary),
                background: Some(Background::Gradient(Gradient::Linear(gradient))),
                border: Border {
                    color: with_alpha(
                        tokens.orchid_accent,
                        if tokens.is_light() { 0.36 } else { 0.45 },
                    ),
                    width: 1.0,
                    radius: radius::LG.into(),
                },
                shadow: Shadow {
                    color: tokens.shadow_amethyst,
                    offset: Vector::new(0.0, 10.0),
                    blur_radius: 30.0,
                },
                snap: true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{lotus_mist_theme, purple_obsidian_theme};

    #[test]
    fn card_elevations_increase_shadow_and_border_emphasis() {
        let dark = purple_obsidian_theme();
        let light = lotus_mist_theme();

        let subtle = card_style(&dark, CardElevation::Subtle);
        let elevated = card_style(&dark, CardElevation::Elevated);
        let accent = card_style(&dark, CardElevation::Accent);
        let elevated_light = card_style(&light, CardElevation::Elevated);

        assert!(elevated.shadow.blur_radius > subtle.shadow.blur_radius);
        assert!(accent.border.color.a > subtle.border.color.a);
        assert!(matches!(accent.background, Some(Background::Gradient(_))));
        assert_ne!(elevated.background, elevated_light.background);
    }
}
