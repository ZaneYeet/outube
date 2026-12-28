use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, div,
    prelude::FluentBuilder as _, px,
    component::{
        Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        spinner::Spinner,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::{
    ActiveGameState, GameConfig, GameHistoryEntry, GameKind, GameMode, format_compact_count,
};
use crate::theme::palette;

pub fn render_game_view(
    app: &OutlierRadarApp,
    kind: GameKind,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let active = app.active_game.as_ref().filter(|g| g.kind == kind);
    let inspecting = app
        .inspecting_game_history_id
        .and_then(|id| {
            let list = match kind {
                GameKind::Thumbnail => &app.thumbnail_game_history,
                GameKind::Outlier => &app.outlier_game_history,
            };
            list.iter().find(|h| h.id == id)
        });

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(match active {
            Some(state) if state.finished => {
                render_game_summary(app, state, cx).into_any_element()
            }
            Some(state) => render_active_game(app, state, cx).into_any_element(),
            None => match inspecting {
                Some(entry) => render_history_detail(app, entry, cx).into_any_element(),
                None => render_game_setup(app, kind, cx).into_any_element(),
            },
        })
}

fn render_game_setup(
    app: &OutlierRadarApp,
    kind: GameKind,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let config = match kind {
        GameKind::Thumbnail => &app.thumbnail_game_config,
        GameKind::Outlier => &app.outlier_game_config,
    };
    let history = match kind {
        GameKind::Thumbnail => &app.thumbnail_game_history,
        GameKind::Outlier => &app.outlier_game_history,
    };
    let eligible_note = match kind {
        GameKind::Thumbnail => {
            "Two long-form videos appear side by side — pick the one with higher views.".to_string()
        }
        GameKind::Outlier => {
            "Three long-form videos from the same channel appear — pick the highest outlier score."
                .to_string()
        }
    };

    v_flex()
        .w_full()
        .max_w(px(1220.0))
        .gap_6()
        // Header
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_size(px(34.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(palette::text_primary())
                        .child(kind.label()),
                )
                .child(
                    div()
                        .text_size(px(16.0))
                        .text_color(palette::text_secondary())
                        .child(eligible_note),
                ),
        )
        // Three Mode Preset Cards
        .child(
            h_flex()
                .w_full()
                .gap_3()
                .flex_wrap()
                .child(mode_card(
                    kind,
                    GameMode::Practice,
                    config.mode == GameMode::Practice,
                    "Practice Mode",
                    "Unlimited rounds · No lives · No time limit. Scoring tracks your streak and accuracy.",
                    cx,
                ))
                .child(mode_card(
                    kind,
                    GameMode::Difficult,
                    config.mode == GameMode::Difficult,
                    "Difficult Mode",
                    "3 lives (lose 1 per wrong guess) · 30 seconds per round.",
                    cx,
                ))
                .child(mode_card(
                    kind,
                    GameMode::Custom,
                    config.mode == GameMode::Custom,
                    "Custom Mode",
                    "Configure timer, round count, and lives below.",
                    cx,
                )),
        )
        // Advanced Controls BELOW the 3 mode cards
        .child(render_advanced_controls(kind, config, cx))
        // Start CTA
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    Button::new(gpui_kit::ElementId::Name(
                        format!("start-game-{}", kind.as_db_key()).into(),
                    ))
                    .primary()
                    .large()
                    .rounded_full()
                    .label(format!("Start {}", kind.label()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_game(kind, None, window, cx);
                    })),
                )
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(format!(
                            "Mode: {} · Timer: {} · Rounds: {} · Lives: {}",
                            config.mode.label(),
                            config
                                .time_limit_sec
                                .map(|s| format!("{s}s"))
                                .unwrap_or_else(|| "Off".into()),
                            config
                                .round_limit
                                .map(|r| r.to_string())
                                .unwrap_or_else(|| "Unlimited".into()),
                            config
                                .lives
                                .map(|l| l.to_string())
                                .unwrap_or_else(|| "Off".into()),
                        )),
                ),
        )
        // Saved History (up to 50 games)
        .child(
            v_flex()
                .w_full()
                .gap_3()
                .pt_2()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette::text_primary())
                                .child("Game History"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family("Cascadia Mono")
                                .text_color(palette::text_muted())
                                .child(format!("{}/50 saved", history.len())),
                        ),
                )
                .child(if history.is_empty() {
                    div()
                        .w_full()
                        .p_5()
                        .rounded(px(16.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_elevated())
                        .text_xs()
                        .text_color(palette::text_muted())
                        .child("No completed games yet. Play a round to save up to 50 games for review and replay.")
                        .into_any_element()
                } else {
                    v_flex()
                        .w_full()
                        .gap_2()
                        .children(history.iter().map(|entry| {
                            let id = entry.id;
                            let entry_for_replay = entry.clone();
                            let acc = if entry.total_rounds == 0 {
                                0
                            } else {
                                ((entry.correct_count as f64 / entry.total_rounds as f64) * 100.0)
                                    .round() as u32
                            };
                            let delta_text = entry.previous_score.map(|prev| {
                                let diff = entry.score as isize - prev as isize;
                                if diff > 0 {
                                    format!(" · Replay +{diff} vs {prev}")
                                } else if diff < 0 {
                                    format!(" · Replay {diff} vs {prev}")
                                } else {
                                    format!(" · Replay tied {prev}")
                                }
                            }).unwrap_or_default();

                            h_flex()
                                .w_full()
                                .px_4()
                                .py_3()
                                .gap_3()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .rounded(px(14.0))
                                .border_1()
                                .border_color(palette::hairline())
                                .bg(palette::surface_elevated())
                                .child(
                                    h_flex()
                                        .gap_3()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded(px(8.0))
                                                .bg(palette::glass_emerald())
                                                .text_size(px(10.5))
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::emerald())
                                                .child(entry.config.mode.label()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::text_primary())
                                                .child(format!(
                                                    "{}/{} ({acc}%) · streak {}",
                                                    entry.correct_count,
                                                    entry.total_rounds,
                                                    entry.best_streak
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::text_muted())
                                                .child(format!(
                                                    "{}{delta_text}",
                                                    entry.played_at.format("%Y-%m-%d %H:%M")
                                                )),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("game-hist-view-{id}").into(),
                                            ))
                                            .xsmall()
                                            .outline()
                                            .rounded_full()
                                            .label("Re-analyse")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.inspecting_game_history_id = Some(id);
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("game-hist-replay-{id}").into(),
                                            ))
                                            .xsmall()
                                            .primary()
                                            .rounded_full()
                                            .label("Replay")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.start_game(
                                                    kind,
                                                    Some(entry_for_replay.clone()),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                        ),
                                )
                        }))
                        .into_any_element()
                }),
        )
}

