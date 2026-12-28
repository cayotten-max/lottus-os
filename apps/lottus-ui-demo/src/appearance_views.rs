//! Live dynamic theme switcher and 4K authorial SVG wallpaper picker view.

use iced::mouse::Interaction;
use iced::widget::{column, container, mouse_area, row, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Theme};
use lottus_core::ThemeMode;
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, WallpaperCatalog, WallpaperId,
    WallpaperMeta, glass_card, glass_toggle, lottus_button, radius, spacing, status_badge_themed,
    wallpaper_preview, with_alpha,
};

use crate::{BackdropMode, DemoApp, Message};

/// Renders the **Temas & Wallpapers** gallery page for live glassmorphism validation.
pub fn view_appearance(app: &DemoApp) -> Element<'_, Message> {
    column![view_theme_switcher_card(app), view_wallpaper_gallery(app)]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .into()
}

fn view_theme_switcher_card(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let mode = app.motion.theme.mode();
    let light_pct = app.motion.theme.light_factor() * 100.0;
    let is_svg = app.backdrop_mode == BackdropMode::VectorSvg;

    let dark_btn = lottus_button(
        "Purple Obsidian (Dark)",
        if mode.is_dark() {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        },
    )
    .on_press(Message::SetThemeMode(ThemeMode::Dark));

    let light_btn = lottus_button(
        "Lotus Mist (Light)",
        if mode.is_light() {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        },
    )
    .on_press(Message::SetThemeMode(ThemeMode::Light));

    let blend_bar = view_theme_blend_bar(app.motion.theme.light_factor(), &tokens);

    glass_card(
        column![
            row![
                text("Sistema de Temas Dinâmicos (165Hz SpringColor)")
                    .size(17)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(mode.display_name(), BadgeTone::Accent, &tokens),
                status_badge_themed(
                    format!("Transição Light: {light_pct:.0}%"),
                    if app.motion.theme.is_active() {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                    &tokens,
                ),
            ]
            .spacing(spacing::XS)
            .align_y(Alignment::Center),
            text(
                "Alterna suavemente canvas, superfícies de vidro fosco, bordas, textos e \
                 variante Dark/Light do wallpaper SVG 4K sem piscar a tela.",
            )
            .size(13)
            .color(tokens.text_secondary),
            row![
                dark_btn,
                light_btn,
                lottus_button("Alternar Tema", ButtonVariant::Ghost).on_press(Message::ToggleTheme),
                space::horizontal(),
                blend_bar,
            ]
            .spacing(spacing::SM)
            .align_y(Alignment::Center),
            row![
                glass_toggle(
                    "Usar Wallpaper Vetorial SVG 4K atrás do glassmorphism",
                    is_svg,
                    Message::ToggleWallpaperBackdrop,
                ),
                space::horizontal(),
                status_badge_themed(
                    if is_svg {
                        "Fundo: SVG 4K (VRAM)"
                    } else {
                        "Fundo: Gradiente Atmosférico"
                    },
                    BadgeTone::Neutral,
                    &tokens,
                ),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
        CardElevation::Accent,
    )
    .width(Length::Fill)
    .into()
}

fn view_theme_blend_bar<'a>(
    light_factor: f32,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let blend_fill_width = (light_factor * 220.0).clamp(6.0, 220.0);

    container(
        container(text(""))
            .width(blend_fill_width)
            .height(8)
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
    )
    .width(220)
    .height(8)
    .style(move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(tokens.orchid_accent, 0.20))),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: radius::PILL.into(),
        },
        shadow: Shadow::default(),
        text_color: None,
        snap: true,
    })
    .into()
}

