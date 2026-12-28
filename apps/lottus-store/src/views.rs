//! Big Sur Purple UI views for **`LottusStore`**: Sidebar, Search Bar, Deduplicated Grid, and App Details.

use iced::widget::{button, column, container, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};
use lottus_core::{OS_NAME, PackageSource};
use lottus_store_core::{AppCategory, PackageAction, SourceFilter, UnifiedApp};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, DEFAULT_SIDEBAR_WIDTH, PurpleObsidianTokens,
    big_sur_sidebar, glass_card, glass_input, glass_scrollable_style, lottus_button, radius,
    sidebar_item_themed, sidebar_section_title_themed, spacing, status_badge_themed,
    wallpaper_backdrop, window_traffic_lights, with_alpha,
};

use crate::{LottusStoreApp, Message, StoreSection};

/// Renders the complete **`LottusStore`** shell over the dynamic Obsidian Lotus wallpaper backdrop.
pub fn view_app(app: &LottusStoreApp) -> Element<'_, Message> {
    let tokens = app.theme.tokens();
    let sidebar = view_sidebar(app, &tokens);
    let main_pane = view_main_pane(app, &tokens);

    let shell = row![sidebar, main_pane]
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
    app: &'a LottusStoreApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let header = column![
        row![
            window_traffic_lights(),
            space::horizontal(),
            status_badge_themed("Store", BadgeTone::Accent, tokens),
        ]
        .align_y(Alignment::Center),
        text("LottusStore").size(18).color(tokens.text_primary),
    ]
    .spacing(6);

    let installed_count = app.installed_count();
    let updates_count = app.updates_count();

    let mut nav = column![
        sidebar_section_title_themed("DESCOBRIR", tokens),
        sidebar_item_themed(
            "✦",
            "Explorar",
            None,
            app.section == StoreSection::Explore,
            Message::SelectSection(StoreSection::Explore),
            tokens,
        ),
        space::vertical().height(6),
        sidebar_section_title_themed("CATEGORIAS", tokens),
    ]
    .spacing(5);

    for cat in AppCategory::ALL {
        nav = nav.push(sidebar_item_themed(
            cat.glyph(),
            cat.label(),
            None,
            app.section == StoreSection::Category(cat),
            Message::SelectSection(StoreSection::Category(cat)),
            tokens,
        ));
    }

    nav = nav.push(space::vertical().height(6));
    nav = nav.push(sidebar_section_title_themed("BIBLIOTECA", tokens));
    nav = nav.push(sidebar_item_themed(
        "✓",
        "Instalados",
        Some(installed_count.to_string()),
        app.section == StoreSection::Installed,
        Message::SelectSection(StoreSection::Installed),
        tokens,
    ));
    nav = nav.push(sidebar_item_themed(
        "↑",
        "Atualizações",
        if updates_count > 0 {
            Some(updates_count.to_string())
        } else {
            None
        },
        app.section == StoreSection::Updates,
        Message::SelectSection(StoreSection::Updates),
        tokens,
    ));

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

    let online_badge = if app.flathub_online || app.aur_online {
        status_badge_themed("Flathub + AUR Online", BadgeTone::Success, tokens)
    } else {
        status_badge_themed("Offline (Cache SQLite)", BadgeTone::Warning, tokens)
    };

    let footer = column![
        online_badge,
        gpu_badge,
        lottus_button(
            format!("Tema: {}", app.theme.mode().display_name()),
            ButtonVariant::Ghost,
        )
        .on_press(Message::ToggleTheme)
        .width(Length::Fill),
        text(format!("{OS_NAME} • {}", app.service.backend_label()))
            .size(10.5)
            .color(tokens.text_muted),
    ]
    .spacing(6);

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

