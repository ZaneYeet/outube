use gpui_kit::{
    Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, div,
    prelude::FluentBuilder as _, px, relative, rgb,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        spinner::Spinner,
        v_flex,
    },
};

use crate::analytics::WordAnalysisReport;
use crate::app::OutlierRadarApp;
use crate::models::format_compact_count;
use crate::theme::palette;
use crate::ui::uiverse_input::uiverse_input_field;

/// Distinct high-contrast colors cycling endlessly for unlimited compared words.
const COMPARE_COLORS: &[u32] = &[
    0xF97316, // orange
    0x38BDF8, // sky
    0x22C55E, // green
    0xA855F7, // purple
    0xF43F5E, // rose
    0xEAB308, // amber
    0x14B8A6, // teal
    0x6366F1, // indigo
];

fn compare_color(idx: usize) -> Hsla {
    rgb(COMPARE_COLORS[idx % COMPARE_COLORS.len()]).into()
}

fn verdict_for(report: &WordAnalysisReport) -> (&'static str, Hsla) {
    if report.match_count == 0 {
        ("No matches", palette::text_muted())
    } else if report.avg_outlier_score >= 3.0 {
        ("Strong Outlier", rgb(0x22C55E).into())
    } else if report.avg_outlier_score >= 1.5 {
        ("Above Baseline", palette::emerald())
    } else if report.avg_outlier_score >= 1.0 {
        ("Near Baseline", palette::text_primary())
    } else {
        ("Below Baseline", rgb(0xF87171).into())
    }
}

pub fn render_word_analyzer_view(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let query = app.word_analyzer_query.trim();
    let report = &app.word_analyzer_report;
    let has_query = !query.is_empty();
    let (verdict, verdict_color) = verdict_for(report);

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        // Header
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(26.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(palette::text_primary())
                        .child("Word Analyzer"),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(palette::text_secondary())
                        .child(
                            "Test any word or short title locally against your database — and compare unlimited words side by side.",
                        ),
                ),
        )
        // Warning banner
        .child(
            h_flex()
                .w_full()
                .max_w(px(1080.0))
                .px_4()
                .py_3()
                .gap_2()
                .items_center()
                .rounded(px(14.0))
                .border_1()
                .border_color(palette::emerald_border())
                .bg(palette::glass_emerald())
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::emerald())
                        .child("Note:"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(palette::text_primary())
                        .child(
                            "This analyzer cannot process complex full titles. Keep queries simple (1–4 words) and press Enter or click Analyze. Always uses exact whole-word matching (no fuzzy search). Supports -exclude and OR.",
                        ),
                ),
        )
        // Input bar + Analyze + Add to Comparison
        .child(
            h_flex()
                .w_full()
                .max_w(px(1080.0))
                .gap_2()
                .flex_wrap()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(260.0))
                        .child(uiverse_input_field(&app.word_analyzer_input)),
                )
                .child(
                    Button::new("word-analyze-btn")
                        .primary()
                        .rounded_full()
                        .label("Analyze")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_word_analysis(cx);
                        })),
                )
                .child(
                    Button::new("word-add-compare-btn")
                        .outline()
                        .rounded_full()
                        .label("+ Add to Comparison")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_word_to_comparison(window, cx);
                        })),
                ),
        )
        // Unlimited Word Comparison Section (charts + table)
        .when(!app.word_comparisons.is_empty(), |el| {
            el.child(render_comparison_section(&app.word_comparisons, cx))
        })
        // Single-word results
        .child(if !has_query {
            div()
                .w_full()
                .max_w(px(1080.0))
                .p_8()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .text_sm()
                .text_color(palette::text_muted())
                .child("Enter a word like \"secret\", \"100 days\", or \"challenge\", press Enter, or click \"+ Add to Comparison\" to chart unlimited words side by side.")
                .into_any_element()
        } else if report.match_count == 0 {
            div()
                .w_full()
                .max_w(px(1080.0))
                .p_8()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .text_sm()
                .text_color(palette::text_secondary())
                .child(format!(
                    "No videos matched \"{query}\". Try fewer words or check spelling."
                ))
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .max_w(px(1080.0))
                .gap_5()
                .child(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .flex_wrap()
                        .child(metric_card(
                            "Avg Outlier Score",
                            format!("{:.2}x", report.avg_outlier_score),
                            verdict_color,
                        ))
                        .child(metric_card(
                            "Median Outlier",
                            format!("{:.2}x", report.median_outlier_score),
                            palette::text_primary(),
                        ))
                        .child(metric_card(
                            "Hit Rate (>= 3.0x)",
                            format!("{:.0}%", report.high_signal_pct),
                            palette::emerald(),
                        ))
                        .child(metric_card(
                            "Matching Videos",
                            report.match_count.to_string(),
                            palette::text_primary(),
                        ))
                        .child(metric_card(
                            "Total Views",
                            format_compact_count(report.total_views),
                            palette::text_primary(),
                        ))
                        .child(metric_card("Signal Verdict", verdict.to_string(), verdict_color)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child(format!(
                            "Top Matching Videos (showing {} of {})",
                            report.top_video_indices.len(),
                            report.match_count
                        )),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .children(report.top_video_indices.iter().copied().filter_map(|idx| {
                            let v = app.videos.get(idx)?;
                            let thumb = app.thumb_paths.get(&v.video_id).cloned();
                            let open_url = v.url.clone();
                            Some(
                                h_flex()
                                    .id(gpui_kit::ElementId::Name(
                                        format!("wa-vid-{}", v.video_id).into(),
                                    ))
                                    .w_full()
                                    .p_3()
                                    .gap_3()
                                    .items_center()
                                    .rounded(px(14.0))
                                    .border_1()
                                    .border_color(palette::hairline())
                                    .bg(palette::surface_elevated())
                                    .cursor_pointer()
                                    .hover(|s| s.border_color(palette::emerald_border()))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_url_safely(&open_url, window, cx);
                                    }))
                                    .child(
                                        div()
                                            .w(px(128.0))
                                            .h(px(72.0))
                                            .flex_shrink_0()
                                            .rounded(px(12.0))
                                            .overflow_hidden()
                                            .bg(palette::surface_input())
                                            .child(match thumb {
                                                Some(p) => gpui_kit::img(p)
                                                    .w_full()
                                                    .h_full()
                                                    .rounded(px(12.0))
                                                    .object_fit(gpui_kit::ObjectFit::Cover)
                                                    .into_any_element(),
                                                None => v_flex()
                                                    .size_full()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(
                                                        Spinner::new()
                                                            .small()
                                                            .color(palette::emerald()),
                                                    )
                                                    .into_any_element(),
                                            }),
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                    .text_color(palette::text_primary())
                                                    .truncate()
                                                    .child(v.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(palette::text_secondary())
                                                    .child(format!(
                                                        "{} · {} views",
                                                        v.channel_title,
                                                        format_compact_count(v.views)
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .px_3()
                                            .py_1()
                                            .rounded(px(8.0))
                                            .bg(palette::glass_emerald())
                                            .text_sm()
                                            .font_family("Cascadia Mono")
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(palette::emerald())
                                            .child(format!("{:.1}x", v.outlier_score)),
                                    ),
                            )
                        })),
                )
                .into_any_element()
        })
}

