//! Big Sur Purple UI views for **`Lottus Files`**: Sidebar, Tabs, Breadcrumbs, Grid/List/Columns, and Dialogs.

use std::path::Path;

use iced::widget::{
    Id, button, column, container, mouse_area, row, scrollable, space, stack, text,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use lottus_core::OS_NAME;
use lottus_files_core::{
    FileEntry, FileViewMode, MillerColumn, SortKey, SortOrder, breadcrumbs_for_path,
    format_byte_size, format_system_time,
};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, DEFAULT_SIDEBAR_WIDTH, PurpleObsidianTokens,
    big_sur_sidebar, glass_card, glass_input, glass_scrollable_style, lottus_button, radius,
    sidebar_item_themed, sidebar_section_title_themed, spacing, status_badge_themed,
    wallpaper_backdrop, window_traffic_lights, with_alpha,
};

use crate::{ActiveDialog, ClipboardMode, LottusFilesApp, Message, SEARCH_INPUT_ID};

/// Renders the full **`Lottus Files`** shell with wallpaper backdrop, `QuickLook`, and modal dialogs.
pub fn view_app(app: &LottusFilesApp) -> Element<'_, Message> {
    let tokens = app.theme.tokens();

    let shell = row![view_sidebar(app, &tokens), view_workspace(app, &tokens),]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill);

    let mut layers: Vec<Element<'_, Message>> = vec![shell.into()];

    if app.quicklook.is_visible() {
        layers.push(app.quicklook.view_overlay(&tokens));
    }

    if let Some(dialog) = app.active_dialog.as_ref() {
        layers.push(view_dialog_overlay(dialog, &tokens));
    }

    let stacked = stack(layers).width(Length::Fill).height(Length::Fill);

    wallpaper_backdrop(
        &app.wallpapers,
        app.backdrop_wallpaper,
        app.theme.light_factor(),
        stacked,
    )
}