fn mode_card(
    kind: GameKind,
    mode: GameMode,
    active: bool,
    title: &'static str,
    desc: &'static str,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    v_flex()
        .id(gpui_kit::ElementId::Name(
            format!("game-mode-{}-{:?}", kind.as_db_key(), mode).into(),
        ))
        .flex_1()
        .min_w(px(220.0))
        .p_4()
        .gap_2()
        .rounded(px(16.0))
        .cursor_pointer()
        .border_1()
        .border_color(if active {
            palette::emerald()
        } else {
            palette::hairline()
        })
        .bg(if active {
            palette::surface_hover()
        } else {
            palette::surface_elevated()
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_game_mode(kind, mode, cx);
        }))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(if active {
                            palette::emerald()
                        } else {
                            palette::text_primary()
                        })
                        .child(title),
                )
                .when(active, |el| {
                    el.child(
                        div()
                            .size(px(8.0))
                            .rounded_full()
                            .bg(palette::emerald()),
                    )
                }),
        )
        .child(
            div()
                .text_xs()
                .text_color(palette::text_secondary())
                .child(desc),
        )
}

fn render_advanced_controls(
    kind: GameKind,
    config: &GameConfig,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let time_opts: &[(Option<u32>, &str)] = &[
        (None, "Off"),
        (Some(10), "10s"),
        (Some(15), "15s"),
        (Some(30), "30s"),
        (Some(45), "45s"),
        (Some(60), "60s"),
    ];
    let round_opts: &[(Option<usize>, &str)] = &[
        (None, "Unlimited"),
        (Some(5), "5"),
        (Some(10), "10"),
        (Some(20), "20"),
        (Some(50), "50"),
    ];
    let life_opts: &[(Option<u32>, &str)] = &[
        (None, "Off"),
        (Some(1), "1"),
        (Some(3), "3"),
        (Some(5), "5"),
    ];

    v_flex()
        .w_full()
        .p_4()
        .gap_3()
        .rounded(px(16.0))
        .border_1()
        .border_color(palette::hairline())
        .bg(palette::surface_elevated())
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(palette::text_primary())
                .child("Advanced Controls"),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
                .child(
                    div()
                        .w(px(120.0))
                        .text_xs()
                        .text_color(palette::text_secondary())
                        .child("Time per round"),
                )
                .children(time_opts.iter().map(|&(val, label)| {
                    let selected = config.time_limit_sec == val;
                    Button::new(gpui_kit::ElementId::Name(
                        format!("adv-time-{}-{label}", kind.as_db_key()).into(),
                    ))
                    .xsmall()
                    .outline()
                    .rounded_full()
                    .selected(selected)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update_game_custom_config(kind, Some(val), None, None, cx);
                    }))
                })),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
                .child(
                    div()
                        .w(px(120.0))
                        .text_xs()
                        .text_color(palette::text_secondary())
                        .child("Rounds"),
                )
                .children(round_opts.iter().map(|&(val, label)| {
                    let selected = config.round_limit == val;
                    Button::new(gpui_kit::ElementId::Name(
                        format!("adv-round-{}-{label}", kind.as_db_key()).into(),
                    ))
                    .xsmall()
                    .outline()
                    .rounded_full()
                    .selected(selected)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update_game_custom_config(kind, None, Some(val), None, cx);
                    }))
                })),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
                .child(
                    div()
                        .w(px(120.0))
                        .text_xs()
                        .text_color(palette::text_secondary())
                        .child("Lives"),
                )
                .children(life_opts.iter().map(|&(val, label)| {
                    let selected = config.lives == val;
                    Button::new(gpui_kit::ElementId::Name(
                        format!("adv-life-{}-{label}", kind.as_db_key()).into(),
                    ))
                    .xsmall()
                    .outline()
                    .rounded_full()
                    .selected(selected)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update_game_custom_config(kind, None, None, Some(val), cx);
                    }))
                })),
        )
}