fn render_comparison_section(
    items: &[WordAnalysisReport],
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    // Rank overall winners: avg outlier desc -> median desc -> hit rate desc -> views desc -> count desc.
    // Keep original indices so colors stay consistent and remove buttons delete the right entry.
    let mut ranked: Vec<(usize, &WordAnalysisReport)> = items.iter().enumerate().collect();
    ranked.sort_by(|(_, a), (_, b)| {
        b.avg_outlier_score
            .partial_cmp(&a.avg_outlier_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.median_outlier_score
                    .partial_cmp(&a.median_outlier_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                b.high_signal_pct
                    .partial_cmp(&a.high_signal_pct)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| b.total_views.cmp(&a.total_views))
            .then_with(|| b.match_count.cmp(&a.match_count))
    });

    let max_avg = items
        .iter()
        .map(|r| r.avg_outlier_score)
        .fold(0.01_f64, f64::max);
    let max_median = items
        .iter()
        .map(|r| r.median_outlier_score)
        .fold(0.01_f64, f64::max);
    let max_hit = items
        .iter()
        .map(|r| r.high_signal_pct)
        .fold(0.0_f64, f64::max);
    let max_matches = items.iter().map(|r| r.match_count).max().unwrap_or(1).max(1);
    let max_views = items.iter().map(|r| r.total_views).max().unwrap_or(1).max(1);

    // Helper to build a chart sorted by its own winner (highest first) with delta from #1.
    let build_sorted_bars = |mut entries: Vec<(f64, String, f32, String, Hsla)>,
                             fmt_delta: fn(f64) -> String|
     -> Vec<ChartBarRow> {
        entries.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let top = entries.first().map(|e| e.0).unwrap_or(0.0);
        entries
            .into_iter()
            .enumerate()
            .map(|(rank, (val, label, ratio, readout, color))| {
                let delta = if rank == 0 {
                    None
                } else {
                    let diff = val - top;
                    if diff.abs() > 1e-6 {
                        Some(fmt_delta(diff))
                    } else {
                        Some("tied".to_string())
                    }
                };
                ChartBarRow {
                    rank: rank + 1,
                    label,
                    ratio,
                    readout,
                    delta,
                    color,
                }
            })
            .collect()
    };

    let fmt_mult_delta = |d: f64| format!("{d:+.2}x");
    let fmt_pct_delta = |d: f64| format!("{d:+.1}%");
    let fmt_count_delta = |d: f64| format!("{:+.0}", d);
    let fmt_views_delta = |d: f64| {
        if d < 0.0 {
            format!("-{}", format_compact_count((-d).round() as u64))
        } else {
            format!("+{}", format_compact_count(d.round() as u64))
        }
    };

    let avg_bars = build_sorted_bars(
        items
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    r.avg_outlier_score,
                    r.query.clone(),
                    (r.avg_outlier_score / max_avg) as f32,
                    format!("{:.2}x", r.avg_outlier_score),
                    compare_color(i),
                )
            })
            .collect(),
        fmt_mult_delta,
    );
    let median_bars = build_sorted_bars(
        items
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    r.median_outlier_score,
                    r.query.clone(),
                    (r.median_outlier_score / max_median) as f32,
                    format!("{:.2}x", r.median_outlier_score),
                    compare_color(i),
                )
            })
            .collect(),
        fmt_mult_delta,
    );
    let hit_bars = build_sorted_bars(
        items
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    r.high_signal_pct,
                    r.query.clone(),
                    if max_hit > 0.0 {
                        (r.high_signal_pct / 100.0) as f32
                    } else {
                        0.0
                    },
                    format!("{:.1}%", r.high_signal_pct),
                    compare_color(i),
                )
            })
            .collect(),
        fmt_pct_delta,
    );
    let match_bars = build_sorted_bars(
        items
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    r.match_count as f64,
                    r.query.clone(),
                    r.match_count as f32 / max_matches as f32,
                    r.match_count.to_string(),
                    compare_color(i),
                )
            })
            .collect(),
        fmt_count_delta,
    );
    let view_bars = build_sorted_bars(
        items
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (
                    r.total_views as f64,
                    r.query.clone(),
                    r.total_views as f32 / max_views as f32,
                    format_compact_count(r.total_views),
                    compare_color(i),
                )
            })
            .collect(),
        fmt_views_delta,
    );

    v_flex()
        .w_full()
        .max_w(px(1080.0))
        .p_5()
        .gap_4()
        .rounded(px(18.0))
        .border_1()
        .border_color(palette::emerald_border())
        .bg(palette::surface_elevated())
        // Header + Clear All
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(palette::text_primary())
                                .child(format!("Word Comparison ({} words)", items.len())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette::text_muted())
                                .child("· ranked by winner"),
                        ),
                )
                .child(
                    Button::new("word-compare-clear")
                        .xsmall()
                        .outline()
                        .rounded_full()
                        .label("Clear All")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clear_word_comparisons(cx);
                        })),
                ),
        )
        // Word chips sorted by overall winner, with remove button
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .flex_wrap()
                .children(ranked.iter().enumerate().map(|(rank, &(orig_idx, r))| {
                    let color = compare_color(orig_idx);
                    let is_winner = rank == 0 && ranked.len() > 1;
                    h_flex()
                        .px_3()
                        .py_1()
                        .gap_2()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if is_winner { palette::emerald() } else { color })
                        .bg(palette::surface_input())
                        .child(
                            div()
                                .text_xs()
                                .font_family("Cascadia Mono")
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if is_winner {
                                    palette::emerald()
                                } else {
                                    palette::text_muted()
                                })
                                .child(format!("#{}", rank + 1)),
                        )
                        .child(div().size(px(8.0)).rounded_full().bg(color))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(palette::text_primary())
                                .child(r.query.clone()),
                        )
                        .child(
                            div()
                                .id(gpui_kit::ElementId::Name(
                                    format!("wc-rm-{orig_idx}-{}", r.query).into(),
                                ))
                                .text_xs()
                                .text_color(palette::text_muted())
                                .cursor_pointer()
                                .hover(|s| s.text_color(rgb(0xEF4444)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_word_from_comparison(orig_idx, cx);
                                }))
                                .child("x"),
                        )
                })),
        )
        // Charts grid (each chart independently sorted highest-to-lowest with delta from #1)
        .child(
            h_flex()
                .w_full()
                .gap_4()
                .flex_wrap()
                .items_start()
                .child(bar_chart_card("Average Outlier Score", avg_bars))
                .child(bar_chart_card("Median Outlier Score", median_bars))
                .child(bar_chart_card("Hit Rate (% >= 3.0x)", hit_bars))
                .child(bar_chart_card("Matching Videos", match_bars))
                .child(bar_chart_card("Total Views", view_bars)),
        )
        // Compact side-by-side summary leaderboard sorted by overall winner
        .child(
            v_flex()
                .w_full()
                .gap_1()
                .pt_2()
                .border_t_1()
                .border_color(palette::hairline())
                .children(ranked.iter().enumerate().map(|(rank, &(orig_idx, r))| {
                    let color = compare_color(orig_idx);
                    let (v_label, v_color) = verdict_for(r);
                    let is_winner = rank == 0 && ranked.len() > 1;
                    h_flex()
                        .w_full()
                        .px_3()
                        .py_2()
                        .gap_3()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if is_winner {
                            palette::emerald_border()
                        } else {
                            palette::hairline()
                        })
                        .bg(palette::surface_input())
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(if is_winner {
                                            palette::emerald()
                                        } else {
                                            palette::text_muted()
                                        })
                                        .child(format!("#{}", rank + 1)),
                                )
                                .child(div().size(px(8.0)).rounded_full().bg(color))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(palette::text_primary())
                                        .child(r.query.clone()),
                                )
                                .when(is_winner, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_full()
                                            .bg(palette::glass_emerald())
                                            .text_size(px(10.0))
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(palette::emerald())
                                            .child("WINNER"),
                                    )
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .text_color(v_color)
                                        .child(v_label),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family("Cascadia Mono")
                                .text_color(palette::text_secondary())
                                .child(format!(
                                    "Avg {:.2}x · Med {:.2}x · Hit {:.1}% · {} vids · {} views",
                                    r.avg_outlier_score,
                                    r.median_outlier_score,
                                    r.high_signal_pct,
                                    r.match_count,
                                    format_compact_count(r.total_views)
                                )),
                        )
                })),
        )
}