fn view_sidebar<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let current_dir = &app.tabs.active().current_dir;

    let header = column![
        row![
            window_traffic_lights(),
            space::horizontal(),
            status_badge_themed("Files", BadgeTone::Accent, &tokens),
        ]
        .align_y(Alignment::Center),
        text("Lottus Files").size(18).color(tokens.text_primary),
    ]
    .spacing(6);

    let mut nav = column![sidebar_section_title_themed("FAVORITOS", &tokens)].spacing(6);

    for fav in &app.favorites {
        let active = current_dir == &fav.path;
        nav = nav.push(sidebar_item_themed(
            fav.kind.glyph(),
            fav.label.as_str(),
            None,
            active,
            Message::NavigateTo(fav.path.clone()),
            &tokens,
        ));
    }

    nav = nav.push(space::vertical().height(8));
    nav = nav.push(sidebar_section_title_themed("DISPOSITIVOS", &tokens));

    for vol in &app.volumes {
        let active = current_dir == &vol.mount_path;
        let icon = if vol.is_system { "💽" } else { "🖴" };
        nav = nav.push(sidebar_item_themed(
            icon,
            vol.label.as_str(),
            None,
            active,
            Message::NavigateTo(vol.mount_path.clone()),
            &tokens,
        ));
    }

    let telemetry = app.clock.metrics();
    let gpu_badge = if app.needs_frame_ticks() {
        status_badge_themed(
            format!("165Hz • {:.0} FPS", telemetry.fps),
            BadgeTone::Accent,
            &tokens,
        )
    } else {
        status_badge_themed("GPU Idle (0%)", BadgeTone::Success, &tokens)
    };

    let footer = column![
        gpu_badge,
        row![
            lottus_button(
                format!("Tema: {}", app.theme.mode().display_name()),
                ButtonVariant::Ghost,
            )
            .on_press(Message::ToggleTheme)
            .width(Length::Fill),
        ],
        text(format!("{OS_NAME} • Big Sur Purple"))
            .size(11)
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

fn view_workspace<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tab_bar = view_tab_bar(app, tokens);
    let nav_bar = view_navigation_bar(app, tokens);
    let action_bar = view_action_bar(app);

    let main_viewport: Element<'a, Message> = if app.is_loading_dir {
        container(
            text("Lendo diretório assincronamente via tokio::fs...")
                .size(14)
                .color(tokens.text_secondary),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else if app.showing_recursive_results() {
        view_recursive_results(app, tokens)
    } else {
        match app.view_mode {
            FileViewMode::Grid => view_grid(app, tokens),
            FileViewMode::List => view_list(app, tokens),
            FileViewMode::Columns => view_miller_columns(app, tokens),
        }
    };

    let status_bar = view_status_bar(app, tokens);

    container(
        column![tab_bar, nav_bar, action_bar, main_viewport, status_bar]
            .spacing(spacing::SM)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(spacing::MD))
    .into()
}

fn view_tab_bar<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let mut tabs_row = row![].spacing(6).align_y(Alignment::Center);
    let active_idx = app.tabs.active_index();
    let multi_tab = app.tabs.tabs().len() > 1;

    for (idx, tab) in app.tabs.tabs().iter().enumerate() {
        let is_active = idx == active_idx;
        let title = truncate_label(&tab.title(), 22);

        let mut pill_row = row![text(title).size(12.5).color(if is_active {
            tokens.text_primary
        } else {
            tokens.text_secondary
        }),]
        .spacing(6)
        .align_y(Alignment::Center);

        if multi_tab {
            pill_row = pill_row.push(
                button(text("×").size(12).color(tokens.text_muted))
                    .padding([1, 5])
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: tokens.text_muted,
                        ..button::Style::default()
                    })
                    .on_press(Message::CloseTab(idx)),
            );
        }

        let tab_btn = button(pill_row)
            .padding([6, 12])
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if is_active {
                        with_alpha(tokens.amethyst_primary, 0.34)
                    } else if hovered {
                        with_alpha(tokens.glass_elevated, 0.72)
                    } else {
                        with_alpha(tokens.obsidian_surface, 0.56)
                    })),
                    text_color: tokens.text_primary,
                    border: Border {
                        color: if is_active {
                            with_alpha(tokens.orchid_accent, 0.65)
                        } else {
                            tokens.border_subtle
                        },
                        width: 1.0,
                        radius: radius::MD.into(),
                    },
                    ..button::Style::default()
                }
            })
            .on_press(Message::SelectTab(idx));

        tabs_row = tabs_row.push(tab_btn);
    }

    tabs_row =
        tabs_row.push(lottus_button("+ Nova Aba", ButtonVariant::Ghost).on_press(Message::NewTab));
    tabs_row = tabs_row.push(space::horizontal());
    tabs_row = tabs_row.push(status_badge_themed(
        format!("{} aba(s)", app.tabs.tabs().len()),
        BadgeTone::Neutral,
        &tokens,
    ));

    tabs_row.into()
}

