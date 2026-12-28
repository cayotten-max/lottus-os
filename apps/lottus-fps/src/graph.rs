//! GPU-accelerated real-time frametime sparkline (`iced::widget::canvas`) with 165Hz budget line.

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Theme};
use lottus_fps_core::OverlayThemeStyle;
use lottus_ui_kit::with_alpha;

use crate::Message;

/// Crisp GPU-accelerated frametime curve plotting the last 120 frames against the 165Hz (6.06 ms) budget.
#[derive(Debug, Clone)]
pub struct FrametimeGraphCanvas {
    samples_ms: Vec<f32>,
    target_budget_ms: f32,
    style: OverlayThemeStyle,
    opacity: f32,
}

impl FrametimeGraphCanvas {
    /// Creates a new real-time frametime chart for the overlay HUD.
    pub const fn new(
        samples_ms: Vec<f32>,
        target_budget_ms: f32,
        style: OverlayThemeStyle,
        opacity: f32,
    ) -> Self {
        Self {
            samples_ms,
            target_budget_ms,
            style,
            opacity,
        }
    }

    /// Converts this canvas into a responsive `iced` element with explicit height.
    pub fn into_element<'a>(self, height: f32) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fixed(height))
            .into()
    }
}

impl canvas::Program<Message> for FrametimeGraphCanvas {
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
        let palette = GraphPalette::for_style(self.style, self.opacity);

        let bg = Path::rounded_rectangle(Point::ORIGIN, bounds.size(), 7.0.into());
        frame.fill(&bg, palette.plate_bg);
        frame.stroke(
            &bg,
            Stroke::default().with_color(palette.border).with_width(1.0),
        );

        let peak_ms = self.samples_ms.iter().copied().fold(0.0_f32, f32::max);
        let max_scale_ms = (peak_ms * 1.18).clamp(20.0, 50.0);
        let pad_x = 6.0;
        let pad_y = 6.0;
        let usable_w = (w - pad_x * 2.0).max(1.0);
        let usable_h = (h - pad_y * 2.0).max(1.0);

        draw_reference_lines(
            &mut frame,
            w,
            h,
            pad_x,
            pad_y,
            usable_h,
            max_scale_ms,
            self.target_budget_ms,
            palette,
        );

        if self.samples_ms.is_empty() {
            return vec![frame.into_geometry()];
        }

        let denom = self.samples_ms.len().saturating_sub(1).max(1);
        let points: Vec<(Point, f32)> = self
            .samples_ms
            .iter()
            .enumerate()
            .map(|(idx, &ms)| {
                #[allow(clippy::cast_precision_loss)]
                let tx = if self.samples_ms.len() == 1 {
                    1.0
                } else {
                    idx as f32 / denom as f32
                };
                let ty = (ms / max_scale_ms).clamp(0.0, 1.0);
                (
                    Point::new(pad_x + usable_w * tx, h - pad_y - usable_h * ty),
                    ms,
                )
            })
            .collect();

        draw_series_and_spikes(
            &mut frame,
            &points,
            h - pad_y,
            self.target_budget_ms * 1.75,
            palette,
        );

        vec![frame.into_geometry()]
    }
}

#[derive(Debug, Clone, Copy)]
struct GraphPalette {
    plate_bg: Color,
    border: Color,
    line: Color,
    budget: Color,
    spike: Color,
}

impl GraphPalette {
    fn for_style(style: OverlayThemeStyle, opacity: f32) -> Self {
        match style {
            OverlayThemeStyle::AmoledBlackGlass => Self {
                plate_bg: Color::from_rgba(0.02, 0.02, 0.03, (opacity * 0.92).clamp(0.45, 0.98)),
                border: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                line: Color::from_rgb(0.20, 0.85, 0.62),
                budget: Color::from_rgba(0.78, 0.49, 1.0, 0.65),
                spike: Color::from_rgb(0.98, 0.44, 0.52),
            },
            OverlayThemeStyle::PurpleObsidianGlass => Self {
                plate_bg: Color::from_rgba(0.06, 0.04, 0.10, (opacity * 0.88).clamp(0.45, 0.96)),
                border: Color::from_rgba(0.78, 0.49, 1.0, 0.24),
                line: Color::from_rgb(0.78, 0.49, 1.0),
                budget: Color::from_rgba(0.22, 0.86, 0.65, 0.65),
                spike: Color::from_rgb(0.98, 0.58, 0.34),
            },
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_reference_lines(
    frame: &mut Frame<iced::Renderer>,
    w: f32,
    h: f32,
    pad_x: f32,
    pad_y: f32,
    usable_h: f32,
    max_scale_ms: f32,
    target_budget_ms: f32,
    palette: GraphPalette,
) {
    let y_60hz = h - pad_y - usable_h * (16.67 / max_scale_ms).clamp(0.0, 1.0);
    let line_60 = Path::line(Point::new(pad_x, y_60hz), Point::new(w - pad_x, y_60hz));
    frame.stroke(
        &line_60,
        Stroke::default()
            .with_color(with_alpha(palette.border, 0.65))
            .with_width(1.0),
    );

    let budget_norm = (target_budget_ms / max_scale_ms).clamp(0.0, 1.0);
    let y_budget = h - pad_y - usable_h * budget_norm;
    let line_165 = Path::line(Point::new(pad_x, y_budget), Point::new(w - pad_x, y_budget));
    frame.stroke(
        &line_165,
        Stroke::default().with_color(palette.budget).with_width(1.1),
    );
}

fn draw_series_and_spikes(
    frame: &mut Frame<iced::Renderer>,
    points: &[(Point, f32)],
    baseline_y: f32,
    spike_threshold: f32,
    palette: GraphPalette,
) {
    if points.len() >= 2 {
        let area = Path::new(|builder| {
            builder.move_to(Point::new(points[0].0.x, baseline_y));
            for &(pt, _) in points {
                builder.line_to(pt);
            }
            if let Some(&(last, _)) = points.last() {
                builder.line_to(Point::new(last.x, baseline_y));
            }
            builder.close();
        });
        frame.fill(&area, with_alpha(palette.line, 0.18));

        let curve = Path::new(|builder| {
            builder.move_to(points[0].0);
            for &(pt, _) in &points[1..] {
                builder.line_to(pt);
            }
        });
        frame.stroke(
            &curve,
            Stroke::default().with_color(palette.line).with_width(1.8),
        );
    }

    for &(pt, ms) in points {
        if ms > spike_threshold {
            frame.fill(&Path::circle(pt, 2.3), palette.spike);
        }
    }

    if let Some(&(latest_pt, latest_ms)) = points.last() {
        let head_col = if latest_ms > spike_threshold {
            palette.spike
        } else {
            palette.line
        };
        frame.fill(&Path::circle(latest_pt, 4.5), with_alpha(head_col, 0.28));
        frame.fill(&Path::circle(latest_pt, 2.3), head_col);
    }
}
