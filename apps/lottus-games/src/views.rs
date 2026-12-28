//! Big Sur Purple UI shell for **`LottusGame Center`**: Sidebar, Animated Cover Grid, and `SteamGridDB` Settings.

use iced::widget::{button, column, container, image, mouse_area, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use lottus_core::OS_NAME;
use lottus_games_core::{GameEntry, GamePlatform, StackComponentStatus};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, DEFAULT_SIDEBAR_WIDTH, PurpleObsidianTokens,
    big_sur_sidebar, glass_card, glass_input, glass_scrollable_style, lottus_button, radius,
    sidebar_item_themed, sidebar_section_title_themed, spacing, status_badge_themed,
    wallpaper_backdrop, window_traffic_lights, with_alpha,
};

use crate::detail_view::view_game_details;
use crate::{GamesSection, LottusGamesApp, Message};

/// Renders the complete **`LottusGame Center`** application over the Obsidian Lotus backdrop.
pub fn view_app(app: &LottusGamesApp) -> Element<'_, Message> {
    let tokens = app.theme.tokens();
    let sidebar = view_sidebar(app, &tokens);

    let main_pane: Element<'_, Message> = if app.section == GamesSection::SteamGridDbSettings {
        view_sgdb_settings(app, &tokens)
    } else if let Some(game) = app.selected_game() {
        view_game_details(app, game, &tokens)
    } else {
        view_library_grid(app, &tokens)
    };

    let status_bar = view_status_bar(app, &tokens);

    let workspace = container(
        column![main_pane, status_bar]
            .spacing(spacing::SM)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(spacing::LG));

    let shell = row![sidebar, workspace]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill);

    wallpaper_backdrop(
        &app.wallpapers,
        app.backdrop_wallpaper,
        app.theme.light_factor(),
        shell,
    )
}

fn view_sidebar<'a>(
    app: &'a LottusGamesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let header = column![
        row![
            window_traffic_lights(),
            space::horizontal(),
            status_badge_themed("Games", BadgeTone::Accent, tokens),
        ]
        .align_y(Alignment::Center),
        text("LottusGame Center")
            .size(17)
            .color(tokens.text_primary),
        lottus_button("+ Adicionar .exe", ButtonVariant::Primary)
            .on_press(Message::OpenAddExeDialog)
            .width(Length::Fill),
    ]
    .spacing(8);

    let fav_count = app.games.iter().filter(|g| g.favorite).count();
    let mut nav = column![
        sidebar_section_title_themed("BIBLIOTECA", tokens),
        sidebar_item_themed(
            "🎮",
            "Todos os Jogos",
            Some(app.games.len().to_string()),
            app.section == GamesSection::All,
            Message::SelectSection(GamesSection::All),
            tokens,
        ),
        sidebar_item_themed(
            "★",
            "Favoritos",
            if fav_count > 0 {
                Some(fav_count.to_string())
            } else {
                None
            },
            app.section == GamesSection::Favorites,
            Message::SelectSection(GamesSection::Favorites),
            tokens,
        ),
        sidebar_item_themed(
            "◷",
            "Recentes",
            None,
            app.section == GamesSection::Recent,
            Message::SelectSection(GamesSection::Recent),
            tokens,
        ),
        space::vertical().height(6),
        sidebar_section_title_themed("PLATAFORMAS", tokens),
    ]
    .spacing(5);

    for plat in GamePlatform::ALL {
        nav = nav.push(sidebar_item_themed(
            "◈",
            plat.label(),
            None,
            app.section == GamesSection::Platform(plat),
            Message::SelectSection(GamesSection::Platform(plat)),
            tokens,
        ));
    }

    nav = nav.push(space::vertical().height(6));
    nav = nav.push(sidebar_section_title_themed("ARTE & CAPAS", tokens));
    nav = nav.push(sidebar_item_themed(
        "🖼",
        "SteamGridDB",
        None,
        app.section == GamesSection::SteamGridDbSettings,
        Message::SelectSection(GamesSection::SteamGridDbSettings),
        tokens,
    ));

    let footer = view_sidebar_footer(app, tokens);

    big_sur_sidebar(
        header,
        scrollable(nav)
            .height(Length::Fill)
            .style(glass_scrollable_style),
        footer,
    )
    .width(Length::Fixed(DEFAULT_SIDEBAR_WIDTH))
    .into()
}

fn view_sidebar_footer<'a>(
    app: &'a LottusGamesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let metrics = app.clock.metrics();
    let gpu_badge = if app.needs_frame_ticks() {
        status_badge_themed(
            format!("165Hz • {:.0} FPS", metrics.fps),
            BadgeTone::Accent,
            tokens,
        )
    } else {
        status_badge_themed("GPU Idle (0% redraw)", BadgeTone::Success, tokens)
    };

    column![
        gpu_badge,
        lottus_button(
            format!("Tema: {}", app.theme.mode().display_name()),
            ButtonVariant::Ghost,
        )
        .on_press(Message::ToggleTheme)
        .width(Length::Fill),
        text(format!("{OS_NAME} • {}", app.launcher.backend_label()))
            .size(10.5)
            .color(tokens.text_muted),
    ]
    .spacing(6)
    .into()
}

