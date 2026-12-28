//! Custom GPU-accelerated 165Hz image viewport widget (`#![forbid(unsafe_code)]`).
//!
//! Renders a VRAM-resident [`iced::widget::image::Handle`] with continuous spring-driven
//! zoom, pan, 90-degree smooth rotation, and selectable `Linear` / `Nearest` filtering.

use std::time::{Duration, Instant};

use iced::advanced::image as core_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::image::{FilterMethod, Handle};
use iced::{Element, Event, Length, Point, Radians, Rectangle, Size, mouse};

const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(320);

/// Interactive pointer events emitted by [`ImageViewport`].
#[derive(Debug, Clone, Copy)]
pub enum ViewportAction {
    /// Mouse wheel zoom gesture centered relative to the viewport midpoint.
    WheelZoom {
        /// Positive for zoom-in, negative for zoom-out.
        delta_lines: f32,
        /// Horizontal cursor offset from viewport center in logical pixels.
        cursor_offset_x: f32,
        /// Vertical cursor offset from viewport center in logical pixels.
        cursor_offset_y: f32,
    },
    /// Smooth pointer drag delta in logical pixels.
    DragPan {
        /// Horizontal delta in pixels.
        dx: f32,
        /// Vertical delta in pixels.
        dy: f32,
    },
    /// Double-click inside the viewport (toggles Fit <-> 200% zoom).
    DoubleClick,
}

#[derive(Debug, Default)]
struct ViewportState {
    dragging: bool,
    last_cursor: Option<Point>,
    last_click: Option<Instant>,
}

/// GPU image viewport supporting smooth 165Hz zoom, pan, rotation, and pixel-art filtering.
pub struct ImageViewport<'a, Message> {
    handle: Handle,
    image_width: u32,
    image_height: u32,
    zoom: f32,
    pan_x: f32,
    pan_y: f32,
    rotation_deg: f32,
    filter_method: FilterMethod,
    on_action: Box<dyn Fn(ViewportAction) -> Message + 'a>,
}

impl<'a, Message> ImageViewport<'a, Message> {
    /// Creates a new [`ImageViewport`] for a VRAM-ready [`Handle`].
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        handle: Handle,
        image_width: u32,
        image_height: u32,
        zoom: f32,
        pan_x: f32,
        pan_y: f32,
        rotation_deg: f32,
        filter_method: FilterMethod,
        on_action: impl Fn(ViewportAction) -> Message + 'a,
    ) -> Self {
        Self {
            handle,
            image_width: image_width.max(1),
            image_height: image_height.max(1),
            zoom: zoom.max(0.05),
            pan_x,
            pan_y,
            rotation_deg,
            filter_method,
            on_action: Box::new(on_action),
        }
    }

    fn compute_draw_rect(&self, bounds: Rectangle) -> Rectangle {
        #[allow(clippy::cast_precision_loss)]
        let img_w = self.image_width as f32;
        #[allow(clippy::cast_precision_loss)]
        let img_h = self.image_height as f32;

        let radians = self.rotation_deg.to_radians();
        let cos = radians.cos().abs();
        let sin = radians.sin().abs();

        // Effective bounding size during smooth rotation so 90°/270° fit cleanly in viewport.
        let eff_w = (img_w * cos + img_h * sin).max(1.0);
        let eff_h = (img_w * sin + img_h * cos).max(1.0);

        let pad = 28.0_f32;
        let avail_w = (bounds.width - pad * 2.0).max(32.0);
        let avail_h = (bounds.height - pad * 2.0).max(32.0);
        let fit_scale = (avail_w / eff_w).min(avail_h / eff_h);

        let draw_w = img_w * fit_scale * self.zoom;
        let draw_h = img_h * fit_scale * self.zoom;
        let center_x = bounds.x + bounds.width * 0.5 + self.pan_x;
        let center_y = bounds.y + bounds.height * 0.5 + self.pan_y;

        Rectangle {
            x: center_x - draw_w * 0.5,
            y: center_y - draw_h * 0.5,
            width: draw_w,
            height: draw_h,
        }
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for ImageViewport<'_, Message>
where
    Renderer: core_image::Renderer<Handle = Handle>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ViewportState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ViewportState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<ViewportState>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    let delta_lines = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => *y,
                        mouse::ScrollDelta::Pixels { y, .. } => *y / 60.0,
                    };
                    if delta_lines.abs() > f32::EPSILON {
                        let cursor_offset_x = pos.x - bounds.width * 0.5;
                        let cursor_offset_y = pos.y - bounds.height * 0.5;
                        shell.publish((self.on_action)(ViewportAction::WheelZoom {
                            delta_lines,
                            cursor_offset_x,
                            cursor_offset_y,
                        }));
                        shell.capture_event();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    let now = Instant::now();
                    let is_double = state.last_click.is_some_and(|prev| {
                        now.saturating_duration_since(prev) <= DOUBLE_CLICK_WINDOW
                    });

                    if is_double {
                        state.last_click = None;
                        state.dragging = false;
                        state.last_cursor = None;
                        shell.publish((self.on_action)(ViewportAction::DoubleClick));
                    } else {
                        state.last_click = Some(now);
                        state.dragging = true;
                        state.last_cursor = Some(pos);
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if state.dragging {
                    if let Some(prev) = state.last_cursor {
                        let dx = position.x - prev.x;
                        let dy = position.y - prev.y;
                        if dx.abs() > f32::EPSILON || dy.abs() > f32::EPSILON {
                            shell.publish((self.on_action)(ViewportAction::DragPan { dx, dy }));
                        }
                    }
                    state.last_cursor = Some(*position);
                    shell.capture_event();
                }
            }
            Event::Mouse(
                mouse::Event::ButtonReleased(mouse::Button::Left) | mouse::Event::CursorLeft,
            ) => {
                state.dragging = false;
                state.last_cursor = None;
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ViewportState>();
        if state.dragging {
            return mouse::Interaction::Grabbing;
        }
        if cursor.is_over(layout.bounds()) && self.zoom > 1.02 {
            return mouse::Interaction::Grab;
        }
        mouse::Interaction::None
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip_bounds) = bounds.intersection(viewport) else {
            return;
        };

        let draw_rect = self.compute_draw_rect(bounds);
        let core_img = core_image::Image {
            handle: self.handle.clone(),
            filter_method: self.filter_method,
            rotation: Radians(self.rotation_deg.to_radians()),
            border_radius: 0.0.into(),
            opacity: 1.0,
            snap: true,
        };

        renderer.draw_image(core_img, draw_rect, clip_bounds);
    }
}

impl<'a, Message: 'a, Theme, Renderer> From<ImageViewport<'a, Message>>
    for Element<'a, Message, Theme, Renderer>
where
    Renderer: core_image::Renderer<Handle = Handle> + 'a,
{
    fn from(widget: ImageViewport<'a, Message>) -> Self {
        Self::new(widget)
    }
}
