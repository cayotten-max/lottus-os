//! Tab 1 (**Hardware & GPU**): Real `NVML` RTX 3060 telemetry + `sysinfo` Intel Xeon & RAM view.

use iced::widget::{column, container, row, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};
use lottus_ui_kit::{
    BadgeTone, CardElevation, PurpleObsidianTokens, glass_card, radius, spacing,
    status_badge_themed, with_alpha,
};

use crate::charts::{SparklineChart, smooth_progress_bar};
use crate::{LottusControlApp, Message};

/// Renders Tab 1: **Hardware & GPU** (RTX 3060 live telemetry + Intel Xeon per-thread & RAM).
pub fn view_hardware_tab<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let Some(sample) = app.latest_sample.as_ref() else {
        return glass_card(
            text("Coletando telemetria inicial de GPU (NVML) e CPU/RAM (sysinfo)...")
                .size(14)
                .color(tokens.text_secondary),
            CardElevation::Elevated,
        )
        .width(Length::Fill)
        .into();
    };

    let gpu_header = view_gpu_hero_card(sample, tokens);
    let gpu_charts = view_gpu_chart_rows(app, sample, tokens);
    let cpu_ram_row = view_cpu_ram_row(app, sample, tokens);
    let per_core_card = view_per_core_grid(&sample.system.per_core_usage, tokens);

    column![gpu_header, gpu_charts, cpu_ram_row, per_core_card]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_gpu_hero_card<'a>(
    sample: &'a lottus_control_core::TelemetrySample,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let gpu = &sample.gpu;
    let is_real_nvml = sample.gpu_source.is_real_nvml();
    let power_text = gpu
        .power_draw_watts()
        .map_or_else(|| "N/D".to_owned(), |w| format!("{w:.1} W"));
    let fan_text = gpu
        .fan_speed_percent
        .map_or_else(|| "N/D".to_owned(), |pct| format!("{pct}%"));

    glass_card(
        row![
            column![
                row![
                    status_badge_themed("GPU Primária", BadgeTone::Accent, tokens),
                    status_badge_themed(
                        sample.gpu_source.badge_label(),
                        if is_real_nvml {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Warning
                        },
                        tokens,
                    ),
                    status_badge_themed(
                        format!("Amostra #{}", sample.sample_seq),
                        BadgeTone::Neutral,
                        tokens,
                    ),
                ]
                .spacing(6),
                text(&gpu.name).size(20).color(tokens.text_primary),
                text(format!(
                    "Core {} MHz  •  Mem {} MHz  •  Consumo {}  •  Ventoinha {}",
                    gpu.graphics_clock_mhz, gpu.memory_clock_mhz, power_text, fan_text
                ))
                .size(13)
                .color(tokens.text_secondary),
            ]
            .spacing(6),
            space::horizontal(),
            column![
                text(format!("{} °C", gpu.temperature_celsius))
                    .size(26)
                    .color(temp_color(gpu.temperature_celsius, tokens)),
                text(format!("Uso GPU: {}%", gpu.utilization_percent))
                    .size(12.5)
                    .color(tokens.text_secondary),
            ]
            .align_x(Alignment::End)
            .spacing(4),
        ]
        .align_y(Alignment::Center),
        CardElevation::Accent,
    )
    .width(Length::Fill)
    .into()
}

