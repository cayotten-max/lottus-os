//! Animated `Lottus QuickLook` modal (Spacebar) reusing `lottus-view-core` and `lottus-motion`.

use std::path::PathBuf;
use std::time::Duration;

use iced::widget::image::Handle;
use iced::widget::{column, container, image, mouse_area, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding, Shadow, Vector};
use lottus_files_core::{QuickLookPayload, TextPreview, format_byte_size, format_system_time};
use lottus_motion::{RestThresholds, Spring, SpringConfig};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, PurpleObsidianTokens, glass_scrollable_style, lottus_button, radius,
    spacing, status_badge_themed, with_alpha,
};
use lottus_view_core::AnimationPlayer;

use crate::Message;

/// State machine for the translucent floating `Lottus QuickLook` modal.
pub struct QuickLookState {
    is_open: bool,
    open_spring: Spring,
    target_path: Option<PathBuf>,
    loading: bool,
    payload: Option<QuickLookPayload>,
    error: Option<String>,
    media_handles: Vec<Handle>,
    anim_player: Option<AnimationPlayer>,
}

impl Default for QuickLookState {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickLookState {
    /// Initializes a closed, idle `QuickLook` modal consuming zero GPU resources.
    pub fn new() -> Self {
        let mut cfg = SpringConfig::snappy();
        cfg.rest = RestThresholds::new(0.004, 0.01);
        Self {
            is_open: false,
            open_spring: Spring::new(0.0, cfg),
            target_path: None,
            loading: false,
            payload: None,
            error: None,
            media_handles: Vec::new(),
            anim_player: None,
        }
    }

    /// Returns `true` when `QuickLook` is logically open.
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    /// Returns `true` while the overlay should remain mounted (open or animating shut).
    pub fn is_visible(&self) -> bool {
        self.is_open || self.open_spring.value() > 0.02
    }

    /// Returns the currently inspected target path, if any.
    pub fn target_path(&self) -> Option<&PathBuf> {
        self.target_path.as_ref()
    }

    /// Returns `true` when the open/close spring is actively moving.
    pub fn has_active_spring(&self) -> bool {
        self.open_spring.is_active()
    }

    /// Returns `true` when an animated GIF/WebP inside `QuickLook` is actively playing.
    pub fn is_media_animating(&self) -> bool {
        self.is_open
            && self
                .anim_player
                .as_ref()
                .is_some_and(AnimationPlayer::is_playing)
    }

    /// Opens `QuickLook` smoothly for `path` and resets previous preview buffers.
    pub fn begin_open(&mut self, path: PathBuf) {
        self.is_open = true;
        self.loading = true;
        self.target_path = Some(path);
        self.payload = None;
        self.error = None;
        self.media_handles.clear();
        self.anim_player = None;
        self.open_spring.set_target(1.0);
    }

    /// Closes `QuickLook` smoothly via spring animation, stopping GIF playback immediately.
    pub fn begin_close(&mut self) {
        self.is_open = false;
        if let Some(player) = self.anim_player.as_mut() {
            player.set_playing(false);
        }
        self.open_spring.set_target(0.0);
    }

    /// Applies an asynchronous `QuickLookPayload` result (ignoring stale responses).
    pub fn apply_loaded(&mut self, path: &PathBuf, result: Result<QuickLookPayload, String>) {
        if self.target_path.as_ref() != Some(path) || !self.is_open {
            return;
        }
        self.loading = false;
        match result {
            Ok(payload) => {
                self.error = None;
                if let QuickLookPayload::Media { media, .. } = &payload {
                    self.media_handles = media
                        .frames
                        .iter()
                        .map(|frame| {
                            Handle::from_rgba(
                                frame.width,
                                frame.height,
                                frame.rgba.as_ref().clone(),
                            )
                        })
                        .collect();
                    self.anim_player = Some(AnimationPlayer::from_frames(&media.frames));
                } else {
                    self.media_handles.clear();
                    self.anim_player = None;
                }
                self.payload = Some(payload);
            }
            Err(err) => {
                self.payload = None;
                self.media_handles.clear();
                self.anim_player = None;
                self.error = Some(err);
            }
        }
    }

