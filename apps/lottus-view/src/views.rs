//! Translucent Big Sur views for `Lottus View` (toolbar, metadata inspector, animation bar, welcome).

use iced::widget::image::FilterMethod;
use iced::widget::{column, container, row, rule, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Theme, Vector};
use lottus_core::{OS_NAME, ThemeMode};
use lottus_motion::MotionState;
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, divider_style, glass_card,
    lottus_button, radius, spacing, status_badge_themed, wallpaper_backdrop, window_traffic_lights,
    with_alpha,
};
use lottus_view_core::{PlaybackSpeed, format_byte_size};

use crate::viewport::ImageViewport;
use crate::{InspectorState, LoadedVisual, LoadingState, LottusViewApp, Message, UiChrome};

/// Renders the root `Lottus View` window over the active 4K SVG backdrop.
pub fn view_app(app: &LottusViewApp) -> Element<'_, Message> {
    let tokens = app.theme.tokens();

    let stage: Element<'_, Message> = if let Some(loaded) = app.active.as_ref() {
        view_media_stage(app, loaded, &tokens)
    } else {
        view_welcome_screen(app, &tokens)
    };

    let overlay_layer: Element<'_, Message> = match app.chrome {
        UiChrome::Full => view_full_chrome(app, stage, &tokens),
        UiChrome::Clean => view_clean_chrome(stage, &tokens),
    };

    wallpaper_backdrop(
        &app.wallpapers,
        app.backdrop_wallpaper,
        app.theme.light_factor(),
        overlay_layer,
    )
}

fn view_full_chrome<'a>(
    app: &'a LottusViewApp,
    stage: Element<'a, Message>,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut main_col = column![view_top_toolbar(app, tokens), stage]
        .spacing(spacing::SM)
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(loaded) = app.active.as_ref()
        && loaded.player.is_animated()
    {
        main_col = main_col.push(view_animation_bar(loaded, tokens));
    }

    main_col = main_col.push(view_bottom_status_bar(app, tokens));

    container(main_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::new(12.0))
        .into()
}

fn view_clean_chrome<'a>(
    stage: Element<'a, Message>,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let restore_btn = container(
        lottus_button("Mostrar UI (H)", ButtonVariant::Secondary)
            .on_press(Message::ToggleCleanMode),
    )
    .width(Length::Fill)
    .padding(Padding::new(14.0))
    .align_x(Alignment::End)
    .align_y(Alignment::Start);

    let subtle_canvas = container(stage)
        .width(Length::Fill)
        .height(Length::Fill)
        .style({
            let bg = with_alpha(tokens.obsidian_deep, 0.72);
            move |_theme: &Theme| container::Style {
                background: Some(Background::Color(bg)),
                border: Border::default(),
                shadow: Shadow::default(),
                text_color: None,
                snap: true,
            }
        });

    stack![subtle_canvas, restore_btn]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_media_stage<'a>(
    app: &'a LottusViewApp,
    loaded: &'a LoadedVisual,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let handle = loaded.active_handle();
    let viewport = ImageViewport::new(
        handle,
        loaded.media.metadata.width,
        loaded.media.metadata.height,
        app.zoom.value(),
        app.pan.value()[0],
        app.pan.value()[1],
        app.rotation.value(),
        app.filter_method,
        Message::Viewport,
    );

    let canvas_box = container(viewport)
        .width(Length::Fill)
        .height(Length::Fill)
        .style({
            let tokens = *tokens;
            let bg = if tokens.is_light() {
                with_alpha(tokens.obsidian_surface, 0.42)
            } else {
                with_alpha(tokens.obsidian_deep, 0.62)
            };
            move |_theme: &Theme| container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    color: tokens.border_subtle,
                    width: 1.0,
                    radius: radius::LG.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(tokens.text_primary),
                snap: true,
            }
        });

    let mut stage_layers = stack![canvas_box].width(Length::Fill).height(Length::Fill);

    if app.chrome == UiChrome::Full && app.inspector == InspectorState::Visible {
        let inspector_overlay = container(view_metadata_panel(app, loaded, tokens))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding::new(14.0))
            .align_x(Alignment::End)
            .align_y(Alignment::Start);
        stage_layers = stage_layers.push(inspector_overlay);
    }

    stage_layers.into()
}

