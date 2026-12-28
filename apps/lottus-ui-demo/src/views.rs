//! Modular dynamic Dark/Light views rendered by `lottus-ui-demo`.

use iced::widget::{button, column, container, row, rule, scrollable, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Theme};
use lottus_core::{
    FRAME_BUDGET_165HZ, HdrStatus, OS_CODENAME, OS_NAME, PlatformKind, TARGET_REFRESH_RATE_HZ,
    palette as core_palette,
};
use lottus_motion::MotionState;
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, big_sur_sidebar, divider_style,
    glass_card, glass_input, glass_scrollable_style, glass_toggle, lottus_button, radius,
    sidebar_section_title_themed, spacing, status_badge_themed, wallpaper_backdrop,
    window_backdrop, window_traffic_lights, with_alpha,
};

use crate::appearance_views::{view_appearance, view_overview_wallpaper_strip};
use crate::motion_views::{view_big_sur_dock, view_motion_lab, view_spring_toggle};
use crate::{BackdropMode, DemoApp, DemoPage, Message, PlatformSnapshot, RefreshTarget};

/// Renders the full two-pane Big Sur layout over the live 4K SVG wallpaper or gradient backdrop.
pub fn view_app(app: &DemoApp) -> Element<'_, Message> {
    let sidebar = view_sidebar(app);

    let main_body = match app.page {
        DemoPage::Overview => view_overview(app),
        DemoPage::Appearance => view_appearance(app),
        DemoPage::MotionLab => view_motion_lab(app),
        DemoPage::Components => view_components(app),
        DemoPage::Controls => view_controls(app),
        DemoPage::System => view_system(app),
    };

    let scrollable_content = scrollable(container(main_body).padding(Padding {
        top: 4.0,
        right: 12.0,
        bottom: 16.0,
        left: 0.0,
    }))
    .height(Length::Fill)
    .style(glass_scrollable_style);

    let right_pane = column![
        view_header(app),
        rule::horizontal(1).style(divider_style),
        scrollable_content,
        view_big_sur_dock(app),
        view_status_footer(app),
    ]
    .spacing(12)
    .width(Length::Fill)
    .height(Length::Fill);

    let shell = container(
        row![sidebar, right_pane]
            .spacing(spacing::LG)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(spacing::MD));

    match app.backdrop_mode {
        BackdropMode::VectorSvg => wallpaper_backdrop(
            &app.wallpapers,
            app.selected_wallpaper,
            app.motion.theme.light_factor(),
            shell,
        ),
        BackdropMode::AtmosphereGradient => window_backdrop(shell).into(),
    }
}

fn view_sidebar(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let mode = app.motion.theme.mode();

    let brand_header = column![
        window_traffic_lights(),
        column![
            text(OS_NAME).size(20).color(tokens.text_primary),
            text(format!("{OS_CODENAME} · {}", mode.display_name()))
                .size(12)
                .color(tokens.amethyst_primary),
        ]
        .spacing(2),
    ]
    .spacing(14);

    let navigation = column![
        sidebar_section_title_themed("DESIGN SYSTEM & MOTION", &tokens),
        stack![
            view_sidebar_pill(app, &tokens),
            view_sidebar_nav_buttons(app, &tokens),
        ],
    ]
    .spacing(6);

    let platform_badge = match app.snapshot.as_ref().map(|s| s.kind) {
        Some(PlatformKind::WindowsDev) => {
            status_badge_themed("Windows Dev", BadgeTone::Warning, &tokens)
        }
        Some(PlatformKind::LinuxProduction) => {
            status_badge_themed("Linux Native", BadgeTone::Success, &tokens)
        }
        None => status_badge_themed("Offline", BadgeTone::Danger, &tokens),
    };

    let footer = glass_card(
        column![
            text("Motor Gráfico & Tema")
                .size(11)
                .color(tokens.text_muted),
            text("iced 0.14 · wgpu · svg")
                .size(13)
                .color(tokens.text_primary),
            row![
                status_badge_themed(
                    format!("{TARGET_REFRESH_RATE_HZ}Hz"),
                    BadgeTone::Accent,
                    &tokens,
                ),
                platform_badge,
            ]
            .spacing(spacing::XS),
        ]
        .spacing(8),
        CardElevation::Subtle,
    )
    .width(Length::Fill);

    big_sur_sidebar(brand_header, navigation, footer).into()
}

