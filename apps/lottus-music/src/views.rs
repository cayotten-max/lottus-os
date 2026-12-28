//! Full Big Sur Purple views for `Lottus Music` (Now Playing, Queue, Albums, Folders).

use iced::widget::{button, column, container, row, rule, scrollable, slider, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Theme};
use lottus_core::{MediaPlaybackState, OS_NAME, ThemeMode};
use lottus_motion::MotionState;
use lottus_music_core::{format_duration, group_by_albums, group_by_folders};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, big_sur_sidebar,
    color_from_core, divider_style, glass_card, glass_scrollable_style, lottus_button, radius,
    sidebar_section_title_themed, spacing, status_badge_themed, wallpaper_backdrop,
    window_traffic_lights, with_alpha,
};

use crate::mini_view::{themed_slider_style, view_cover_art, view_mini_player};
use crate::{LottusMusicApp, Message, MusicTab, PlayerViewMode};

/// Renders the root `Lottus Music` interface with subtle dynamic cover-art tinting.
pub fn view_app(app: &LottusMusicApp) -> Element<'_, Message> {
    let tokens = app.theme.tokens();
    let cover_tint = color_from_core(app.cover_tint.value_core());

    let content: Element<'_, Message> = match app.view_mode {
        PlayerViewMode::Mini => view_mini_player(app, &tokens),
        PlayerViewMode::Full => view_full_player(app, &tokens, cover_tint),
    };

    // Subtle atmospheric tint derived from the active album cover art (animated at 165Hz).
    let tint_veil = container(space())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(with_alpha(
                cover_tint,
                if tokens.is_light() { 0.08 } else { 0.12 },
            ))),
            border: Border::default(),
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let layered = stack![tint_veil, content]
        .width(Length::Fill)
        .height(Length::Fill);

    wallpaper_backdrop(
        &app.wallpapers,
        app.backdrop_wallpaper,
        app.theme.light_factor(),
        layered,
    )
}

fn view_full_player<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
    cover_tint: Color,
) -> Element<'a, Message> {
    let sidebar = view_sidebar(app, tokens);

    let tab_body = match app.active_tab {
        MusicTab::Queue => view_queue_tab(app, tokens),
        MusicTab::Albums => view_albums_tab(app, tokens),
        MusicTab::Folders => view_folders_tab(app, tokens),
    };

    let tab_scroll = scrollable(container(tab_body).padding(Padding {
        top: 4.0,
        right: 10.0,
        bottom: 12.0,
        left: 0.0,
    }))
    .height(Length::Fill)
    .style(glass_scrollable_style);

    let right_pane = column![
        view_top_bar(app, tokens),
        view_now_playing_card(app, tokens, cover_tint),
        rule::horizontal(1).style(divider_style),
        tab_scroll,
        view_footer_bar(app, tokens),
    ]
    .spacing(12)
    .width(Length::Fill)
    .height(Length::Fill);

    container(
        row![sidebar, right_pane]
            .spacing(spacing::MD)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(spacing::MD))
    .into()
}

fn view_sidebar<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let header = column![
        window_traffic_lights(),
        column![
            text(format!("{OS_NAME} Music"))
                .size(19)
                .color(tokens.text_primary),
            text("Áudio Nativo Rust · 165Hz")
                .size(12)
                .color(tokens.amethyst_primary),
        ]
        .spacing(2),
    ]
    .spacing(12);

    let albums_count = group_by_albums(&app.library).len();
    let folders_count = group_by_folders(&app.library).len();

    let nav = column![
        sidebar_section_title_themed("BIBLIOTECA", tokens),
        stack![
            view_sidebar_pill(app, tokens),
            column![
                sidebar_nav_btn(
                    "▶",
                    "Fila de Reprodução",
                    Some(app.queue.len().to_string()),
                    app.active_tab == MusicTab::Queue,
                    tokens,
                    Message::SelectTab(MusicTab::Queue),
                ),
                sidebar_nav_btn(
                    "◉",
                    "Álbuns",
                    Some(albums_count.to_string()),
                    app.active_tab == MusicTab::Albums,
                    tokens,
                    Message::SelectTab(MusicTab::Albums),
                ),
                sidebar_nav_btn(
                    "◫",
                    "Pastas",
                    Some(folders_count.to_string()),
                    app.active_tab == MusicTab::Folders,
                    tokens,
                    Message::SelectTab(MusicTab::Folders),
                ),
            ]
            .spacing(6),
        ],
        sidebar_section_title_themed("IMPORTAR", tokens),
        column![
            lottus_button("Abrir Músicas...", ButtonVariant::Primary)
                .width(Length::Fill)
                .on_press(Message::OpenFilesDialog),
            lottus_button("Abrir Pasta...", ButtonVariant::Secondary)
                .width(Length::Fill)
                .on_press(Message::OpenFolderDialog),
            lottus_button("Faixa Demo (WAV)", ButtonVariant::Ghost)
                .width(Length::Fill)
                .on_press(Message::LoadDemoTrack),
        ]
        .spacing(8),
    ]
    .spacing(8);

    let snap = &app.engine_snapshot;
    let footer = glass_card(
        column![
            text("SAÍDA DE ÁUDIO").size(11).color(tokens.text_muted),
            text(&snap.output_device)
                .size(12)
                .color(tokens.text_primary),
            row![
                status_badge_themed(
                    format!("{:?}", snap.backend_kind),
                    BadgeTone::Accent,
                    tokens
                ),
                status_badge_themed(
                    format!("{:.1} kHz", f64::from(snap.output_sample_rate_hz) / 1_000.0),
                    BadgeTone::Neutral,
                    tokens,
                ),
            ]
            .spacing(spacing::XS),
        ]
        .spacing(6),
        CardElevation::Subtle,
    )
    .width(Length::Fill);

    big_sur_sidebar(header, nav, footer).into()
}