fn view_gpu_chart_rows<'a>(
    app: &'a LottusControlApp,
    sample: &'a lottus_control_core::TelemetrySample,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let gpu = &sample.gpu;
    let power_text = gpu
        .power_draw_watts()
        .map_or_else(|| "N/D".to_owned(), |w| format!("{w:.1} W"));
    let fan_text = gpu
        .fan_speed_percent
        .map_or_else(|| "N/D".to_owned(), |pct| format!("{pct}%"));

    let top = row![
        metric_sparkline_card(
            "Uso de GPU",
            format!("{}%", gpu.utilization_percent),
            format!("Core {} MHz", gpu.graphics_clock_mhz),
            app.gpu_util_spring.value() / 100.0,
            app.history.gpu_util_series(),
            0.0,
            100.0,
            tokens.amethyst_primary,
            tokens,
        ),
        metric_sparkline_card(
            "VRAM (RTX 3060)",
            format!("{} / {} MB", gpu.vram_used_mib, gpu.vram_total_mib),
            format!(
                "{}% alocada • Mem {} MHz",
                gpu.vram_usage_percent(),
                gpu.memory_clock_mhz
            ),
            app.vram_pct_spring.value() / 100.0,
            app.history.vram_percent_series(),
            0.0,
            100.0,
            tokens.orchid_accent,
            tokens,
        ),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    let bottom = row![
        metric_sparkline_card(
            "Temperatura GPU",
            format!("{} °C", gpu.temperature_celsius),
            format!("Ventoinha: {fan_text}"),
            (app.gpu_temp_spring.value() / 95.0).clamp(0.0, 1.0),
            app.history.gpu_temp_series(),
            20.0,
            95.0,
            temp_color(gpu.temperature_celsius, tokens),
            tokens,
        ),
        metric_sparkline_card(
            "Potência da GPU",
            power_text,
            "Envelope térmico RTX 3060 (170 W TDP)".to_owned(),
            (gpu.power_draw_watts().unwrap_or(0.0) / 170.0).clamp(0.0, 1.0),
            app.history.gpu_power_series(),
            0.0,
            180.0,
            tokens.warning,
            tokens,
        ),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    column![top, bottom]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_cpu_ram_row<'a>(
    app: &'a LottusControlApp,
    sample: &'a lottus_control_core::TelemetrySample,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let sys = &sample.system;
    row![
        metric_sparkline_card(
            "CPU Host (sysinfo)",
            format!("{:.1}%", sys.cpu_usage_percent),
            format!("{} ({} threads)", sys.cpu_brand, sys.logical_cores),
            app.cpu_util_spring.value() / 100.0,
            app.history.cpu_usage_series(),
            0.0,
            100.0,
            tokens.success,
            tokens,
        ),
        metric_sparkline_card(
            "Memória RAM",
            format!(
                "{:.1} / {:.1} GB",
                mib_to_gib(sys.ram_used_mib),
                mib_to_gib(sys.ram_total_mib)
            ),
            format!(
                "{}% em uso ({} / {} MB)",
                sys.ram_usage_percent(),
                sys.ram_used_mib,
                sys.ram_total_mib
            ),
            app.ram_pct_spring.value() / 100.0,
            app.history.ram_percent_series(),
            0.0,
            100.0,
            tokens.orchid_accent,
            tokens,
        ),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

#[allow(clippy::too_many_arguments)]
fn metric_sparkline_card<'a>(
    title: &'a str,
    primary_value: String,
    subtitle: String,
    bar_fraction: f32,
    series: Vec<f32>,
    min_val: f32,
    max_val: f32,
    accent: Color,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let chart = SparklineChart::new(series, min_val, max_val, accent, tokens).into_element(68.0);

    glass_card(
        column![
            row![
                text(title).size(13).color(tokens.text_secondary),
                space::horizontal(),
                text(primary_value).size(17).color(tokens.text_primary),
            ]
            .align_y(Alignment::Center),
            text(subtitle).size(11.5).color(tokens.text_muted),
            smooth_progress_bar(bar_fraction, accent, tokens),
            chart,
        ]
        .spacing(8),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_per_core_grid<'a>(per_core: &[f32], tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let mut rows_col = column![
        row![
            text("Utilização por Thread / Núcleo (Xeon)")
                .size(13.5)
                .color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(
                format!("{} threads lógicos", per_core.len()),
                BadgeTone::Neutral,
                tokens,
            ),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    for (row_idx, chunk) in per_core.chunks(8).enumerate() {
        let mut line = row![].spacing(6).width(Length::Fill);
        for (col_idx, &usage) in chunk.iter().enumerate() {
            let core_num = row_idx * 8 + col_idx;
            let bar_col = if usage > 80.0 {
                tokens_copy.danger
            } else if usage > 45.0 {
                tokens_copy.orchid_accent
            } else {
                tokens_copy.amethyst_primary
            };

            let cell = container(
                column![
                    row![
                        text(format!("T{core_num:02}"))
                            .size(10.5)
                            .color(tokens_copy.text_muted),
                        space::horizontal(),
                        text(format!("{usage:.0}%"))
                            .size(10.5)
                            .color(tokens_copy.text_primary),
                    ],
                    smooth_progress_bar(usage / 100.0, bar_col, &tokens_copy),
                ]
                .spacing(4),
            )
            .width(Length::Fill)
            .padding(Padding::new(6.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(with_alpha(
                    tokens_copy.obsidian_deep,
                    0.46,
                ))),
                border: Border {
                    color: tokens_copy.border_subtle,
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                ..container::Style::default()
            });

            line = line.push(cell);
        }
        for _ in chunk.len()..8 {
            line = line.push(space::horizontal().width(Length::Fill));
        }
        rows_col = rows_col.push(line);
    }

    glass_card(rows_col, CardElevation::Subtle)
        .width(Length::Fill)
        .into()
}

const fn temp_color(temp_c: u32, tokens: &PurpleObsidianTokens) -> Color {
    if temp_c >= 80 {
        tokens.danger
    } else if temp_c >= 65 {
        tokens.warning
    } else {
        tokens.success
    }
}

fn mib_to_gib(mib: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    {
        (mib as f64) / 1024.0
    }
}