fn view_sidebar_pill<'a>(app: &'a DemoApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let tokens = *tokens;
    let indicator_y = app.motion.sidebar_y.value().max(0.0);

    let sliding_pill = container(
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

    container(sliding_pill)
        .width(Length::Fill)
        .padding(Padding {
            top: indicator_y,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        })
        .into()
}

fn view_sidebar_nav_buttons<'a>(
    app: &'a DemoApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let total_clicks = app.primary_clicks + app.secondary_clicks + app.ghost_clicks;
    let display_count = app.snapshot.as_ref().map_or(0, |s| s.displays.len());
    let active_springs = app.motion.active_spring_count();

    column![
        animated_sidebar_button(
            "◆",
            "Visão Geral",
            Some("165Hz".to_owned()),
            app.page == DemoPage::Overview,
            tokens,
            Message::SelectPage(DemoPage::Overview),
        ),
        animated_sidebar_button(
            "◐",
            "Temas & Wallpapers",
            Some(if app.motion.theme.mode().is_dark() {
                "Dark".to_owned()
            } else {
                "Light".to_owned()
            }),
            app.page == DemoPage::Appearance,
            tokens,
            Message::SelectPage(DemoPage::Appearance),
        ),
        animated_sidebar_button(
            "✦",
            "Física 165Hz",
            (active_springs > 0).then(|| active_springs.to_string()),
            app.page == DemoPage::MotionLab,
            tokens,
            Message::SelectPage(DemoPage::MotionLab),
        ),
        animated_sidebar_button(
            "❖",
            "Botões & Cards",
            (total_clicks > 0).then(|| total_clicks.to_string()),
            app.page == DemoPage::Components,
            tokens,
            Message::SelectPage(DemoPage::Components),
        ),
        animated_sidebar_button(
            "◉",
            "Inputs & Switches",
            None,
            app.page == DemoPage::Controls,
            tokens,
            Message::SelectPage(DemoPage::Controls),
        ),
        animated_sidebar_button(
            "⬡",
            "Sistema & RTX 3060",
            Some(display_count.to_string()),
            app.page == DemoPage::System,
            tokens,
            Message::SelectPage(DemoPage::System),
        ),
    ]
    .spacing(6)
    .into()
}

