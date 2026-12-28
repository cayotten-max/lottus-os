//! Desktop multi-monitor stage (Single Monitor / Side-by-Side 2-Monitor Simulator),
//! Spotlight overlay, and Big Sur Purple Quick Settings panel for **`lottus-shell`**.

use iced::widget::{button, column, container, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};
use lottus_control_core::DisplayPreset;
use lottus_core::{HdrStatus, ThemeMode};
use lottus_shell_core::{MonitorViewMode, MonitorWorkspaceState, SpotlightResult, VirtualWindow};
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, WallpaperId, glass_card,
    glass_input, glass_scrollable_style, glass_toggle, lottus_button, radius, spacing,
    status_badge_themed, window_traffic_lights, with_alpha,
};

use crate::{LottusShellApp, Message};

/// Renders the main desktop workspace stage (focused monitor or 2 monitors side by side).
pub fn view_desktop_stage<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let monitors = app.workspaces.monitors();
    let focused = app.workspaces.focused_monitor_index();

    let stage_body: Element<'a, Message> = match app.workspaces.view_mode() {
        MonitorViewMode::FocusedMonitor => {
            if let Some(mon) = monitors.get(focused) {
                view_monitor_canvas(focused, mon, true, tokens)
            } else {
                space::vertical().into()
            }
        }
        MonitorViewMode::SideBySideDual => {
            let mut dual = row![]
                .spacing(spacing::MD)
                .width(Length::Fill)
                .height(Length::Fill);
            for (idx, mon) in monitors.iter().enumerate() {
                dual = dual.push(view_monitor_canvas(idx, mon, idx == focused, tokens));
            }
            dual.into()
        }
    };

    let status_strip = view_shell_status_strip(app, tokens);

    column![stage_body, status_strip]
        .spacing(spacing::SM)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_monitor_canvas<'a>(
    mon_idx: usize,
    mon: &'a MonitorWorkspaceState,
    is_focused: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let header = view_monitor_header(mon_idx, mon, tokens);

    let mut windows_col = column![].spacing(spacing::MD).width(Length::Fill);
    if let Some(ws) = mon.current_workspace() {
        if ws.windows.is_empty() {
            windows_col = windows_col.push(
                glass_card(
                    column![
                        text(format!("Workspace {} ({}) limpo", ws.index, ws.name))
                            .size(15)
                            .color(tokens.text_primary),
                        text("Clique em um app na Dock Magnética inferior ou pressione Alt+Space (Spotlight) para abrir aplicativos aqui.")
                            .size(12.5)
                            .color(tokens.text_secondary),
                    ]
                    .spacing(6),
                    CardElevation::Subtle,
                )
                .width(Length::Fill),
            );
        } else {
            for chunk in ws.windows.chunks(2) {
                let mut line = row![].spacing(spacing::MD).width(Length::Fill);
                for win in chunk {
                    line = line.push(view_virtual_window(mon_idx, win, tokens));
                }
                if chunk.len() == 1 {
                    line = line.push(space::horizontal().width(Length::Fill));
                }
                windows_col = windows_col.push(line);
            }
        }
    }

    container(
        column![
            header,
            scrollable(windows_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(glass_scrollable_style),
        ]
        .spacing(spacing::MD)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::new(14.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_deep,
            if is_focused { 0.32 } else { 0.20 },
        ))),
        border: Border {
            color: if is_focused {
                with_alpha(tokens_copy.orchid_accent, 0.55)
            } else {
                tokens_copy.border_subtle
            },
            width: if is_focused { 1.4 } else { 1.0 },
            radius: radius::LG.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_monitor_header<'a>(
    mon_idx: usize,
    mon: &'a MonitorWorkspaceState,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let hdr_on = matches!(mon.display.hdr, HdrStatus::Enabled { .. });
    let mut ws_tabs = row![].spacing(6).align_y(Alignment::Center);
    for (ws_idx, ws) in mon.workspaces.iter().enumerate() {
        let active = ws_idx == mon.active_workspace;
        ws_tabs = ws_tabs.push(
            lottus_button(
                format!("{}: {}", ws.index, ws.name),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SwitchWorkspace(mon_idx, ws_idx)),
        );
    }

    row![
        column![
            row![
                text(&mon.display.name).size(15).color(tokens.text_primary),
                status_badge_themed(
                    mon.hdr_refresh_badge(),
                    if hdr_on {
                        BadgeTone::Accent
                    } else {
                        BadgeTone::Neutral
                    },
                    tokens,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(format!(
                "{} • {}×{} @ {}Hz • Explicit Sync: {} • Direct Scanout: {}",
                mon.display.id,
                mon.display.width_px,
                mon.display.height_px,
                mon.display.refresh_rate_hz,
                if mon.display.sync.explicit_sync {
                    "ON"
                } else {
                    "OFF"
                },
                if mon.display.sync.direct_scanout {
                    "ON"
                } else {
                    "OFF"
                }
            ))
            .size(11)
            .color(tokens.text_muted),
        ]
        .spacing(2),
        space::horizontal(),
        ws_tabs,
    ]
    .align_y(Alignment::Center)
    .into()
}

fn view_virtual_window<'a>(
    mon_idx: usize,
    win: &'a VirtualWindow,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let accent = Color::from_rgb8(win.accent_rgb[0], win.accent_rgb[1], win.accent_rgb[2]);
    let focused = win.focused;

    let body = column![
        row![
            window_traffic_lights(),
            text(&win.title).size(13).color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(&win.status_tag, BadgeTone::Accent, tokens),
            lottus_button("×", ButtonVariant::Ghost)
                .on_press(Message::CloseVirtualWindow(mon_idx, win.id)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        text(format!(
            "Aplicativo nativo {} • Sessão Wayland Purple Obsidian • 165Hz",
            win.app_id
        ))
        .size(12)
        .color(tokens.text_secondary),
        row![
            lottus_button("Focar Janela", ButtonVariant::Secondary)
                .on_press(Message::FocusVirtualWindow(mon_idx, win.id)),
            lottus_button("Abrir Binário Nativo", ButtonVariant::Ghost)
                .on_press(Message::LaunchExternalApp(win.app_id.clone())),
        ]
        .spacing(8),
    ]
    .spacing(10);

    container(body)
        .width(Length::Fill)
        .padding(Padding::new(14.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_surface,
                if focused { 0.80 } else { 0.62 },
            ))),
            border: Border {
                color: if focused {
                    with_alpha(accent, 0.80)
                } else {
                    tokens_copy.border_subtle
                },
                width: if focused { 1.5 } else { 1.0 },
                radius: radius::MD.into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, if focused { 0.24 } else { 0.08 }),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 16.0,
            },
            ..container::Style::default()
        })
        .into()
}