fn render_active_game(
    app: &OutlierRadarApp,
    state: &ActiveGameState,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let revealed = state.current_chosen_index.is_some() || state.current_timed_out;
    let round_num = state.rounds_played.len() + if revealed { 0 } else { 1 };
    let round_label = match state.config.round_limit {
        Some(limit) => format!("Round {round_num}/{limit}"),
        None => format!("Round {round_num}"),
    };
    let prompt_text = match state.kind {
        GameKind::Thumbnail => "Which video has higher views?".to_string(),
        GameKind::Outlier => format!(
            "Which {} video has the highest outlier score?",
            state.current_channel_title
        ),
    };

    v_flex()
        .w_full()
        .max_w(px(1380.0))
        .gap_6()
        // Status header
        .child(
            h_flex()
                .w_full()
                .px_4()
                .py_3()
                .flex_wrap()
                .gap_3()
                .justify_between()
                .items_center()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .child(
                    h_flex()
                        .gap_4()
                        .items_center()
                        .flex_wrap()
                        .child(stat_chip("Score", state.score.to_string(), palette::emerald()))
                        .child(stat_chip(
                            "Streak",
                            state.current_streak.to_string(),
                            palette::text_primary(),
                        ))
                        .child(stat_chip("Progress", round_label, palette::text_secondary()))
                        .when_some(state.lives_left, |el, lives| {
                            el.child(stat_chip(
                                "Lives",
                                if lives == 0 {
                                    "0".into()
                                } else {
                                    "♥ ".repeat(lives as usize).trim_end().to_string()
                                },
                                gpui_kit::rgb(0xF87171).into(),
                            ))
                        })
                        .when_some(state.seconds_left, |el, secs| {
                            el.child(stat_chip(
                                "Time",
                                format!("{secs}s"),
                                if secs <= 5 {
                                    gpui_kit::rgb(0xF87171).into()
                                } else {
                                    palette::emerald()
                                },
                            ))
                        }),
                )
                .child(
                    Button::new("game-end-save-btn")
                        .xsmall()
                        .outline()
                        .rounded_full()
                        .label("End & Save")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.finish_active_game(cx);
                        })),
                ),
        )
        // Prompt
        .child(
            div()
                .text_size(px(28.0))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(palette::text_primary())
                .child(prompt_text),
        )
        // Video options (2 for Thumbnail Game, 3 for Outlier Game)
        .child(
            h_flex()
                .w_full()
                .gap_4()
                .flex_wrap()
                .items_stretch()
                .children(state.current_video_ids.iter().enumerate().map(|(idx, vid_id)| {
                    let video = app.videos.iter().find(|v| &v.video_id == vid_id);
                    let thumb = app.thumb_paths.get(vid_id).cloned();
                    let is_correct = idx == state.current_correct_index;
                    let is_chosen = state.current_chosen_index == Some(idx);

                    let border_color = if !revealed {
                        palette::hairline()
                    } else if is_correct {
                        gpui_kit::rgb(0x22C55E).into()
                    } else if is_chosen {
                        gpui_kit::rgb(0xEF4444).into()
                    } else {
                        palette::hairline()
                    };

                    let title = video
                        .map(|v| v.title.clone())
                        .unwrap_or_else(|| vid_id.clone());
                    let ch_title = video
                        .map(|v| v.channel_title.clone())
                        .unwrap_or_default();
                    let views_label = video
                        .map(|v| format!("{} views", format_compact_count(v.views)))
                        .unwrap_or_default();
                    let outlier_label = video
                        .map(|v| format!("{:.1}x outlier", v.outlier_score))
                        .unwrap_or_default();

                    let card_w: f32 = match state.kind {
                        GameKind::Thumbnail => 560.0,
                        GameKind::Outlier => 410.0,
                    };
                    let thumb_h = (card_w * 9.0 / 16.0).round();

                    v_flex()
                        .id(gpui_kit::ElementId::Name(
                            format!("game-opt-{idx}-{vid_id}").into(),
                        ))
                        .w(px(card_w))
                        .p_4()
                        .gap_3()
                        .rounded(px(20.0))
                        .border_2()
                        .border_color(border_color)
                        .bg(palette::surface_elevated())
                        .when(!revealed, |el| {
                            el.cursor_pointer()
                                .hover(|s| s.border_color(palette::emerald()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.submit_game_answer(idx, cx);
                                }))
                        })
                        .child(
                            div()
                                .w_full()
                                .h(px(thumb_h))
                                .rounded(px(16.0))
                                .overflow_hidden()
                                .bg(palette::surface_input())
                                .child(match thumb {
                                    Some(path) => gpui_kit::img(path)
                                        .w_full()
                                        .h_full()
                                        .rounded(px(16.0))
                                        .object_fit(gpui_kit::ObjectFit::Cover)
                                        .into_any_element(),
                                    None => v_flex()
                                        .size_full()
                                        .items_center()
                                        .justify_center()
                                        .gap_2()
                                        .child(Spinner::new().small().color(palette::emerald()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(palette::text_muted())
                                                .child("Loading thumbnail…"),
                                        )
                                        .into_any_element(),
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(17.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette::text_primary())
                                .line_clamp(2)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .text_color(palette::text_secondary())
                                .child(ch_title),
                        )
                        .when(revealed, |el| {
                            el.child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .pt_1()
                                    .border_t_1()
                                    .border_color(palette::hairline())
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_family("Cascadia Mono")
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(if is_correct {
                                                gpui_kit::rgb(0x22C55E).into()
                                            } else {
                                                palette::text_primary()
                                            })
                                            .child(match state.kind {
                                                GameKind::Thumbnail => views_label.clone(),
                                                GameKind::Outlier => outlier_label.clone(),
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family("Cascadia Mono")
                                            .text_color(palette::text_muted())
                                            .child(match state.kind {
                                                GameKind::Thumbnail => outlier_label,
                                                GameKind::Outlier => views_label,
                                            }),
                                    ),
                            )
                        })
                })),
        )
        // Reveal feedback + Next Round button
        .when(revealed, |el| {
            let correct = state.current_chosen_index == Some(state.current_correct_index);
            let msg = if state.current_timed_out {
                "Time's up!"
            } else if correct {
                "Correct!"
            } else {
                "Wrong pick"
            };
            let color: gpui_kit::Hsla = if correct {
                gpui_kit::rgb(0x22C55E).into()
            } else {
                gpui_kit::rgb(0xF87171).into()
            };
            el.child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(color)
                            .child(msg),
                    )
                    .child(
                        Button::new("game-next-round-btn")
                            .primary()
                            .rounded_full()
                            .label("Next Round")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.advance_game_round(cx);
                            })),
                    ),
            )
        })
}

