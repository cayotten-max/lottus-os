//! Floating 165Hz Big Sur Purple Magnetic Dock driven by `lottus-motion` springs.

use iced::widget::{button, column, container, mouse_area, row, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use lottus_shell_core::DockAppEntry;
use lottus_ui_kit::{PurpleObsidianTokens, radius, with_alpha};

use crate::{LottusShellApp, Message};

/// Renders the centered floating magnetic Dock with live 165Hz spring scaling, hover tooltips,
/// notification badges, and active running indicator dots.
pub fn view_magnetic_dock<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let hovered = app.dock.hovered_slot();
    let max_lift = app.dock.curve().max_lift_px;

    let mut icon_row = row![].spacing(10).align_y(Alignment::End);
    for (idx, entry) in app.dock.apps().iter().enumerate() {
        let size_px = app.dock.icon_size_px(idx);
        let lift_px = app.dock.icon_lift_px(idx);
        #[allow(clippy::cast_precision_loss)]
        let is_hovered = hovered.is_some_and(|slot| (slot - idx as f32).abs() < 0.45);
        icon_row = icon_row.push(view_dock_item(
            idx, entry, size_px, lift_px, max_lift, is_hovered, tokens,
        ));
    }

    let dock_tray = container(icon_row)
        .padding(Padding::from([10.0, 16.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_surface,
                0.76,
            ))),
            border: Border {
                color: with_alpha(tokens_copy.orchid_accent, 0.35),
                width: 1.2,
                radius: radius::LG.into(),
            },
            shadow: Shadow {
                color: with_alpha(tokens_copy.obsidian_deep, 0.65),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 26.0,
            },
            ..container::Style::default()
        });

    let dock_area = mouse_area(dock_tray).on_exit(Message::DockHover(None));

    container(dock_area)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding(Padding::from([0.0, 12.0]))
        .into()
}

fn view_dock_item<'a>(
    idx: usize,
    entry: &'a DockAppEntry,
    size_px: f32,
    lift_px: f32,
    max_lift: f32,
    is_hovered: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let accent = Color::from_rgb8(
        entry.accent_rgb[0],
        entry.accent_rgb[1],
        entry.accent_rgb[2],
    );
    let glyph_size = (size_px * 0.44).clamp(18.0, 32.0);
    let bottom_pad = lift_px.clamp(0.0, max_lift + 4.0);
    let top_pad = (max_lift - bottom_pad).max(0.0);

    let tooltip: Element<'a, Message> = if is_hovered {
        container(text(&entry.name).size(11).color(tokens.text_primary))
            .padding(Padding::from([3.0, 8.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(
                    tokens_copy.obsidian_deep,
                    0.92,
                ))),
                border: Border {
                    color: with_alpha(accent, 0.65),
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                ..container::Style::default()
            })
            .into()
    } else {
        space::vertical().height(22).into()
    };

    let tile_inner = view_dock_tile_inner(entry, glyph_size, tokens);

    let tile_btn = button(tile_inner)
        .width(Length::Fixed(size_px))
        .height(Length::Fixed(size_px))
        .padding(4)
        .style(move |_, _| button::Style {
            background: Some(Background::Color(with_alpha(
                accent,
                if is_hovered { 0.88 } else { 0.56 },
            ))),
            text_color: tokens_copy.text_on_primary,
            border: Border {
                color: with_alpha(accent, if is_hovered { 1.0 } else { 0.72 }),
                width: if is_hovered { 1.6 } else { 1.0 },
                radius: radius::MD.into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, if is_hovered { 0.45 } else { 0.18 }),
                offset: Vector::new(0.0, if is_hovered { 6.0 } else { 2.0 }),
                blur_radius: if is_hovered { 16.0 } else { 6.0 },
            },
            ..button::Style::default()
        })
        .on_press(Message::ActivateDockApp(entry.id.clone()));

    let dot_color = if entry.running {
        tokens.orchid_accent
    } else {
        Color::TRANSPARENT
    };
    let running_dot = container(space::vertical().height(4))
        .width(Length::Fixed(6.0))
        .height(Length::Fixed(6.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                radius: radius::PILL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });

    let item_col = column![
        tooltip,
        space::vertical().height(top_pad),
        tile_btn,
        space::vertical().height(bottom_pad),
        running_dot,
    ]
    .spacing(3)
    .align_x(Alignment::Center);

    #[allow(clippy::cast_precision_loss)]
    mouse_area(item_col)
        .on_enter(Message::DockHover(Some(idx as f32)))
        .into()
}

fn view_dock_tile_inner<'a>(
    entry: &'a DockAppEntry,
    glyph_size: f32,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    if let Some(count) = entry.badge_count {
        column![
            row![
                space::horizontal(),
                container(
                    text(count.to_string())
                        .size(9.5)
                        .color(tokens.text_on_primary),
                )
                .padding(Padding::from([1.0, 5.0]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(tokens_copy.danger)),
                    border: Border {
                        radius: radius::PILL.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            ],
            text(&entry.glyph)
                .size(glyph_size)
                .color(tokens.text_on_primary),
        ]
        .align_x(Alignment::Center)
        .into()
    } else {
        container(
            text(&entry.glyph)
                .size(glyph_size)
                .color(tokens.text_on_primary),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    }
}
