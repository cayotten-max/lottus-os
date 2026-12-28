//! Translucent Big Sur Purple configuration sidebar for `LottusFPS`.

use iced::widget::{column, container, row, scrollable, slider, space, text};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use lottus_fps_core::{
    FrameLoadScenario, MAX_OVERLAY_OPACITY, MAX_OVERLAY_SCALE, MIN_OVERLAY_OPACITY,
    MIN_OVERLAY_SCALE, MetricToggle, OverlayCorner, OverlayLayout, OverlayThemeStyle,
};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, PurpleObsidianTokens, WallpaperId, big_sur_sidebar,
    glass_scrollable_style, glass_toggle, lottus_button, radius, sidebar_section_title_themed,
    spacing, status_badge_themed, window_traffic_lights, with_alpha,
};

use crate::{LottusFpsApp, Message, StageBackdrop};

const SIDEBAR_WIDTH: f32 = 340.0;

/// Renders the left translucent Big Sur configuration panel for `LottusFPS`.
pub fn view_config_sidebar<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let gpu_badge = app.latest_sample.as_ref().map_or_else(
        || status_badge_themed("Detectando GPU...", BadgeTone::Neutral, tokens),
        |sample| {
            status_badge_themed(
                sample.gpu_source.badge_label(),
                if sample.gpu_source.is_real_nvml() {
                    BadgeTone::Success
                } else {
                    BadgeTone::Warning
                },
                tokens,
            )
        },
    );

    let gpu_state_badge = if app.needs_frame_ticks() {
        status_badge_themed("165Hz Ativo", BadgeTone::Accent, tokens)
    } else {
        status_badge_themed("GPU Idle", BadgeTone::Success, tokens)
    };

    let header = column![
        row![
            window_traffic_lights(),
            space::horizontal(),
            gpu_state_badge
        ]
        .align_y(Alignment::Center),
        row![
            text("LottusFPS").size(19).color(tokens.text_primary),
            space::horizontal(),
            gpu_badge,
        ]
        .align_y(Alignment::Center),
        text("Overlay Base • RTX 3060 + Xeon")
            .size(11.5)
            .color(tokens.text_muted),
    ]
    .spacing(6);

    let controls = scrollable(
        column![
            view_preset_section(app, tokens),
            view_style_and_sliders(app, tokens),
            view_corner_section(app, tokens),
            view_metrics_toggles(app, tokens),
            view_scenario_section(app, tokens),
            view_stage_backdrop_section(app, tokens),
        ]
        .spacing(spacing::MD)
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 12.0,
            left: 0.0,
        }),
    )
    .height(Length::Fill)
    .style(glass_scrollable_style);

    let footer = container(
        text("Atalhos: O (HUD Compacto) • Esc (Voltar) • Espaço (Pausar)")
            .size(10.5)
            .color(tokens.text_muted),
    )
    .padding(Padding::from([6.0, 8.0]))
    .width(Length::Fill)
    .style({
        let t = *tokens;
        move |_| container::Style {
            background: Some(Background::Color(with_alpha(t.obsidian_deep, 0.45))),
            border: Border {
                color: t.border_subtle,
                width: 1.0,
                radius: radius::SM.into(),
            },
            ..container::Style::default()
        }
    });

    big_sur_sidebar(header, controls, footer)
        .width(SIDEBAR_WIDTH)
        .into()
}

fn view_preset_section<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut list = column![sidebar_section_title_themed("PRESETS DE HUD", tokens)].spacing(6);
    for layout in OverlayLayout::ALL {
        let active = app.config.layout == layout;
        let variant = if active {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        list = list.push(
            lottus_button(
                format!("{} — {}", layout.label(), layout.subtitle()),
                variant,
            )
            .on_press(Message::SelectPreset(layout))
            .width(Length::Fill),
        );
    }
    list.into()
}

