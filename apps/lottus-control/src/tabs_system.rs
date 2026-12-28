//! Tabs 2–5: **Displays & HDR**, **Performance & `sched_ext`**, **IA Local & GPU Unlock**, and **Aparência**.

use iced::widget::{column, container, row, slider, space, text};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use lottus_control_core::{ALL_SCHEDULER_PROFILES, DisplayPreset, SchedulerEngine, profile_label};
use lottus_core::{ColorSpace, HdrStatus};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, WallpaperId, glass_card,
    glass_toggle, lottus_button, radius, spacing, status_badge_themed, wallpaper_preview,
    with_alpha,
};

use crate::charts::{control_slider_style, view_dual_monitor_preview};
use crate::{LottusControlApp, Message};

/// Renders Tab 2: **Displays & HDR** (2-monitor layout, 165Hz, scaling 100%–200%, VRR, HDR, SDR nits, presets).
pub fn view_displays_tab<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut presets_row = row![
        text("Perfis rápidos:")
            .size(13)
            .color(tokens.text_secondary),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    for preset in DisplayPreset::ALL {
        let active = app.display_ctrl.active_preset() == Some(preset);
        presets_row = presets_row.push(
            lottus_button(
                preset.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::ApplyDisplayPreset(preset)),
        );
    }

    let layout_card = glass_card(
        column![
            row![
                text("Layout Multi-Monitor (2 Telas)")
                    .size(16)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    if app.display_ctrl.is_simulated() {
                        "Win32 Mock • Pronto p/ Wayland KMS"
                    } else {
                        "Wayland Nativo"
                    },
                    BadgeTone::Accent,
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            view_dual_monitor_preview(&app.displays, &app.selected_display_id, tokens),
            presets_row,
        ]
        .spacing(spacing::SM),
        CardElevation::Elevated,
    )
    .width(Length::Fill);

    let selected = app
        .displays
        .iter()
        .find(|d| d.id == app.selected_display_id)
        .or_else(|| app.displays.first());

    let detail_card = selected.map_or_else(
        || {
            glass_card(
                text("Nenhum monitor detectado.").color(tokens.text_muted),
                CardElevation::Subtle,
            )
            .into()
        },
        |disp| view_selected_display_card(disp, tokens),
    );

    column![layout_card, detail_card]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_selected_display_card<'a>(
    disp: &'a lottus_core::DisplayInfo,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let hdr_enabled = matches!(disp.hdr, HdrStatus::Enabled { .. });
    let (hz_row, scale_row) = view_display_hz_and_scale_rows(disp, tokens);

    let id_vrr = disp.id.clone();
    let id_hdr = disp.id.clone();
    let id_nits = disp.id.clone();
    #[allow(clippy::cast_precision_loss)]
    let nits_f32 = disp.sdr_brightness_nits as f32;

    let color_label = match disp.color_space {
        ColorSpace::Srgb => "sRGB (8-bit SDR)",
        ColorSpace::Bt2020Pq => "BT.2020 PQ (HDR10 10-bit)",
        ColorSpace::ScRgb => "scRGB Linear",
    };

    glass_card(
        column![
            row![
                column![
                    text(&disp.name).size(16).color(tokens.text_primary),
                    text(format!(
                        "{} • {} × {} • {}",
                        disp.id, disp.width_px, disp.height_px, color_label
                    ))
                    .size(12.5)
                    .color(tokens.text_secondary),
                ]
                .spacing(4),
                space::horizontal(),
                status_badge_themed(
                    if disp.sync.explicit_sync {
                        "Explicit Sync + Direct Scanout"
                    } else {
                        "Standard Sync"
                    },
                    BadgeTone::Neutral,
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            hz_row,
            scale_row,
            row![
                glass_toggle(
                    "VRR / Adaptive Sync (FreeSync / G-Sync)",
                    disp.vrr_enabled,
                    move |on| Message::SetDisplayVrr(id_vrr.clone(), on),
                ),
                space::horizontal(),
                glass_toggle("HDR10 (wp-color-management-v1)", hdr_enabled, move |on| {
                    Message::SetDisplayHdr(id_hdr.clone(), on)
                }),
            ]
            .spacing(spacing::LG)
            .align_y(Alignment::Center),
            row![
                text("Brilho SDR no HDR:")
                    .size(13)
                    .color(tokens.text_secondary)
                    .width(Length::Fixed(180.0)),
                slider(80.0_f32..=400.0_f32, nits_f32, move |v| {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    Message::SetDisplaySdrNits(id_nits.clone(), v.round() as u32)
                })
                .step(10.0_f32)
                .width(Length::Fill)
                .style(move |_, status| control_slider_style(&tokens_copy, status)),
                status_badge_themed(
                    format!("{} nits", disp.sdr_brightness_nits),
                    BadgeTone::Accent,
                    tokens,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_display_hz_and_scale_rows<'a>(
    disp: &'a lottus_core::DisplayInfo,
    tokens: &PurpleObsidianTokens,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let mut hz_row = row![
        text("Taxa de Atualização:")
            .size(13)
            .color(tokens.text_secondary)
            .width(Length::Fixed(180.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    for hz in [60_u32, 120, 144, 165] {
        let active = disp.refresh_rate_hz == hz;
        hz_row = hz_row.push(
            lottus_button(
                format!("{hz} Hz"),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SetDisplayRefresh(disp.id.clone(), hz)),
        );
    }

    let mut scale_row = row![
        text("Escala Fracionária:")
            .size(13)
            .color(tokens.text_secondary)
            .width(Length::Fixed(180.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    for scale in [100_u16, 125, 150, 175, 200] {
        let active = disp.scale_percent == scale;
        scale_row = scale_row.push(
            lottus_button(
                format!("{scale}%"),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SetDisplayScale(disp.id.clone(), scale)),
        );
    }

    (hz_row.into(), scale_row.into())
}

/// Renders Tab 3: **Performance & `sched_ext`** (`scx_lavd`, `scx_rusty`, `BORE` + profiles).
pub fn view_performance_tab<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let active_engine = app.scheduler_ctrl.active_engine();
    let active_profile = app
        .scheduler_ctrl
        .status()
        .map_or(lottus_core::SchedulerProfile::Balanced, |s| s.profile);

    let header = glass_card(
        row![
            column![
                text("Escalonador de CPU — sched_ext & Kernel linux-lottus")
                    .size(18)
                    .color(tokens.text_primary),
                text("Troca sem reinício de escalonadores BPF no kernel Linux via daemon lottusd.")
                    .size(12.5)
                    .color(tokens.text_secondary),
            ]
            .spacing(4),
            space::horizontal(),
            status_badge_themed(
                if app.scheduler_ctrl.is_simulated() {
                    "Simulado (pronto p/ lottusd Etapa 4.2)"
                } else {
                    "sched_ext BPF Ativo"
                },
                BadgeTone::Warning,
                tokens,
            ),
        ]
        .align_y(Alignment::Center),
        CardElevation::Accent,
    )
    .width(Length::Fill);

    let mut engines_row = row![].spacing(spacing::MD).width(Length::Fill);
    for engine in SchedulerEngine::ALL {
        engines_row = engines_row.push(view_scheduler_engine_card(
            engine,
            engine == active_engine,
            tokens,
        ));
    }

    let mut profiles_row = row![].spacing(8).align_y(Alignment::Center);
    for profile in ALL_SCHEDULER_PROFILES {
        let selected = profile == active_profile;
        profiles_row = profiles_row.push(
            lottus_button(
                profile_label(profile),
                if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::SelectSchedulerProfile(profile)),
        );
    }

    let profile_card = glass_card(
        column![
            text("Modo de Desempenho")
                .size(15)
                .color(tokens.text_primary),
            text(
                "Ajusta agressividade de preempção, boost do Intel Xeon e latência de quadro 165Hz."
            )
            .size(12)
            .color(tokens.text_secondary),
            profiles_row,
        ]
        .spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::Fill);

    column![header, engines_row, profile_card]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_scheduler_engine_card<'a>(
    engine: SchedulerEngine,
    selected: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    glass_card(
        column![
            row![
                text(engine.id()).size(16).color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    if selected { "Ativo" } else { "Disponível" },
                    if selected {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            text(engine.summary()).size(12).color(tokens.text_secondary),
            space::vertical().height(6),
            lottus_button(
                if selected {
                    "Selecionado"
                } else {
                    "Ativar Escalonador"
                },
                if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::SelectSchedulerEngine(engine))
            .width(Length::Fill),
        ]
        .spacing(8),
        if selected {
            CardElevation::Accent
        } else {
            CardElevation::Elevated
        },
    )
    .width(Length::Fill)
    .into()
}

/// Renders Tab 4: **IA Local & GPU Unlock** (Ollama, `llama.cpp`, `ComfyUI` + Phase 7 Atomic GPU Unlock).
pub fn view_ai_tab<'a>(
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

    let unlock_card = view_gpu_unlock_card(app, tokens);

    column![services_col, unlock_card]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn gpu_unlock_preflight_badges<'a>(
    preflight: &lottus_core::GpuUnlockPreflight,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    use lottus_core::SecureBootState;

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
    use lottus_core::{GpuUnlockAction, GpuUnlockState};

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

/// Renders Tab 5: **Aparência** (165Hz Dark/Light animated theme + 4 authorial 4K SVG wallpapers).
pub fn view_appearance_tab<'a>(
    app: &'a LottusControlApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let theme_card = glass_card(
        row![
            column![
                text("Tema Dinâmico 165Hz — Obsidian Lotus")
                    .size(17)
                    .color(tokens.text_primary),
                text(format!(
                    "Modo atual: {} (interpolação suave via SpringColor sem piscar).",
                    app.theme.mode().display_name()
                ))
                .size(12.5)
                .color(tokens.text_secondary),
            ]
            .spacing(4),
            space::horizontal(),
            lottus_button(
                format!("Alternar para {}", app.theme.mode().toggle().display_name()),
                ButtonVariant::Primary,
            )
            .on_press(Message::ToggleTheme),
        ]
        .align_y(Alignment::Center),
        CardElevation::Accent,
    )
    .width(Length::Fill);

    let mut grid = column![].spacing(spacing::MD).width(Length::Fill);
    for chunk in WallpaperId::ALL.chunks(2) {
        let mut line = row![].spacing(spacing::MD).width(Length::Fill);
        for &id in chunk {
            let meta = id.metadata();
            let active = app.active_wallpaper == id;
            let preview = wallpaper_preview(&app.wallpapers, id, app.theme.mode(), 156.0);

            let card = glass_card(
                column![
                    preview,
                    row![
                        column![
                            text(meta.name).size(14.5).color(tokens.text_primary),
                            text(meta.subtitle).size(11.5).color(tokens.text_muted),
                        ]
                        .spacing(2),
                        space::horizontal(),
                        lottus_button(
                            if active { "Em uso" } else { "Aplicar" },
                            if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Secondary
                            },
                        )
                        .on_press(Message::SelectWallpaper(id)),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
                if active {
                    CardElevation::Accent
                } else {
                    CardElevation::Elevated
                },
            )
            .width(Length::Fill);

            line = line.push(card);
        }
        grid = grid.push(line);
    }

    column![theme_card, grid]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}
