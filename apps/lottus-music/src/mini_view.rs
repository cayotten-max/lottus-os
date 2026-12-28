//! Compact **Mini Player** mode, album cover art widget, and themed progress/volume sliders.

use iced::widget::{column, container, image, row, slider, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Theme, Vector};
use lottus_core::MediaPlaybackState;
use lottus_music_core::format_duration;
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, color_from_core, glass_card,
    lottus_button, radius, spacing, status_badge_themed, with_alpha,
};

use crate::{LottusMusicApp, Message};

/// Compact window size for the floating **Mini Player** mode.
pub const MINI_PLAYER_SIZE: iced::Size = iced::Size::new(460.0, 198.0);

/// Default window size for the full **Lottus Music** library & queue view.
pub const FULL_PLAYER_SIZE: iced::Size = iced::Size::new(1180.0, 760.0);

/// Renders the compact **Mini Player** layout (cover, title/artist, seek bar, 3 core controls).
pub fn view_mini_player<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let is_playing = app.engine_snapshot.state == MediaPlaybackState::Playing;
    let tint = color_from_core(app.cover_tint.value_core());

    let (title, artist) = app.queue.current_track().map_or_else(
        || {
            (
                "Nenhuma faixa selecionada".to_owned(),
                "Lottus Music".to_owned(),
            )
        },
        |t| (t.title.clone(), t.artist.clone()),
    );

    let pos_text = format_duration(app.engine_snapshot.position);
    let dur_text = format_duration(app.active_duration());
    let progress = app.progress_visual.value().clamp(0.0, 1.0);

    let header_row = row![
        view_cover_art(app, 68.0, tint, tokens),
        column![
            row![
                text(title).size(15).color(tokens.text_primary),
                space::horizontal(),
                lottus_button("Expandir", ButtonVariant::Ghost).on_press(Message::ToggleMiniPlayer),
            ]
            .align_y(Alignment::Center),
            text(artist).size(12).color(tokens.text_secondary),
            row![
                status_badge_themed(
                    format!("{pos_text} / {dur_text}"),
                    BadgeTone::Accent,
                    tokens,
                ),
                space::horizontal(),
            ],
        ]
        .spacing(4)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let seek_slider = slider(0.0..=1.0, progress, Message::SeekFraction)
        .step(0.002_f32)
        .width(Length::Fill)
        .style(move |theme, status| themed_slider_style(theme, status, tint));

    let transport = row![
        space::horizontal(),
        lottus_button("⏮", ButtonVariant::Secondary).on_press(Message::PrevTrack),
        lottus_button(
            if is_playing {
                "⏸ Pausar"
            } else {
                "▶ Tocar"
            },
            ButtonVariant::Primary,
        )
        .on_press(Message::TogglePlayPause),
        lottus_button("⏭", ButtonVariant::Secondary).on_press(Message::NextTrack),
        space::horizontal(),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center);

    let card = glass_card(
        column![header_row, seek_slider, transport].spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .height(Length::Fill);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::new(10.0))
        .into()
}

/// Renders the embedded album cover image or a styled Obsidian Lotus monogram placeholder.
pub fn view_cover_art<'a>(
    app: &'a LottusMusicApp,
    size: f32,
    tint: Color,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let reveal = app.cover_reveal.value().clamp(0.4, 1.0);
    let inner: Element<'a, Message> = if let Some(handle) = app.active_cover_handle.as_ref() {
        image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .opacity(reveal)
            .into()
    } else {
        container(text("♫").size(size * 0.42).color(tokens.text_on_primary))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    };

    container(inner)
        .width(size)
        .height(size)
        .clip(true)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(with_alpha(tint, 0.34))),
            border: Border {
                color: with_alpha(tint, 0.58),
                width: 1.0,
                radius: radius::MD.into(),
            },
            shadow: Shadow {
                color: with_alpha(tint, 0.30),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 16.0,
            },
            text_color: Some(tokens.text_on_primary),
            snap: true,
        })
        .into()
}

/// Styled translucent progress/volume slider tinted with the active album cover accent.
pub fn themed_slider_style(theme: &Theme, status: slider::Status, accent: Color) -> slider::Style {
    let tokens = PurpleObsidianTokens::from_theme(theme);
    let handle_radius = match status {
        slider::Status::Active => 6.0,
        slider::Status::Hovered | slider::Status::Dragged => 7.5,
    };

    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(accent),
                Background::Color(with_alpha(tokens.orchid_accent, 0.22)),
            ),
            width: 5.0,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: handle_radius,
            },
            background: Background::Color(Color::from_rgb8(0xFC, 0xFA, 0xFF)),
            border_width: 1.5,
            border_color: accent,
        },
    }
}