fn view_navigation_bar<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let tab = app.tabs.active();

    let back_btn = if tab.can_go_back() {
        lottus_button("←", ButtonVariant::Secondary).on_press(Message::GoBack)
    } else {
        lottus_button("←", ButtonVariant::Ghost)
    };

    let fwd_btn = if tab.can_go_forward() {
        lottus_button("→", ButtonVariant::Secondary).on_press(Message::GoForward)
    } else {
        lottus_button("→", ButtonVariant::Ghost)
    };

    let up_btn = lottus_button("↑", ButtonVariant::Secondary).on_press(Message::GoUp);

    let crumbs = breadcrumbs_for_path(&tab.current_dir);
    let mut crumb_row = row![].spacing(4).align_y(Alignment::Center);
    let last_idx = crumbs.len().saturating_sub(1);

    for (idx, seg) in crumbs.into_iter().enumerate() {
        let is_last = idx == last_idx;
        crumb_row = crumb_row.push(
            lottus_button(
                seg.label,
                if is_last {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::NavigateTo(seg.path)),
        );
        if !is_last {
            crumb_row = crumb_row.push(text("›").size(13).color(tokens.text_muted));
        }
    }

    let crumb_bar = container(
        scrollable(crumb_row)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(2).scroller_width(2),
            ))
            .style(glass_scrollable_style),
    )
    .width(Length::Fill)
    .padding([4, 8])
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(tokens.obsidian_surface, 0.56))),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: radius::MD.into(),
        },
        ..container::Style::default()
    });

    let mut mode_row = row![].spacing(4).align_y(Alignment::Center);
    for mode in FileViewMode::ALL {
        let active = app.view_mode == mode;
        mode_row = mode_row.push(
            lottus_button(
                mode.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SetViewMode(mode)),
        );
    }

    let search_box = glass_input("Buscar (Ctrl+F)...", &app.search.query)
        .id(Id::new(SEARCH_INPUT_ID))
        .on_input(Message::SearchQueryChanged)
        .on_submit(Message::TriggerRecursiveSearch)
        .width(Length::Fixed(210.0));

    let search_action = if app.search.is_searching {
        lottus_button("Cancelar", ButtonVariant::Secondary).on_press(Message::CancelRecursiveSearch)
    } else {
        lottus_button("Recursiva", ButtonVariant::Secondary)
            .on_press(Message::TriggerRecursiveSearch)
    };

    row![
        back_btn,
        fwd_btn,
        up_btn,
        crumb_bar,
        mode_row,
        search_box,
        search_action,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn view_action_bar(app: &LottusFilesApp) -> Element<'_, Message> {
    let has_sel = app.selected_entry().is_some();

    let quicklook_btn = if has_sel {
        lottus_button("👁 QuickLook (Espaço)", ButtonVariant::Primary)
            .on_press(Message::ToggleQuickLook)
    } else {
        lottus_button("👁 QuickLook (Espaço)", ButtonVariant::Ghost)
    };

    let open_btn = if has_sel {
        lottus_button("Abrir", ButtonVariant::Secondary).on_press(Message::OpenSelected)
    } else {
        lottus_button("Abrir", ButtonVariant::Ghost)
    };

    let rename_btn = if has_sel {
        lottus_button("Renomear (F2)", ButtonVariant::Ghost).on_press(Message::OpenRenameDialog)
    } else {
        lottus_button("Renomear (F2)", ButtonVariant::Ghost)
    };

    let copy_btn = if has_sel {
        lottus_button("Copiar", ButtonVariant::Ghost)
            .on_press(Message::StageClipboard(ClipboardMode::Copy))
    } else {
        lottus_button("Copiar", ButtonVariant::Ghost)
    };

    let cut_btn = if has_sel {
        lottus_button("Mover", ButtonVariant::Ghost)
            .on_press(Message::StageClipboard(ClipboardMode::Move))
    } else {
        lottus_button("Mover", ButtonVariant::Ghost)
    };

    let paste_btn = if let Some((mode, _)) = &app.clipboard {
        let lbl = match mode {
            ClipboardMode::Copy => "Colar Cópia",
            ClipboardMode::Move => "Mover Aqui",
        };
        lottus_button(lbl, ButtonVariant::Primary).on_press(Message::PasteClipboard)
    } else {
        lottus_button("Colar", ButtonVariant::Ghost)
    };

    let delete_btn = if has_sel {
        lottus_button("🗑 Excluir", ButtonVariant::Ghost).on_press(Message::OpenDeleteConfirm)
    } else {
        lottus_button("🗑 Excluir", ButtonVariant::Ghost)
    };

    let copy_path_btn = if has_sel {
        lottus_button("Copiar Caminho", ButtonVariant::Ghost).on_press(Message::CopySelectedPath)
    } else {
        lottus_button("Copiar Caminho", ButtonVariant::Ghost)
    };

    let hidden_label = if app.show_hidden {
        "Ocultos: ON"
    } else {
        "Ocultos: OFF"
    };

    let sort_arrow = match app.sort_order {
        SortOrder::Ascending => "↑",
        SortOrder::Descending => "↓",
    };

    glass_card(
        row![
            quicklook_btn,
            open_btn,
            lottus_button("+ Pasta", ButtonVariant::Secondary)
                .on_press(Message::OpenNewFolderDialog),
            rename_btn,
            copy_btn,
            cut_btn,
            paste_btn,
            delete_btn,
            copy_path_btn,
            space::horizontal(),
            lottus_button(
                format!("Ord: {} {sort_arrow}", app.sort_key.label()),
                ButtonVariant::Ghost,
            )
            .on_press(Message::CycleSortKey),
            lottus_button(
                hidden_label,
                if app.show_hidden {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::ToggleHidden),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
        CardElevation::Subtle,
    )
    .width(Length::Fill)
    .into()
}

fn view_grid<'a>(app: &'a LottusFilesApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let items = app.filtered_entries();
    if items.is_empty() {
        return view_empty_state(
            "Pasta vazia ou nenhum arquivo corresponde ao filtro.",
            tokens,
        );
    }

    let selected = app.tabs.active().selected_path.as_deref();
    let mut grid = column![].spacing(spacing::SM).width(Length::Fill);

    for chunk in items.chunks(4) {
        let mut line = row![].spacing(spacing::SM).width(Length::Fill);
        for entry in chunk {
            let is_sel = selected == Some(entry.path.as_path());
            line = line.push(view_grid_card(entry, is_sel, tokens));
        }
        for _ in chunk.len()..4 {
            line = line.push(space::horizontal().width(Length::Fill));
        }
        grid = grid.push(line);
    }

    scrollable(grid)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style)
        .into()
}