struct ChartBarRow {
    rank: usize,
    label: String,
    ratio: f32,
    readout: String,
    delta: Option<String>,
    color: Hsla,
}

fn bar_chart_card(title: &'static str, bars: Vec<ChartBarRow>) -> impl IntoElement {
    let show_rank = bars.len() > 1;
    v_flex()
        .flex_1()
        .min_w(px(300.0))
        .p_4()
        .gap_3()
        .rounded(px(14.0))
        .border_1()
        .border_color(palette::hairline())
        .bg(palette::surface_input())
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child(title),
                )
                .when(show_rank, |el| {
                    el.child(
                        div()
                            .text_size(px(10.0))
                            .text_color(palette::text_muted())
                            .child("winner first"),
                    )
                }),
        )
        .child(
            v_flex()
                .w_full()
                .gap_2()
                .children(bars.into_iter().map(|bar| {
                    let frac = bar.ratio.clamp(0.0, 1.0);
                    let is_top = show_rank && bar.rank == 1;
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1p5()
                                        .items_center()
                                        .when(show_rank, |el| {
                                            el.child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .font_family("Cascadia Mono")
                                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                                    .text_color(if is_top {
                                                        palette::emerald()
                                                    } else {
                                                        palette::text_muted()
                                                    })
                                                    .child(format!("#{}", bar.rank)),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(if is_top {
                                                    gpui_kit::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui_kit::FontWeight::NORMAL
                                                })
                                                .text_color(if is_top {
                                                    palette::text_primary()
                                                } else {
                                                    palette::text_secondary()
                                                })
                                                .truncate()
                                                .child(bar.label),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family("Cascadia Mono")
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(if is_top {
                                                    palette::emerald()
                                                } else {
                                                    palette::text_primary()
                                                })
                                                .child(bar.readout),
                                        )
                                        .when_some(bar.delta, |el, delta| {
                                            el.child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .font_family("Cascadia Mono")
                                                    .text_color(palette::text_muted())
                                                    .child(format!("({delta})")),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(10.0))
                                .rounded_full()
                                .bg(palette::bg())
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(frac.max(if frac > 0.0 { 0.03 } else { 0.0 })))
                                        .rounded_full()
                                        .bg(bar.color),
                                ),
                        )
                })),
        )
}

fn metric_card(label: &'static str, value: String, color: Hsla) -> impl IntoElement {
    v_flex()
        .min_w(px(155.0))
        .p_4()
        .gap_1()
        .rounded(px(14.0))
        .border_1()
        .border_color(palette::hairline())
        .bg(palette::surface_elevated())
        .child(
            div()
                .text_xs()
                .text_color(palette::text_muted())
                .child(label),
        )
        .child(
            div()
                .text_size(px(20.0))
                .font_family("Cascadia Mono")
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(color)
                .child(value),
        )
}