    /// Applies a newly loaded bounded text page without replacing other `QuickLook` state.
    pub fn apply_text_page(&mut self, result: Result<TextPreview, String>) {
        if !self.is_open {
            return;
        }
        match result {
            Ok(next_page) => {
                if let Some(QuickLookPayload::Text { preview, .. }) = self.payload.as_mut()
                    && preview.path == next_page.path
                {
                    *preview = next_page;
                    self.error = None;
                }
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
    }

    /// Toggles pause/play when previewing an animated GIF or WebP.
    pub fn toggle_media_play(&mut self) {
        if let Some(player) = self.anim_player.as_mut() {
            player.toggle_play();
        }
    }

    /// Steps animated GIF/WebP playback forward or backward one frame.
    pub fn step_media_frame(&mut self, forward: bool) {
        if let Some(player) = self.anim_player.as_mut() {
            if forward {
                player.step_next_frame();
            } else {
                player.step_prev_frame();
            }
        }
    }

    /// Advances the modal spring and active GIF/WebP frame timer by `dt`.
    pub fn step(&mut self, dt: Duration) {
        self.open_spring.step(dt);
        if self.is_open
            && let Some(player) = self.anim_player.as_mut()
        {
            let _ = player.advance(dt);
        }

        // Release preview memory once the close animation reaches complete rest.
        if !self.is_open && !self.open_spring.is_active() && self.payload.is_some() {
            self.payload = None;
            self.media_handles.clear();
            self.anim_player = None;
            self.target_path = None;
            self.error = None;
        }
    }

    /// Returns the active text page info `(path, current_page, total_pages)` if previewing text.
    pub fn text_page_info(&self) -> Option<(PathBuf, usize, usize)> {
        if let Some(QuickLookPayload::Text { preview, .. }) = &self.payload {
            Some((
                preview.path.clone(),
                preview.page_index,
                preview.total_pages,
            ))
        } else {
            None
        }
    }

    /// Renders the floating translucent `Lottus QuickLook` modal overlay.
    pub fn view_overlay<'a>(&'a self, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
        let tokens = *tokens;
        let progress = self.open_spring.value().clamp(0.0, 1.0);
        let backdrop_alpha = 0.56 * progress;

        let title = self
            .target_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || "Lottus QuickLook".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            );

        let header = row![
            status_badge_themed("QuickLook", BadgeTone::Accent, &tokens),
            text(title).size(16).color(tokens.text_primary),
            space::horizontal(),
            lottus_button("Abrir no Sistema", ButtonVariant::Secondary)
                .on_press(Message::QuickLookOpenExternal),
            lottus_button("Fechar (Esc)", ButtonVariant::Ghost).on_press(Message::CloseQuickLook),
        ]
        .spacing(spacing::SM)
        .align_y(Alignment::Center);

        let body: Element<'_, Message> = if self.loading {
            container(
                text("Carregando prévia instantânea fora da thread de UI...")
                    .size(14)
                    .color(tokens.text_secondary),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        } else if let Some(err) = self.error.as_deref() {
            container(
                column![
                    status_badge_themed("Erro na prévia", BadgeTone::Danger, &tokens),
                    text(err).size(13).color(tokens.text_secondary),
                ]
                .spacing(spacing::SM)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        } else if let Some(payload) = self.payload.as_ref() {
            self.view_payload(payload, &tokens)
        } else {
            space::vertical().into()
        };

        let card_width = 780.0 + 60.0 * progress;
        let card_height = 520.0 + 40.0 * progress;

        let modal_card = container(column![header, body].spacing(spacing::MD))
            .width(Length::Fixed(card_width))
            .height(Length::Fixed(card_height))
            .padding(Padding::new(spacing::LG))
            .style(move |_| container::Style {
                text_color: Some(tokens.text_primary),
                background: Some(Background::Color(with_alpha(
                    tokens.obsidian_surface,
                    (0.92 * progress).clamp(0.05, 0.94),
                ))),
                border: Border {
                    color: with_alpha(tokens.orchid_accent, 0.55 * progress),
                    width: 1.25,
                    radius: radius::LG.into(),
                },
                shadow: Shadow {
                    color: with_alpha(Color::BLACK, 0.48 * progress),
                    offset: Vector::new(0.0, 14.0),
                    blur_radius: 36.0,
                },
                snap: true,
            });

        let centered = container(mouse_area(modal_card).on_press(Message::Noop))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(Color::BLACK, backdrop_alpha))),
                ..container::Style::default()
            });

        mouse_area(centered)
            .on_press(Message::CloseQuickLook)
            .into()
    }

    fn view_payload<'a>(
        &'a self,
        payload: &'a QuickLookPayload,
        tokens: &PurpleObsidianTokens,
    ) -> Element<'a, Message> {
        match payload {
            QuickLookPayload::Media { entry, media } => {
                self.view_media_payload(entry, media, tokens)
            }
            QuickLookPayload::Text { entry, preview } => view_text_payload(entry, preview, tokens),
            QuickLookPayload::Folder(summary) => {
                let count_label = if summary.truncated {
                    format!("{}+ itens", summary.total_items)
                } else {
                    format!("{} itens", summary.total_items)
                };

                view_metadata_card(
                    summary.entry.preview_kind.icon_glyph(),
                    &summary.entry.name,
                    "Pasta de Arquivos",
                    &[
                        ("Conteúdo", count_label),
                        (
                            "Subpastas / Arquivos",
                            format!(
                                "{} pastas • {} arquivos",
                                summary.folder_count, summary.file_count
                            ),
                        ),
                        (
                            "Tamanho imediato",
                            format_byte_size(summary.immediate_bytes),
                        ),
                        ("Modificado", format_system_time(summary.entry.modified)),
                        ("Criado", format_system_time(summary.entry.created)),
                        ("Caminho", summary.entry.path.to_string_lossy().into_owned()),
                    ],
                    tokens,
                )
            }
            QuickLookPayload::MetadataOnly(entry) => view_metadata_card(
                entry.preview_kind.icon_glyph(),
                &entry.name,
                entry.preview_kind.label(),
                &[
                    (
                        "Tipo",
                        format!("{} ({})", entry.preview_kind.label(), entry.short_badge()),
                    ),
                    ("Tamanho", format_byte_size(entry.size_bytes)),
                    ("Modificado", format_system_time(entry.modified)),
                    ("Criado", format_system_time(entry.created)),
                    ("Caminho", entry.path.to_string_lossy().into_owned()),
                ],
                tokens,
            ),
        }
    }

    fn view_media_payload<'a>(
        &'a self,
        entry: &'a lottus_files_core::FileEntry,
        media: &'a lottus_view_core::DecodedMedia,
        tokens: &PurpleObsidianTokens,
    ) -> Element<'a, Message> {
        let tokens = *tokens;
        let frame_idx = self
            .anim_player
            .as_ref()
            .map_or(0, AnimationPlayer::current_frame);
        let handle = self
            .media_handles
            .get(frame_idx)
            .or_else(|| self.media_handles.first());

        let mut badges = row![
            status_badge_themed(media.metadata.format.label(), BadgeTone::Accent, &tokens),
            status_badge_themed(
                format!("{} × {}", media.metadata.width, media.metadata.height),
                BadgeTone::Neutral,
                &tokens,
            ),
            status_badge_themed(
                format_byte_size(entry.size_bytes),
                BadgeTone::Neutral,
                &tokens,
            ),
            status_badge_themed(
                media.metadata.color_profile.as_str(),
                BadgeTone::Neutral,
                &tokens,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if media.is_animated() {
            let playing = self
                .anim_player
                .as_ref()
                .is_some_and(AnimationPlayer::is_playing);
            badges = badges
                .push(status_badge_themed(
                    format!("Frame {}/{}", frame_idx + 1, media.frames.len()),
                    BadgeTone::Success,
                    &tokens,
                ))
                .push(space::horizontal())
                .push(
                    lottus_button("◀", ButtonVariant::Ghost).on_press(Message::QuickLookPrevFrame),
                )
                .push(
                    lottus_button(
                        if playing { "⏸ Pausar" } else { "▶ Animar" },
                        ButtonVariant::Secondary,
                    )
                    .on_press(Message::QuickLookTogglePlay),
                )
                .push(
                    lottus_button("▶", ButtonVariant::Ghost).on_press(Message::QuickLookNextFrame),
                );
        }

        let preview_box: Element<'a, Message> = if let Some(h) = handle {
            container(
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(iced::ContentFit::Contain),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(tokens.obsidian_deep, 0.55))),
                border: Border {
                    color: tokens.border_subtle,
                    width: 1.0,
                    radius: radius::MD.into(),
                },
                ..container::Style::default()
            })
            .into()
        } else {
            text("Sem quadros decodificados.")
                .color(tokens.text_muted)
                .into()
        };

        column![badges, preview_box]
            .spacing(spacing::SM)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn view_text_payload<'a>(
    entry: &'a lottus_files_core::FileEntry,
    preview: &'a TextPreview,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let mut bar = row![
        status_badge_themed(entry.short_badge(), BadgeTone::Accent, &tokens),
        status_badge_themed(
            format_byte_size(preview.total_bytes),
            BadgeTone::Neutral,
            &tokens,
        ),
        status_badge_themed(
            format!("Página {}/{}", preview.page_index + 1, preview.total_pages),
            BadgeTone::Neutral,
            &tokens,
        ),
        space::horizontal(),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if preview.page_index > 0 {
        bar = bar.push(
            lottus_button("← Página anterior", ButtonVariant::Ghost)
                .on_press(Message::QuickLookTextPage(preview.page_index - 1)),
        );
    }
    if preview.page_index + 1 < preview.total_pages {
        bar = bar.push(
            lottus_button("Próxima página →", ButtonVariant::Secondary)
                .on_press(Message::QuickLookTextPage(preview.page_index + 1)),
        );
    }

    let numbered: String = preview
        .content
        .lines()
        .enumerate()
        .map(|(idx, line)| format!("{:>5} │ {line}", preview.first_line + idx))
        .collect::<Vec<_>>()
        .join("\n");

    let code_box = container(
        scrollable(
            text(numbered)
                .size(12.5)
                .font(Font::MONOSPACE)
                .color(tokens.text_primary),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(12.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(tokens.obsidian_deep, 0.72))),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: radius::MD.into(),
        },
        ..container::Style::default()
    });

    column![bar, code_box]
        .spacing(spacing::SM)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_metadata_card<'a>(
    glyph: &'a str,
    title: &'a str,
    subtitle: &'a str,
    rows: &[(&'static str, String)],
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let mut details = column![
        text(glyph).size(52),
        text(title).size(18).color(tokens.text_primary),
        status_badge_themed(subtitle, BadgeTone::Accent, &tokens),
    ]
    .spacing(8)
    .align_x(Alignment::Center);

    let mut table = column![].spacing(6).width(Length::Fixed(520.0));
    for (label, value) in rows {
        table = table.push(
            row![
                text(*label)
                    .size(12.5)
                    .color(tokens.text_muted)
                    .width(Length::Fixed(150.0)),
                text(value.clone())
                    .size(12.5)
                    .color(tokens.text_primary)
                    .width(Length::Fill),
            ]
            .spacing(10),
        );
    }

    details = details.push(
        container(table)
            .padding(Padding::new(14.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(tokens.obsidian_deep, 0.52))),
                border: Border {
                    color: tokens.border_subtle,
                    width: 1.0,
                    radius: radius::MD.into(),
                },
                ..container::Style::default()
            }),
    );

    container(details)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}
