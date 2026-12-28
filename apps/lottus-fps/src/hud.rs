//! Live `LottusFPS` HUD renderer (4 presets, AMOLED Black / Purple Obsidian styles) & preview stage.

use iced::widget::{column, container, row, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use lottus_fps_core::{
    FrameMetrics, OverlayConfig, OverlayLayout, OverlayThemeStyle, TelemetrySample,
};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, glass_card, lottus_button,
    radius, spacing, status_badge_themed, wallpaper_backdrop,
};

use crate::graph::FrametimeGraphCanvas;
use crate::{LottusFpsApp, Message, StageBackdrop};

/// Visual palette tailored specifically for the floating HUD surface.
#[derive(Debug, Clone, Copy)]
struct HudColors {
    surface: Color,
    border: Color,
    accent: Color,
    text_primary: Color,
    text_muted: Color,
    good: Color,
    warn: Color,
    alert: Color,
    divider: Color,
}

impl HudColors {
    fn from_config(style: OverlayThemeStyle, opacity: f32) -> Self {
        let alpha = opacity.clamp(0.35, 1.0);
        match style {
            OverlayThemeStyle::AmoledBlackGlass => Self {
                surface: Color::from_rgba(0.0, 0.0, 0.0, alpha),
                border: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                accent: Color::from_rgb(0.78, 0.49, 1.0),
                text_primary: Color::from_rgb(0.99, 0.99, 1.0),
                text_muted: Color::from_rgb(0.72, 0.74, 0.80),
                good: Color::from_rgb(0.22, 0.88, 0.62),
                warn: Color::from_rgb(0.99, 0.76, 0.24),
                alert: Color::from_rgb(0.98, 0.44, 0.52),
                divider: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            },
            OverlayThemeStyle::PurpleObsidianGlass => Self {
                surface: Color::from_rgba(0.075, 0.055, 0.135, alpha),
                border: Color::from_rgba(0.78, 0.49, 1.0, 0.42),
                accent: Color::from_rgb(0.78, 0.49, 1.0),
                text_primary: Color::from_rgb(0.96, 0.94, 1.0),
                text_muted: Color::from_rgb(0.78, 0.72, 0.90),
                good: Color::from_rgb(0.28, 0.90, 0.68),
                warn: Color::from_rgb(0.98, 0.78, 0.30),
                alert: Color::from_rgb(0.99, 0.46, 0.56),
                divider: Color::from_rgba(0.78, 0.49, 1.0, 0.24),
            },
        }
    }

    fn fps_color(self, metrics: &FrameMetrics) -> Color {
        if metrics.sample_count == 0 {
            self.text_muted
        } else if metrics.within_target_budget {
            self.good
        } else if metrics.current_frametime_ms <= 16.8 {
            self.warn
        } else {
            self.alert
        }
    }
}

