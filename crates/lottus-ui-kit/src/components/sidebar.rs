//! macOS Big Sur-inspired translucent navigation sidebar adapting to Dark and Light themes.

use iced::widget::{Container, button, column, container, row, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Theme, Vector};

use crate::tokens::{PurpleObsidianTokens, radius, spacing, with_alpha};

/// Default width of the Big Sur navigation sidebar in logical pixels.
pub const DEFAULT_SIDEBAR_WIDTH: f32 = 256.0;

/// Renders decorative macOS Big Sur-style window dots.
pub fn window_traffic_lights<'a, Message: 'a>() -> Element<'a, Message> {
    let dot = |color: Color| {
        container(text(""))
            .width(11)
            .height(11)
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(color)),
                border: Border {
                    color: with_alpha(Color::BLACK, 0.14),
                    width: 0.75,
                    radius: radius::PILL.into(),
                },
                shadow: Shadow::default(),
                text_color: None,
                snap: true,
            })
    };

    row![
        dot(Color::from_rgb8(0xFF, 0x5F, 0x57)),
        dot(Color::from_rgb8(0xFE, 0xBC, 0x2E)),
        dot(Color::from_rgb8(0x28, 0xC8, 0x40)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// Renders an uppercase section header inside a Big Sur sidebar using dark canonical tokens.
pub fn sidebar_section_title<'a, Message: 'a>(title: impl Into<String>) -> Element<'a, Message> {
    sidebar_section_title_themed(title, &PurpleObsidianTokens::canonical())
}

/// Renders an uppercase section header inside a Big Sur sidebar using dynamic `tokens`.
pub fn sidebar_section_title_themed<'a, Message: 'a>(
    title: impl Into<String>,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let label: String = title.into();

    container(text(label).size(11).color(tokens.text_muted))
        .padding(Padding {
            top: 8.0,
            right: 10.0,
            bottom: 4.0,
            left: 10.0,
        })
        .into()
}

/// Renders a single selectable navigation item styled after macOS Big Sur sidebars.
pub fn sidebar_item<'a, Message: Clone + 'a>(
    glyph: impl Into<String>,
    label: impl Into<String>,
    count_tag: Option<String>,
    is_selected: bool,
    on_press: Message,
) -> Element<'a, Message> {
    sidebar_item_themed(
        glyph,
        label,
        count_tag,
        is_selected,
        on_press,
        &PurpleObsidianTokens::canonical(),
    )
}

/// Renders a selectable Big Sur sidebar navigation item using dynamic `tokens`.
pub fn sidebar_item_themed<'a, Message: Clone + 'a>(
    glyph: impl Into<String>,
    label: impl Into<String>,
    count_tag: Option<String>,
    is_selected: bool,
    on_press: Message,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let glyph_text: String = glyph.into();
    let label_text: String = label.into();

    let indicator_color = if is_selected {
        tokens.orchid_accent
    } else {
        Color::TRANSPARENT
    };

    let indicator = container(text(""))
        .width(3)
        .height(16)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(indicator_color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let glyph_color = if is_selected {
        tokens.orchid_accent
    } else {
        tokens.text_secondary
    };

    let mut content = row![
        indicator,
        text(glyph_text).size(14).color(glyph_color),
        text(label_text).size(14),
        space::horizontal(),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center);

    if let Some(tag) = count_tag {
        let tag_color = if is_selected {
            tokens.text_primary
        } else {
            tokens.text_muted
        };

        let pill = container(text(tag).size(11).color(tag_color))
            .padding(Padding::from([2, 7]))
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(with_alpha(
                    tokens.orchid_accent,
                    if is_selected { 0.24 } else { 0.12 },
                ))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius::PILL.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(tag_color),
                snap: true,
            });
        content = content.push(pill);
    }

    button(content)
        .width(Length::Fill)
        .padding(Padding::from([9, 10]))
        .on_press(on_press)
        .style(move |theme, status| sidebar_item_style(theme, status, is_selected))
        .into()
}

/// Computes the [`button::Style`] for a sidebar navigation item under the active [`Theme`].
pub fn sidebar_item_style(
    theme: &Theme,
    status: button::Status,
    is_selected: bool,
) -> button::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);

    let (background, border_color, text_color) = if is_selected {
        match status {
            button::Status::Hovered | button::Status::Pressed => (
                Some(Background::Color(with_alpha(
                    tokens.amethyst_primary,
                    if tokens.is_light() { 0.22 } else { 0.34 },
                ))),
                with_alpha(tokens.orchid_accent, 0.52),
                tokens.text_primary,
            ),
            button::Status::Active | button::Status::Disabled => (
                Some(Background::Color(with_alpha(
                    tokens.amethyst_primary,
                    if tokens.is_light() { 0.16 } else { 0.24 },
                ))),
                with_alpha(tokens.orchid_accent, 0.36),
                tokens.text_primary,
            ),
        }
    } else {
        match status {
            button::Status::Active => (None, Color::TRANSPARENT, tokens.text_secondary),
            button::Status::Hovered => (
                Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.10))),
                with_alpha(tokens.orchid_accent, 0.18),
                tokens.text_primary,
            ),
            button::Status::Pressed => (
                Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.18))),
                with_alpha(tokens.orchid_accent, 0.30),
                tokens.text_primary,
            ),
            button::Status::Disabled => (
                None,
                Color::TRANSPARENT,
                with_alpha(tokens.text_muted, 0.55),
            ),
        }
    };

    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: radius::SM.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Wraps header, navigation content, and footer inside a frosted macOS Big Sur sidebar panel.
pub fn big_sur_sidebar<'a, Message: 'a>(
    header: impl Into<Element<'a, Message>>,
    navigation: impl Into<Element<'a, Message>>,
    footer: impl Into<Element<'a, Message>>,
) -> Container<'a, Message> {
    let content = column![
        header.into(),
        navigation.into(),
        space::vertical(),
        footer.into(),
    ]
    .spacing(spacing::MD)
    .height(Length::Fill);

    container(content)
        .width(DEFAULT_SIDEBAR_WIDTH)
        .height(Length::Fill)
        .padding(Padding::new(spacing::MD))
        .style(sidebar_panel_style)
}

/// Computes the translucent frosted [`container::Style`] of the Big Sur sidebar.
pub fn sidebar_panel_style(theme: &Theme) -> container::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);

    container::Style {
        text_color: Some(tokens.text_primary),
        background: Some(Background::Color(tokens.glass_sidebar)),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: radius::LG.into(),
        },
        shadow: Shadow {
            color: with_alpha(tokens.shadow_ambient, 0.42),
            offset: Vector::new(4.0, 0.0),
            blur_radius: 24.0,
        },
        snap: true,
    }
}