fn animated_sidebar_button<'a>(
    glyph: &'a str,
    label: &'a str,
    count_tag: Option<String>,
    is_selected: bool,
    tokens: &PurpleObsidianTokens,
    on_press: Message,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let glyph_color = if is_selected {
        tokens.amethyst_primary
    } else {
        tokens.text_secondary
    };

    let mut content = row![
        space::horizontal().width(6),
        text(glyph).size(14).color(glyph_color),
        text(label).size(14),
        space::horizontal(),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center);

    if let Some(tag) = count_tag {
        let tag_color = if is_selected {
            tokens.text_primary
        } else {
            tokens.text_muted
        };
        let pill = container(text(tag).size(11).color(tag_color))
            .padding(Padding::from([2, 7]))
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(with_alpha(
                    tokens.amethyst_primary,
                    if is_selected { 0.22 } else { 0.12 },
                ))),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: radius::PILL.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(tag_color),
                snap: true,
            });
        content = content.push(pill);
    }

    button(content)
        .width(Length::Fill)
        .height(40)
        .padding(Padding::from([0, 10]))
        .on_press(on_press)
        .style(move |_theme: &Theme, status| {
            let (bg, text_color) = match status {
                button::Status::Hovered if !is_selected => (
                    Some(Background::Color(with_alpha(tokens.amethyst_primary, 0.10))),
                    tokens.text_primary,
                ),
                _ if is_selected => (None, tokens.text_primary),
                _ => (None, tokens.text_secondary),
            };
            button::Style {
                background: bg,
                text_color,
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

fn view_header(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let mode = app.motion.theme.mode();

    let titles = column![
        text(app.page.title()).size(26).color(tokens.text_primary),
        text(app.page.subtitle())
            .size(13)
            .color(tokens.text_secondary),
    ]
    .spacing(4);

    let search = glass_input("Filtrar componentes...", &app.quick_search)
        .on_input(Message::QuickSearchChanged)
        .width(210);

    let theme_toggle_btn = lottus_button(
        if mode.is_dark() {
            "☀ Lotus Mist"
        } else {
            "☾ Obsidian"
        },
        ButtonVariant::Secondary,
    )
    .on_press(Message::ToggleTheme);

    let refresh =
        lottus_button("Atualizar", ButtonVariant::Ghost).on_press(Message::RefreshSnapshot);

    row![
        titles,
        space::horizontal(),
        search,
        theme_toggle_btn,
        refresh
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
    .into()
}

fn view_status_footer(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let metrics = app.motion.metrics();
    let active_springs = app.motion.active_spring_count();
    let is_animating = metrics.state == MotionState::Animating || active_springs > 0;
    let target_ms = f64::from(FRAME_BUDGET_165HZ.subsec_nanos()) / 1_000_000.0;

    let motion_badge = if is_animating {
        status_badge_themed(
            format!(
                "Animating · {:.0} FPS · {:.2}/{target_ms:.2} ms",
                metrics.fps, metrics.frametime_ms
            ),
            if metrics.within_budget {
                BadgeTone::Success
            } else {
                BadgeTone::Warning
            },
            &tokens,
        )
    } else {
        status_badge_themed(
            format!("Idle · 0 FPS · alvo {target_ms:.2} ms"),
            BadgeTone::Neutral,
            &tokens,
        )
    };

    let springs_badge = status_badge_themed(
        format!("{active_springs} molas ativas"),
        if active_springs > 0 {
            BadgeTone::Accent
        } else {
            BadgeTone::Neutral
        },
        &tokens,
    );

    let status_bar = row![
        motion_badge,
        springs_badge,
        text(&app.last_event).size(12).color(tokens.text_secondary),
        space::horizontal(),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center);

    glass_card(status_bar, CardElevation::Subtle)
        .padding(Padding::from([8, 14]))
        .width(Length::Fill)
        .into()
}

fn view_overview(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let mode = app.motion.theme.mode();

    let hero = glass_card(
        column![
            row![
                status_badge_themed("Etapa 1.4 · Fase 1 Completa", BadgeTone::Accent, &tokens),
                status_badge_themed(mode.display_name(), BadgeTone::Neutral, &tokens),
                status_badge_themed("4K SVG + 165Hz", BadgeTone::Success, &tokens),
            ]
            .spacing(spacing::XS),
            text(format!("{OS_NAME} — {OS_CODENAME}"))
                .size(28)
                .color(tokens.text_primary),
            text(
                "Temas dinâmicos Purple Obsidian (Dark) e Lotus Mist (Light) animados via \
                 SpringColor a 165Hz sobre wallpapers vetoriais autorais em 4K.",
            )
            .size(14)
            .color(tokens.text_secondary),
            row![
                lottus_button("Temas & Wallpapers 4K", ButtonVariant::Primary)
                    .on_press(Message::SelectPage(DemoPage::Appearance)),
                lottus_button("Laboratório 165Hz", ButtonVariant::Secondary)
                    .on_press(Message::SelectPage(DemoPage::MotionLab)),
                lottus_button("Alternar Dark / Light", ButtonVariant::Ghost)
                    .on_press(Message::ToggleTheme),
            ]
            .spacing(spacing::SM),
        ]
        .spacing(14),
        CardElevation::Accent,
    )
    .width(Length::Fill);

    column![
        hero,
        view_overview_wallpaper_strip(app),
        view_palette_card(app),
        view_overview_metrics(app),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

fn view_palette_card(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let is_light = app.motion.theme.mode().is_light();

    let swatches = if is_light {
        row![
            swatch_tile(
                "Lotus Mist Canvas",
                core_palette::LOTUS_MIST_CANVAS_HEX,
                tokens.obsidian_deep,
                app.selected_swatch == core_palette::LOTUS_MIST_CANVAS_HEX,
                &tokens,
            ),
            swatch_tile(
                "Lilac Glass Surface",
                core_palette::LOTUS_MIST_SURFACE_HEX,
                tokens.obsidian_surface,
                app.selected_swatch == core_palette::LOTUS_MIST_SURFACE_HEX,
                &tokens,
            ),
            swatch_tile(
                "Deep Amethyst",
                core_palette::LOTUS_MIST_PRIMARY_HEX,
                tokens.amethyst_primary,
                app.selected_swatch == core_palette::LOTUS_MIST_PRIMARY_HEX,
                &tokens,
            ),
            swatch_tile(
                "Lotus Accent",
                core_palette::LOTUS_MIST_ACCENT_HEX,
                tokens.orchid_accent,
                app.selected_swatch == core_palette::LOTUS_MIST_ACCENT_HEX,
                &tokens,
            ),
        ]
    } else {
        row![
            swatch_tile(
                "Obsidian Deep",
                core_palette::OBSIDIAN_DEEP_HEX,
                tokens.obsidian_deep,
                app.selected_swatch == core_palette::OBSIDIAN_DEEP_HEX,
                &tokens,
            ),
            swatch_tile(
                "Obsidian Surface",
                core_palette::OBSIDIAN_SURFACE_HEX,
                tokens.obsidian_surface,
                app.selected_swatch == core_palette::OBSIDIAN_SURFACE_HEX,
                &tokens,
            ),
            swatch_tile(
                "Amethyst Primary",
                core_palette::AMETHYST_PRIMARY_HEX,
                tokens.amethyst_primary,
                app.selected_swatch == core_palette::AMETHYST_PRIMARY_HEX,
                &tokens,
            ),
            swatch_tile(
                "Orchid Accent",
                core_palette::ORCHID_ACCENT_HEX,
                tokens.orchid_accent,
                app.selected_swatch == core_palette::ORCHID_ACCENT_HEX,
                &tokens,
            ),
        ]
    }
    .spacing(spacing::SM)
    .width(Length::Fill);

    glass_card(
        column![
            row![
                text(format!(
                    "Paleta Ativa — {} (lottus-core)",
                    app.motion.theme.mode().display_name()
                ))
                .size(16)
                .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!("Token: {}", app.selected_swatch),
                    BadgeTone::Accent,
                    &tokens,
                ),
            ]
            .align_y(Alignment::Center),
            swatches,
        ]
        .spacing(spacing::SM),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn swatch_tile<'a>(
    name: &'static str,
    hex: &'static str,
    color: Color,
    is_selected: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;

    let chip = container(text(""))
        .width(Length::Fill)
        .height(42)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                color: if is_selected {
                    tokens.amethyst_primary
                } else {
                    tokens.border_subtle
                },
                width: if is_selected { 2.0 } else { 1.0 },
                radius: radius::SM.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let body = column![
        chip,
        text(name).size(13).color(tokens.text_primary),
        text(hex).size(12).color(tokens.text_muted),
        lottus_button(
            if is_selected {
                "Selecionado"
            } else {
                "Inspecionar"
            },
            if is_selected {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            },
        )
        .on_press(Message::SelectSwatch(hex)),
    ]
    .spacing(6);

    glass_card(body, CardElevation::Subtle)
        .width(Length::FillPortion(1))
        .into()
}

fn view_overview_metrics(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();

    let gpu_summary = app
        .snapshot
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .map_or_else(
            || "Telemetria aguardando backend".to_owned(),
            |g| {
                format!(
                    "{} · {}°C · {}% VRAM",
                    g.name,
                    g.temperature_celsius,
                    g.vram_usage_percent()
                )
            },
        );

    let sched_summary = app
        .snapshot
        .as_ref()
        .and_then(|s| s.scheduler.as_ref())
        .map_or_else(
            || "Escalonador indisponível".to_owned(),
            |st| format!("{:?} ({})", st.profile, st.active_scheduler),
        );

    let card_left = glass_card(
        column![
            text("ORÇAMENTO DE FRAME").size(11).color(tokens.text_muted),
            text(format!("{TARGET_REFRESH_RATE_HZ} Hz · 6,06 ms"))
                .size(22)
                .color(tokens.amethyst_primary),
            text("Subscription window::frames() dorme automaticamente em Idle.")
                .size(13)
                .color(tokens.text_secondary),
        ]
        .spacing(6),
        CardElevation::Elevated,
    )
    .width(Length::FillPortion(1));

    let card_right = glass_card(
        column![
            text("AMBIENTE LOTTUS-CORE")
                .size(11)
                .color(tokens.text_muted),
            text(gpu_summary).size(15).color(tokens.text_primary),
            text(sched_summary).size(13).color(tokens.text_secondary),
        ]
        .spacing(6),
        CardElevation::Elevated,
    )
    .width(Length::FillPortion(1));

    row![card_left, card_right]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_components(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();

    column![
        view_buttons_card(app, &tokens),
        view_badges_card(&tokens),
        view_elevation_cards(&tokens),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

fn view_buttons_card<'a>(app: &'a DemoApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let primary_btn = lottus_button(
        format!("Ação Primária ({})", app.primary_clicks),
        ButtonVariant::Primary,
    )
    .on_press(Message::PrimaryActionPressed);

    let mut secondary_btn = lottus_button(
        format!("Secundário Glass ({})", app.secondary_clicks),
        ButtonVariant::Secondary,
    );
    let mut ghost_btn = lottus_button(
        format!("Ghost Discreto ({})", app.ghost_clicks),
        ButtonVariant::Ghost,
    );

    if !app.disable_secondary_actions {
        secondary_btn = secondary_btn.on_press(Message::SecondaryActionPressed);
        ghost_btn = ghost_btn.on_press(Message::GhostActionPressed);
    }

    glass_card(
        column![
            row![
                text("Botões Interativos").size(17).color(tokens.text_primary),
                space::horizontal(),
                glass_toggle(
                    "Desabilitar secundários",
                    app.disable_secondary_actions,
                    Message::ToggleDisableActions,
                ),
            ]
            .align_y(Alignment::Center),
            text("Hierarquia visual Big Sur adaptada para Dark (Purple Obsidian) e Light (Lotus Mist).")
                .size(13)
                .color(tokens.text_secondary),
            row![
                primary_btn,
                secondary_btn,
                ghost_btn,
                space::horizontal(),
                lottus_button("Zerar Contadores", ButtonVariant::Ghost)
                    .on_press(Message::ResetDemoState),
            ]
            .spacing(spacing::SM)
            .align_y(Alignment::Center),
        ]
        .spacing(14),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_badges_card<'a>(tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    glass_card(
        column![
            text("Badges de Status").size(17).color(tokens.text_primary),
            text("Pílulas translúcidas calibradas para contraste nítido em ambos os temas.")
                .size(13)
                .color(tokens.text_secondary),
            row![
                status_badge_themed("Accent · 165Hz", BadgeTone::Accent, tokens),
                status_badge_themed("Success · wgpu OK", BadgeTone::Success, tokens),
                status_badge_themed("Warning · Windows Mock", BadgeTone::Warning, tokens),
                status_badge_themed("Danger · db.lck Ativo", BadgeTone::Danger, tokens),
                status_badge_themed("Neutral · v0.1.0", BadgeTone::Neutral, tokens),
            ]
            .spacing(spacing::SM),
        ]
        .spacing(12),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_elevation_cards<'a>(tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    row![
        glass_card(
            column![
                status_badge_themed("Subtle", BadgeTone::Neutral, tokens),
                text("Camada Sutil").size(16).color(tokens.text_primary),
                text("Ideal para painéis internos e agrupamentos secundários.")
                    .size(13)
                    .color(tokens.text_secondary),
            ]
            .spacing(8),
            CardElevation::Subtle,
        )
        .width(Length::FillPortion(1)),
        glass_card(
            column![
                status_badge_themed("Elevated", BadgeTone::Accent, tokens),
                text("Camada Elevada").size(16).color(tokens.text_primary),
                text("Superfície padrão com borda orquídea e sombra ambiente Big Sur.")
                    .size(13)
                    .color(tokens.text_secondary),
            ]
            .spacing(8),
            CardElevation::Elevated,
        )
        .width(Length::FillPortion(1)),
        glass_card(
            column![
                status_badge_themed("Accent", BadgeTone::Success, tokens),
                text("Camada Destaque").size(16).color(tokens.text_primary),
                text("Gradiente ametista translúcido para hero cards e ações principais.")
                    .size(13)
                    .color(tokens.text_secondary),
            ]
            .spacing(8),
            CardElevation::Accent,
        )
        .width(Length::FillPortion(1)),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

fn view_controls(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();

    row![
        view_inputs_card(app, &tokens),
        view_toggles_card(app, &tokens),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

fn view_inputs_card<'a>(app: &'a DemoApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    glass_card(
        column![
            text("Inputs de Texto Glassmorphism")
                .size(17)
                .color(tokens.text_primary),
            text("Foco luminoso em Ametista/Orquídea calibrado para Dark e Light.")
                .size(13)
                .color(tokens.text_secondary),
            column![
                text("Nome do Perfil").size(12).color(tokens.text_muted),
                glass_input("Ex: Xeon + RTX 3060", &app.profile_name)
                    .on_input(Message::ProfileNameChanged),
            ]
            .spacing(6),
            column![
                text("Comando CLI (lottus)")
                    .size(12)
                    .color(tokens.text_muted),
                glass_input("Digite um comando...", &app.command_draft)
                    .on_input(Message::CommandDraftChanged),
            ]
            .spacing(6),
            column![
                text("Notas de Sessão").size(12).color(tokens.text_muted),
                glass_input("Anotações rápidas...", &app.notes_draft)
                    .on_input(Message::NotesDraftChanged),
            ]
            .spacing(6),
        ]
        .spacing(12),
        CardElevation::Elevated,
    )
    .width(Length::FillPortion(1))
    .into()
}

fn view_toggles_card<'a>(app: &'a DemoApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let is_165hz = app.refresh_target == RefreshTarget::High165Hz;

    glass_card(
        column![
            text("Toggles Big Sur Animados por Mola (snappy)")
                .size(17)
                .color(tokens.text_primary),
            text("Knob e cor da pista interpolados por lottus-motion + sincronizados com lottus-core.")
                .size(13)
                .color(tokens.text_secondary),
            view_spring_toggle(
                "Alvo de renderização 165Hz",
                "Orçamento de 6,06 ms por quadro",
                is_165hz,
                &app.motion.toggles[0],
                tokens,
                Message::ToggleTarget165Hz(!is_165hz),
            ),
            view_spring_toggle(
                "HDR 4K no display principal (DP-1)",
                "Atualiza DisplayBackend::set_hdr_enabled",
                app.hdr_primary_enabled,
                &app.motion.toggles[1],
                tokens,
                Message::TogglePrimaryHdr(!app.hdr_primary_enabled),
            ),
            view_spring_toggle(
                "Escalonador Gaming Low-Latency",
                "Atualiza SchedulerBackend::set_profile",
                app.gaming_scheduler_enabled,
                &app.motion.toggles[2],
                tokens,
                Message::ToggleGamingScheduler(!app.gaming_scheduler_enabled),
            ),
            rule::horizontal(1).style(divider_style),
            text(format!("Perfil: {} · $ {}", app.profile_name, app.command_draft))
                .size(12)
                .color(tokens.amethyst_primary),
        ]
        .spacing(10),
        CardElevation::Elevated,
    )
    .width(Length::FillPortion(1))
    .into()
}

fn view_system(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();

    let Some(snapshot) = app.snapshot.as_ref() else {
        return glass_card(
            text("Contexto de plataforma indisponível no ambiente atual.")
                .size(14)
                .color(tokens.danger),
            CardElevation::Elevated,
        )
        .width(Length::Fill)
        .into();
    };

    let top_row = row![
        view_gpu_card(snapshot, &tokens),
        view_displays_card(snapshot, &tokens),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    let bottom_row = row![
        view_packages_card(app, snapshot, &tokens),
        view_paths_card(snapshot, &tokens),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    column![top_row, bottom_row]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_gpu_card<'a>(
    snapshot: &'a PlatformSnapshot,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let body = if let Some(gpu) = snapshot.gpu.as_ref() {
        column![
            row![
                text("GPU & Telemetria").size(16).color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!("{}°C", gpu.temperature_celsius),
                    BadgeTone::Success,
                    tokens,
                ),
            ]
            .align_y(Alignment::Center),
            text(&gpu.name).size(14).color(tokens.amethyst_primary),
            text(format!(
                "Uso GPU: {}% · VRAM: {} / {} MiB ({}%)",
                gpu.utilization_percent,
                gpu.vram_used_mib,
                gpu.vram_total_mib,
                gpu.vram_usage_percent()
            ))
            .size(13)
            .color(tokens.text_secondary),
            text(format!(
                "Clocks: Core {} MHz · Memória {} MHz",
                gpu.graphics_clock_mhz, gpu.memory_clock_mhz
            ))
            .size(13)
            .color(tokens.text_secondary),
        ]
        .spacing(8)
    } else {
        column![
            text("GPU & Telemetria").size(16).color(tokens.text_primary),
            status_badge_themed("NVML planejado (Etapa 2.4)", BadgeTone::Warning, tokens),
        ]
        .spacing(8)
    };

    glass_card(body, CardElevation::Elevated)
        .width(Length::FillPortion(1))
        .into()
}

fn view_displays_card<'a>(
    snapshot: &'a PlatformSnapshot,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut list = column![text("Monitores & HDR").size(16).color(tokens.text_primary)].spacing(8);

    if snapshot.displays.is_empty() {
        list = list.push(status_badge_themed(
            "Wayland planejado (Etapa 5.2)",
            BadgeTone::Warning,
            tokens,
        ));
    } else {
        for display in &snapshot.displays {
            let hdr_tone = match display.hdr {
                HdrStatus::Enabled { .. } => BadgeTone::Accent,
                HdrStatus::SupportedDisabled => BadgeTone::Neutral,
                HdrStatus::Unsupported => BadgeTone::Warning,
            };
            let hdr_label = match display.hdr {
                HdrStatus::Enabled { max_luminance_nits } => {
                    format!("HDR {max_luminance_nits} nits")
                }
                HdrStatus::SupportedDisabled => "SDR".to_owned(),
                HdrStatus::Unsupported => "Sem HDR".to_owned(),
            };

            list = list.push(
                row![
                    column![
                        text(format!("{} ({})", display.name, display.id))
                            .size(13)
                            .color(tokens.text_primary),
                        text(format!(
                            "{}x{} @ {}Hz · {:?}",
                            display.width_px,
                            display.height_px,
                            display.refresh_rate_hz,
                            display.color_space
                        ))
                        .size(12)
                        .color(tokens.text_muted),
                    ]
                    .spacing(2),
                    space::horizontal(),
                    status_badge_themed(hdr_label, hdr_tone, tokens),
                ]
                .align_y(Alignment::Center),
            );
        }
    }

    glass_card(list, CardElevation::Elevated)
        .width(Length::FillPortion(1))
        .into()
}

fn view_packages_card<'a>(
    app: &'a DemoApp,
    snapshot: &'a PlatformSnapshot,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let lock_badge = if snapshot.db_locked {
        status_badge_themed("db.lck Ativo", BadgeTone::Danger, tokens)
    } else {
        status_badge_themed("db.lck Livre", BadgeTone::Success, tokens)
    };

    let mut content = column![
        row![
            text("Catálogo LottusStore (Mock)")
                .size(16)
                .color(tokens.text_primary),
            space::horizontal(),
            lock_badge,
        ]
        .align_y(Alignment::Center),
        glass_input("Buscar pacote (ex: proton, firefox)...", &app.package_query)
            .on_input(Message::PackageQueryChanged),
    ]
    .spacing(10);

    for pkg in &snapshot.packages {
        let tone = if pkg.installed {
            BadgeTone::Success
        } else {
            BadgeTone::Neutral
        };
        let state_label = if pkg.installed {
            "Instalado"
        } else {
            "Disponível"
        };

        content = content.push(
            row![
                column![
                    text(format!("{} {}", pkg.name, pkg.version))
                        .size(13)
                        .color(tokens.text_primary),
                    text(format!("{} · {:?}", pkg.id, pkg.source))
                        .size(11)
                        .color(tokens.text_muted),
                ]
                .spacing(2),
                space::horizontal(),
                status_badge_themed(state_label, tone, tokens),
            ]
            .align_y(Alignment::Center),
        );
    }

    glass_card(content, CardElevation::Elevated)
        .width(Length::FillPortion(1))
        .into()
}

fn view_paths_card<'a>(
    snapshot: &'a PlatformSnapshot,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let audio_label = snapshot.audio_devices.first().map_or_else(
        || "PipeWire planejado (Etapa 4.2)".to_owned(),
        |dev| format!("{} ({} Hz)", dev.name, dev.sample_rate_hz),
    );

    let content = column![
        text("Diretórios, IPC & Áudio")
            .size(16)
            .color(tokens.text_primary),
        text(format!("Config: {}", snapshot.paths.config_dir.display()))
            .size(12)
            .color(tokens.text_secondary),
        text(format!("Dados: {}", snapshot.paths.data_dir.display()))
            .size(12)
            .color(tokens.text_secondary),
        text(format!("Cache: {}", snapshot.paths.cache_dir.display()))
            .size(12)
            .color(tokens.text_secondary),
        text(format!("IPC: {}", snapshot.paths.ipc_endpoint))
            .size(12)
            .color(tokens.amethyst_primary),
        rule::horizontal(1).style(divider_style),
        text(format!("Áudio padrão: {audio_label}"))
            .size(12)
            .color(tokens.text_secondary),
    ]
    .spacing(8);

    glass_card(content, CardElevation::Elevated)
        .width(Length::FillPortion(1))
        .into()
}