fn render_game_summary(
    app: &OutlierRadarApp,
    state: &ActiveGameState,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let total = state.rounds_played.len();
    let acc = if total == 0 {
        0
    } else {
        ((state.correct_count as f64 / total as f64) * 100.0).round() as u32
    };
    let kind = state.kind;

    v_flex()
        .w_full()
        .max_w(px(960.0))
        .gap_4()
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(palette::text_primary())
                .child(format!("{} — Results", kind.label())),
        )
        .child(
            h_flex()
                .gap_4()
                .flex_wrap()
                .p_4()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::emerald_border())
                .bg(palette::surface_elevated())
                .child(stat_chip("Score", format!("{}/{}", state.correct_count, total), palette::emerald()))
                .child(stat_chip("Accuracy", format!("{acc}%"), palette::text_primary()))
                .child(stat_chip("Best Streak", state.best_streak.to_string(), palette::text_primary()))
                .when_some(state.previous_score, |el, prev| {
                    let diff = state.score as isize - prev as isize;
                    let text = if diff > 0 {
                        format!("+{diff} vs previous ({prev})")
                    } else if diff < 0 {
                        format!("{diff} vs previous ({prev})")
                    } else {
                        format!("Tied previous ({prev})")
                    };
                    el.child(stat_chip("Replay Compare", text, palette::emerald()))
                }),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("game-summary-back-btn")
                        .outline()
                        .rounded_full()
                        .label("Back to Setup")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_game = None;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("game-summary-again-btn")
                        .primary()
                        .rounded_full()
                        .label("Play Again")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.active_game = None;
                            this.start_game(kind, None, window, cx);
                        })),
                ),
        )
        .child(render_rounds_breakdown(app, kind, &state.rounds_played))
}