fn view_main_pane<'a>(
    app: &'a LottusStoreApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let top_bar = view_search_and_filters(app, tokens);

    let body: Element<'a, Message> = if let Some(selected) = app.selected_app() {
        view_app_details(app, selected, tokens)
    } else {
        view_storefront_list(app, tokens)
    };

    let status_bar = view_status_strip(app, tokens);

    container(
        column![top_bar, body, status_bar]
            .spacing(spacing::MD)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(spacing::LG))
    .into()
}

fn view_search_and_filters<'a>(
    app: &'a LottusStoreApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let search_input = glass_input(
        "Buscar no Arch, Chaotic-AUR, Flathub e AUR...",
        &app.search_query,
    )
    .on_input(Message::SearchQueryChanged)
    .on_submit(Message::RunOnlineSearchNow)
    .width(Length::Fill);

    let search_btn = if app.is_searching_online {
        lottus_button("Buscando...", ButtonVariant::Secondary)
    } else {
        lottus_button("Buscar Online", ButtonVariant::Primary).on_press(Message::RunOnlineSearchNow)
    };

    let mut filter_row = row![text("Fonte:").size(12.5).color(tokens.text_secondary),]
        .spacing(6)
        .align_y(Alignment::Center);

    for filter in SourceFilter::ALL {
        let active = app.source_filter == filter;
        filter_row = filter_row.push(
            lottus_button(
                filter.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SetSourceFilter(filter)),
        );
    }

    if !app.search_query.trim().is_empty() {
        filter_row = filter_row.push(space::horizontal()).push(
            lottus_button("Limpar Busca", ButtonVariant::Ghost).on_press(Message::ClearSearch),
        );
    }

    glass_card(
        column![
            row![search_input, search_btn]
                .spacing(spacing::SM)
                .align_y(Alignment::Center),
            filter_row,
        ]
        .spacing(8),
        CardElevation::Subtle,
    )
    .width(Length::Fill)
    .into()
}

fn view_storefront_list<'a>(
    app: &'a LottusStoreApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let visible = app.visible_apps();
    let heading = if app.search_query.trim().is_empty() {
        app.section.title()
    } else {
        format!("Resultados para \"{}\"", app.search_query.trim())
    };

    let mut content = column![
        row![
            text(heading).size(20).color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(
                format!("{} app(s) unificados", visible.len()),
                BadgeTone::Accent,
                tokens,
            ),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    if visible.is_empty() {
        content = content.push(
            glass_card(
                column![
                    text("Nenhum aplicativo encontrado para os filtros atuais.")
                        .size(14)
                        .color(tokens.text_secondary),
                    text("Tente buscar um termo diferente ou alterar o filtro de fonte.")
                        .size(12)
                        .color(tokens.text_muted),
                ]
                .spacing(6),
                CardElevation::Elevated,
            )
            .width(Length::Fill),
        );
    } else {
        for pair in visible.chunks(2) {
            let mut grid_row = row![].spacing(spacing::MD).width(Length::Fill);
            for app_item in pair {
                grid_row = grid_row.push(view_app_card(app_item, tokens));
            }
            if pair.len() == 1 {
                grid_row = grid_row.push(space::horizontal().width(Length::Fill));
            }
            content = content.push(grid_row);
        }
    }

    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style)
        .into()
}