fn view_sidebar_pill<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let y = app.sidebar_y.value().max(0.0);

    let pill = container(
        row![
            container(text(""))
                .width(3)
                .height(18)
                .style(move |_theme: &Theme| container::Style {
                    background: Some(Background::Color(tokens.amethyst_primary)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: radius::PILL.into(),
                    },
                    shadow: Shadow::default(),
                    text_color: None,
                    snap: true,
                }),
            space::horizontal(),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .height(40)
    .padding(Padding::from([0, 10]))
    .style(move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens.amethyst_primary,
            if tokens.is_light() { 0.16 } else { 0.25 },
        ))),
        border: Border {
            color: with_alpha(tokens.orchid_accent, 0.40),
            width: 1.0,
            radius: radius::SM.into(),
        },
        shadow: Shadow::default(),
        text_color: None,
        snap: true,
    });

    container(pill)
        .width(Length::Fill)
        .padding(Padding {
            top: y,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into()
}

fn sidebar_nav_btn<'a>(
    glyph: &'a str,
    label: &'a str,
    count: Option<String>,
    selected: bool,
    tokens: &PurpleObsidianTokens,
    on_press: Message,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let glyph_color = if selected {
        tokens.amethyst_primary
    } else {
        tokens.text_secondary
    };

    let mut content = row![
        space::horizontal().width(6),
        text(glyph).size(13).color(glyph_color),
        text(label).size(14),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if let Some(tag) = count {
        content = content.push(text(tag).size(11).color(tokens.text_muted));
    }

    button(content)
        .width(Length::Fill)
        .height(40)
        .padding(Padding::from([0, 10]))
        .on_press(on_press)
        .style(move |_theme: &Theme, status| {
            let bg = match status {
                button::Status::Hovered if !selected => {
                    Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.10)))
                }
                _ => None,
            };
            button::Style {
                background: bg,
                text_color: if selected {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                },
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius::SM.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

fn view_top_bar<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mode = app.theme.mode();

    row![
        column![
            text(app.active_tab.title())
                .size(24)
                .color(tokens.text_primary),
            text("Arraste músicas ou pastas diretamente para a janela para adicionar à fila.")
                .size(12)
                .color(tokens.text_secondary),
        ]
        .spacing(2),
        space::horizontal(),
        lottus_button("Mini Player (M)", ButtonVariant::Secondary)
            .on_press(Message::ToggleMiniPlayer),
        lottus_button(
            if mode == ThemeMode::Dark {
                "☀ Light"
            } else {
                "☾ Dark"
            },
            ButtonVariant::Ghost,
        )
        .on_press(Message::ToggleTheme),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
    .into()
}

fn view_now_playing_card<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
    cover_tint: Color,
) -> Element<'a, Message> {
    let snap = &app.engine_snapshot;
    let is_playing = snap.state == MediaPlaybackState::Playing;

    let (title, subtitle, quality_badge, rg_badge) = app.queue.current_track().map_or_else(
        || {
            (
                "Pronto para tocar".to_owned(),
                "Selecione arquivos FLAC, WAV, MP3, OGG, M4A ou teste a Faixa Demo.".to_owned(),
                "symphonia 0.6 · ringbuf".to_owned(),
                None,
            )
        },
        |t| {
            let rg = t.replay_gain_db.map(|db| format!("RG {db:+.1} dB"));
            (
                t.title.clone(),
                format!("{} — {}", t.artist, t.album),
                t.quality_label(),
                rg,
            )
        },
    );

    let mut badges = row![status_badge_themed(
        quality_badge,
        BadgeTone::Accent,
        tokens
    )]
    .spacing(spacing::XS);
    if let Some(rg_text) = rg_badge {
        badges = badges.push(status_badge_themed(
            rg_text,
            if snap.normalize_replay_gain {
                BadgeTone::Success
            } else {
                BadgeTone::Neutral
            },
            tokens,
        ));
    }

    let progress = app.progress_visual.value().clamp(0.0, 1.0);
    let seek_bar = row![
        text(format_duration(snap.position))
            .size(12)
            .color(tokens.text_secondary),
        slider(0.0..=1.0, progress, Message::SeekFraction)
            .step(0.001_f32)
            .width(Length::Fill)
            .style(move |theme, status| themed_slider_style(theme, status, cover_tint)),
        text(format_duration(app.active_duration()))
            .size(12)
            .color(tokens.text_muted),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let transport = view_transport_row(app, is_playing, cover_tint, tokens);

    let card_body = row![
        view_cover_art(app, 112.0, cover_tint, tokens),
        column![
            badges,
            text(title).size(20).color(tokens.text_primary),
            text(subtitle).size(13).color(tokens.text_secondary),
            seek_bar,
            transport,
        ]
        .spacing(8)
        .width(Length::Fill),
    ]
    .spacing(spacing::MD)
    .align_y(Alignment::Center);

    glass_card(card_body, CardElevation::Accent)
        .width(Length::Fill)
        .into()
}

fn view_transport_row<'a>(
    app: &'a LottusMusicApp,
    is_playing: bool,
    cover_tint: Color,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let snap = &app.engine_snapshot;
    let vol_pct = (snap.volume * 100.0).round();

    row![
        lottus_button(
            "Shuffle",
            if app.queue.is_shuffle() {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            },
        )
        .on_press(Message::ToggleShuffle),
        lottus_button("⏮", ButtonVariant::Secondary).on_press(Message::PrevTrack),
        lottus_button(
            if is_playing {
                "⏸ Pausar"
            } else {
                "▶ Reproduzir"
            },
            ButtonVariant::Primary,
        )
        .on_press(Message::TogglePlayPause),
        lottus_button("⏭", ButtonVariant::Secondary).on_press(Message::NextTrack),
        lottus_button(
            app.queue.repeat_mode().label(),
            if app.queue.repeat_mode() == lottus_music_core::RepeatMode::Off {
                ButtonVariant::Ghost
            } else {
                ButtonVariant::Secondary
            },
        )
        .on_press(Message::CycleRepeat),
        lottus_button(
            if snap.normalize_replay_gain {
                "ReplayGain: ON"
            } else {
                "ReplayGain: OFF"
            },
            if snap.normalize_replay_gain {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            },
        )
        .on_press(Message::ToggleReplayGain),
        space::horizontal(),
        lottus_button(if snap.muted { "🔇" } else { "🔊" }, ButtonVariant::Ghost,)
            .on_press(Message::ToggleMute),
        slider(0.0..=1.0, snap.volume, Message::VolumeChanged)
            .step(0.01_f32)
            .width(108)
            .style(move |theme, status| themed_slider_style(theme, status, cover_tint)),
        text(format!("{vol_pct:.0}%"))
            .size(12)
            .color(tokens.text_muted),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn view_queue_tab<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    if app.queue.is_empty() {
        return glass_card(
            column![
                text("A fila de reprodução está vazia")
                    .size(16)
                    .color(tokens.text_primary),
                text("Use \"Abrir Músicas\", \"Abrir Pasta\", arraste arquivos para cá ou clique em \"Faixa Demo (WAV)\".")
                    .size(13)
                    .color(tokens.text_secondary),
            ]
            .spacing(6),
            CardElevation::Subtle,
        )
        .width(Length::Fill)
        .into();
    }

    let active_idx = app.queue.current_index();
    let total = app.queue.len();
    let mut list = column![].spacing(6).width(Length::Fill);

    for (idx, track) in app.queue.tracks().iter().enumerate() {
        let is_current = active_idx == Some(idx);

        let mut up_btn = lottus_button("↑", ButtonVariant::Ghost);
        if idx > 0 {
            up_btn = up_btn.on_press(Message::MoveQueueItem(idx, idx - 1));
        }

        let mut down_btn = lottus_button("↓", ButtonVariant::Ghost);
        if idx + 1 < total {
            down_btn = down_btn.on_press(Message::MoveQueueItem(idx, idx + 1));
        }

        let row_content = row![
            lottus_button(
                if is_current { "▶" } else { "♪" },
                if is_current {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::PlayQueueIndex(idx)),
            column![
                text(&track.title).size(14).color(tokens.text_primary),
                text(format!("{} · {}", track.artist, track.album))
                    .size(12)
                    .color(tokens.text_secondary),
            ]
            .spacing(2),
            space::horizontal(),
            status_badge_themed(&track.format_label, BadgeTone::Neutral, tokens),
            text(format_duration(track.duration))
                .size(12)
                .color(tokens.text_muted),
            up_btn,
            down_btn,
            lottus_button("✕", ButtonVariant::Ghost).on_press(Message::RemoveQueueIndex(idx)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        list = list.push(
            glass_card(
                row_content,
                if is_current {
                    CardElevation::Elevated
                } else {
                    CardElevation::Subtle
                },
            )
            .padding(Padding::from([8, 12]))
            .width(Length::Fill),
        );
    }

    list.into()
}

fn view_albums_tab<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let albums = group_by_albums(&app.library);
    if albums.is_empty() {
        return glass_card(
            text("Nenhum álbum indexado ainda. Abra uma pasta de músicas para agrupar álbuns automaticamente.")
                .size(13)
                .color(tokens.text_secondary),
            CardElevation::Subtle,
        )
        .width(Length::Fill)
        .into();
    }

    let mut col = column![].spacing(8).width(Length::Fill);
    for album in albums {
        let count = album.track_indices.len();
        let album_name = album.album.clone();
        col = col.push(
            glass_card(
                row![
                    column![
                        text(album.album).size(15).color(tokens.text_primary),
                        text(album.artist).size(12).color(tokens.text_secondary),
                    ]
                    .spacing(2),
                    space::horizontal(),
                    status_badge_themed(format!("{count} faixas"), BadgeTone::Accent, tokens),
                    lottus_button("Tocar Álbum", ButtonVariant::Secondary)
                        .on_press(Message::PlayAlbum(album_name)),
                ]
                .spacing(spacing::SM)
                .align_y(Alignment::Center),
                CardElevation::Elevated,
            )
            .padding(Padding::from([10, 14]))
            .width(Length::Fill),
        );
    }

    col.into()
}

fn view_folders_tab<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let folders = group_by_folders(&app.library);
    if folders.is_empty() {
        return glass_card(
            text("Nenhuma pasta indexada ainda. Use \"Abrir Pasta...\" na barra lateral.")
                .size(13)
                .color(tokens.text_secondary),
            CardElevation::Subtle,
        )
        .width(Length::Fill)
        .into();
    }

    let mut col = column![].spacing(8).width(Length::Fill);
    for folder in folders {
        let count = folder.track_indices.len();
        let dir = folder.directory.clone();
        col = col.push(
            glass_card(
                row![
                    column![
                        text(folder.name).size(15).color(tokens.text_primary),
                        text(folder.directory.display().to_string())
                            .size(11)
                            .color(tokens.text_muted),
                    ]
                    .spacing(2),
                    space::horizontal(),
                    status_badge_themed(format!("{count} faixas"), BadgeTone::Neutral, tokens),
                    lottus_button("Tocar Pasta", ButtonVariant::Secondary)
                        .on_press(Message::PlayFolder(dir)),
                ]
                .spacing(spacing::SM)
                .align_y(Alignment::Center),
                CardElevation::Elevated,
            )
            .padding(Padding::from([10, 14]))
            .width(Length::Fill),
        );
    }

    col.into()
}

fn view_footer_bar<'a>(
    app: &'a LottusMusicApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let metrics = app.clock.metrics();
    let ticks = app.needs_frame_ticks();

    let perf_badge = if ticks && metrics.state == MotionState::Animating {
        status_badge_themed(
            format!("{:.0} FPS · {:.2} ms", metrics.fps, metrics.frametime_ms),
            if metrics.within_budget {
                BadgeTone::Success
            } else {
                BadgeTone::Warning
            },
            tokens,
        )
    } else {
        status_badge_themed("Idle · 0% GPU redraw", BadgeTone::Neutral, tokens)
    };

    let status_text = app
        .engine_snapshot
        .last_error
        .as_deref()
        .unwrap_or(&app.status_message);

    glass_card(
        row![
            perf_badge,
            status_badge_themed(
                app.engine.media_controls_backend(),
                BadgeTone::Neutral,
                tokens,
            ),
            text(status_text).size(12).color(tokens.text_secondary),
            space::horizontal(),
            text("Espaço Play/Pause · ←/→ Faixa · M Mini Player · S Shuffle · R Repetir · T Tema")
                .size(11)
                .color(tokens.text_muted),
        ]
        .spacing(spacing::SM)
        .align_y(Alignment::Center),
        CardElevation::Subtle,
    )
    .padding(Padding::from([6, 12]))
    .width(Length::Fill)
    .into()
}
