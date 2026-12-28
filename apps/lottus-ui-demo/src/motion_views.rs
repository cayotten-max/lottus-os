//! Dedicated views for the 165Hz Motion Lab, Big Sur Mini-Dock, and spring-driven widgets.

use iced::mouse::Interaction;
use iced::widget::{column, container, mouse_area, row, rule, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Theme, Vector};
use lottus_core::FRAME_BUDGET_165HZ;
use lottus_motion::MotionState;
use lottus_ui_kit::{
    BadgeTone, ButtonVariant, CardElevation, PurpleObsidianTokens, color_from_core,
    color_from_core_alpha, divider_style, glass_card, lottus_button, radius, spacing,
    status_badge_themed, with_alpha,
};

use crate::motion::{DockAppMotion, InteractiveCardMotion, LabPreset, ToggleMotion};
use crate::{DemoApp, Message};

/// Renders the dedicated **Física 165Hz (Motion Lab)** view.
pub fn view_motion_lab(app: &DemoApp) -> Element<'_, Message> {
    column![
        view_live_diagnostics_card(app),
        view_interruption_lab_card(app),
        view_interactive_spring_cards(app),
    ]
    .spacing(spacing::MD)
    .width(Length::Fill)
    .into()
}

/// Renders the always-available **Big Sur Mini-Dock** with `dock_bounce` magnification.
pub fn view_big_sur_dock(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();

    let mut icons = row![].spacing(12).align_y(Alignment::End);
    for (index, item) in app.motion.dock.iter().enumerate() {
        let is_hovered = app.motion.hovered_dock == Some(index);
        icons = icons.push(view_dock_item(index, item, is_hovered, &tokens));
    }

    let dock_shell =
        container(icons)
            .padding(Padding::from([10, 18]))
            .style(move |_theme: &Theme| container::Style {
                text_color: Some(tokens.text_primary),
                background: Some(Background::Color(tokens.glass_elevated)),
                border: Border {
                    color: tokens.border_strong,
                    width: 1.0,
                    radius: 22.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(tokens.shadow_ambient, 0.55),
                    offset: Vector::new(0.0, 10.0),
                    blur_radius: 28.0,
                },
                snap: true,
            });

    let dock_area = mouse_area(dock_shell).on_exit(Message::DockHover(None));

    container(dock_area)
        .width(Length::Fill)
        .height(92)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .into()
}

fn view_dock_item<'a>(
    index: usize,
    item: &'a DockAppMotion,
    is_hovered: bool,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let [scale, lift_px] = item.motion.value();
    let base_size = 44.0_f32;
    let side = (base_size * scale).clamp(38.0, 66.0);
    let lift = lift_px.clamp(0.0, 20.0);
    let glyph_size = (20.0 * scale).clamp(18.0, 28.0);
    let accent = color_from_core(item.accent);
    let fill_alpha = if tokens.is_light() {
        if is_hovered { 0.30 } else { 0.18 }
    } else if is_hovered {
        0.36
    } else {
        0.22
    };
    let accent_bg = color_from_core_alpha(item.accent, fill_alpha);

    let tile = container(text(item.glyph).size(glyph_size).color(tokens.text_primary))
        .width(side)
        .height(side)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_theme: &Theme| container::Style {
            text_color: Some(tokens.text_primary),
            background: Some(Background::Color(accent_bg)),
            border: Border {
                color: with_alpha(accent, if is_hovered { 0.85 } else { 0.44 }),
                width: if is_hovered { 1.5 } else { 1.0 },
                radius: (13.0 * scale.clamp(0.95, 1.3)).into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, if is_hovered { 0.34 } else { 0.14 }),
                offset: Vector::new(0.0, 4.0 + lift * 0.35),
                blur_radius: 10.0 + lift * 1.1,
            },
            snap: true,
        });

    let dot_color = if item.running {
        tokens.amethyst_primary
    } else {
        Color::TRANSPARENT
    };

    let running_dot = container(text(""))
        .width(5)
        .height(5)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let caption_color = if is_hovered {
        tokens.text_primary
    } else {
        tokens.text_muted
    };

    let stack_col = column![
        tile,
        text(item.name).size(10).color(caption_color),
        running_dot,
    ]
    .spacing(3)
    .align_x(Alignment::Center);

    let lifted = container(stack_col).padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: lift,
        left: 0.0,
    });

    mouse_area(lifted)
        .on_enter(Message::DockHover(Some(index)))
        .on_press(Message::DockClick(index))
        .interaction(Interaction::Pointer)
        .into()
}