/// Renders the live preview stage with the overlay pinned to the user's chosen screen corner
/// plus the Linux / `LottusGame Center` environment export strip below.
pub fn view_preview_stage<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let metrics = app.frame_stats.snapshot();
    let series = app.frame_stats.frametime_series();
    let hud = view_overlay_hud(
        &app.config,
        app.visual_opacity(),
        app.visual_scale(),
        &metrics,
        &series,
        app.latest_sample.as_ref(),
    );

    let stage_box = view_game_stage_canvas(app, hud, &metrics, tokens);
    let env_strip = view_integration_strip(app, tokens);

    column![
        view_stage_top_bar(app, &metrics, tokens),
        stage_box,
        env_strip,
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_stage_top_bar<'a>(
    app: &'a LottusFpsApp,
    metrics: &FrameMetrics,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let budget_label = format!(
        "Alvo 165Hz: {:.2} ms • Atual: {:.2} ms",
        metrics.target_budget_ms, metrics.current_frametime_ms
    );
    let budget_tone = if !app.monitoring_active {
        BadgeTone::Neutral
    } else if metrics.within_target_budget {
        BadgeTone::Success
    } else {
        BadgeTone::Warning
    };

    let mode_btn = lottus_button("Modo HUD Compacto (O)", ButtonVariant::Primary)
        .on_press(Message::ToggleCompactHud);
    let pause_btn = lottus_button(
        if app.monitoring_active {
            "Pausar Coleta"
        } else {
            "Retomar Coleta"
        },
        ButtonVariant::Secondary,
    )
    .on_press(Message::ToggleMonitoring);

    glass_card(
        row![
            column![
                text("Palco de Prévia ao Vivo — LottusFPS")
                    .size(16)
                    .color(tokens.text_primary),
                text(format!(
                    "{} • {} • {}",
                    app.config.layout.label(),
                    app.config.style.label(),
                    app.config.corner.label()
                ))
                .size(12)
                .color(tokens.text_secondary),
            ]
            .spacing(2),
            space::horizontal(),
            status_badge_themed(budget_label, budget_tone, tokens),
            pause_btn,
            mode_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_game_stage_canvas<'a>(
    app: &'a LottusFpsApp,
    hud: Element<'a, Message>,
    metrics: &FrameMetrics,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let positioned_hud = position_in_corner(hud, app.config.corner);
    let stage: Element<'a, Message> = match app.stage_backdrop {
        StageBackdrop::DarkGameScene => {
            let backdrop = container(
                column![
                    space::vertical(),
                    text("CENA DE JOGO SIMULADA • 2560×1440 @ 165Hz")
                        .size(12)
                        .color(Color::from_rgba(0.76, 0.72, 0.86, 0.35)),
                    text(format!(
                        "Cenário: {}  |  Amostras no buffer: {}/{}",
                        app.scenario.label(),
                        metrics.sample_count,
                        app.frame_stats.capacity()
                    ))
                    .size(11.5)
                    .color(Color::from_rgba(0.76, 0.72, 0.86, 0.28)),
                    space::vertical(),
                ]
                .align_x(Alignment::Center)
                .spacing(4),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.035, 0.032, 0.055))),
                border: Border {
                    color: Color::from_rgba(0.62, 0.31, 0.87, 0.25),
                    width: 1.0,
                    radius: radius::LG.into(),
                },
                ..container::Style::default()
            });

            stack![backdrop, positioned_hud].into()
        }
        StageBackdrop::Wallpaper(id) => container(wallpaper_backdrop(
            &app.wallpapers,
            id,
            app.theme.light_factor(),
            positioned_hud,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            border: Border {
                color: tokens_copy.border_strong,
                width: 1.0,
                radius: radius::LG.into(),
            },
            ..container::Style::default()
        })
        .into(),
    };

    container(stage)
        .width(Length::Fill)
        .height(Length::FillPortion(5))
        .into()
}

fn position_in_corner<'a>(
    hud: Element<'a, Message>,
    corner: lottus_fps_core::OverlayCorner,
) -> Element<'a, Message> {
    let horizontal_row: Element<'a, Message> = if corner.is_left() {
        row![hud, space::horizontal()].width(Length::Fill).into()
    } else {
        row![space::horizontal(), hud].width(Length::Fill).into()
    };

    let vertical_col: Element<'a, Message> = if corner.is_top() {
        column![horizontal_row, space::vertical()]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        column![space::vertical(), horizontal_row]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    container(vertical_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::new(20.0))
        .into()
}

fn view_integration_strip<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let env_preview = app.runtime_plan.shell_env_prefix();
    let copy_btn =
        lottus_button("Copiar Env Linux", ButtonVariant::Ghost).on_press(Message::CopyRuntimeEnv);

    glass_card(
        column![
            row![
                text("Integração LottusGame Center & Wayland/Vulkan Layer")
                    .size(12.5)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(app.host_status.backend_label, BadgeTone::Accent, tokens),
                copy_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(env_preview).size(11).color(tokens.text_secondary),
            text(&app.status_message).size(11).color(tokens.text_muted),
        ]
        .spacing(5),
        CardElevation::Subtle,
    )
    .width(Length::Fill)
    .into()
}