fn render_history_detail(
    app: &OutlierRadarApp,
    entry: &GameHistoryEntry,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let kind = entry.kind;
    let entry_replay = entry.clone();
    let acc = if entry.total_rounds == 0 {
        0
    } else {
        ((entry.correct_count as f64 / entry.total_rounds as f64) * 100.0).round() as u32
    };

    v_flex()
        .w_full()
        .max_w(px(960.0))
        .gap_4()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(palette::text_primary())
                        .child(format!(
                            "{} · {} ({}/{} · {acc}%)",
                            kind.label(),
                            entry.config.mode.label(),
                            entry.correct_count,
                            entry.total_rounds
                        )),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("hist-detail-back")
                                .outline()
                                .rounded_full()
                                .label("Back")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.inspecting_game_history_id = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("hist-detail-replay")
                                .primary()
                                .rounded_full()
                                .label("Replay These Rounds")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.inspecting_game_history_id = None;
                                    this.start_game(kind, Some(entry_replay.clone()), window, cx);
                                })),
                        ),
                ),
        )
        .child(render_rounds_breakdown(app, kind, &entry.rounds))
}

fn render_rounds_breakdown(
    app: &OutlierRadarApp,
    kind: GameKind,
    rounds: &[crate::models::GameRoundRecord],
) -> impl IntoElement {
    v_flex().w_full().gap_2().children(rounds.iter().map(|r| {
        let ok = r.chosen_index == Some(r.correct_index);
        let badge_color: gpui_kit::Hsla = if ok {
            gpui_kit::rgb(0x22C55E).into()
        } else {
            gpui_kit::rgb(0xF87171).into()
        };
        let winner_title = r
            .video_ids
            .get(r.correct_index)
            .and_then(|id| app.videos.iter().find(|v| &v.video_id == id))
            .map(|v| match kind {
                GameKind::Thumbnail => {
                    format!("{} ({} views)", v.title, format_compact_count(v.views))
                }
                GameKind::Outlier => format!("{} ({:.1}x)", v.title, v.outlier_score),
            })
            .unwrap_or_else(|| "Video removed from DB".into());

        h_flex()
            .w_full()
            .px_3()
            .py_2()
            .gap_3()
            .items_center()
            .rounded(px(12.0))
            .border_1()
            .border_color(palette::hairline())
            .bg(palette::surface_elevated())
            .child(
                div()
                    .w(px(28.0))
                    .text_xs()
                    .font_family("Cascadia Mono")
                    .text_color(palette::text_muted())
                    .child(format!("#{}", r.round_index + 1)),
            )
            .child(
                div()
                    .w(px(68.0))
                    .text_xs()
                    .font_family("Cascadia Mono")
                    .text_color(badge_color)
                    .child(if r.timed_out {
                        "Timeout"
                    } else if ok {
                        "Correct"
                    } else {
                        "Wrong"
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(palette::text_primary())
                    .truncate()
                    .child(format!("Winner: {winner_title}")),
            )
    }))
}

fn stat_chip(label: &'static str, value: String, color: gpui_kit::Hsla) -> impl IntoElement {
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_size(px(11.5))
                .text_color(palette::text_muted())
                .child(label),
        )
        .child(
            div()
                .text_size(px(18.0))
                .font_family("Cascadia Mono")
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(color)
                .child(value),
        )
}