fn view_grid_card<'a>(
    entry: &'a FileEntry,
    selected: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let sub = if entry.is_dir() {
        "Pasta".to_owned()
    } else {
        format_byte_size(entry.size_bytes)
    };

    let content = column![
        row![
            text(entry.preview_kind.icon_glyph()).size(26),
            space::horizontal(),
            status_badge_themed(
                entry.short_badge(),
                if entry.is_dir() {
                    BadgeTone::Accent
                } else {
                    BadgeTone::Neutral
                },
                &tokens,
            ),
        ]
        .align_y(Alignment::Center),
        text(truncate_label(&entry.name, 22))
            .size(13)
            .color(tokens.text_primary),
        text(sub).size(11.5).color(tokens.text_muted),
    ]
    .spacing(6);

    button(content)
        .width(Length::Fill)
        .padding(Padding::new(12.0))
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if selected {
                    with_alpha(tokens.amethyst_primary, 0.30)
                } else if hovered {
                    with_alpha(tokens.glass_elevated, 0.72)
                } else {
                    with_alpha(tokens.obsidian_surface, 0.62)
                })),
                text_color: tokens.text_primary,
                border: Border {
                    color: if selected {
                        tokens.orchid_accent
                    } else if hovered {
                        with_alpha(tokens.orchid_accent, 0.45)
                    } else {
                        tokens.border_subtle
                    },
                    width: if selected { 1.4 } else { 1.0 },
                    radius: radius::MD.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::ClickEntry(entry.path.clone()))
        .into()
}

