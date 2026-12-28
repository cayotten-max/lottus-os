//! Tab 4 (**AI Hub & GPU Unlock**): Local AI runtime discovery (`Ollama`, `ComfyUI`, `llama.cpp`),
//! RTX 3060 12 GB VRAM budget bar + model tier recommendations, execution profiles
//! (`Balanced`, `MaxVRAM`, `LowLatency`), pure-Rust FP16 Benchmark & A/B comparison,
//! and Phase 7 atomic **`lottus-gpu-unlock`** controls.

use iced::widget::{column, container, row, space, text};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use lottus_control_core::{
    AiExecutionProfile, AiRuntimeState, ModelFitLevel, compute_ab_comparison, compute_vram_budget,
};
use lottus_core::{
    GpuTelemetry, GpuUnlockAction, GpuUnlockPreflight, GpuUnlockState, SecureBootState,
};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, glass_card, glass_toggle,
    lottus_button, radius, spacing, status_badge_themed, with_alpha,
};

use crate::charts::smooth_progress_bar;
use crate::{LottusControlApp, Message};

/// Renders Tab 4: **AI Hub & GPU Unlock** (non-blocking 165Hz UI).
pub fn view_ai_tab<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let runtimes_and_profiles = view_runtimes_and_profiles_card(app, tokens);
    let vram_budget_card = view_vram_budget_card(app, tokens);
    let benchmark_card = view_benchmark_card(app, tokens);
    let services_col = view_services_section(app, tokens);
    let unlock_card = view_gpu_unlock_card(app, tokens);

    column![
        runtimes_and_profiles,
        vram_budget_card,
        benchmark_card,
        services_col,
        unlock_card
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

fn view_runtimes_and_profiles_card<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let active_profile = app.ai_hub.execution_profile();
    let mut profile_row = row![text("Perfil de IA:").size(13).color(tokens.text_secondary),]
        .spacing(8)
        .align_y(Alignment::Center);

    for profile in AiExecutionProfile::ALL {
        let selected = profile == active_profile;
        profile_row = profile_row.push(
            lottus_button(
                profile.label(),
                if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::SelectAiProfile(profile)),
        );
    }
    profile_row = profile_row.push(space::horizontal()).push(
        lottus_button("Reescanear Runtimes", ButtonVariant::Ghost)
            .on_press(Message::RefreshAiRuntimes),
    );

    let mut rt_list = column![].spacing(6).width(Length::Fill);
    if app.ai_runtimes.is_empty() {
        rt_list = rt_list.push(
            text("Escaneando runtimes locais (Ollama, ComfyUI, llama.cpp) em background...")
                .size(12.5)
                .color(tokens.text_muted),
        );
    } else {
        for rt in &app.ai_runtimes {
            let tone = match rt.state {
                AiRuntimeState::Running => BadgeTone::Success,
                AiRuntimeState::InstalledStopped => BadgeTone::Accent,
                AiRuntimeState::NotFound => BadgeTone::Neutral,
            };
            rt_list = rt_list.push(
                row![
                    text(&rt.name).size(14).color(tokens.text_primary),
                    status_badge_themed(rt.state.label(), tone, tokens),
                    status_badge_themed(&rt.endpoint, BadgeTone::Neutral, tokens),
                    space::horizontal(),
                    text(&rt.detail).size(12).color(tokens.text_secondary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
    }

    glass_card(
        column![
            row![
                text("Lottus AI Hub — Runtimes Locais & Perfis")
                    .size(16)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!(
                        "Escalonador recomendado: {}",
                        active_profile.recommended_scheduler_engine().id()
                    ),
                    BadgeTone::Accent,
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            profile_row,
            text(active_profile.description())
                .size(12.5)
                .color(tokens.text_secondary),
            rt_list,
        ]
        .spacing(10),
        CardElevation::Accent,
    )
    .width(Length::Fill)
    .into()
}

fn view_vram_budget_card<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let fallback_gpu = GpuTelemetry {
        name: "NVIDIA GeForce RTX 3060 (Aguardando amostra)".to_owned(),
        temperature_celsius: 45,
        utilization_percent: 0,
        vram_used_mib: 1_024,
        vram_total_mib: 12_288,
        graphics_clock_mhz: 1_777,
        memory_clock_mhz: 7_500,
        power_draw_mw: None,
        fan_speed_percent: None,
    };
    let (gpu, source_label) = app
        .latest_sample
        .as_ref()
        .map_or((&fallback_gpu, "Modo Simulado"), |s| {
            (&s.gpu, s.gpu_source.badge_label())
        });
    let budget = compute_vram_budget(gpu, source_label, app.ai_hub.execution_profile());
    #[allow(clippy::cast_precision_loss)]
    let vram_ratio = if budget.total_mib > 0 {
        (budget.used_mib as f32 / budget.total_mib as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let mut tiers = column![].spacing(6).width(Length::Fill);
    for rec in budget.recommendations {
        let tone = match rec.fit {
            ModelFitLevel::Optimal => BadgeTone::Success,
            ModelFitLevel::Tight => BadgeTone::Warning,
            ModelFitLevel::Insufficient => BadgeTone::Neutral,
        };
        tiers = tiers.push(
            row![
                status_badge_themed(rec.fit.label(), tone, tokens),
                text(rec.family).size(13).color(tokens.text_primary),
                status_badge_themed(rec.quantization, BadgeTone::Accent, tokens),
                space::horizontal(),
                text(format!("~{} MiB", rec.required_vram_mib))
                    .size(12)
                    .color(tokens.text_secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    glass_card(
        column![
            row![
                text("VRAM (RTX 3060 12 GB) & Orçamento de Modelos")
                    .size(16)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!(
                        "{} / {} MiB ({} MiB livres)",
                        budget.used_mib, budget.total_mib, budget.free_mib
                    ),
                    BadgeTone::Accent,
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            smooth_progress_bar(vram_ratio, tokens.amethyst_primary, tokens),
            text(format!(
                "{} • Orçamento seguro para IA: {} MiB (reserva 165Hz preservada)",
                budget.tier_label, budget.safe_ai_budget_mib
            ))
            .size(12.5)
            .color(tokens.text_secondary),
            tiers,
        ]
        .spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_benchmark_card<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let ab = compute_ab_comparison(&app.bench_history);
    let gain_badge = ab.map_or_else(
        || {
            status_badge_themed(
                "A/B: Aguardando Baseline + Unlocked",
                BadgeTone::Neutral,
                tokens,
            )
        },
        |cmp| {
            let tone = if cmp.delta_percent >= 0.0 {
                BadgeTone::Success
            } else {
                BadgeTone::Warning
            };
            status_badge_themed(cmp.summary, tone, tokens)
        },
    );

    let run_btn_label = if app.bench_running {
        "Executando Benchmark FP16..."
    } else {
        "Rodar Benchmark Rápido"
    };
    let mut run_btn = lottus_button(run_btn_label, ButtonVariant::Primary);
    if !app.bench_running {
        run_btn = run_btn.on_press(Message::RunQuickBenchmark);
    }

    let mut card_col = column![
        row![
            text("Benchmark FP16 & Comparativo gpu-unlock")
                .size(16)
                .color(tokens.text_primary),
            space::horizontal(),
            gain_badge,
        ]
        .align_y(Alignment::Center),
        row![
            text(
                "Executa multiplicação FP16 fora da thread de UI (tokio) mantendo 165Hz lisos e registra automaticamente o estado do gpu-unlock em fp16_history.json."
            )
            .size(12.5)
            .color(tokens.text_secondary),
            space::horizontal(),
            run_btn,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if let Some(latest) = app.bench_history.last() {
        let cohort_tone = if latest.gpu_unlock_enabled {
            BadgeTone::Success
        } else {
            BadgeTone::Accent
        };
        card_col = card_col.push(
            row![
                status_badge_themed(
                    format!("Último: {}", latest.cohort_label),
                    cohort_tone,
                    tokens
                ),
                status_badge_themed(
                    format!(
                        "{:.2} TFLOPS ({:.2} GFLOPS)",
                        latest.estimated_tflops, latest.measured_gflops
                    ),
                    BadgeTone::Accent,
                    tokens,
                ),
                status_badge_themed(
                    format!("~{:.1} tok/s", latest.estimated_tokens_per_sec),
                    BadgeTone::Success,
                    tokens,
                ),
                status_badge_themed(
                    format!("p50 {:.2} ms • p95 {:.2} ms", latest.p50_ms, latest.p95_ms),
                    BadgeTone::Neutral,
                    tokens,
                ),
                status_badge_themed(
                    format!("{}°C • {} MiB", latest.gpu_temp_c, latest.peak_vram_mib),
                    BadgeTone::Neutral,
                    tokens,
                ),
            ]
            .spacing(8),
        );

        card_col = card_col.push(view_benchmark_history_rows(&app.bench_history, tokens));
    } else {
        card_col = card_col.push(
            text("Nenhum benchmark FP16 registrado ainda. Clique em \"Rodar Benchmark Rápido\" para criar sua Baseline.")
                .size(12.5)
                .color(tokens.text_muted),
        );
    }

    glass_card(card_col, CardElevation::Elevated)
        .width(Length::Fill)
        .into()
}

fn view_benchmark_history_rows<'a>(
    entries: &'a [lottus_control_core::Fp16BenchmarkResult],
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut history_rows = column![
        text(format!(
            "Últimos resultados salvos ({} no histórico):",
            entries.len()
        ))
        .size(12)
        .color(tokens.text_muted),
    ]
    .spacing(4);

    for (i, entry) in entries.iter().rev().take(5).enumerate() {
        history_rows = history_rows.push(
            row![
                text(format!("#{}", i + 1))
                    .size(12)
                    .color(tokens.text_muted),
                status_badge_themed(
                    &entry.cohort_label,
                    if entry.gpu_unlock_enabled {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                    tokens,
                ),
                text(format!(
                    "{:.2} TFLOPS ({:.2} GFLOPS) • ~{:.1} tok/s • p50 {:.2} ms",
                    entry.estimated_tflops,
                    entry.measured_gflops,
                    entry.estimated_tokens_per_sec,
                    entry.p50_ms
                ))
                .size(12)
                .color(tokens.text_primary),
                space::horizontal(),
                text(format!(
                    "{}°C • {} MiB",
                    entry.gpu_temp_c, entry.peak_vram_mib
                ))
                .size(12)
                .color(tokens.text_secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    history_rows.into()
}

fn view_services_section<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut services_col = column![].spacing(spacing::MD).width(Length::Fill);

    for svc in app.ai_hub.services() {
        let kind = svc.kind;
        services_col = services_col.push(
            glass_card(
                column![
                    row![
                        column![
                            row![
                                text(&svc.name).size(16).color(tokens.text_primary),
                                status_badge_themed(&svc.endpoint, BadgeTone::Neutral, tokens),
                                status_badge_themed(
                                    format!("Orçamento VRAM: {} MB", svc.vram_budget_mib),
                                    BadgeTone::Accent,
                                    tokens,
                                ),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            text(&svc.description)
                                .size(12.5)
                                .color(tokens.text_secondary),
                        ]
                        .spacing(4),
                        space::horizontal(),
                        glass_toggle("Ativo", svc.enabled, move |on| {
                            Message::ToggleAiService(kind, on)
                        }),
                    ]
                    .align_y(Alignment::Center),
                    row![
                        glass_toggle("Flash Attention", svc.flash_attention, move |on| {
                            Message::ToggleAiFlashAttention(kind, on)
                        }),
                        glass_toggle("KV Cache Quantizado", svc.kv_cache_quantized, move |on| {
                            Message::ToggleAiKvCache(kind, on)
                        }),
                        space::horizontal(),
                        lottus_button(
                            format!("Precisão KV: {}", svc.kv_cache_format.label()),
                            ButtonVariant::Secondary,
                        )
                        .on_press(Message::CycleAiKvFormat(kind)),
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
                CardElevation::Elevated,
            )
            .width(Length::Fill),
        );
    }

    services_col.into()
}

fn gpu_unlock_preflight_badges<'a>(
    preflight: &GpuUnlockPreflight,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let sb_tone = match preflight.secure_boot {
        SecureBootState::Enabled => BadgeTone::Warning,
        SecureBootState::Disabled => BadgeTone::Success,
        SecureBootState::UnsupportedOrUnknown => BadgeTone::Neutral,
    };

    row![
        status_badge_themed(
            format!("Perfil: {}", preflight.state.boot_profile_label()),
            BadgeTone::Accent,
            tokens,
        ),
        status_badge_themed(
            format!(
                "Headers DKMS: {}",
                if preflight.kernel_headers_installed {
                    "OK"
                } else {
                    "Ausentes"
                }
            ),
            if preflight.kernel_headers_installed {
                BadgeTone::Success
            } else {
                BadgeTone::Warning
            },
            tokens,
        ),
        status_badge_themed(
            format!("DKMS: {}", preflight.dkms_status.label()),
            BadgeTone::Neutral,
            tokens,
        ),
        status_badge_themed(
            format!("Secure Boot: {}", preflight.secure_boot.label()),
            sb_tone,
            tokens,
        ),
    ]
    .spacing(8)
    .into()
}

fn view_gpu_unlock_card<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let gpu_model = app.latest_sample.as_ref().map(|s| s.gpu.name.as_str());
    let preflight = app.ai_hub.gpu_unlock_preflight(gpu_model);

    let (state_tone, border_accent) = match preflight.state {
        GpuUnlockState::Enabled => (BadgeTone::Success, tokens_copy.success),
        GpuUnlockState::Disabled => (BadgeTone::Neutral, tokens_copy.amethyst_primary),
        GpuUnlockState::BlockedBySafeMode | GpuUnlockState::MissingHeaders => {
            (BadgeTone::Warning, tokens_copy.warning)
        }
        GpuUnlockState::WindowsDevMode => (BadgeTone::Accent, tokens_copy.warning),
    };

    let mut card_col = column![
        row![
            text("GPU Unlock (Atômico — RTX 3060)")
                .size(16)
                .color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(preflight.state.label(), state_tone, tokens),
        ]
        .align_y(Alignment::Center),
        text(
            "Contrato de Segurança Atômica (Fase 7): módulo DKMS estritamente opt-in, desativado por padrão no boot/Live ISO e independente do kernel linux-lottus. Emergência via GRUB: `lottus.gpu_unlock=0`."
        )
        .size(12.5)
        .color(tokens.text_secondary),
        gpu_unlock_preflight_badges(&preflight, tokens),
        row![
            glass_toggle(
                "Simulação Segura (--dry-run)",
                app.gpu_unlock_dry_run,
                Message::ToggleGpuUnlockDryRun,
            ),
            space::horizontal(),
            lottus_button("Ativar (Opt-in)", ButtonVariant::Primary)
                .on_press(Message::TriggerGpuUnlockAction(GpuUnlockAction::Enable)),
            lottus_button("Desativar", ButtonVariant::Secondary)
                .on_press(Message::TriggerGpuUnlockAction(GpuUnlockAction::Disable)),
            lottus_button("Rollback de Emergência", ButtonVariant::Ghost)
                .on_press(Message::TriggerGpuUnlockAction(GpuUnlockAction::Rollback)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if let Some(tx) = app.ai_hub.gpu_unlock_last_transaction() {
        card_col = card_col.push(
            text(format!(
                "Última auditoria: {} ({} operações planejadas)",
                tx.summary,
                tx.planned_ops.len()
            ))
            .size(12)
            .color(tokens.text_muted),
        );
    }

    container(card_col)
        .width(Length::Fill)
        .padding(Padding::new(spacing::MD))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_surface,
                0.80,
            ))),
            border: Border {
                color: with_alpha(border_accent, 0.58),
                width: 1.25,
                radius: radius::MD.into(),
            },
            ..container::Style::default()
        })
        .into()
}