fn view_top_toolbar<'a>(
    app: &'a LottusViewApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let has_media = app.active.is_some();
    let has_nav = app.navigator.len() > 1;

    let title_label = app.active.as_ref().map_or_else(
        || format!("{OS_NAME} View"),
        |v| v.media.metadata.file_name.clone(),
    );

    let mut prev_btn = lottus_button("←", ButtonVariant::Secondary);
    let mut next_btn = lottus_button("→", ButtonVariant::Secondary);
    if has_nav {
        prev_btn = prev_btn.on_press(Message::PrevMedia);
        next_btn = next_btn.on_press(Message::NextMedia);
    }

    let filter_label = match app.filter_method {
        FilterMethod::Linear => "Filtro: Linear",
        FilterMethod::Nearest => "Filtro: Pixel (Nearest)",
    };

    let zoom_pct = (app.zoom.target() * 100.0).round();
    let mode = app.theme.mode();

    let mut left_group = row![
        window_traffic_lights(),
        text(title_label).size(15).color(tokens.text_primary),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if let Some(pos) = app.navigator.position_label() {
        left_group = left_group.push(status_badge_themed(pos, BadgeTone::Accent, tokens));
    }

    let mut zoom_out = lottus_button("-", ButtonVariant::Ghost);
    let mut fit_btn = lottus_button(format!("{zoom_pct:.0}%"), ButtonVariant::Secondary);
    let mut zoom_in = lottus_button("+", ButtonVariant::Ghost);
    let mut rot_left = lottus_button("↺", ButtonVariant::Ghost);
    let mut rot_right = lottus_button("↻", ButtonVariant::Ghost);
    if has_media {
        zoom_out = zoom_out.on_press(Message::ZoomOut);
        fit_btn = fit_btn.on_press(Message::ResetView);
        zoom_in = zoom_in.on_press(Message::ZoomIn);
        rot_left = rot_left.on_press(Message::RotateLeft);
        rot_right = rot_right.on_press(Message::RotateRight);
    }

    let controls = row![
        left_group,
        space::horizontal(),
        prev_btn,
        next_btn,
        lottus_button("Abrir Arquivo", ButtonVariant::Primary).on_press(Message::OpenFileDialog),
        lottus_button("Pasta", ButtonVariant::Secondary).on_press(Message::OpenFolderDialog),
        zoom_out,
        fit_btn,
        zoom_in,
        lottus_button(filter_label, ButtonVariant::Secondary).on_press(Message::ToggleFilter),
        rot_left,
        rot_right,
        lottus_button(
            if mode == ThemeMode::Dark {
                "☀"
            } else {
                "☾"
            },
            ButtonVariant::Ghost,
        )
        .on_press(Message::ToggleTheme),
        lottus_button(
            "Info (I)",
            if app.inspector == InspectorState::Visible {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            },
        )
        .on_press(Message::ToggleInspector),
        lottus_button("Limpo (H)", ButtonVariant::Ghost).on_press(Message::ToggleCleanMode),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    glass_card(controls, CardElevation::Elevated)
        .padding(Padding::from([8, 12]))
        .width(Length::Fill)
        .into()
}

fn view_metadata_panel<'a>(
    app: &'a LottusViewApp,
    loaded: &'a LoadedVisual,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let meta = &loaded.media.metadata;
    let decode_ms = meta.decode_time.as_secs_f64() * 1_000.0;
    let cache_items = app.loader.cache().len();
    let cache_bytes = u64::try_from(app.loader.cache().total_bytes()).unwrap_or(u64::MAX);

    let mut rows = column![
        row![
            text("Metadados").size(15).color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(meta.format.label(), BadgeTone::Accent, tokens),
        ]
        .align_y(Alignment::Center),
        rule::horizontal(1).style(divider_style),
        meta_row("Arquivo", meta.file_name.clone(), tokens),
        meta_row("Resolução", meta.resolution_label(), tokens),
        meta_row("Tamanho", meta.file_size_label(), tokens),
        meta_row("Cor / Prof.", meta.color_profile.clone(), tokens),
        meta_row("Decodificador", meta.decoder_backend.clone(), tokens),
        meta_row("Tempo decode", format!("{decode_ms:.2} ms"), tokens),
        meta_row(
            "Filtro GPU",
            match app.filter_method {
                FilterMethod::Linear => "Linear (Suave)".to_owned(),
                FilterMethod::Nearest => "Nearest (Pixel Art)".to_owned(),
            },
            tokens,
        ),
        meta_row(
            "Cache VRAM/RAM",
            format!("{cache_items} itens · {}", format_byte_size(cache_bytes)),
            tokens,
        ),
    ]
    .spacing(7);

    if meta.is_animated {
        let fps_text = meta
            .nominal_fps
            .map_or_else(|| "—".to_owned(), |fps| format!("{fps:.1} FPS"));
        let dur_ms = meta.total_duration.as_millis();
        rows = rows
            .push(rule::horizontal(1).style(divider_style))
            .push(meta_row(
                "Frames",
                format!(
                    "{} / {}",
                    loaded.player.current_frame() + 1,
                    meta.frame_count
                ),
                tokens,
            ))
            .push(meta_row("FPS nominal", fps_text, tokens))
            .push(meta_row("Duração loop", format!("{dur_ms} ms"), tokens));
    }

    let tokens_copy = *tokens;
    container(rows)
        .width(292)
        .padding(Padding::new(14.0))
        .style(move |_theme: &Theme| container::Style {
            text_color: Some(tokens_copy.text_primary),
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_surface,
                if tokens_copy.is_light() { 0.88 } else { 0.84 },
            ))),
            border: Border {
                color: tokens_copy.border_strong,
                width: 1.0,
                radius: radius::LG.into(),
            },
            shadow: Shadow {
                color: tokens_copy.shadow_ambient,
                offset: Vector::new(0.0, 12.0),
                blur_radius: 28.0,
            },
            snap: true,
        })
        .into()
}