/// Renders the standalone **Compact HUD Preview** window (no configuration sidebar).
pub fn view_compact_hud_window<'a>(
    app: &'a LottusFpsApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let metrics = app.frame_stats.snapshot();
    let series = app.frame_stats.frametime_series();
    let hud = view_overlay_hud(
        &app.config,
        app.visual_opacity(),
        app.visual_scale(),
        &metrics,
        &series,
        app.latest_sample.as_ref(),
    );

    let restore_bar = row![
        text("O / Esc: Estúdio • Espaço: Pausar")
            .size(10.5)
            .color(tokens.text_muted),
        space::horizontal(),
        lottus_button(
            if app.monitoring_active {
                "Pausar"
            } else {
                "Retomar"
            },
            ButtonVariant::Ghost,
        )
        .on_press(Message::ToggleMonitoring),
        lottus_button("Expandir", ButtonVariant::Ghost).on_press(Message::ExitCompactHud),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(
        column![hud, restore_bar]
            .spacing(8)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(10.0))
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.02, 0.015, 0.035))),
        ..container::Style::default()
    })
    .into()
}

/// Renders the actual `LottusFPS` HUD surface honoring layout preset, visual style,
/// smooth animated opacity/scale, live RTX 3060 + Xeon metrics, and GPU frametime graph.
pub fn view_overlay_hud<'a>(
    config: &OverlayConfig,
    opacity: f32,
    scale: f32,
    metrics: &FrameMetrics,
    frametime_series: &[f32],
    hw: Option<&TelemetrySample>,
) -> Element<'a, Message> {
    let colors = HudColors::from_config(config.style, opacity);
    let s = scale.clamp(0.75, 1.50);

    let body: Element<'a, Message> = match config.layout {
        OverlayLayout::CompactPill => view_hud_compact_pill(config, metrics, colors, s),
        OverlayLayout::HorizontalBar => view_hud_horizontal_bar(config, metrics, hw, colors, s),
        OverlayLayout::Standard => {
            view_hud_vertical_card(config, metrics, frametime_series, hw, colors, s, false)
        }
        OverlayLayout::FullTelemetry => {
            view_hud_vertical_card(config, metrics, frametime_series, hw, colors, s, true)
        }
    };

    let corner_radius = match config.layout {
        OverlayLayout::CompactPill => radius::PILL,
        OverlayLayout::HorizontalBar => radius::MD,
        OverlayLayout::Standard | OverlayLayout::FullTelemetry => radius::LG,
    };

    container(body)
        .padding(Padding::from([8.0 * s, 12.0 * s]))
        .style(move |_| container::Style {
            background: Some(Background::Color(colors.surface)),
            border: Border {
                color: colors.border,
                width: 1.1,
                radius: corner_radius.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..container::Style::default()
        })
        .into()
}

fn view_hud_compact_pill<'a>(
    config: &OverlayConfig,
    metrics: &FrameMetrics,
    colors: HudColors,
    s: f32,
) -> Element<'a, Message> {
    let fps_col = colors.fps_color(metrics);
    let mut items = row![
        text("●").size(10.0 * s).color(fps_col),
        text(format!("{:>3.0}", metrics.current_fps))
            .size(18.0 * s)
            .color(fps_col),
        text("FPS").size(10.5 * s).color(colors.text_muted),
        text("│").size(12.0 * s).color(colors.divider),
        text(format!("{:.2} ms", metrics.current_frametime_ms))
            .size(13.0 * s)
            .color(colors.text_primary),
    ]
    .spacing(6.0 * s)
    .align_y(Alignment::Center);

    if config.metrics.frame.lows {
        items = items
            .push(text("│").size(12.0 * s).color(colors.divider))
            .push(
                text(format!("1% {:.0}", metrics.one_percent_low_fps))
                    .size(11.5 * s)
                    .color(colors.accent),
            );
    }
    items.into()
}