fn view_list<'a>(app: &'a LottusFilesApp, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let items = app.filtered_entries();
    if items.is_empty() {
        return view_empty_state(
            "Pasta vazia ou nenhum arquivo corresponde ao filtro.",
            tokens,
        );
    }

    let header = container(
        row![
            sort_header_btn("Nome", SortKey::Name, app, tokens, Length::FillPortion(5)),
            sort_header_btn("Tipo", SortKey::Kind, app, tokens, Length::FillPortion(2)),
            sort_header_btn(
                "Tamanho",
                SortKey::Size,
                app,
                tokens,
                Length::FillPortion(2)
            ),
            sort_header_btn(
                "Modificado",
                SortKey::Modified,
                app,
                tokens,
                Length::FillPortion(3),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([6, 12])
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.glass_elevated,
            0.65,
        ))),
        border: Border {
            color: tokens_copy.border_subtle,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..container::Style::default()
    });

    let selected = app.tabs.active().selected_path.as_deref();
    let mut rows_col = column![].spacing(4);

    for (idx, entry) in items.iter().enumerate() {
        let is_sel = selected == Some(entry.path.as_path());
        rows_col = rows_col.push(view_list_row(entry, is_sel, idx % 2 == 1, tokens));
    }

    column![
        header,
        scrollable(rows_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(glass_scrollable_style),
    ]
    .spacing(6)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_list_row<'a>(
    entry: &'a FileEntry,
    is_sel: bool,
    zebra: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let size_str = if entry.is_dir() {
        "—".to_owned()
    } else {
        format_byte_size(entry.size_bytes)
    };
    let mod_str = format_system_time(entry.modified);

    let row_body = row![
        row![
            text(entry.preview_kind.icon_glyph()).size(14),
            text(truncate_label(&entry.name, 48))
                .size(13)
                .color(tokens.text_primary),
        ]
        .spacing(8)
        .width(Length::FillPortion(5))
        .align_y(Alignment::Center),
        text(entry.preview_kind.label())
            .size(12)
            .color(tokens.text_secondary)
            .width(Length::FillPortion(2)),
        text(size_str)
            .size(12)
            .color(tokens.text_secondary)
            .width(Length::FillPortion(2)),
        text(mod_str)
            .size(12)
            .color(tokens.text_muted)
            .width(Length::FillPortion(3)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    button(row_body)
        .width(Length::Fill)
        .padding([7, 12])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if is_sel {
                    with_alpha(tokens.amethyst_primary, 0.34)
                } else if hovered {
                    with_alpha(tokens.glass_elevated, 0.62)
                } else if zebra {
                    with_alpha(tokens.obsidian_surface, 0.56)
                } else {
                    with_alpha(tokens.obsidian_surface, 0.38)
                })),
                text_color: tokens.text_primary,
                border: Border {
                    color: if is_sel {
                        tokens.orchid_accent
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if is_sel { 1.0 } else { 0.0 },
                    radius: radius::SM.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::ClickEntry(entry.path.clone()))
        .into()
}

fn sort_header_btn<'a>(
    label: &'static str,
    key: SortKey,
    app: &LottusFilesApp,
    tokens: &PurpleObsidianTokens,
    width: Length,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let suffix = if app.sort_key == key {
        match app.sort_order {
            SortOrder::Ascending => " ▲",
            SortOrder::Descending => " ▼",
        }
    } else {
        ""
    };

    button(
        text(format!("{label}{suffix}"))
            .size(12)
            .color(if app.sort_key == key {
                tokens.orchid_accent
            } else {
                tokens.text_secondary
            }),
    )
    .width(width)
    .padding([2, 4])
    .style(move |_, _| button::Style {
        background: None,
        text_color: tokens.text_secondary,
        ..button::Style::default()
    })
    .on_press(Message::SetSortKey(key))
    .into()
}

fn view_miller_columns<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let mut columns_row = row![].spacing(8).height(Length::Fill);

    for col in &app.miller_columns {
        columns_row = columns_row.push(view_single_miller_column(col, tokens));
    }

    // Right-hand Finder inspector panel for the active selection.
    let inspector = view_column_inspector(app, tokens);
    columns_row = columns_row.push(inspector);

    scrollable(columns_row)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(6).scroller_width(6),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(glass_scrollable_style)
        .into()
}

