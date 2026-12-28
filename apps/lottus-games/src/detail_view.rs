//! Game Details & Per-Game Profile Editor (`Proton-CachyOS`, `DXVK-gplasync`, `lsfg-vk`, `OptiScaler`,
//! **Modo Seguro Online**, and live `umu-launcher` command preview).

use iced::widget::{column, container, image, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};
use lottus_games_core::{
    GameEntry, GameRuntime, LaunchMode, SyncBackend, build_launch_plan_with_stack,
};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, glass_card, glass_input,
    glass_scrollable_style, glass_toggle, lottus_button, radius, spacing, status_badge_themed,
    with_alpha,
};

use crate::{LottusGamesApp, Message, ProfileToggle};

/// Renders the Game Details hero banner, launch controls, profile editor, and `umu-launcher` plan.
pub fn view_game_details<'a>(
    app: &'a LottusGamesApp,
    game: &'a GameEntry,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let plan = build_launch_plan_with_stack(game, Some(&app.stack_report));

    let top_bar = row![
        lottus_button("← Voltar à Biblioteca", ButtonVariant::Ghost)
            .on_press(Message::CloseGameDetails),
        space::horizontal(),
        lottus_button(
            if game.favorite {
                "★ Favorito"
            } else {
                "☆ Favoritar"
            },
            if game.favorite {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            },
        )
        .on_press(Message::ToggleFavorite(game.id.clone())),
        lottus_button("Remover", ButtonVariant::Ghost)
            .on_press(Message::DeleteGame(game.id.clone())),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let hero = view_hero_banner(app, game, tokens);
    let online_safe_card = view_online_safe_section(game, tokens);
    let runtime_card = view_runtime_and_graphics_card(game, tokens);
    let enhancers_card = view_enhancers_and_args_card(game, tokens);
    let plan_card = view_launch_plan_card(&plan, tokens);

    let mut content = column![
        top_bar,
        hero,
        online_safe_card,
        runtime_card,
        enhancers_card,
        plan_card,
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    if let Some(report) = app.last_launch_report.as_ref() {
        content = content.push(view_launch_log_card(report, tokens));
    }

    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style)
        .into()
}