fn view_shell_status_strip<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let metrics = app.clock.metrics();
    let gpu_badge = if app.needs_frame_ticks() {
        status_badge_themed(
            format!(
                "165Hz • {:.0} FPS ({} molas)",
                metrics.fps,
                app.active_spring_count()
            ),
            BadgeTone::Accent,
            tokens,
        )
    } else {
        status_badge_themed("GPU Idle (0 redraws)", BadgeTone::Success, tokens)
    };

    row![
        status_badge_themed(
            format!(
                "Compositor: {}",
                app.session_status.target_compositor.label()
            ),
            BadgeTone::Neutral,
            tokens,
        ),
        status_badge_themed(
            format!("Escalonador: {}", app.top_bar.scheduler_label),
            BadgeTone::Neutral,
            tokens,
        ),
        text(&app.status_message)
            .size(11.5)
            .color(tokens.text_secondary),
        space::horizontal(),
        gpu_badge,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// Renders the centered translucent Spotlight search modal (`Alt+Space` / `Super`).
pub fn view_spotlight_overlay<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let progress = app.overlay_spring.value().clamp(0.1, 1.0);
    let results = app.spotlight_results();

    let mut list = column![].spacing(6).width(Length::Fill);
    if results.is_empty() {
        list = list.push(
            text("Nenhum aplicativo ou comando encontrado.")
                .size(13)
                .color(tokens.text_muted),
        );
    } else {
        for (idx, item) in results.iter().enumerate() {
            list = list.push(view_spotlight_row(
                idx,
                item,
                idx == app.spotlight_selected,
                tokens,
            ));
        }
    }

    let modal = container(
        column![
            row![
                text("✦ Spotlight LottusOS")
                    .size(15)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    "↑/↓ Navegar • Enter Executar • Esc Fechar",
                    BadgeTone::Neutral,
                    tokens
                ),
            ]
            .align_y(Alignment::Center),
            glass_input(
                "Buscar apps LottusOS, .desktop, 4K HDR, scx_lavd...",
                &app.spotlight_query
            )
            .on_input(Message::SpotlightQueryChanged)
            .on_submit(Message::SpotlightSubmit)
            .width(Length::Fill),
            scrollable(list)
                .height(Length::Fixed(310.0))
                .style(glass_scrollable_style),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(640.0))
    .padding(Padding::new(16.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_surface,
            0.94 * progress,
        ))),
        border: Border {
            color: with_alpha(tokens_copy.orchid_accent, 0.72),
            width: 1.5,
            radius: radius::LG.into(),
        },
        shadow: Shadow {
            color: with_alpha(tokens_copy.obsidian_deep, 0.78),
            offset: Vector::new(0.0, 16.0),
            blur_radius: 36.0,
        },
        ..container::Style::default()
    });

    container(modal)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .padding(Padding {
            top: 64.0,
            right: 20.0,
            bottom: 20.0,
            left: 20.0,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_deep,
                0.42 * progress,
            ))),
            ..container::Style::default()
        })
        .into()
}