fn view_library_grid<'a>(
    app: &'a LottusGamesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let visible = app.visible_games();

    let toolbar = glass_card(
        row![
            glass_input("Buscar jogo, tag ou plataforma...", &app.search_query)
                .on_input(Message::SearchQueryChanged)
                .width(Length::Fill),
            lottus_button(
                if app.only_online_safe {
                    "🛡 Modo Seguro: ON"
                } else {
                    "🛡 Filtrar Modo Seguro"
                },
                if app.only_online_safe {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::ToggleOnlineSafeFilter),
            lottus_button("Carregar Exemplos", ButtonVariant::Ghost)
                .on_press(Message::SeedDemoGames),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        CardElevation::Subtle,
    )
    .width(Length::Fill);

    let stack_health = view_gaming_stack_health_card(app, tokens);

    let mut grid = column![
        row![
            text(app.section.title())
                .size(22)
                .color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(
                format!("{} jogo(s) • Arraste .exe aqui", visible.len()),
                BadgeTone::Accent,
                tokens,
            ),
        ]
        .align_y(Alignment::Center),
        stack_health,
        toolbar,
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    if visible.is_empty() {
        grid = grid.push(
            glass_card(
                column![
                    text("Nenhum jogo corresponde ao filtro atual.")
                        .size(14.5)
                        .color(tokens.text_secondary),
                    text("Clique em '+ Adicionar .exe', arraste um executável ou clique em 'Carregar Exemplos'.")
                        .size(12.5)
                        .color(tokens.text_muted),
                ]
                .spacing(6),
                CardElevation::Elevated,
            )
            .width(Length::Fill),
        );
    } else {
        for chunk in visible.chunks(3) {
            let mut line = row![].spacing(spacing::MD).width(Length::Fill);
            for game in chunk {
                let hover_lift = app.hover_value(&game.id);
                line = line.push(view_cover_card(game, hover_lift, tokens));
            }
            for _ in chunk.len()..3 {
                line = line.push(space::horizontal().width(Length::Fill));
            }
            grid = grid.push(line);
        }
    }

    scrollable(grid)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style)
        .into()
}

fn view_gaming_stack_health_card<'a>(
    app: &'a LottusGamesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    const FEATURED_COMPONENTS: &[(&str, &str)] = &[
        ("umu-run", "umu-run"),
        ("proton-cachyos", "Proton-CachyOS"),
        ("ge-proton", "GE-Proton"),
        ("ntsync", "NTSYNC"),
        ("lsfg-vk", "lsfg-vk"),
        ("optiscaler", "OptiScaler"),
    ];

    let report = &app.stack_report;
    let overall_tone = if report.is_windows_dev {
        BadgeTone::Accent
    } else if report.missing_count() == 0 {
        BadgeTone::Success
    } else {
        BadgeTone::Warning
    };
    let overall_label = if report.is_windows_dev {
        "Windows Dev"
    } else if report.missing_count() == 0 {
        "Linux 100% Pronto"
    } else {
        "Linux Parcial"
    };

    let mut badges_row = row![].spacing(8).align_y(Alignment::Center);
    for (id, short_name) in FEATURED_COMPONENTS {
        let status = report
            .component(id)
            .map_or(StackComponentStatus::Missing, |c| c.status);
        let tone = match status {
            StackComponentStatus::Ready => BadgeTone::Success,
            StackComponentStatus::Missing => BadgeTone::Warning,
            StackComponentStatus::WindowsDevMode => BadgeTone::Neutral,
        };
        badges_row = badges_row.push(status_badge_themed(
            format!("{short_name}: {}", status.label()),
            tone,
            tokens,
        ));
    }

    glass_card(
        column![
            row![
                text("Saúde do Gaming Stack")
                    .size(14.5)
                    .color(tokens.text_primary),
                status_badge_themed(overall_label, overall_tone, tokens),
                space::horizontal(),
                lottus_button("Reescanear", ButtonVariant::Ghost)
                    .on_press(Message::RefreshGamingStack),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(report.summary_line())
                .size(12)
                .color(tokens.text_secondary),
            badges_row,
        ]
        .spacing(8),
        CardElevation::Subtle,
    )
    .width(Length::Fill)
    .into()
}