fn meta_row<'a>(
    label: &'a str,
    value: String,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    row![
        text(label).size(12).color(tokens.text_muted),
        space::horizontal(),
        text(value).size(12).color(tokens.text_primary),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn view_animation_bar<'a>(
    loaded: &'a LoadedVisual,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let is_playing = loaded.player.is_playing();
    let frame_idx = loaded.player.current_frame();
    let total = loaded.player.frame_count().max(1);
    let current_speed = loaded.player.speed();

    #[allow(clippy::cast_precision_loss)]
    let progress = ((frame_idx + 1) as f32 / total as f32).clamp(0.0, 1.0);
    let fill_w = (progress * 180.0).clamp(6.0, 180.0);

    let tokens_copy = *tokens;
    let progress_bar = container(container(text("")).width(fill_w).height(6).style(
        move |_theme: &Theme| container::Style {
            background: Some(Background::Color(tokens_copy.amethyst_primary)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        },
    ))
    .width(180)
    .height(6)
    .style(move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.orchid_accent,
            0.22,
        ))),
        border: Border {
            color: tokens_copy.border_subtle,
            width: 1.0,
            radius: radius::PILL.into(),
        },
        shadow: Shadow::default(),
        text_color: None,
        snap: true,
    });

    let mut speed_row = row![].spacing(4);
    for speed in PlaybackSpeed::ALL {
        let variant = if speed == current_speed {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Ghost
        };
        speed_row = speed_row
            .push(lottus_button(speed.label(), variant).on_press(Message::SetSpeed(speed)));
    }

    let content = row![
        lottus_button(
            if is_playing {
                "Pausar (Espaço)"
            } else {
                "Reproduzir (Espaço)"
            },
            ButtonVariant::Primary,
        )
        .on_press(Message::TogglePlayPause),
        lottus_button("◄ Frame (,)", ButtonVariant::Secondary).on_press(Message::StepPrevFrame),
        lottus_button("Frame (.) ►", ButtonVariant::Secondary).on_press(Message::StepNextFrame),
        status_badge_themed(
            format!("Frame {} / {total}", frame_idx + 1),
            BadgeTone::Accent,
            tokens,
        ),
        progress_bar,
        space::horizontal(),
        speed_row,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    glass_card(content, CardElevation::Elevated)
        .padding(Padding::from([8, 12]))
        .width(Length::Fill)
        .into()
}