/// Renders a Big Sur toggle switch animated continuously by `lottus-motion` (`Spring` + `SpringColor`).
pub fn view_spring_toggle<'a>(
    label: &'a str,
    description: &'a str,
    enabled: bool,
    motion: &'a ToggleMotion,
    tokens: &PurpleObsidianTokens,
    on_toggle: Message,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let progress = motion.progress.value().clamp(0.0, 1.0);
    let track_rgba = motion.track_color.value_core();
    let track_color = if !enabled && tokens.is_light() {
        with_alpha(tokens.amethyst_primary, 0.20)
    } else {
        color_from_core_alpha(track_rgba, 0.90)
    };
    let border_color = with_alpha(tokens.orchid_accent, 0.28 + 0.42 * progress);

    let knob_offset = 3.0 + progress * 20.0;
    let knob = container(text(""))
        .width(18)
        .height(18)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0xFC, 0xFA, 0xFF))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow {
                color: with_alpha(tokens.shadow_ambient, 0.35),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 4.0,
            },
            text_color: None,
            snap: true,
        });

    let switch_track = container(knob)
        .width(44)
        .height(24)
        .padding(Padding {
            top: 3.0,
            right: 0.0,
            bottom: 3.0,
            left: knob_offset,
        })
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(track_color)),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        });

    let content = row![
        column![
            text(label).size(14).color(tokens.text_primary),
            text(description).size(12).color(tokens.text_muted),
        ]
        .spacing(2),
        space::horizontal(),
        status_badge_themed(
            if enabled { "Ativo" } else { "Inativo" },
            if enabled {
                BadgeTone::Accent
            } else {
                BadgeTone::Neutral
            },
            &tokens,
        ),
        switch_track,
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center);

    let row_bg = if tokens.is_light() {
        with_alpha(tokens.obsidian_surface, 0.56)
    } else {
        with_alpha(tokens.obsidian_deep, 0.36)
    };

    mouse_area(
        container(content)
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(row_bg)),
                border: Border {
                    color: tokens.border_subtle,
                    width: 1.0,
                    radius: radius::MD.into(),
                },
                shadow: Shadow::default(),
                text_color: Some(tokens.text_primary),
                snap: true,
            }),
    )
    .on_press(on_toggle)
    .interaction(Interaction::Pointer)
    .into()
}

fn view_live_diagnostics_card(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let metrics = app.motion.metrics();
    let active_springs = app.motion.active_spring_count();
    let is_animating = metrics.state == MotionState::Animating || active_springs > 0;
    let target_ms = f64::from(FRAME_BUDGET_165HZ.subsec_nanos()) / 1_000_000.0;

    let state_badge = if is_animating {
        status_badge_themed(
            "Animating · window::frames() ativo",
            BadgeTone::Accent,
            &tokens,
        )
    } else {
        status_badge_themed(
            "Idle · 0% GPU redraw (dormindo)",
            BadgeTone::Neutral,
            &tokens,
        )
    };

    let budget_badge = if !is_animating {
        status_badge_themed(
            format!("Alvo {target_ms:.2} ms"),
            BadgeTone::Neutral,
            &tokens,
        )
    } else if metrics.within_budget {
        status_badge_themed("Dentro do orçamento 165Hz", BadgeTone::Success, &tokens)
    } else {
        status_badge_themed("Acima de 6,06 ms", BadgeTone::Warning, &tokens)
    };

    let fps_display = if is_animating {
        format!("{:.1} FPS", metrics.fps)
    } else {
        "0.0 FPS (Idle)".to_owned()
    };

    let frametime_display = if is_animating {
        format!("{:.2} ms / {target_ms:.2} ms", metrics.frametime_ms)
    } else {
        format!("— / {target_ms:.2} ms")
    };

    let tiles = row![
        metric_tile(
            "TAXA DE QUADROS",
            fps_display,
            tokens.amethyst_primary,
            &tokens
        ),
        metric_tile(
            "FRAMETIME VS ALVO",
            frametime_display,
            tokens.text_primary,
            &tokens
        ),
        metric_tile(
            "MOLAS ATIVAS",
            format!("{active_springs} canais"),
            if active_springs > 0 {
                tokens.success
            } else {
                tokens.text_secondary
            },
            &tokens,
        ),
    ]
    .spacing(spacing::SM)
    .width(Length::Fill);

    glass_card(
        column![
            row![
                text("Diagnóstico de Motion 165Hz em Tempo Real")
                    .size(17)
                    .color(tokens.text_primary),
                space::horizontal(),
                state_badge,
                budget_badge,
            ]
            .spacing(spacing::XS)
            .align_y(Alignment::Center),
            tiles,
        ]
        .spacing(12),
        CardElevation::Accent,
    )
    .width(Length::Fill)
    .into()
}