fn view_hero_banner<'a>(
    app: &'a LottusGamesApp,
    game: &'a GameEntry,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let accent = Color::from_rgb8(game.accent_rgb[0], game.accent_rgb[1], game.accent_rgb[2]);
    let cover_thumb = view_hero_cover_thumb(game, accent, tokens);

    let mut badges = row![
        status_badge_themed(game.platform.label(), BadgeTone::Accent, tokens),
        status_badge_themed(game.profile.runtime.label(), BadgeTone::Neutral, tokens),
        status_badge_themed(game.playtime_label(), BadgeTone::Neutral, tokens),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if game.profile.online_safe_mode {
        badges = badges.push(status_badge_themed(
            "🛡 Modo Seguro Online",
            BadgeTone::Success,
            tokens,
        ));
    }

    let native_label = if cfg!(target_os = "linux") {
        "▶ Jogar via umu-launcher"
    } else {
        "▶ Abrir .exe Local"
    };
    let local_exe_exists = game.executable_path.is_file();
    let launch_buttons = row![
        lottus_button("▶ Simular Lançamento (Dry-Run)", ButtonVariant::Primary)
            .on_press(Message::LaunchGame(LaunchMode::SimulatedDryRun)),
        if local_exe_exists {
            lottus_button(native_label, ButtonVariant::Secondary)
                .on_press(Message::LaunchGame(LaunchMode::NativeExecute))
        } else {
            lottus_button(native_label, ButtonVariant::Ghost)
        },
        space::horizontal(),
        lottus_button(
            if app.is_fetching_artwork {
                "Buscando SteamGridDB..."
            } else {
                "Baixar Capas (SteamGridDB)"
            },
            ButtonVariant::Secondary,
        )
        .on_press(Message::FetchSteamGridDbArtwork(game.id.clone())),
        lottus_button("Capa Local", ButtonVariant::Ghost)
            .on_press(Message::PickLocalCover(game.id.clone())),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        row![
            cover_thumb,
            column![
                badges,
                text(&game.title).size(26).color(tokens.text_primary),
                text(game.executable_path.to_string_lossy().into_owned())
                    .size(11.5)
                    .font(Font::MONOSPACE)
                    .color(tokens.text_muted),
                space::vertical().height(6),
                launch_buttons,
            ]
            .spacing(6)
            .width(Length::Fill),
        ]
        .spacing(spacing::MD)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::new(spacing::LG))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_surface,
            0.82,
        ))),
        border: Border {
            color: with_alpha(accent, 0.55),
            width: 1.4,
            radius: radius::LG.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_hero_cover_thumb<'a>(
    game: &'a GameEntry,
    accent: Color,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    if let Some(path) = game.cover_path.as_ref().filter(|p| p.is_file()) {
        return container(
            image(image::Handle::from_path(path))
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced::ContentFit::Cover),
        )
        .width(Length::Fixed(104.0))
        .height(Length::Fixed(152.0))
        .style(move |_| container::Style {
            border: Border {
                color: with_alpha(accent, 0.7),
                width: 1.5,
                radius: radius::MD.into(),
            },
            ..container::Style::default()
        })
        .into();
    }

    let monogram: String = game
        .title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();

    container(
        column![
            text(monogram).size(30).color(tokens.text_on_primary),
            text(game.platform.short_label())
                .size(11)
                .color(with_alpha(tokens.text_on_primary, 0.85)),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(104.0))
    .height(Length::Fixed(152.0))
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.42))),
        border: Border {
            color: with_alpha(accent, 0.78),
            width: 1.5,
            radius: radius::MD.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_online_safe_section<'a>(
    game: &'a GameEntry,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let active = game.profile.online_safe_mode;

    let mut body = column![
        row![
            column![
                row![
                    text("🛡 Modo Seguro Online (Anti-Cheat Safe)")
                        .size(15.5)
                        .color(tokens.text_primary),
                    status_badge_themed(
                        if active { "PROTEGIDO" } else { "DESATIVADO" },
                        if active {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Neutral
                        },
                        tokens,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text("Bloqueia automaticamente OptiScaler, lsfg-vk, dlssg-open, DXVK_ASYNC e LD_PRELOAD em jogos multiplayer.")
                    .size(12)
                    .color(tokens.text_secondary),
            ]
            .spacing(4)
            .width(Length::Fill),
            glass_toggle("Ativar Proteção", active, |on| {
                Message::ToggleProfileFlag(ProfileToggle::OnlineSafeMode, on)
            }),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if let Some(notice) = game.profile.online_safe_notice() {
        body = body.push(
            container(text(notice).size(12).color(tokens.text_primary))
                .width(Length::Fill)
                .padding(Padding::new(10.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(with_alpha(tokens_copy.success, 0.14))),
                    border: Border {
                        color: with_alpha(tokens_copy.success, 0.45),
                        width: 1.0,
                        radius: radius::SM.into(),
                    },
                    ..container::Style::default()
                }),
        );
    }

    glass_card(
        body,
        if active {
            CardElevation::Accent
        } else {
            CardElevation::Elevated
        },
    )
    .width(Length::Fill)
    .into()
}

fn view_runtime_and_graphics_card<'a>(
    game: &'a GameEntry,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut rt_row = row![
        text("Runtime:")
            .size(13)
            .color(tokens.text_secondary)
            .width(Length::Fixed(130.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    for rt in GameRuntime::ALL {
        let active = game.profile.runtime == rt;
        rt_row = rt_row.push(
            lottus_button(
                rt.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SetRuntime(rt)),
        );
    }

    let mut sync_row = row![
        text("Sincronização:")
            .size(13)
            .color(tokens.text_secondary)
            .width(Length::Fixed(130.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    for sync in SyncBackend::ALL {
        let active = game.profile.graphics.sync_backend == sync;
        sync_row = sync_row.push(
            lottus_button(
                sync.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SetSyncBackend(sync)),
        );
    }

    glass_card(
        column![
            text("Runtime & Camadas Gráficas")
                .size(15)
                .color(tokens.text_primary),
            rt_row,
            sync_row,
            row![
                glass_toggle(
                    "DXVK-gplasync (DX9-11→Vulkan)",
                    game.profile.graphics.dxvk_gplasync,
                    |on| Message::ToggleProfileFlag(ProfileToggle::DxvkGplasync, on),
                ),
                glass_toggle(
                    "vkd3d-proton (DX12→Vulkan)",
                    game.profile.graphics.vkd3d_proton,
                    |on| Message::ToggleProfileFlag(ProfileToggle::Vkd3dProton, on),
                ),
            ]
            .spacing(spacing::LG),
            row![
                glass_toggle(
                    "HDR Wayland (ENABLE_HDR_WSI)",
                    game.profile.graphics.hdr_wayland,
                    |on| Message::ToggleProfileFlag(ProfileToggle::HdrWayland, on),
                ),
                glass_toggle("Overlay LottusFPS", game.profile.lottus_fps_overlay, |on| {
                    Message::ToggleProfileFlag(ProfileToggle::LottusFpsOverlay, on)
                },),
            ]
            .spacing(spacing::LG),
        ]
        .spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_enhancers_and_args_card<'a>(
    game: &'a GameEntry,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let locked = game.profile.online_safe_mode;

    let toggles_row: Element<'a, Message> = if locked {
        row![
            status_badge_themed(
                "lsfg-vk: Bloqueado (Anti-Cheat)",
                BadgeTone::Warning,
                tokens
            ),
            status_badge_themed(
                "dlssg-open: Bloqueado (Anti-Cheat)",
                BadgeTone::Warning,
                tokens,
            ),
            status_badge_themed(
                "OptiScaler: Bloqueado (Anti-Cheat)",
                BadgeTone::Warning,
                tokens,
            ),
        ]
        .spacing(8)
        .into()
    } else {
        row![
            glass_toggle(
                "lsfg-vk (Frame Gen)",
                game.profile.enhancers.lsfg_vk,
                |on| { Message::ToggleProfileFlag(ProfileToggle::LsfgVk, on) }
            ),
            glass_toggle("dlssg-open", game.profile.enhancers.dlssg_open, |on| {
                Message::ToggleProfileFlag(ProfileToggle::DlssgOpen, on)
            }),
            glass_toggle(
                "OptiScaler (DLSS/FSR/XeSS)",
                game.profile.enhancers.optiscaler,
                |on| { Message::ToggleProfileFlag(ProfileToggle::OptiScaler, on) }
            ),
        ]
        .spacing(spacing::LG)
        .into()
    };

    glass_card(
        column![
            text("Upscaling, Frame Generation & Argumentos")
                .size(15)
                .color(tokens.text_primary),
            toggles_row,
            row![
                text("Argumentos:")
                    .size(13)
                    .color(tokens.text_secondary)
                    .width(Length::Fixed(110.0)),
                glass_input("Ex.: --skipStartScreen -vulkan", &game.profile.custom_args)
                    .on_input(Message::CustomArgsChanged)
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_launch_plan_card<'a>(
    plan: &lottus_games_core::LaunchPlan,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let preview = plan.shell_preview();

    container(
        column![
            row![
                text("Plano de Execução Linux (umu-launcher / Proton)")
                    .size(13)
                    .color(tokens.text_primary),
                space::horizontal(),
                lottus_button("Copiar Comando", ButtonVariant::Secondary)
                    .on_press(Message::CopyLaunchCommand(preview.clone())),
            ]
            .align_y(Alignment::Center),
            text(preview)
                .size(12)
                .font(Font::MONOSPACE)
                .color(tokens.orchid_accent),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(Padding::new(14.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_deep,
            0.78,
        ))),
        border: Border {
            color: tokens_copy.border_subtle,
            width: 1.0,
            radius: radius::MD.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_launch_log_card<'a>(
    report: &'a lottus_games_core::LaunchReport,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let joined = report.log_lines.join("\n");
    let badge_text = if report.process_spawned {
        report.pid.map_or_else(
            || "Executado Localmente".to_owned(),
            |pid| format!("Executado (PID {pid})"),
        )
    } else {
        "Simulação Dry-Run Concluída".to_owned()
    };
    glass_card(
        column![
            row![
                status_badge_themed(badge_text, BadgeTone::Success, tokens),
                space::horizontal(),
            ],
            text(joined)
                .size(11.5)
                .font(Font::MONOSPACE)
                .color(tokens.text_secondary),
        ]
        .spacing(8),
        CardElevation::Subtle,
    )
    .width(Length::Fill)
    .into()
}