fn view_single_miller_column<'a>(
    col: &'a MillerColumn,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let mut list = column![].spacing(3);
    for entry in &col.entries {
        let active = col.active_child.as_deref() == Some(entry.path.as_path());
        let chevron = if entry.is_dir() { "›" } else { "" };

        let item = button(
            row![
                text(entry.preview_kind.icon_glyph()).size(13),
                text(truncate_label(&entry.name, 22))
                    .size(12.5)
                    .color(tokens.text_primary)
                    .width(Length::Fill),
                text(chevron).size(13).color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 8])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if active {
                    with_alpha(tokens.amethyst_primary, 0.38)
                } else if hovered {
                    with_alpha(tokens.glass_elevated, 0.65)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: tokens.text_primary,
                border: Border {
                    color: if active {
                        with_alpha(tokens.orchid_accent, 0.65)
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if active { 1.0 } else { 0.0 },
                    radius: radius::SM.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::MillerClick {
            entry_path: entry.path.clone(),
            is_dir: entry.is_dir(),
        });

        list = list.push(item);
    }

    container(
        column![
            row![
                text(truncate_label(&col.title, 20))
                    .size(12)
                    .color(tokens.orchid_accent),
                space::horizontal(),
                text(format!("{}", col.entries.len()))
                    .size(11)
                    .color(tokens.text_muted),
            ],
            scrollable(list)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(glass_scrollable_style),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(238.0))
    .height(Length::Fill)
    .padding(Padding::new(8.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(tokens.obsidian_surface, 0.64))),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: radius::MD.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_column_inspector<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let body: Element<'_, Message> = if let Some(entry) = app.selected_entry() {
        column![
            text(entry.preview_kind.icon_glyph()).size(46),
            text(truncate_label(&entry.name, 26))
                .size(15)
                .color(tokens.text_primary),
            status_badge_themed(entry.preview_kind.label(), BadgeTone::Accent, &tokens),
            text(format!(
                "Tamanho: {}",
                if entry.is_dir() {
                    "—".to_owned()
                } else {
                    format_byte_size(entry.size_bytes)
                }
            ))
            .size(12)
            .color(tokens.text_secondary),
            text(format!(
                "Modificado: {}",
                format_system_time(entry.modified)
            ))
            .size(12)
            .color(tokens.text_muted),
            space::vertical().height(8),
            lottus_button("👁 QuickLook (Espaço)", ButtonVariant::Primary)
                .on_press(Message::ToggleQuickLook)
                .width(Length::Fill),
            lottus_button("Abrir no Sistema", ButtonVariant::Secondary)
                .on_press(Message::OpenSelected)
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .into()
    } else {
        column![
            text("📁").size(40),
            text("Inspetor de Colunas")
                .size(14)
                .color(tokens.text_primary),
            text("Selecione um arquivo e aperte Espaço para QuickLook instantâneo.")
                .size(12)
                .color(tokens.text_muted),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .into()
    };

    container(body)
        .width(Length::Fixed(248.0))
        .height(Length::Fill)
        .padding(Padding::new(14.0))
        .center_y(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(tokens.obsidian_surface, 0.72))),
            border: Border {
                color: with_alpha(tokens.orchid_accent, 0.35),
                width: 1.0,
                radius: radius::MD.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn view_recursive_results<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let header = if app.search.is_searching {
        row![
            status_badge_themed(
                "Busca recursiva em background...",
                BadgeTone::Accent,
                &tokens
            ),
            space::horizontal(),
            lottus_button("Cancelar", ButtonVariant::Secondary)
                .on_press(Message::CancelRecursiveSearch),
        ]
        .align_y(Alignment::Center)
    } else if let Some(report) = &app.search.report {
        let extra = if report.truncated { "+" } else { "" };
        row![
            status_badge_themed(
                format!(
                    "{}{extra} resultado(s) para \"{}\" ({} inspecionados)",
                    report.matches.len(),
                    report.query,
                    report.scanned_entries
                ),
                BadgeTone::Success,
                &tokens,
            ),
            space::horizontal(),
            lottus_button("Voltar à Pasta", ButtonVariant::Secondary)
                .on_press(Message::ClearSearch),
        ]
        .align_y(Alignment::Center)
    } else {
        row![]
    };

    let selected = app.tabs.active().selected_path.as_deref();
    let mut results = column![].spacing(4);

    if let Some(report) = &app.search.report {
        for entry in &report.matches {
            let is_sel = selected == Some(entry.path.as_path());
            let parent_label = entry
                .path
                .parent()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned());

            results = results.push(
                button(
                    row![
                        text(entry.preview_kind.icon_glyph()).size(14),
                        column![
                            text(&entry.name).size(13).color(tokens.text_primary),
                            text(truncate_label(&parent_label, 72))
                                .size(11)
                                .color(tokens.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        status_badge_themed(entry.short_badge(), BadgeTone::Neutral, &tokens),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 12])
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered);
                    button::Style {
                        background: Some(Background::Color(if is_sel {
                            with_alpha(tokens.amethyst_primary, 0.34)
                        } else if hovered {
                            with_alpha(tokens.glass_elevated, 0.65)
                        } else {
                            with_alpha(tokens.obsidian_surface, 0.52)
                        })),
                        text_color: tokens.text_primary,
                        border: Border {
                            color: if is_sel {
                                tokens.orchid_accent
                            } else {
                                tokens.border_subtle
                            },
                            width: 1.0,
                            radius: radius::SM.into(),
                        },
                        ..button::Style::default()
                    }
                })
                .on_press(Message::ClickEntry(entry.path.clone())),
            );
        }
    }

    column![
        header,
        scrollable(results)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(glass_scrollable_style),
    ]
    .spacing(spacing::SM)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn view_status_bar<'a>(
    app: &'a LottusFilesApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let total = app.filtered_entries().len();
    let sel_info = app.selected_entry().map_or_else(
        || format!("{total} item(ns)"),
        |e| {
            format!(
                "{total} item(ns) • Selecionado: {} ({})",
                e.name,
                if e.is_dir() {
                    "Pasta".to_owned()
                } else {
                    format_byte_size(e.size_bytes)
                }
            )
        },
    );

    container(
        row![
            text(sel_info).size(12).color(tokens.text_secondary),
            space::horizontal(),
            text(&app.status_message)
                .size(12)
                .color(tokens.orchid_accent),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 12])
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(tokens.obsidian_surface, 0.68))),
        border: Border {
            color: tokens.border_subtle,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_dialog_overlay<'a>(
    dialog: &'a ActiveDialog,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let card_inner: Element<'_, Message> = match dialog {
        ActiveDialog::NewFolder { name } => column![
            status_badge_themed("Nova Pasta (Ctrl+Shift+N)", BadgeTone::Accent, &tokens),
            text("Digite o nome da nova pasta:")
                .size(14)
                .color(tokens.text_primary),
            glass_input("Nome da pasta...", name)
                .on_input(Message::DialogInputChanged)
                .on_submit(Message::ConfirmDialog),
            row![
                space::horizontal(),
                lottus_button("Cancelar", ButtonVariant::Ghost).on_press(Message::CancelDialog),
                lottus_button("Criar Pasta", ButtonVariant::Primary)
                    .on_press(Message::ConfirmDialog),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .into(),
        ActiveDialog::Rename { source, new_name } => {
            let old_name = file_name_display(source);
            column![
                status_badge_themed("Renomear (F2)", BadgeTone::Accent, &tokens),
                text(format!("Renomear \"{old_name}\" para:"))
                    .size(14)
                    .color(tokens.text_primary),
                glass_input("Novo nome...", new_name)
                    .on_input(Message::DialogInputChanged)
                    .on_submit(Message::ConfirmDialog),
                row![
                    space::horizontal(),
                    lottus_button("Cancelar", ButtonVariant::Ghost).on_press(Message::CancelDialog),
                    lottus_button("Renomear", ButtonVariant::Primary)
                        .on_press(Message::ConfirmDialog),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .into()
        }
        ActiveDialog::ConfirmDelete { target } => {
            let label = file_name_display(target);
            column![
                status_badge_themed("Confirmação de Exclusão", BadgeTone::Danger, &tokens),
                text(format!(
                    "Deseja enviar \"{label}\" para a Lixeira ou excluir permanentemente?"
                ))
                .size(14)
                .color(tokens.text_primary),
                text(target.to_string_lossy().into_owned())
                    .size(11.5)
                    .color(tokens.text_muted),
                row![
                    lottus_button("Cancelar", ButtonVariant::Ghost).on_press(Message::CancelDialog),
                    space::horizontal(),
                    lottus_button("Excluir Permanentemente", ButtonVariant::Secondary)
                        .on_press(Message::ConfirmPermanentDelete),
                    lottus_button("Enviar para Lixeira", ButtonVariant::Primary)
                        .on_press(Message::ConfirmDialog),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .into()
        }
    };

    let card = container(card_inner)
        .width(Length::Fixed(480.0))
        .padding(Padding::new(spacing::LG))
        .style(move |_| container::Style {
            text_color: Some(tokens.text_primary),
            background: Some(Background::Color(with_alpha(tokens.obsidian_surface, 0.94))),
            border: Border {
                color: with_alpha(tokens.orchid_accent, 0.6),
                width: 1.2,
                radius: radius::LG.into(),
            },
            shadow: Shadow {
                color: with_alpha(Color::BLACK, 0.45),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 28.0,
            },
            snap: true,
        });

    let centered = container(mouse_area(card).on_press(Message::Noop))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(with_alpha(Color::BLACK, 0.48))),
            ..container::Style::default()
        });

    mouse_area(centered).on_press(Message::CancelDialog).into()
}

fn view_empty_state<'a>(msg: &'a str, tokens: &PurpleObsidianTokens) -> Element<'a, Message> {
    let tokens = *tokens;
    container(
        column![
            text("📂").size(44),
            text(msg).size(14).color(tokens.text_secondary),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

fn file_name_display(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn truncate_label(input: &str, max_chars: usize) -> String {
    let count = input.chars().count();
    if count <= max_chars {
        return input.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let prefix: String = input.chars().take(keep).collect();
    format!("{prefix}…")
}