fn view_style_and_sliders<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let mut style_row = row![].spacing(6);
    for style in OverlayThemeStyle::ALL {
        let active = app.config.style == style;
        let short = match style {
            OverlayThemeStyle::AmoledBlackGlass => "AMOLED Black",
            OverlayThemeStyle::PurpleObsidianGlass => "Purple Obsidian",
        };
        style_row = style_row.push(
            lottus_button(
                short,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::SelectStyle(style))
            .width(Length::Fill),
        );
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let opacity_pct = (app.config.opacity * 100.0).round() as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let scale_pct = (app.config.scale * 100.0).round() as u32;

    let opacity_slider = slider(
        MIN_OVERLAY_OPACITY..=MAX_OVERLAY_OPACITY,
        app.config.opacity,
        Message::OpacityChanged,
    )
    .step(0.02_f32)
    .style(move |_, status| fps_slider_style(&tokens_copy, status));

    let scale_slider = slider(
        MIN_OVERLAY_SCALE..=MAX_OVERLAY_SCALE,
        app.config.scale,
        Message::ScaleChanged,
    )
    .step(0.05_f32)
    .style(move |_, status| fps_slider_style(&tokens_copy, status));

    column![
        sidebar_section_title_themed("ESTILO DO OVERLAY", tokens),
        style_row,
        row![
            text("Opacidade").size(12).color(tokens.text_secondary),
            space::horizontal(),
            text(format!("{opacity_pct}%"))
                .size(12)
                .color(tokens.text_primary),
        ],
        opacity_slider,
        row![
            text("Escala do HUD").size(12).color(tokens.text_secondary),
            space::horizontal(),
            text(format!("{scale_pct}%"))
                .size(12)
                .color(tokens.text_primary),
        ],
        scale_slider,
    ]
    .spacing(6)
    .into()
}

fn view_corner_section<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let corner_btn = |corner: OverlayCorner| {
        let active = app.config.corner == corner;
        lottus_button(
            corner.short_label(),
            if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
        )
        .on_press(Message::SelectCorner(corner))
        .width(Length::Fill)
    };

    column![
        sidebar_section_title_themed("POSIÇÃO NA TELA", tokens),
        row![
            corner_btn(OverlayCorner::TopLeft),
            corner_btn(OverlayCorner::TopRight),
        ]
        .spacing(6),
        row![
            corner_btn(OverlayCorner::BottomLeft),
            corner_btn(OverlayCorner::BottomRight),
        ]
        .spacing(6),
    ]
    .spacing(6)
    .into()
}

fn view_metrics_toggles<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let toggles = [
        ("FPS + Frametime (ms)", MetricToggle::Fps),
        ("1% Low / 0.1% Low", MetricToggle::Lows),
        ("Gráfico Frametime (GPU)", MetricToggle::FrametimeGraph),
        ("GPU % (RTX 3060)", MetricToggle::GpuUsage),
        ("Temp / Clocks / Watts", MetricToggle::GpuTempClocks),
        ("VRAM (Usada / Total)", MetricToggle::GpuVram),
        ("CPU % (Intel Xeon)", MetricToggle::CpuUsage),
        ("Memória RAM", MetricToggle::RamUsage),
    ];

    let mut list = column![sidebar_section_title_themed("MÉTRICAS VISÍVEIS", tokens)].spacing(6);
    for (label, metric) in toggles {
        let checked = app.config.metrics.is_enabled(metric);
        list = list.push(glass_toggle(label, checked, move |next| {
            Message::ToggleMetric(metric, next)
        }));
    }
    list.into()
}

fn view_scenario_section<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut list = column![sidebar_section_title_themed("SIMULADOR DE CARGA", tokens)].spacing(6);
    for scenario in FrameLoadScenario::ALL {
        let active = app.scenario == scenario;
        list = list.push(
            lottus_button(
                scenario.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SelectScenario(scenario))
            .width(Length::Fill),
        );
    }
    list.into()
}

fn view_stage_backdrop_section<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let dark_scene_active = app.stage_backdrop == StageBackdrop::DarkGameScene;
    let mut wp_row = row![].spacing(4);
    for wp in WallpaperId::ALL {
        let active = app.stage_backdrop == StageBackdrop::Wallpaper(wp);
        let short = match wp {
            WallpaperId::ObsidianLotus => "Obsidian",
            WallpaperId::NeonPetals => "Neon",
            WallpaperId::VioletAurora => "Aurora",
            WallpaperId::CrystalLilac => "Lilac",
        };
        wp_row = wp_row.push(
            lottus_button(
                short,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SelectBackdrop(StageBackdrop::Wallpaper(wp)))
            .width(Length::Fill),
        );
    }

    column![
        sidebar_section_title_themed("PALCO & TEMA ESTÚDIO", tokens),
        row![
            lottus_button(
                "Cena Escura",
                if dark_scene_active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::SelectBackdrop(StageBackdrop::DarkGameScene))
            .width(Length::Fill),
            lottus_button(
                format!("Tema: {}", app.theme.mode().display_name()),
                ButtonVariant::Secondary,
            )
            .on_press(Message::ToggleStudioTheme)
            .width(Length::Fill),
        ]
        .spacing(6),
        wp_row,
    ]
    .spacing(6)
    .into()
}

fn fps_slider_style(tokens: &PurpleObsidianTokens, status: slider::Status) -> slider::Style {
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
