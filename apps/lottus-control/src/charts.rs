//! GPU-accelerated sparkline charts (`iced::widget::canvas`), smooth bars, and 2-monitor preview.

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, row, slider, space, text};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Theme,
};
use lottus_core::{DisplayInfo, HdrStatus};
use lottus_ui_kit::{BadgeTone, PurpleObsidianTokens, radius, status_badge_themed, with_alpha};

use crate::Message;

/// Crisp GPU-accelerated sparkline chart rendering a circular telemetry history buffer.
#[derive(Debug, Clone)]
pub struct SparklineChart {
    values: Vec<f32>,
    min_val: f32,
    max_val: f32,
    line_color: Color,
    grid_color: Color,
    bg_color: Color,
}

impl SparklineChart {
    /// Creates a sparkline chart scaled across `min_val..=max_val`.
    pub const fn new(
        values: Vec<f32>,
        min_val: f32,
        max_val: f32,
        line_color: Color,
        tokens: &PurpleObsidianTokens,
    ) -> Self {
        Self {
            values,
            min_val,
            max_val,
            line_color,
            grid_color: tokens.border_subtle,
            bg_color: tokens.obsidian_deep,
        }
    }

    /// Converts this chart into a fixed-height `iced` element.
    pub fn into_element<'a>(self, height: f32) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fixed(height))
            .into()
    }
}

impl canvas::Program<Message> for SparklineChart {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<iced::Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);

        // Translucent recessed chart plate.
        let bg = Path::rounded_rectangle(Point::ORIGIN, bounds.size(), 8.0.into());
        frame.fill(&bg, with_alpha(self.bg_color, 0.50));
        frame.stroke(
            &bg,
            Stroke::default()
                .with_color(with_alpha(self.grid_color, 0.7))
                .with_width(1.0),
        );

        // Subtle horizontal reference gridlines (25%, 50%, 75%).
        for step in [0.25_f32, 0.50, 0.75] {
            let y = h * step;
            let line = Path::line(Point::new(6.0, y), Point::new(w - 6.0, y));
            frame.stroke(
                &line,
                Stroke::default()
                    .with_color(with_alpha(self.grid_color, 0.35))
                    .with_width(1.0),
            );
        }

        if self.values.is_empty() {
            return vec![frame.into_geometry()];
        }

        let span = (self.max_val - self.min_val).max(1.0);
        let pad_x = 8.0;
        let pad_y = 8.0;
        let usable_w = (w - pad_x * 2.0).max(1.0);
        let usable_h = (h - pad_y * 2.0).max(1.0);
        let denom = self.values.len().saturating_sub(1).max(1);

        let points: Vec<Point> = self
            .values
            .iter()
            .enumerate()
            .map(|(idx, &val)| {
                #[allow(clippy::cast_precision_loss)]
                let t_x = if self.values.len() == 1 {
                    1.0
                } else {
                    idx as f32 / denom as f32
                };
                let norm_y = ((val - self.min_val) / span).clamp(0.0, 1.0);
                Point::new(pad_x + usable_w * t_x, h - pad_y - usable_h * norm_y)
            })
            .collect();

        if points.len() >= 2 {
            // Soft translucent area under the curve.
            let area = Path::new(|builder| {
                builder.move_to(Point::new(points[0].x, h - pad_y));
                for &pt in &points {
                    builder.line_to(pt);
                }
                if let Some(&last) = points.last() {
                    builder.line_to(Point::new(last.x, h - pad_y));
                }
                builder.close();
            });
            frame.fill(&area, with_alpha(self.line_color, 0.22));

            // Crisp vector polyline.
            let curve = Path::new(|builder| {
                builder.move_to(points[0]);
                for &pt in &points[1..] {
                    builder.line_to(pt);
                }
            });
            frame.stroke(
                &curve,
                Stroke::default()
                    .with_color(self.line_color)
                    .with_width(2.0),
            );
        }

        if let Some(&latest) = points.last() {
            let glow = Path::circle(latest, 5.5);
            frame.fill(&glow, with_alpha(self.line_color, 0.30));
            let dot = Path::circle(latest, 2.8);
            frame.fill(&dot, self.line_color);
        }

        vec![frame.into_geometry()]
    }
}

