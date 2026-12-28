use gpui_kit::{
    Context, IntoElement, ParentElement as _, Styled as _, StyledImage as _, div, px,
    component::{
        Disableable as _, Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        chart::LineChart,
        h_flex,
        input::Input,
        scroll::ScrollableElement as _,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::{AnalysisType, format_compact_count, format_duration, format_vph};
use crate::theme::palette;

#[derive(Clone)]
struct SnapshotPoint {
    label: String,
    views: f64,
}

pub fn render_detail_drawer(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let Some(video) = app.selected_video() else {
        return div()
            .w(px(470.0))
            .flex_shrink_0()
            .h_full()
            .bg(palette::surface_elevated())
            .border_l_1()
            .border_color(palette::hairline())
            .flex()
            .items_center()
            .justify_center()
            .px_6()
            .child(
                div()
                    .text_sm()
                    .text_color(palette::text_muted())
                    .child("Select a video to inspect growth curve and AI insights."),
            )
            .into_any_element();
    };

    let is_high_signal = video.outlier_score >= 3.0;
    let watch_url = video.url.clone();
    let watch_url_overlay = video.url.clone();
    let watch_url_btn = video.url.clone();
    let copy_url = video.url.clone();
    let channel_url = format!("https://www.youtube.com/channel/{}", video.channel_id);
    let view_ch_id = video.channel_id.clone();
    let view_ch_title = video.channel_title.clone();
    let track_ch_id = video.channel_id.clone();
    let track_ch_title = video.channel_title.clone();
    let is_tracked = app.is_channel_tracked(&video.channel_id);
    let fav_ch_id = video.channel_id.clone();
    let is_fav = app.is_favorite_channel(&video.channel_id);
    let save_vid_id = video.video_id.clone();
    let is_saved = app.is_saved_video(&video.video_id);
    let video_id_for_ai = video.video_id.clone();

    let eng_text = video
        .engagement_rate
        .map(|r| format!("{:.2}%", r * 100.0))
        .unwrap_or_else(|| "—".to_string());

    let (points, chart_caption): (Vec<SnapshotPoint>, String) = if app.selected_snapshots.len() >= 2 {
        let pts = app
            .selected_snapshots
            .iter()
            .enumerate()
            .map(|(i, snap)| SnapshotPoint {
                label: format!("S{}", i + 1),
                views: snap.views as f64,
            })
            .collect();
        let cap = format!("{} snapshots", app.selected_snapshots.len());
        (pts, cap)
    } else {
        // Newly fetched videos only have 0–1 snapshots in SQLite. Show a real
        // Published -> Now trajectory so the chart never renders blank.
        let pts = vec![
            SnapshotPoint {
                label: "Pub".to_string(),
                views: 0.0,
            },
            SnapshotPoint {
                label: "Now".to_string(),
                views: video.views as f64,
            },
        ];
        (pts, "Published → Now (sync again for more points)".to_string())
    };

    let channel_median_label = app
        .channels
        .iter()
        .find(|c| c.channel_id == video.channel_id)
        .map(|c| {
            let med = if video.is_short {
                c.median_short_views
            } else {
                c.median_long_views
            };
            if med > 0.0 {
                format!("Baseline: {}", format_compact_count(med.round() as u64))
            } else {
                "Baseline: pending".to_string()
            }
        })
        .unwrap_or_default();

    let chart_id = format!("growth-chart-{}", video.video_id);
    let chart_appear_key = video.video_id.clone();
    let thumb_path = app.thumb_paths.get(&video.video_id).cloned();

    let cached_breakdown = app
        .selected_analyses
        .iter()
        .find(|a| a.analysis_type == app.selected_analysis_type);

    v_flex()
        .w(px(470.0))
        .flex_shrink_0()
        .h_full()
        .bg(palette::surface_elevated())
        .border_l_1()
        .border_color(palette::hairline())
        .overflow_y_scrollbar()
        .p_5()
        .gap_5()
        // Big 16:9 video preview card with Play overlay
        .child(
            div()
                .relative()
                .w_full()
                .h(px(236.0))
                .rounded(px(8.0))
                .overflow_hidden()
                .bg(palette::surface_input())
                .border_1()
                .border_color(palette::hairline())
                .flex()
                .items_center()
                .justify_center()
                .child(if let Some(path) = thumb_path {
                    gpui_kit::img(path)
                        .w_full()
                        .h_full()
                        .object_fit(gpui_kit::ObjectFit::Cover)
                        .into_any_element()
                } else {
                    div()
                        .text_xs()
                        .text_color(palette::text_muted())
                        .child("Thumbnail preview")
                        .into_any_element()
                })
                .child(
                    div()
                        .absolute()
                        .child(
                            Button::new("drawer-play-overlay")
                                .small()
                                .primary()
                                .label("▶ Play on YouTube")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_url_safely(&watch_url_overlay, window, cx);
                                })),
                        ),
                ),
        )
        // Header + title
        .child(
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette::text_secondary())
                                .child(video.channel_title.clone()),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(5.0))
                                .bg(if is_high_signal {
                                    palette::glass_emerald()
                                } else {
                                    palette::glass_overlay()
                                })
                                .border_1()
                                .border_color(if is_high_signal {
                                    palette::emerald_border()
                                } else {
                                    palette::hairline()
                                })
                                .text_size(px(12.0))
                                .font_family("Cascadia Mono")
                                .text_color(if is_high_signal {
                                    palette::emerald()
                                } else {
                                    palette::text_primary()
                                })
                                .child(format!("{:.2}x", video.outlier_score)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child(video.title.clone()),
                ),
        )
        // Official YouTube & streaming actions
        .child(if app.editing_video {
            v_flex()
                .w_full()
                .p_3()
                .gap_2()
                .rounded(px(6.0))
                .border_1()
                .border_color(palette::emerald_border())
                .bg(palette::surface_hover())
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette::text_secondary())
                        .child("Edit video title & language"),
                )
                .child(Input::new(&app.edit_video_title_input).small())
                .child(Input::new(&app.edit_video_lang_input).small())
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("save-edit-entry")
                                .small()
                                .primary()
                                .label("Save")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_video_edit(window, cx);
                                })),
                        )
                        .child(
                            Button::new("cancel-edit-entry")
                                .small()
                                .ghost()
                                .label("Cancel")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.editing_video = false;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        })
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .flex_wrap()
                .child(
                    Button::new("drawer-play-embed")
                        .small()
                        .primary()
                        .label("▶ Play")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_url_safely(&watch_url_btn, window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-open-url")
                        .small()
                        .outline()
                        .label("Open YouTube")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_url_safely(&watch_url, window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-copy-url")
                        .small()
                        .outline()
                        .label("Copy URL")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.copy_url_with_feedback(&copy_url, window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-view-channel-videos")
                        .small()
                        .outline()
                        .label("Channel Videos")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view_channel_videos(
                                view_ch_id.clone(),
                                view_ch_title.clone(),
                                cx,
                            );
                        })),
                )
                .child(
                    Button::new("drawer-save-video")
                        .small()
                        .outline()
                        .label(if is_saved { "★ Saved" } else { "☆ Save Video" })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.toggle_saved_video(save_vid_id.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-track-channel")
                        .small()
                        .outline()
                        .label(if is_tracked { "✓ Tracked" } else { "+ Track Channel" })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if !is_tracked {
                                this.track_channel_quick(
                                    track_ch_id.clone(),
                                    track_ch_title.clone(),
                                    window,
                                    cx,
                                );
                            }
                        })),
                )
                .child(
                    Button::new("drawer-fav-channel")
                        .small()
                        .ghost()
                        .label(if is_fav { "★ Favorited" } else { "☆ Favorite" })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.toggle_favorite_channel(fav_ch_id.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-edit-entry")
                        .small()
                        .ghost()
                        .label("Edit")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.begin_edit_video(window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-delete-entry")
                        .small()
                        .ghost()
                        .label("Delete")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.delete_selected_video(window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-open-channel")
                        .small()
                        .ghost()
                        .label("YouTube Channel")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_url_safely(&channel_url, window, cx);
                        })),
                ),
        )
        // Compact tabular metrics strip inside elevated Obsidian pill card
        .child(
            v_flex()
                .w_full()
                .p_3()
                .gap_2()
                .rounded(px(8.0))
                .bg(palette::surface_input())
                .border_1()
                .border_color(palette::hairline())
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(metric_block("Views", format_compact_count(video.views)))
                        .child(metric_block("VPH", format_vph(video.vph)))
                        .child(metric_block("Engage", eng_text))
                        .child(metric_block("Length", format_duration(video.duration_sec))),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(channel_median_label),
                ),
        )
        // View growth curve (always renders for newly searched videos too)
        .child(
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(palette::text_secondary())
                                .child("View Growth Curve"),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family("Cascadia Mono")
                                .text_color(palette::text_muted())
                                .truncate()
                                .child(chart_caption),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(200.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .rounded(px(6.0))
                        .p_3()
                        .child(
                            LineChart::new(points)
                                .id(gpui_kit::ElementId::Name(chart_id.into()))
                                .appear_key(chart_appear_key)
                                .x(|p| p.label.clone())
                                .y(|p| p.views)
                                .stroke(palette::emerald())
                                .natural()
                                .dot()
                                .grid(false)
                                .name("Views"),
                        ),
                ),
        )
        // Cached AI Analysis panel
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(palette::text_secondary())
                        .child("AI Analysis"),
                )
                .child(
                    h_flex().gap_1().children(AnalysisType::ALL.into_iter().map(|kind| {
                        let active = app.selected_analysis_type == kind;
                        Button::new(gpui_kit::ElementId::Name(format!("ai-tab-{}", kind.as_db_key()).into()))
                            .xsmall()
                            .ghost()
                            .selected(active)
                            .label(match kind {
                                AnalysisType::OutlierBreakdown => "Breakdown",
                                AnalysisType::DerivativeIdeas => "Ideas",
                                AnalysisType::CommentSentiment => "Comments",
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_analysis_type = kind;
                                cx.notify();
                            }))
                    })),
                )
                .child(if app.is_analyzing {
                    v_flex()
                        .w_full()
                        .p_3()
                        .gap_2()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_hover())
                        .child(div().w(px(140.0)).h(px(10.0)).rounded(px(3.0)).bg(palette::surface_input()))
                        .child(div().w_full().h(px(11.0)).rounded(px(3.0)).bg(palette::surface_input()))
                        .child(div().w_full().h(px(11.0)).rounded(px(3.0)).bg(palette::surface_input()))
                        .child(div().w(px(180.0)).h(px(11.0)).rounded(px(3.0)).bg(palette::surface_input()))
                        .into_any_element()
                } else if let Some(analysis) = cached_breakdown {
                    v_flex()
                        .w_full()
                        .p_3()
                        .gap_2()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_hover())
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::emerald())
                                        .child(format!("CACHED · {} · {}", analysis.model, analysis.prompt_version)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_muted())
                                        .child(analysis.created_at.format("%Y-%m-%d").to_string()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette::text_primary())
                                .child(analysis.output_md.clone()),
                        )
                        .into_any_element()
                } else {
                    v_flex()
                        .w_full()
                        .p_3()
                        .gap_2()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette::text_muted())
                                .child("No cached result for this model & prompt version."),
                        )
                        .into_any_element()
                })
                .child(
                    Button::new("run-ai-breakdown")
                        .small()
                        .outline()
                        .disabled(app.is_analyzing)
                        .label(if app.is_analyzing {
                            "Analyzing…"
                        } else {
                            "Run AI Breakdown"
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run_ai_analysis(&video_id_for_ai, window, cx);
                        })),
                ),
        )
        .into_any_element()
}

fn metric_block(label: &'static str, value: String) -> impl IntoElement {
    v_flex()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette::text_muted())
                .child(label),
        )
        .child(
            div()
                .text_size(px(13.0))
                .font_family("Cascadia Mono")
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(palette::text_primary())
                .child(value),
        )
}