fn view_hud_horizontal_bar<'a>(
    config: &OverlayConfig,
    metrics: &FrameMetrics,
    hw: Option<&TelemetrySample>,
    colors: HudColors,
    s: f32,
) -> Element<'a, Message> {
    let fps_col = colors.fps_color(metrics);
    let mut bar = row![].spacing(10.0 * s).align_y(Alignment::Center);

    if config.metrics.frame.fps {
        bar = bar.push(
            row![
                text(format!("{:>3.0} FPS", metrics.current_fps))
                    .size(14.5 * s)
                    .color(fps_col),
                text(format!("{:.1}ms", metrics.current_frametime_ms))
                    .size(12.0 * s)
                    .color(colors.text_primary),
            ]
            .spacing(6.0 * s)
            .align_y(Alignment::Center),
        );
    }

    if config.metrics.frame.lows {
        bar = bar
            .push(text("│").size(11.0 * s).color(colors.divider))
            .push(
                text(format!(
                    "1% {:.0}  0.1% {:.0}",
                    metrics.one_percent_low_fps, metrics.zero_point_one_percent_low_fps
                ))
                .size(11.5 * s)
                .color(colors.accent),
            );
    }

    if let Some(sample) = hw {
        if config.metrics.any_gpu() {
            bar = bar
                .push(text("│").size(11.0 * s).color(colors.divider))
                .push(
                    text(format_gpu_inline(config, sample))
                        .size(11.5 * s)
                        .color(colors.text_primary),
                );
        }
        if config.metrics.any_system() {
            bar = bar
                .push(text("│").size(11.0 * s).color(colors.divider))
                .push(
                    text(format_system_inline(config, sample))
                        .size(11.5 * s)
                        .color(colors.text_muted),
                );
        }
    }

    bar.into()
}

fn view_hud_vertical_card<'a>(
    config: &OverlayConfig,
    metrics: &FrameMetrics,
    frametime_series: &[f32],
    hw: Option<&TelemetrySample>,
    colors: HudColors,
    s: f32,
    show_extended_header: bool,
) -> Element<'a, Message> {
    let fps_col = colors.fps_color(metrics);
    let mut col = column![].spacing(6.0 * s).width(Length::Fixed(
        (if show_extended_header { 340.0 } else { 290.0 }) * s,
    ));

    if config.metrics.frame.fps {
        col = col.push(
            row![
                text(format!("{:>3.0}", metrics.current_fps))
                    .size(26.0 * s)
                    .color(fps_col),
                column![
                    text("FPS").size(10.0 * s).color(colors.text_muted),
                    text(format!("AVG {:.0}", metrics.average_fps))
                        .size(10.5 * s)
                        .color(colors.text_primary),
                ]
                .spacing(1.0),
                space::horizontal(),
                column![
                    text(format!("{:.2} ms", metrics.current_frametime_ms))
                        .size(14.0 * s)
                        .color(colors.text_primary),
                    text(format!("Alvo {:.2} ms", metrics.target_budget_ms))
                        .size(10.0 * s)
                        .color(colors.text_muted),
                ]
                .align_x(Alignment::End)
                .spacing(1.0),
            ]
            .spacing(8.0 * s)
            .align_y(Alignment::Center),
        );
    }

    if config.metrics.frame.lows {
        col = col.push(
            row![
                text(format!("1% LOW: {:.0} FPS", metrics.one_percent_low_fps))
                    .size(11.0 * s)
                    .color(colors.accent),
                space::horizontal(),
                text(format!(
                    "0.1% LOW: {:.0} FPS",
                    metrics.zero_point_one_percent_low_fps
                ))
                .size(11.0 * s)
                .color(colors.text_muted),
            ]
            .align_y(Alignment::Center),
        );
    }

    if config.metrics.frame.frametime_graph {
        let graph = FrametimeGraphCanvas::new(
            frametime_series.to_vec(),
            metrics.target_budget_ms,
            config.style,
            config.opacity,
        )
        .into_element(62.0 * s);
        col = col.push(graph);
    }

    if let Some(sample) = hw {
        col = push_hardware_rows(col, config, sample, colors, s);
    } else {
        col = col.push(
            text("Aguardando primeira amostra NVML / sysinfo...")
                .size(10.5 * s)
                .color(colors.text_muted),
        );
    }

    col.into()
}