fn view_cover_card<'a>(
    game: &'a GameEntry,
    hover_lift: f32,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let lift = hover_lift.clamp(0.0, 1.0);
    let accent = Color::from_rgb8(game.accent_rgb[0], game.accent_rgb[1], game.accent_rgb[2]);

    let cover_art = view_cover_artwork_plate(game, accent, lift, tokens);

    let mode_badge = if game.profile.online_safe_mode {
        status_badge_themed("🛡 Seguro Online", BadgeTone::Success, tokens)
    } else if game.profile.enhancers.any_enabled() {
        status_badge_themed("⚡ Frame Gen / Upscale", BadgeTone::Accent, tokens)
    } else {
        status_badge_themed(
            game.profile.graphics.sync_backend.label(),
            BadgeTone::Neutral,
            tokens,
        )
    };

    let card_inner = column![
        cover_art,
        text(&game.title).size(15).color(tokens.text_primary),
        row![
            text(game.playtime_label())
                .size(11.5)
                .color(tokens.text_muted),
            space::horizontal(),
            mode_badge,
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    let card_btn = button(card_inner)
        .width(Length::Fill)
        .padding(Padding::new(10.0))
        .style(move |_, _| button::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_surface,
                0.70 + 0.16 * lift,
            ))),
            text_color: tokens_copy.text_primary,
            border: Border {
                color: if lift > 0.05 {
                    with_alpha(accent, 0.55 + 0.45 * lift)
                } else {
                    tokens_copy.border_subtle
                },
                width: 1.0 + 0.6 * lift,
                radius: radius::MD.into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, 0.28 * lift),
                offset: Vector::new(0.0, 4.0 + 8.0 * lift),
                blur_radius: 10.0 + 18.0 * lift,
            },
            ..button::Style::default()
        })
        .on_press(Message::OpenGameDetails(game.id.clone()));

    let id_enter = game.id.clone();
    let id_exit = game.id.clone();
    mouse_area(card_btn)
        .on_enter(Message::CardHoverChanged(id_enter, true))
        .on_exit(Message::CardHoverChanged(id_exit, false))
        .into()
}

fn view_cover_artwork_plate<'a>(
    game: &'a GameEntry,
    accent: Color,
    lift: f32,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    if let Some(path) = game.cover_path.as_ref().filter(|p| p.is_file()) {
        return container(
            image(image::Handle::from_path(path))
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced::ContentFit::Cover),
        )
        .width(Length::Fill)
        .height(Length::Fixed(186.0))
        .into();
    }

    let initials: String = game
        .title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();

    container(
        column![
            row![
                status_badge_themed(game.platform.short_label(), BadgeTone::Neutral, tokens),
                space::horizontal(),
                if game.favorite {
                    status_badge_themed("★", BadgeTone::Accent, tokens)
                } else {
                    space::horizontal().width(1).into()
                },
            ],
            space::vertical(),
            text(initials).size(38).color(tokens.text_on_primary),
            text(game.profile.runtime.label())
                .size(11)
                .color(with_alpha(tokens.text_on_primary, 0.85)),
            space::vertical(),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(186.0))
    .padding(Padding::new(10.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.34 + 0.16 * lift))),
        border: Border {
            color: with_alpha(accent, 0.55 + 0.35 * lift),
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_sgdb_settings<'a>(
    app: &'a LottusGamesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let key_configured = !app.sgdb_api_key.trim().is_empty();

    column![
        text("Configurações SteamGridDB API v2")
            .size(22)
            .color(tokens.text_primary),
        glass_card(
            column![
                row![
                    text("Chave de API Pessoal (armazenada apenas no SQLite local)")
                        .size(15)
                        .color(tokens.text_primary),
                    space::horizontal(),
                    status_badge_themed(
                        if key_configured {
                            "Chave Configurada"
                        } else {
                            "Sem Chave (Fallback Local)"
                        },
                        if key_configured {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Warning
                        },
                        tokens,
                    ),
                ]
                .align_y(Alignment::Center),
                text("Nenhum segredo é embutido no código do LottusOS. Insira sua chave gratuita de steamgriddb.com/profile/preferences/api para baixar grids verticais 600×900, heroes e logos automaticamente.")
                    .size(12.5)
                    .color(tokens.text_secondary),
                row![
                    glass_input("Cole sua SteamGridDB API Key...", &app.sgdb_api_key)
                        .on_input(Message::SgdbKeyInputChanged)
                        .on_submit(Message::SaveSgdbKey)
                        .width(Length::Fill),
                    lottus_button("Salvar Chave", ButtonVariant::Primary)
                        .on_press(Message::SaveSgdbKey),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text("Mesmo sem chave ou offline, você pode selecionar capas locais (.png/.jpg/.webp) via botão 'Capa Local' nos detalhes do jogo ou usar as capas estilizadas Purple Obsidian.")
                    .size(12)
                    .color(tokens.text_muted),
            ]
            .spacing(12),
            CardElevation::Elevated,
        )
        .width(Length::Fill),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_status_bar<'a>(
    app: &'a LottusGamesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    container(
        row![
            text(&app.status_message)
                .size(12)
                .color(tokens.text_secondary),
            space::horizontal(),
            text(format!("Biblioteca SQLite: {} jogo(s)", app.games.len()))
                .size(11.5)
                .color(tokens.text_muted),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 12])
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_surface,
            0.68,
        ))),
        border: Border {
            color: tokens_copy.border_subtle,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..container::Style::default()
    })
    .into()
}