fn metric_tile<'a>(
    label: &'a str,
    value: String,
    value_color: Color,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    glass_card(
        column![
            text(label).size(11).color(tokens.text_muted),
            text(value).size(18).color(value_color),
        ]
        .spacing(4),
        CardElevation::Subtle,
    )
    .width(Length::FillPortion(1))
    .into()
}

fn view_interruption_lab_card(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let presets = [
        LabPreset::Snappy,
        LabPreset::CriticallyDamped,
        LabPreset::Gentle,
        LabPreset::DockBounce,
    ];

    let mut preset_row = row![].spacing(spacing::XS);
    for preset in presets {
        let variant = if app.motion.lab_preset == preset {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        preset_row = preset_row.push(
            lottus_button(preset.label(), variant).on_press(Message::LabSelectPreset(preset)),
        );
    }

    let pos = app.motion.lab_spring.value();
    let vel = app.motion.lab_spring.velocity();
    let target = app.motion.lab_spring.target();

    let controls_row = row![
        lottus_button("Alvo 0%", ButtonVariant::Secondary).on_press(Message::LabSetTarget(0.0)),
        lottus_button("Alvo 35%", ButtonVariant::Secondary).on_press(Message::LabSetTarget(0.35)),
        lottus_button("Alvo 70%", ButtonVariant::Secondary).on_press(Message::LabSetTarget(0.70)),
        lottus_button("Alvo 100%", ButtonVariant::Secondary).on_press(Message::LabSetTarget(1.0)),
        lottus_button("Inverter Agora", ButtonVariant::Primary).on_press(Message::LabInvertTarget),
        lottus_button("Impulso +", ButtonVariant::Ghost).on_press(Message::LabImpulse),
    ]
    .spacing(spacing::XS);

    glass_card(
        column![
            row![
                text("Laboratório de Interrupção & Curvas")
                    .size(17)
                    .color(tokens.text_primary),
                space::horizontal(),
                status_badge_themed(
                    format!("{:?}", app.motion.lab_preset.config().regime()),
                    BadgeTone::Accent,
                    &tokens,
                ),
            ]
            .align_y(Alignment::Center),
            text(
                "Clique rapidamente nos alvos ou em \"Inverter Agora\" no meio do trajeto: \
                 a velocidade atual é preservada sem saltos e a cor interpola via SpringColor.",
            )
            .size(13)
            .color(tokens.text_secondary),
            preset_row,
            view_lab_track(app, pos, &tokens),
            controls_row,
            rule::horizontal(1).style(divider_style),
            row![
                text(format!("Posição: {pos:.3}"))
                    .size(12)
                    .color(tokens.text_primary),
                text(format!("Alvo: {target:.2}"))
                    .size(12)
                    .color(tokens.amethyst_primary),
                text(format!("Velocidade: {vel:+.2} u/s"))
                    .size(12)
                    .color(tokens.text_secondary),
            ]
            .spacing(spacing::LG),
        ]
        .spacing(12),
        CardElevation::Elevated,
    )
    .width(Length::Fill)
    .into()
}

fn view_lab_track<'a>(
    app: &'a DemoApp,
    pos: f32,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let track_width = 520.0_f32;
    let orb_x = (pos * track_width).clamp(0.0, track_width + 44.0);
    let orb_color = color_from_core(app.motion.lab_color.value_core());

    let orb = container(text(""))
        .width(28)
        .height(28)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(orb_color)),
            border: Border {
                color: with_alpha(Color::WHITE, 0.72),
                width: 1.5,
                radius: radius::PILL.into(),
            },
            shadow: Shadow {
                color: with_alpha(orb_color, 0.50),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            text_color: None,
            snap: true,
        });

    container(orb)
        .width(Length::Fill)
        .height(48)
        .padding(Padding {
            top: 10.0,
            right: 12.0,
            bottom: 10.0,
            left: 12.0 + orb_x,
        })
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(tokens.glass_input)),
            border: Border {
                color: tokens.border_strong,
                width: 1.0,
                radius: radius::PILL.into(),
            },
            shadow: Shadow::default(),
            text_color: None,
            snap: true,
        })
        .into()
}