/// Renders a smooth spring-driven percentage progress bar in Purple Obsidian styling.
pub fn smooth_progress_bar<'a>(
    fraction: f32,
    fill_color: Color,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let clamped = fraction.clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let filled_portion = ((clamped * 1000.0).round() as u16).clamp(0, 1000);
    let empty_portion = 1000_u16.saturating_sub(filled_portion);

    let mut bar_row = row![].width(Length::Fill).height(Length::Fixed(8.0));
    if filled_portion > 0 {
        bar_row = bar_row.push(
            container(space::horizontal())
                .width(Length::FillPortion(filled_portion))
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(fill_color)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: radius::PILL.into(),
                    },
                    ..container::Style::default()
                }),
        );
    }
    if empty_portion > 0 {
        bar_row = bar_row.push(space::horizontal().width(Length::FillPortion(empty_portion)));
    }

    container(bar_row)
        .width(Length::Fill)
        .height(Length::Fixed(8.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(tokens.obsidian_deep, 0.65))),
            border: Border {
                color: tokens.border_subtle,
                width: 1.0,
                radius: radius::PILL.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// Interactive visual side-by-side 2-monitor layout diagram for the Displays & HDR tab.
pub fn view_dual_monitor_preview<'a>(
    displays: &'a [DisplayInfo],
    selected_id: &str,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let mut monitors_row = row![].spacing(18).align_y(Alignment::End);

    for (idx, disp) in displays.iter().enumerate() {
        let is_selected = disp.id == selected_id;
        monitors_row = monitors_row.push(view_single_monitor_tile(idx, disp, is_selected, tokens));
    }

    container(monitors_row)
        .width(Length::Fill)
        .padding(Padding::new(18.0))
        .center_x(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_deep,
                0.48,
            ))),
            border: Border {
                color: tokens_copy.border_subtle,
                width: 1.0,
                radius: radius::MD.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn view_single_monitor_tile<'a>(
    idx: usize,
    disp: &'a DisplayInfo,
    is_selected: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let is_4k = disp.width_px >= 3840;
    let hdr_on = matches!(disp.hdr, HdrStatus::Enabled { .. });
    let width_px = if is_4k { 260.0 } else { 220.0 };
    let height_px = if is_4k { 148.0 } else { 130.0 };

    let screen_body = column![
        row![
            status_badge_themed(
                format!("Monitor {} • {}", idx + 1, disp.id),
                if is_selected {
                    BadgeTone::Accent
                } else {
                    BadgeTone::Neutral
                },
                &tokens,
            ),
            space::horizontal(),
            status_badge_themed(
                if hdr_on { "HDR10" } else { "SDR" },
                if hdr_on {
                    BadgeTone::Success
                } else {
                    BadgeTone::Neutral
                },
                &tokens,
            ),
        ]
        .align_y(Alignment::Center),
        space::vertical(),
        text(format!(
            "{} × {} @ {}Hz",
            disp.width_px, disp.height_px, disp.refresh_rate_hz
        ))
        .size(14)
        .color(tokens.text_primary),
        text(format!(
            "Escala {}% • VRR {}",
            disp.scale_percent,
            if disp.vrr_enabled { "ON" } else { "OFF" }
        ))
        .size(11.5)
        .color(tokens.text_secondary),
        space::vertical(),
    ]
    .spacing(4)
    .align_x(Alignment::Center);

    let monitor_card = button(screen_body)
        .width(Length::Fixed(width_px))
        .height(Length::Fixed(height_px))
        .padding(Padding::new(12.0))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if is_selected {
                    with_alpha(tokens.amethyst_primary, 0.34)
                } else if hovered {
                    with_alpha(tokens.glass_elevated, 0.72)
                } else {
                    with_alpha(tokens.obsidian_deep, 0.74)
                })),
                text_color: tokens.text_primary,
                border: Border {
                    color: if is_selected {
                        tokens.orchid_accent
                    } else {
                        tokens.border_strong
                    },
                    width: if is_selected { 2.0 } else { 1.2 },
                    radius: radius::MD.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::SelectDisplay(disp.id.clone()));

    let stand = container(space::horizontal())
        .width(Length::Fixed(56.0))
        .height(Length::Fixed(6.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(tokens.border_strong, 0.8))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
            ..container::Style::default()
        });

    column![
        monitor_card,
        stand,
        text(if disp.is_primary {
            "Principal"
        } else {
            "Secundário"
        })
        .size(11.5)
        .color(tokens.text_muted),
    ]
    .spacing(6)
    .align_x(Alignment::Center)
    .into()
}

/// Purple Obsidian styled slider used for HDR SDR-brightness calibration.
pub fn control_slider_style(
    tokens: &PurpleObsidianTokens,
    status: slider::Status,
) -> slider::Style {
    let active = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(tokens.amethyst_primary),
                Background::Color(with_alpha(tokens.obsidian_deep, 0.72)),
            ),
            width: 5.0,
            border: Border {
                color: tokens.border_subtle,
                width: 0.8,
                radius: radius::PILL.into(),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: if active { 8.0 } else { 6.5 },
            },
            background: Background::Color(if active {
                tokens.orchid_accent
            } else {
                tokens.text_primary
            }),
            border_width: 1.5,
            border_color: tokens.amethyst_primary,
        },
    }
}
