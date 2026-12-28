//! Big Sur Purple translucent Top Bar for **`lottus-shell`**.

use iced::widget::{button, container, row, space, text};
use iced::{Alignment, Background, Border, Element, Length, Padding};
use lottus_shell_core::{MonitorViewMode, ShellOverlay};
use lottus_ui_kit::{BadgeTone, PurpleObsidianTokens, radius, status_badge_themed, with_alpha};

use crate::{LottusShellApp, Message};

/// Renders the full-width translucent Top Bar (Lottus menu, monitor/workspace switchers,
/// focused window title, live GPU/CPU telemetry pill, MPRIS2 mini-controls, HDR/165Hz badge,
/// Spotlight, Quick Settings, and clock).
pub fn view_top_bar<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let left_group = view_left_controls(app, tokens);
    let right_group = view_right_controls(app, tokens);

    container(
        row![left_group, space::horizontal(), right_group]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([6.0, 14.0]))
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens_copy.obsidian_deep,
            0.78,
        ))),
        border: Border {
            color: tokens_copy.border_subtle,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view_left_controls<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let focused_idx = app.workspaces.focused_monitor_index();
    let is_dual = app.workspaces.view_mode() == MonitorViewMode::SideBySideDual;

    let mut items = row![
        top_bar_pill("✦ LottusOS", true, Message::ToggleSpotlight, tokens),
        top_bar_pill(
            "Mon 1 (4K HDR)",
            focused_idx == 0 && !is_dual,
            Message::SelectMonitor(0),
            tokens,
        ),
        top_bar_pill(
            "Mon 2",
            focused_idx == 1 && !is_dual,
            Message::SelectMonitor(1),
            tokens,
        ),
        top_bar_pill(
            "2 Monitores",
            is_dual,
            Message::ToggleDualMonitorView,
            tokens,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if let Some(mon) = app.workspaces.focused_monitor() {
        for (ws_idx, ws) in mon.workspaces.iter().enumerate() {
            let active = ws_idx == mon.active_workspace;
            items = items.push(top_bar_pill(
                format!("{}", ws.index),
                active,
                Message::SwitchWorkspace(focused_idx, ws_idx),
                tokens,
            ));
        }
    }

    items = items.push(
        text(app.workspaces.focused_window_title())
            .size(12)
            .color(tokens.text_secondary),
    );

    items.into()
}

fn view_right_controls<'a>(
    app: &'a LottusShellApp,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let hdr_badge = app.workspaces.focused_monitor().map_or_else(
        || "4K HDR • 165Hz".to_owned(),
        lottus_shell_core::MonitorWorkspaceState::hdr_refresh_badge,
    );
    let media_icon = if app.top_bar.media.playing {
        "⏸"
    } else {
        "▶"
    };
    let spotlight_open = app.top_bar.active_overlay == ShellOverlay::Spotlight;
    let qs_open = app.top_bar.active_overlay == ShellOverlay::QuickSettings;

    row![
        status_badge_themed(
            app.top_bar.telemetry.compact_label(),
            BadgeTone::Neutral,
            tokens,
        ),
        top_bar_pill(
            format!("{media_icon} {}", app.top_bar.media.artist),
            app.top_bar.media.playing,
            Message::ToggleMediaPlayPause,
            tokens,
        ),
        status_badge_themed(
            hdr_badge,
            if app.workspaces.focused_hdr_enabled() {
                BadgeTone::Accent
            } else {
                BadgeTone::Success
            },
            tokens,
        ),
        top_bar_pill("⌘ Buscar", spotlight_open, Message::ToggleSpotlight, tokens),
        top_bar_pill("⚙ Painel", qs_open, Message::ToggleQuickSettings, tokens,),
        text(&app.top_bar.clock_label)
            .size(12.5)
            .color(tokens.text_primary),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn top_bar_pill<'a>(
    label: impl Into<String>,
    active: bool,
    on_press: Message,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens_copy = *tokens;
    let label_str: String = label.into();

    button(text(label_str).size(11.5).color(if active {
        tokens.text_on_primary
    } else {
        tokens.text_primary
    }))
    .padding(Padding::from([4.0, 9.0]))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let bg = if active {
            with_alpha(tokens_copy.amethyst_primary, 0.85)
        } else if hovered {
            with_alpha(tokens_copy.orchid_accent, 0.24)
        } else {
            with_alpha(tokens_copy.obsidian_surface, 0.55)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active {
                tokens_copy.text_on_primary
            } else {
                tokens_copy.text_primary
            },
            border: Border {
                color: if active {
                    with_alpha(tokens_copy.orchid_accent, 0.85)
                } else {
                    tokens_copy.border_subtle
                },
                width: 1.0,
                radius: radius::PILL.into(),
            },
            ..button::Style::default()
        }
    })
    .on_press(on_press)
    .into()
}