fn push_hardware_rows<'a>(
    mut col: iced::widget::Column<'a, Message>,
    config: &OverlayConfig,
    sample: &TelemetrySample,
    colors: HudColors,
    s: f32,
) -> iced::widget::Column<'a, Message> {
    if config.metrics.any_gpu() {
        let mut gpu_parts = Vec::new();
        if config.metrics.gpu.usage {
            gpu_parts.push(format!("{}%", sample.gpu.utilization_percent));
        }
        if config.metrics.gpu.temp_and_clocks {
            let watts = sample
                .gpu
                .power_draw_watts()
                .map_or_else(String::new, |w| format!(" • {w:.0}W"));
            gpu_parts.push(format!(
                "{}°C • {} MHz{watts}",
                sample.gpu.temperature_celsius, sample.gpu.graphics_clock_mhz
            ));
        }
        col = col.push(hud_metric_row(
            "GPU",
            gpu_parts.join("  "),
            colors.accent,
            colors,
            s,
        ));

        if config.metrics.gpu.vram {
            #[allow(clippy::cast_precision_loss)]
            let used_gb = sample.gpu.vram_used_mib as f32 / 1024.0;
            #[allow(clippy::cast_precision_loss)]
            let total_gb = sample.gpu.vram_total_mib as f32 / 1024.0;
            col = col.push(hud_metric_row(
                "VRAM",
                format!(
                    "{used_gb:.1} / {total_gb:.0} GB ({}%)",
                    sample.gpu.vram_usage_percent()
                ),
                colors.text_primary,
                colors,
                s,
            ));
        }
    }

    if config.metrics.system.cpu {
        col = col.push(hud_metric_row(
            "CPU",
            format!(
                "{:.1}%  ({} threads)",
                sample.system.cpu_usage_percent, sample.system.logical_cores
            ),
            colors.text_primary,
            colors,
            s,
        ));
    }

    if config.metrics.system.ram {
        #[allow(clippy::cast_precision_loss)]
        let used_gb = sample.system.ram_used_mib as f32 / 1024.0;
        #[allow(clippy::cast_precision_loss)]
        let total_gb = sample.system.ram_total_mib as f32 / 1024.0;
        col = col.push(hud_metric_row(
            "RAM",
            format!(
                "{used_gb:.1} / {total_gb:.1} GB ({}%)",
                sample.system.ram_usage_percent()
            ),
            colors.text_primary,
            colors,
            s,
        ));
    }

    col
}

fn hud_metric_row<'a>(
    label: &'static str,
    value: String,
    value_color: Color,
    colors: HudColors,
    s: f32,
) -> Element<'a, Message> {
    row![
        text(label).size(11.0 * s).color(colors.text_muted),
        space::horizontal(),
        text(value).size(11.5 * s).color(value_color),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn format_gpu_inline(config: &OverlayConfig, sample: &TelemetrySample) -> String {
    let mut parts = Vec::new();
    if config.metrics.gpu.usage {
        parts.push(format!("GPU {}%", sample.gpu.utilization_percent));
    }
    if config.metrics.gpu.temp_and_clocks {
        parts.push(format!("{}°C", sample.gpu.temperature_celsius));
    }
    if config.metrics.gpu.vram {
        #[allow(clippy::cast_precision_loss)]
        let used_gb = sample.gpu.vram_used_mib as f32 / 1024.0;
        parts.push(format!("VRAM {used_gb:.1}G"));
    }
    parts.join(" ")
}

fn format_system_inline(config: &OverlayConfig, sample: &TelemetrySample) -> String {
    let mut parts = Vec::new();
    if config.metrics.system.cpu {
        parts.push(format!("CPU {:.0}%", sample.system.cpu_usage_percent));
    }
    if config.metrics.system.ram {
        #[allow(clippy::cast_precision_loss)]
        let used_gb = sample.system.ram_used_mib as f32 / 1024.0;
        parts.push(format!("RAM {used_gb:.1}G"));
    }
    parts.join(" ")
}