fn view_interactive_spring_cards(app: &DemoApp) -> Element<'_, Message> {
    let tokens = app.motion.theme.tokens();
    let specs = [
        (
            "Damage Tracking Zero-GPU",
            "Repouso Automático",
            "Quando posição e velocidade ficam abaixo do limiar, a subscription desliga.",
        ),
        (
            "Clamping contra Picos",
            "dt <= 50 ms",
            "Integrador analítico fechado garante estabilidade absoluta mesmo sob travamentos.",
        ),
        (
            "Inércia Contínua",
            "Clique para Impulso",
            "Passe o mouse para elevar com SpringVec2 e clique para aplicar impulso físico.",
        ),
    ];

    let mut cards_row = row![].spacing(spacing::MD).width(Length::Fill);
    for (idx, (title, tag, desc)) in specs.into_iter().enumerate() {
        cards_row = cards_row.push(view_spring_card(
            idx,
            title,
            tag,
            desc,
            &app.motion.cards[idx],
            &tokens,
        ));
    }

    cards_row.into()
}

fn view_spring_card<'a>(
    index: usize,
    title: &'a str,
    tag: &'a str,
    description: &'a str,
    motion: &'a InteractiveCardMotion,
    tokens: &PurpleObsidianTokens,
) -> Element<'a, Message> {
    let tokens = *tokens;
    let [lift_px, glow] = motion.transform.value();
    let lift = lift_px.clamp(0.0, 14.0);
    let glow_clamped = glow.clamp(0.0, 1.5);
    let border_col = if motion.hovered {
        with_alpha(
            tokens.amethyst_primary,
            (0.45 + 0.35 * glow_clamped).min(0.9),
        )
    } else {
        tokens.border_subtle
    };

    let card = container(
        column![
            status_badge_themed(
                tag,
                if motion.hovered {
                    BadgeTone::Accent
                } else {
                    BadgeTone::Neutral
                },
                &tokens,
            ),
            text(title).size(15).color(tokens.text_primary),
            text(description).size(12).color(tokens.text_secondary),
            text(format!("Elevação: {lift:.1} px"))
                .size(11)
                .color(tokens.amethyst_primary),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(Padding::new(spacing::MD))
    .style(move |_theme: &Theme| container::Style {
        text_color: Some(tokens.text_primary),
        background: Some(Background::Color(with_alpha(
            tokens.obsidian_surface,
            (0.74 + 0.14 * glow_clamped.min(1.0)).min(0.92),
        ))),
        border: Border {
            color: border_col,
            width: if motion.hovered { 1.5 } else { 1.0 },
            radius: radius::LG.into(),
        },
        shadow: Shadow {
            color: with_alpha(
                if motion.hovered {
                    tokens.amethyst_primary
                } else {
                    tokens.shadow_ambient
                },
                0.24 + 0.18 * glow_clamped.min(1.0),
            ),
            offset: Vector::new(0.0, 6.0 + lift * 0.7),
            blur_radius: 18.0 + lift * 1.4,
        },
        snap: true,
    });

    let lifted_wrapper = container(card).width(Length::Fill).padding(Padding {
        top: (14.0 - lift).max(0.0),
        right: 0.0,
        bottom: lift,
        left: 0.0,
    });

    let area = mouse_area(lifted_wrapper)
        .on_enter(Message::CardHover(index, true))
        .on_exit(Message::CardHover(index, false))
        .on_press(Message::CardPress(index))
        .interaction(Interaction::Pointer);

    container(area).width(Length::FillPortion(1)).into()
}