fn view_bottom_status_bar<'a>(
    app: &'a LottusViewApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let metrics = app.clock.metrics();
    let ticks_active = app.needs_frame_ticks();

    let perf_badge = if ticks_active && metrics.state == MotionState::Animating {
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

    let status_text = match &app.loading {
        LoadingState::Idle => app.status_message.clone(),
        LoadingState::Loading(label) => format!("Decodificando em background: {label}..."),
        LoadingState::Error(err) => format!("Erro: {err}"),
    };

    let status_color = match &app.loading {
        LoadingState::Error(_) => tokens.danger,
        _ => tokens.text_secondary,
    };

    let bar = row![
        perf_badge,
        text(status_text).size(12).color(status_color),
        space::horizontal(),
        text("←/→ Navegar · Scroll Zoom · Arrastar Pan · R Girar · 0/F Fit · Espaço Play · ,/. Frame · I Info · H Limpo")
            .size(11)
            .color(tokens.text_muted),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center);

    glass_card(bar, CardElevation::Subtle)
        .padding(Padding::from([6, 12]))
        .width(Length::Fill)
        .into()
}

fn view_welcome_screen<'a>(
    app: &'a LottusViewApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let error_banner: Option<Element<'a, Message>> = match &app.loading {
        LoadingState::Error(err) => Some(status_badge_themed(
            format!("Falha ao abrir: {err}"),
            BadgeTone::Danger,
            tokens,
        )),
        LoadingState::Loading(label) => Some(status_badge_themed(
            format!("Decodificando {label}..."),
            BadgeTone::Accent,
            tokens,
        )),
        LoadingState::Idle => None,
    };

    let mut card_content = column![
        row![
            status_badge_themed("Lottus View · Etapa 2.1", BadgeTone::Accent, tokens),
            status_badge_themed("zune-image SIMD", BadgeTone::Success, tokens),
            status_badge_themed("165Hz wgpu", BadgeTone::Neutral, tokens),
        ]
        .spacing(spacing::XS),
        text("Visualizador Instantâneo de Fotos & GIFs")
            .size(26)
            .color(tokens.text_primary),
        text(
            "Abra qualquer JPEG, PNG, BMP, GIF ou WebP animado com decodificação assíncrona \
             fora da thread de UI, pré-carregamento da pasta e zoom/pan físico a 165Hz.",
        )
        .size(14)
        .color(tokens.text_secondary),
        row![
            lottus_button("Abrir Arquivo...", ButtonVariant::Primary)
                .on_press(Message::OpenFileDialog),
            lottus_button("Abrir Pasta...", ButtonVariant::Secondary)
                .on_press(Message::OpenFolderDialog),
            lottus_button("Carregar Demo Animada (GIF)", ButtonVariant::Ghost)
                .on_press(Message::LoadDemoGif),
        ]
        .spacing(spacing::SM),
        text("Dica: você também pode arrastar e soltar uma imagem diretamente nesta janela.")
            .size(12)
            .color(tokens.text_muted),
    ]
    .spacing(14);

    if let Some(banner) = error_banner {
        card_content = card_content.push(banner);
    }

    let hero = glass_card(card_content, CardElevation::Accent).max_width(680);

    container(hero)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}
