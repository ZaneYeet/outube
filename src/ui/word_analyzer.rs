use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, px,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        spinner::Spinner,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::format_compact_count;
use crate::theme::palette;
use crate::ui::uiverse_input::uiverse_input_field;

pub fn render_word_analyzer_view(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let query = app.word_analyzer_query.trim();
    let report = &app.word_analyzer_report;
    let has_query = !query.is_empty();

    let (verdict, verdict_color): (&str, gpui_kit::Hsla) = if report.match_count == 0 {
        ("No matching videos", palette::text_muted())
    } else if report.avg_outlier_score >= 3.0 {
        ("Strong Outlier Signal", gpui_kit::rgb(0x22C55E).into())
    } else if report.avg_outlier_score >= 1.5 {
        ("Above Baseline", palette::emerald())
    } else if report.avg_outlier_score >= 1.0 {
        ("Near Baseline", palette::text_primary())
    } else {
        ("Below Baseline / Weak", gpui_kit::rgb(0xF87171).into())
    };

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
                        .child("Test any word or short title locally against your database — zero AI required."),
                ),
        )
        // Explicit simplicity warning banner
        .child(
            h_flex()
                .w_full()
                .max_w(px(900.0))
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
        // Input bar
        .child(
            h_flex()
                .w_full()
                .max_w(px(900.0))
                .gap_3()
                .items_center()
                .child(div().flex_1().min_w_0().child(uiverse_input_field(&app.word_analyzer_input)))
                .child(
                    Button::new("word-analyze-btn")
                        .primary()
                        .rounded_full()
                        .label("Analyze")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_word_analysis(cx);
                        })),
                ),
        )
        // Results
        .child(if !has_query {
            div()
                .w_full()
                .max_w(px(900.0))
                .p_8()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .text_sm()
                .text_color(palette::text_muted())
                .child("Enter a word like \"secret\", \"100 days\", or \"challenge\" to see its local outlier score.")
                .into_any_element()
        } else if report.match_count == 0 {
            div()
                .w_full()
                .max_w(px(900.0))
                .p_8()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .text_sm()
                .text_color(palette::text_secondary())
                .child(format!(
                    "No videos matched \"{query}\". Try fewer words or remove double quotes."
                ))
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .max_w(px(1080.0))
                .gap_5()
                // Score summary strip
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
                // Top matching videos list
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

fn metric_card(label: &'static str, value: String, color: gpui_kit::Hsla) -> impl IntoElement {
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