fn view_wallpaper_gallery(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let mode = app.motion.theme.mode();
    let metas = WallpaperCatalog::all_metadata();

    let row_top = row![
        view_wallpaper_tile(app, metas[0], mode, &tokens),
        view_wallpaper_tile(app, metas[1], mode, &tokens),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    let row_bottom = row![
        view_wallpaper_tile(app, metas[2], mode, &tokens),
        view_wallpaper_tile(app, metas[3], mode, &tokens),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill);

    glass_card(
        column![
            row![
                text("Pacote Inicial de Wallpapers Vetoriais Autorais (4K SVG)")
                    .size(17)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!("Ativo: {}", app.selected_wallpaper.metadata().name),
                    BadgeTone::Success,
                    &tokens,
                ),
            ]
            .align_y(Alignment::Center),
            text(
                "Clique em qualquer wallpaper para aplicá-lo ao vivo atrás da barra lateral \
                 Big Sur, cards translúcidos e Mini-Dock.",
            )
            .size(13)
            .color(tokens.text_secondary),
            row_top,
            row_bottom,
        ]
        .spacing(14),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_wallpaper_tile<'a>(
    app: &'a DemoApp,
    meta: WallpaperMeta,
    mode: ThemeMode,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let is_selected = app.selected_wallpaper == meta.id;
    let preview = wallpaper_preview(&app.wallpapers, meta.id, mode, 128.0);

    let framed_preview = container(preview)
        .width(Length::Fill)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(tokens.obsidian_deep)),
            border: Border {
                color: if is_selected {
                    tokens.amethyst_primary
                } else {
                    tokens.border_subtle
                },
                width: if is_selected { 2.0 } else { 1.0 },
                radius: radius::MD.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let tags_row = row![
        status_badge_themed(meta.palette_tags[0], BadgeTone::Neutral, &tokens),
        status_badge_themed(meta.palette_tags[1], BadgeTone::Accent, &tokens),
        status_badge_themed(meta.palette_tags[2], BadgeTone::Neutral, &tokens),
    ]
    .spacing(spacing::XS);

    let card = glass_card(
        column![
            framed_preview,
            row![
                column![
                    text(meta.name).size(15).color(tokens.text_primary),
                    text(meta.subtitle).size(12).color(tokens.text_secondary),
                ]
                .spacing(2),
                space::horizontal(),
                status_badge_themed(
                    if is_selected { "Em Uso" } else { "4K SVG" },
                    if is_selected {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                    &tokens,
                ),
            ]
            .align_y(Alignment::Center),
            tags_row,
            text(if mode.is_dark() {
                meta.dark_asset_path
            } else {
                meta.light_asset_path
            })
            .size(11)
            .color(tokens.text_muted),
        ]
        .spacing(8),
        if is_selected {
            CardElevation::Accent
        } else {
            CardElevation::Subtle
        },
    )
    .width(Length::Fill);

    let interactive = mouse_area(card)
        .on_press(Message::SelectWallpaper(meta.id))
        .interaction(Interaction::Pointer);

    container(interactive).width(Length::FillPortion(1)).into()
}

/// Compact quick-picker strip of the 4 wallpapers embedded on the Overview page.
pub fn view_overview_wallpaper_strip(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let mode = app.motion.theme.mode();

    let mut strip = row![].spacing(spacing::SM).width(Length::Fill);
    for id in WallpaperId::ALL {
        let meta = id.metadata();
        let active = app.selected_wallpaper == id;
        let btn = lottus_button(
            meta.name,
            if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
        )
        .on_press(Message::SelectWallpaper(id));
        strip = strip.push(btn);
    }

    glass_card(
        row![
            column![
                text("Wallpaper 4K Ativo")
                    .size(14)
                    .color(tokens.text_primary),
                text(format!(
                    "{} · Variante {}",
                    app.selected_wallpaper.metadata().name,
                    mode.display_name()
                ))
                .size(12)
                .color(tokens.text_secondary),
            ]
            .spacing(2),
            space::horizontal(),
            strip.width(Length::Shrink),
        ]
        .spacing(spacing::MD)
        .align_y(Alignment::Center),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}