/// Renders the top-right translucent Quick Settings drawer.
pub fn view_quick_settings_panel<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let progress = app.overlay_spring.value().clamp(0.1, 1.0);
    let body = view_quick_settings_body(app, tokens);

    let drawer = container(body)
        .width(Length::Fixed(420.0))
        .padding(Padding::new(16.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                tokens_copy.obsidian_surface,
                0.94 * progress,
            ))),
            border: Border {
                color: with_alpha(tokens_copy.orchid_accent, 0.68),
                width: 1.4,
                radius: radius::LG.into(),
            },
            shadow: Shadow {
                color: with_alpha(tokens_copy.obsidian_deep, 0.72),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 28.0,
            },
            ..container::Style::default()
        });

    container(row![space::horizontal(), drawer].width(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: 48.0,
            right: 14.0,
            bottom: 14.0,
            left: 14.0,
        })
        .into()
}

fn view_quick_settings_body<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let active_preset = app.workspaces.active_preset();
    let mut wallpaper_row = row![].spacing(6);
    for wp in WallpaperId::ALL {
        let active = wp == app.active_wallpaper;
        wallpaper_row = wallpaper_row.push(
            lottus_button(
                wp.metadata().name,
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                },
            )
            .on_press(Message::SelectWallpaper(wp)),
        );
    }

    column![
        row![
            text("Quick Settings").size(16).color(tokens.text_primary),
            space::horizontal(),
            status_badge_themed(
                if app.top_bar.daemon_online {
                    "lottusd Online"
                } else {
                    "lottusd Offline"
                },
                if app.top_bar.daemon_online {
                    BadgeTone::Success
                } else {
                    BadgeTone::Warning
                },
                tokens,
            ),
        ]
        .align_y(Alignment::Center),
        glass_toggle(
            "Tema Claro (Lotus Mist) / Escuro (Purple Obsidian)",
            app.theme.mode() == ThemeMode::Light,
            |_| Message::ToggleTheme,
        ),
        glass_toggle(
            "HDR10 no Monitor Focado (BT.2020 PQ • ENABLE_HDR_WSI)",
            app.workspaces.focused_hdr_enabled(),
            |_| Message::ToggleFocusedHdr,
        ),
        text("Perfis de Display (2 Monitores)")
            .size(12)
            .color(tokens.text_secondary),
        row![
            preset_btn(
                "4K HDR",
                active_preset == DisplayPreset::FourKHdr,
                DisplayPreset::FourKHdr
            ),
            preset_btn(
                "Competitivo 165Hz",
                active_preset == DisplayPreset::Competitive165Hz,
                DisplayPreset::Competitive165Hz
            ),
            preset_btn(
                "Dual",
                active_preset == DisplayPreset::BalancedDual,
                DisplayPreset::BalancedDual
            ),
        ]
        .spacing(6),
        text("Escalonador CPU (sched_ext / BORE)")
            .size(12)
            .color(tokens.text_secondary),
        row![
            sched_btn("scx_lavd", &app.top_bar.scheduler_label),
            sched_btn("scx_rusty", &app.top_bar.scheduler_label),
            sched_btn("BORE", &app.top_bar.scheduler_label),
        ]
        .spacing(6),
        text("Wallpapers 4K SVG LottusOS")
            .size(12)
            .color(tokens.text_secondary),
        scrollable(wallpaper_row).direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        )),
        row![
            lottus_button("Ping lottusd", ButtonVariant::Secondary)
                .on_press(Message::CheckDaemonStatus),
            space::horizontal(),
            lottus_button("Fechar (Esc)", ButtonVariant::Ghost).on_press(Message::CloseOverlay),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(10)
    .into()
}

fn view_spotlight_row<'a>(
    idx: usize,
    item: &SpotlightResult,
    selected: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    button(
        row![
            column![
                text(item.title.clone()).size(13.5).color(if selected {
                    tokens.text_on_primary
                } else {
                    tokens.text_primary
                }),
                text(item.subtitle.clone()).size(11.5).color(if selected {
                    with_alpha(tokens.text_on_primary, 0.85)
                } else {
                    tokens.text_muted
                }),
            ]
            .spacing(2)
            .width(Length::Fill),
            status_badge_themed(
                item.category.clone(),
                if selected {
                    BadgeTone::Accent
                } else {
                    BadgeTone::Neutral
                },
                tokens,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([8.0, 12.0]))
    .style(move |_, _| button::Style {
        background: Some(Background::Color(if selected {
            with_alpha(tokens_copy.amethyst_primary, 0.85)
        } else {
            with_alpha(tokens_copy.obsidian_deep, 0.45)
        })),
        text_color: tokens_copy.text_primary,
        border: Border {
            color: if selected {
                tokens_copy.orchid_accent
            } else {
                tokens_copy.border_subtle
            },
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..button::Style::default()
    })
    .on_press(Message::ExecuteSpotlightIndex(idx))
    .into()
}

fn preset_btn(label: &str, active: bool, preset: DisplayPreset) -> Element<'_, Message> {
    lottus_button(
        label,
        if active {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Ghost
        },
    )
    .on_press(Message::ApplyDisplayPreset(preset))
    .into()
}

fn sched_btn<'a>(name: &'a str, active_sched: &str) -> Element<'a, Message> {
    lottus_button(
        name,
        if active_sched == name {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Ghost
        },
    )
    .on_press(Message::SelectScheduler(name.to_owned()))
    .into()
}