fn view_app_card<'a>(item: &'a UnifiedApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let primary_source = item.primary_offer().map_or("Arch", |o| o.source.label());
    let sources_summary = if item.offers.len() > 1 {
        let joined: Vec<&str> = item.offers.iter().map(|o| o.source.label()).collect();
        format!("{} fontes: {}", item.offers.len(), joined.join(" · "))
    } else {
        format!("Fonte: {primary_source}")
    };

    let status_pill = if item.has_update() {
        status_badge_themed("Atualização", BadgeTone::Warning, tokens)
    } else if item.is_installed() {
        status_badge_themed("Instalado", BadgeTone::Success, tokens)
    } else if item.verified {
        status_badge_themed("Verificado", BadgeTone::Accent, tokens)
    } else {
        status_badge_themed(primary_source, BadgeTone::Neutral, tokens)
    };

    let body = column![
        row![
            text(item.category.glyph()).size(22),
            column![
                text(&item.name).size(15.5).color(tokens.text_primary),
                text(format!("{} • {}", item.developer, item.category.label()))
                    .size(11.5)
                    .color(tokens.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            status_pill,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(truncate(&item.summary, 110))
            .size(12.5)
            .color(tokens.text_secondary),
        row![
            status_badge_themed(sources_summary, BadgeTone::Neutral, tokens),
            space::horizontal(),
            text("Detalhes →").size(12).color(tokens.orchid_accent),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    button(body)
        .width(Length::Fill)
        .padding(Padding::new(14.0))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if hovered {
                    with_alpha(tokens_copy.glass_elevated, 0.80)
                } else {
                    with_alpha(tokens_copy.obsidian_surface, 0.70)
                })),
                text_color: tokens_copy.text_primary,
                border: Border {
                    color: if hovered {
                        tokens_copy.orchid_accent
                    } else {
                        tokens_copy.border_subtle
                    },
                    width: 1.0,
                    radius: radius::MD.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::OpenAppDetails(item.canonical_key.clone()))
        .into()
}

fn view_app_details<'a>(
    app: &'a LottusStoreApp,
    item: &'a UnifiedApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let offer_idx = app
        .selected_offer_index
        .min(item.offers.len().saturating_sub(1));
    let offer = &item.offers[offer_idx];

    let is_busy_here = app
        .active_tx
        .as_ref()
        .is_some_and(|tx| tx.canonical_key == item.canonical_key);

    let action_bar = view_detail_action_buttons(app, offer, is_busy_here, tokens);
    let source_selector = view_source_selector(item, offer_idx, tokens);
    let terminal_card = view_terminal_command_card(offer, tokens);

    let mut detail_col = column![
        row![
            lottus_button("← Voltar à Vitrine", ButtonVariant::Ghost)
                .on_press(Message::CloseAppDetails),
            space::horizontal(),
            status_badge_themed(item.category.label(), BadgeTone::Accent, tokens),
            status_badge_themed(
                format!("Pacote: {}", offer.package_id),
                BadgeTone::Neutral,
                tokens,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        glass_card(
            column![
                row![
                    text(item.category.glyph()).size(40),
                    column![
                        text(&item.name).size(24).color(tokens.text_primary),
                        text(format!(
                            "{}  •  Versão {}  •  Fonte ativa: {}",
                            item.developer,
                            offer.version,
                            offer.source.label()
                        ))
                        .size(13)
                        .color(tokens.text_secondary),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    action_bar,
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                text(&item.summary).size(14).color(tokens.text_primary),
            ]
            .spacing(12),
            CardElevation::Accent,
        )
        .width(Length::Fill),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    if let Some(tx) = app
        .active_tx
        .as_ref()
        .filter(|t| t.canonical_key == item.canonical_key)
    {
        let pct = (app.progress_spring.value().clamp(0.0, 1.0) * 100.0).round();
        detail_col = detail_col.push(
            glass_card(
                column![
                    row![
                        status_badge_themed(tx.action.label(), BadgeTone::Accent, tokens),
                        text(&tx.stage_label).size(13).color(tokens.text_primary),
                        space::horizontal(),
                        text(format!("{pct:.0}%"))
                            .size(13)
                            .color(tokens.orchid_accent),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    view_spring_progress_bar(app.progress_spring.value(), tokens),
                ]
                .spacing(8),
                CardElevation::Elevated,
            )
            .width(Length::Fill),
        );
    }

    detail_col = detail_col.push(source_selector).push(terminal_card);

    scrollable(detail_col)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style)
        .into()
}

fn view_terminal_command_card<'a>(
    offer: &lottus_store_core::SourcePackage,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let terminal_cmd = if offer.is_installed() && !offer.has_update() {
        offer.remove_command()
    } else {
        offer.install_command()
    };

    container(
        row![
            column![
                text("Comando Equivalente no Terminal (100% compatível com CLI)")
                    .size(11.5)
                    .color(tokens.text_muted),
                text(terminal_cmd.clone())
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(tokens.orchid_accent),
            ]
            .spacing(4)
            .width(Length::Fill),
            lottus_button("Copiar Comando", ButtonVariant::Secondary)
                .on_press(Message::CopyTerminalCommand(terminal_cmd)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::new(12.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_deep,
            0.74,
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

fn view_detail_action_buttons<'a>(
    app: &LottusStoreApp,
    offer: &'a lottus_store_core::SourcePackage,
    is_busy_here: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    if is_busy_here {
        return status_badge_themed("Em andamento...", BadgeTone::Accent, tokens);
    }
    if app.active_tx.is_some() {
        return lottus_button("Aguarde...", ButtonVariant::Ghost).into();
    }

    let mut actions = row![].spacing(8).align_y(Alignment::Center);
    if offer.has_update() {
        actions = actions.push(
            lottus_button("↑ Atualizar", ButtonVariant::Primary)
                .on_press(Message::StartPackageAction(PackageAction::Update)),
        );
    }
    if offer.is_installed() {
        actions = actions.push(
            lottus_button("Remover", ButtonVariant::Secondary)
                .on_press(Message::StartPackageAction(PackageAction::Remove)),
        );
    } else {
        actions = actions.push(
            lottus_button("Instalar", ButtonVariant::Primary)
                .on_press(Message::StartPackageAction(PackageAction::Install)),
        );
    }
    actions.into()
}

fn view_source_selector<'a>(
    item: &'a UnifiedApp,
    selected_idx: usize,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut pills = row![].spacing(8).align_y(Alignment::Center);

    for (idx, offer) in item.offers.iter().enumerate() {
        let active = idx == selected_idx;
        let tag = match offer.source {
            PackageSource::LottusRepo
            | PackageSource::PacmanOfficial
            | PackageSource::ChaoticAur => {
                format!("★ {} ({})", offer.source.label(), offer.version)
            }
            PackageSource::Flatpak | PackageSource::Aur => {
                format!("{} ({})", offer.source.label(), offer.version)
            }
        };

        pills = pills.push(
            lottus_button(
                tag,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
            )
            .on_press(Message::SelectOfferIndex(idx)),
        );
    }

    glass_card(
        column![
            row![
                text("Seletor de Fonte (Prioridade: Nativo/Chaotic → Flathub → AUR)")
                    .size(13.5)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!("{} origem(ns)", item.offers.len()),
                    BadgeTone::Neutral,
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            scrollable(pills)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(3).scroller_width(3),
                ))
                .style(glass_scrollable_style),
        ]
        .spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_spring_progress_bar<'a>(
    progress: f32,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let clamped = progress.clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let filled = ((clamped * 1000.0).round() as u16).clamp(0, 1000);
    let rest = 1000_u16.saturating_sub(filled);

    let mut bar = row![].width(Length::Fill).height(Length::Fixed(10.0));
    if filled > 0 {
        bar = bar.push(
            container(space::horizontal())
                .width(Length::FillPortion(filled))
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(tokens_copy.amethyst_primary)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: radius::PILL.into(),
                    },
                    ..container::Style::default()
                }),
        );
    }
    if rest > 0 {
        bar = bar.push(space::horizontal().width(Length::FillPortion(rest)));
    }

    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(10.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_deep,
                0.70,
            ))),
            border: Border {
                color: tokens_copy.border_subtle,
                width: 1.0,
                radius: radius::PILL.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn view_status_strip<'a>(
    app: &'a LottusStoreApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    container(
        row![
            text(&app.status_message)
                .size(12)
                .color(tokens.text_secondary),
            space::horizontal(),
            text(format!("Catálogo SQLite: {} apps", app.catalog.len()))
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

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let prefix: String = s.chars().take(keep).collect();
    format!("{prefix}…")
}
