use chrono::Utc;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, px,
    component::{
        Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        scroll::ScrollableElement as _,
        spinner::Spinner,
        switch::Switch,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::{AVAILABLE_LANGUAGES, SettingsTab, format_compact_count, format_vph};
use crate::theme::palette;
use crate::ui::feed::render_video_card;
use crate::ui::uiverse_input::uiverse_input_field;
use crate::ui::uiverse_select::uiverse_select_dropdown;

// ---------------------------------------------------------------------------
// 1. Bookmarks / Saved Videos (reuses the exact 1of10 card format)
// ---------------------------------------------------------------------------

pub fn render_saved_view(
    app: &OutlierRadarApp,
    window: &gpui_kit::Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let mut saved: Vec<_> = app
        .videos
        .iter()
        .filter(|v| app.is_saved_video(&v.video_id))
        .cloned()
        .collect();
    saved.sort_by(|a, b| {
        b.outlier_score
            .partial_cmp(&a.outlier_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let viewport_w: f32 = window.viewport_size().width.into();
    let avail_w = (viewport_w - 56.0 - 48.0).max(280.0);
    let gap: f32 = 16.0;
    let cols = ((avail_w + gap) / (256.0 + gap)).floor().clamp(1.0, 6.0) as usize;
    let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(200.0);
    let thumb_h = (card_w * 9.0 / 16.0).round();
    let now = Utc::now();

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Bookmarks",
            "Outliers saved for later study and new YouTube video ideas.",
            format!("{} saved", saved.len()),
        ))
        .child(if saved.is_empty() {
            empty_state(
                "No bookmarked videos yet",
                "Click ☆ on any video card in Outliers to save it here.",
            )
        } else {
            let mut cards = Vec::with_capacity(saved.len());
            for v in saved {
                let is_saved = true;
                let is_fav_ch = app.is_favorite_channel(&v.channel_id);
                let is_tracked = app.is_channel_tracked(&v.channel_id);
                let menu_open = app.open_menu_video_id.as_deref() == Some(v.video_id.as_str());
                let thumb = app.thumb_paths.get(&v.video_id).cloned();
                let avatar = app.avatar_paths.get(&v.channel_id).cloned();
                let channel_subs = app.channel_subscriber_count(&v.channel_id);
                let channel_avg = app.channel_avg_views(&v.channel_id, v.is_short);
                let note_vid_id = v.video_id.clone();
                let existing_note = app.video_notes.get(&v.video_id).cloned();
                let has_note = existing_note.as_ref().is_some_and(|n| !n.trim().is_empty());
                cards.push(
                    v_flex()
                        .w(px(card_w))
                        .gap_2()
                        .child(render_video_card(
                            v, card_w, thumb_h, is_saved, is_fav_ch, is_tracked, menu_open,
                            thumb, avatar, channel_subs, channel_avg, now, cx,
                        ))
                        .child(
                            v_flex()
                                .id(gpui_kit::ElementId::Name(
                                    format!("saved-note-box-{note_vid_id}").into(),
                                ))
                                .w_full()
                                .px_3()
                                .py_2()
                                .gap_1()
                                .rounded(px(12.0))
                                .border_1()
                                .border_color(if has_note {
                                    palette::emerald_border()
                                } else {
                                    palette::hairline()
                                })
                                .bg(palette::surface_elevated())
                                .cursor_pointer()
                                .hover(|s| s.border_color(palette::emerald()))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_note_editor(note_vid_id.clone(), window, cx);
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(if has_note {
                                            palette::text_primary()
                                        } else {
                                            palette::text_muted()
                                        })
                                        .line_clamp(3)
                                        .child(
                                            existing_note
                                                .filter(|n| !n.trim().is_empty())
                                                .unwrap_or_else(|| "+ Add your note / insight…".into()),
                                        ),
                                ),
                        ),
                );
            }
            h_flex()
                .w_full()
                .gap_4()
                .flex_wrap()
                .items_start()
                .children(cards)
                .into_any_element()
        })
}

// ---------------------------------------------------------------------------
// 2. Favorite Channels (CHANNELS ONLY — click any channel to view its videos)
// ---------------------------------------------------------------------------

pub fn render_favorites_view(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let fav_channels: Vec<_> = app
        .channels
        .iter()
        .filter(|ch| app.is_favorite_channel(&ch.channel_id))
        .collect();

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Favorite Channels",
            "Click any channel below to view all its videos in Outliers.",
            format!("{} channels", fav_channels.len()),
        ))
        .child(if fav_channels.is_empty() {
            empty_state(
                "No favorite channels yet",
                "Hover a video card's ⋯ menu and choose \"☆ Favorite Channel\" to pin creators here.",
            )
        } else {
            h_flex()
                .w_full()
                .gap_4()
                .flex_wrap()
                .children(fav_channels.into_iter().map(|ch| {
                    let ch_id_view = ch.channel_id.clone();
                    let ch_title_view = ch.title.clone();
                    let ch_id_unfav = ch.channel_id.clone();
                    let vid_count = app
                        .videos
                        .iter()
                        .filter(|v| v.channel_id == ch.channel_id)
                        .count();
                    let avatar = app.avatar_paths.get(&ch.channel_id).cloned();
                    let initial = ch
                        .title
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_ascii_uppercase()
                        .to_string();

                    h_flex()
                        .id(gpui_kit::ElementId::Name(
                            format!("fav-ch-card-{}", ch.channel_id).into(),
                        ))
                        .w(px(260.0))
                        .p_4()
                        .gap_3()
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_elevated())
                        .hover(|s| s.bg(palette::surface_hover()))
                        .items_center()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view_channel_videos(
                                ch_id_view.clone(),
                                ch_title_view.clone(),
                                cx,
                            );
                        }))
                        .child(channel_avatar(avatar, initial, 42.0))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(palette::text_primary())
                                        .truncate()
                                        .child(ch.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_muted())
                                        .child(format!("{vid_count} videos")),
                                ),
                        )
                        .child(
                            Button::new(gpui_kit::ElementId::Name(
                                format!("fav-rm-{}", ch.channel_id).into(),
                            ))
                            .ghost()
                            .xsmall()
                            .label("★")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.toggle_favorite_channel(ch_id_unfav.clone(), window, cx);
                            })),
                        )
                }))
                .into_any_element()
        })
}

// ---------------------------------------------------------------------------
// 3. Trending Formats (works 100% locally WITHOUT AI; optional AI enhance!)
// ---------------------------------------------------------------------------

pub fn render_trending_formats_view(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let clusters = &app.format_cache.local_clusters;

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Trending Formats",
            "Local format clusters and imported format collections arranged with their matching videos.",
            format!(
                "{} local · {} imported",
                clusters.len(),
                app.settings.auto_trend_formats.len()
            ),
        ))
        // Live AI Format & Pattern Discovery panel (20-retry wait-and-retry)
        .child(
            v_flex()
                .w_full()
                .p_4()
                .gap_2()
                .rounded(px(16.0))
                .border_1()
                .border_color(if app.auto_radar_error.is_some() {
                    gpui_kit::rgb(0xF87171).into()
                } else {
                    palette::emerald_border()
                })
                .bg(palette::surface_elevated())
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if app.auto_radar_error.is_some() {
                                    gpui_kit::rgb(0xF87171).into()
                                } else {
                                    palette::emerald()
                                })
                                .child(if app.is_running_auto_radar {
                                    format!(
                                        "● AI scanning database for new formats… (attempt {}/20)",
                                        app.auto_radar_attempt.max(1)
                                    )
                                } else if app.auto_radar_error.is_some() {
                                    "✗ AI format discovery failed after 20 retries".to_string()
                                } else {
                                    "● AI-Discovered Formats, Hooks & Channels".to_string()
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_muted())
                                        .child(if !app.settings.auto_trend_updated_at.is_empty() {
                                            format!("Updated {}", app.settings.auto_trend_updated_at)
                                        } else {
                                            String::new()
                                        }),
                                )
                                .child(
                                    Button::new("retry-ai-formats-btn")
                                        .xsmall()
                                        .outline()
                                        .label(if app.is_running_auto_radar { "Scanning…" } else { "Retry AI Scan" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_auto_trend_radar_if_ready(cx);
                                        })),
                                ),
                        ),
                )
                .child(if let Some(err) = &app.auto_radar_error {
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_family("Cascadia Mono")
                                .text_color(gpui_kit::rgb(0xFCA5A5))
                                .child(err.clone()),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("copy-ai-error-btn")
                                        .xsmall()
                                        .primary()
                                        .label("Copy Error")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.copy_auto_radar_error(window, cx);
                                        })),
                                ),
                        )
                        .into_any_element()
                } else if app.settings.auto_trend_formats.is_empty() {
                    div()
                        .text_size(px(12.0))
                        .text_color(palette::text_secondary())
                        .child(if app.is_running_auto_radar {
                            "Clustering your database into structured JSON formats…".to_string()
                        } else {
                            "Configure an AI endpoint + model in Settings (or local Ollama). OuTube automatically discovers new title formats and groups the matching videos right below.".to_string()
                        })
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(12.0))
                        .text_color(palette::text_secondary())
                        .child(format!(
                            "Discovered {} structured format{} from your database.",
                            app.settings.auto_trend_formats.len(),
                            if app.settings.auto_trend_formats.len() == 1 { "" } else { "s" }
                        ))
                        .into_any_element()
                }),
        )
        // Native AI-discovered format cards with real clickable videos underneath
        .children(app.settings.auto_trend_formats.iter().map(|ai_fmt| {
            let mut vids: Vec<&crate::models::Video> = ai_fmt
                .video_ids
                .iter()
                .filter_map(|id| {
                    let &idx = app.format_cache.video_index.get(id)?;
                    app.videos.get(idx)
                })
                .collect();
            vids.sort_unstable_by(|a, b| {
                b.outlier_score
                    .partial_cmp(&a.outlier_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let avg_score: f64 = if vids.is_empty() {
                0.0
            } else {
                vids.iter().map(|v| v.outlier_score).sum::<f64>() / vids.len() as f64
            };
            let total_views: u64 = vids.iter().map(|v| v.views).sum();
            let sample_vids: Vec<_> = vids.into_iter().take(6).collect();

            v_flex()
                .w_full()
                .p_4()
                .gap_3()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::emerald_border())
                .bg(palette::surface_elevated())
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(palette::text_primary())
                                                .child(crate::ai::sanitize_display_text(&ai_fmt.pattern)),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded(px(6.0))
                                                .bg(palette::glass_emerald())
                                                .text_size(px(11.0))
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::emerald())
                                                .child(format!(
                                                    "{avg_score:.1}x avg · {} views",
                                                    format_compact_count(total_views)
                                                )),
                                        ),
                                )
                                .children((!ai_fmt.why_it_works.is_empty()).then(|| {
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(palette::text_secondary())
                                        .child(crate::ai::sanitize_display_text(&ai_fmt.why_it_works))
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .flex_wrap()
                        .children(sample_vids.into_iter().map(|v| {
                            let thumb = app.thumb_paths.get(&v.video_id).cloned();
                            let open_url = v.url.clone();
                            let tip_key = format!("ai-{}-{}", ai_fmt.pattern, v.video_id);
                            let tip_key_hover = tip_key.clone();
                            let show_tip = app.hovered_format_title_key.as_deref() == Some(tip_key.as_str());
                            v_flex()
                                .relative()
                                .id(gpui_kit::ElementId::Name(
                                    format!("ai-fmt-v-{}-{}", ai_fmt.pattern, v.video_id).into(),
                                ))
                                .w(px(272.0))
                                .gap_2()
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.92))
                                .on_hover(cx.listener(move |this, hovered, _, cx| {
                                    this.on_format_title_hover(tip_key_hover.clone(), *hovered, cx);
                                }))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_url_safely(&open_url, window, cx);
                                }))
                                .child(
                                    div()
                                        .w(px(272.0))
                                        .h(px(153.0))
                                        .rounded(px(16.0))
                                        .overflow_hidden()
                                        .bg(palette::surface_input())
                                        .border_1()
                                        .border_color(palette::hairline())
                                        .child(match thumb {
                                            Some(p) => gpui_kit::img(p)
                                                .w_full()
                                                .h_full()
                                                .rounded(px(16.0))
                                                .object_fit(gpui_kit::ObjectFit::Cover)
                                                .into_any_element(),
                                            None => v_flex()
                                                .size_full()
                                                .items_center()
                                                .justify_center()
                                                .child(Spinner::new().small().color(palette::emerald()))
                                                .into_any_element(),
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_start()
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(11.0))
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::emerald())
                                                .child(format!("{:.1}x", v.outlier_score)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(12.5))
                                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                .text_color(palette::text_primary())
                                                .line_clamp(2)
                                                .child(v.title.clone()),
                                        ),
                                )
                                .children(show_tip.then(|| {
                                    gpui_kit::deferred(
                                        div()
                                            .absolute()
                                            .top(px(158.0))
                                            .left_0()
                                            .max_w(px(340.0))
                                            .p_2()
                                            .rounded(px(10.0))
                                            .shadow_lg()
                                            .bg(gpui_kit::rgb(0x181822))
                                            .border_1()
                                            .border_color(gpui_kit::rgb(0x3B3B4D))
                                            .text_size(px(12.0))
                                            .text_color(palette::text_primary())
                                            .child(v.title.clone()),
                                    )
                                    .with_priority(25)
                                }))
                        })),
                )
        }))
        .child(if clusters.is_empty() {
            empty_state(
                "No recurring formats detected yet",
                "Scrape more outlier videos on the Outliers tab to surface repeating title patterns.",
            )
        } else {
            v_flex()
                .w_full()
                .gap_4()
                .children(clusters.iter().map(|(label, vid_indices, avg_score, total_views)| {
                    let label = *label;
                    let avg_score = *avg_score;
                    let total_views = *total_views;
                    let sample_vids: Vec<&crate::models::Video> = vid_indices
                        .iter()
                        .take(6)
                        .filter_map(|&i| app.videos.get(i))
                        .collect();

                    v_flex()
                        .w_full()
                        .p_4()
                        .gap_3()
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_elevated())
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_3()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(palette::text_primary())
                                                .child(label),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded(px(4.0))
                                                .bg(palette::glass_emerald())
                                                .text_size(px(11.0))
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::emerald())
                                                .child(format!(
                                                    "{avg_score:.1}x avg · {} views",
                                                    format_compact_count(total_views)
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .gap_3()
                                .flex_wrap()
                                .children(sample_vids.into_iter().map(|v| {
                                    let thumb = app.thumb_paths.get(&v.video_id).cloned();
                                    let open_url = v.url.clone();
                                    let tip_key = format!("loc-{label}-{}", v.video_id);
                                    let tip_key_hover = tip_key.clone();
                                    let show_tip = app.hovered_format_title_key.as_deref() == Some(tip_key.as_str());
                                    v_flex()
                                        .relative()
                                        .id(gpui_kit::ElementId::Name(
                                            format!("fmt-v-{label}-{}", v.video_id).into(),
                                        ))
                                        .w(px(272.0))
                                        .gap_2()
                                        .cursor_pointer()
                                        .hover(|s| s.opacity(0.92))
                                        .on_hover(cx.listener(move |this, hovered, _, cx| {
                                            this.on_format_title_hover(tip_key_hover.clone(), *hovered, cx);
                                        }))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_url_safely(&open_url, window, cx);
                                        }))
                                        .child(
                                            div()
                                                .w(px(272.0))
                                                .h(px(153.0))
                                                .rounded(px(14.0))
                                                .overflow_hidden()
                                                .bg(palette::surface_input())
                                                .border_1()
                                                .border_color(palette::hairline())
                                                .child(match thumb {
                                                    Some(p) => gpui_kit::img(p)
                                                        .w_full()
                                                        .h_full()
                                                        .object_fit(gpui_kit::ObjectFit::Cover)
                                                        .into_any_element(),
                                                    None => v_flex()
                                                .size_full()
                                                .items_center()
                                                .justify_center()
                                                .child(Spinner::new().small().color(palette::emerald()))
                                                .into_any_element(),
                                                }),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_start()
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .text_size(px(11.0))
                                                        .font_family("Cascadia Mono")
                                                        .text_color(palette::emerald())
                                                        .child(format!("{:.1}x", v.outlier_score)),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_size(px(12.5))
                                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                                        .text_color(palette::text_primary())
                                                        .line_clamp(2)
                                                        .child(v.title.clone()),
                                                ),
                                        )
                                        .children(show_tip.then(|| {
                                            gpui_kit::deferred(
                                                div()
                                                    .absolute()
                                                    .top(px(158.0))
                                                    .left_0()
                                                    .max_w(px(340.0))
                                                    .p_2()
                                                    .rounded(px(10.0))
                                                    .shadow_lg()
                                                    .bg(gpui_kit::rgb(0x181822))
                                                    .border_1()
                                                    .border_color(gpui_kit::rgb(0x3B3B4D))
                                                    .text_size(px(12.0))
                                                    .text_color(palette::text_primary())
                                                    .child(v.title.clone()),
                                            )
                                            .with_priority(25)
                                        }))
                                })),
                        )
                }))
                .into_any_element()
        })
}

// ---------------------------------------------------------------------------
// 4. Title & Thumbnail Change Winners (always tracked across syncs!)
// ---------------------------------------------------------------------------

pub fn render_changes_view(app: &OutlierRadarApp) -> impl IntoElement {
    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Title & Thumbnail Changes",
            "Automatically logs every title change detected across syncs (and prepares thumbnail A/B history).",
            format!("{} changes", app.title_changes.len()),
        ))
        .child(if app.title_changes.is_empty() {
            empty_state(
                "No title or thumbnail changes logged yet",
                "Keep syncing tracked channels — whenever a creator edits a video title, the Before → After card appears here automatically.",
            )
        } else {
            v_flex()
                .w_full()
                .gap_3()
                .children(app.title_changes.iter().map(|tc| {
                    let thumb = app.thumb_paths.get(&tc.video_id).cloned();
                    h_flex()
                        .w_full()
                        .p_4()
                        .gap_4()
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::surface_elevated())
                        .items_center()
                        .child(
                            div()
                                .w(px(160.0))
                                .h(px(90.0))
                                .flex_shrink_0()
                                .rounded(px(6.0))
                                .overflow_hidden()
                                .bg(palette::surface_input())
                                .child(match thumb {
                                    Some(p) => gpui_kit::img(p)
                                        .w_full()
                                        .h_full()
                                        .object_fit(gpui_kit::ObjectFit::Cover)
                                        .into_any_element(),
                                    None => v_flex()
                                                .size_full()
                                                .items_center()
                                                .justify_center()
                                                .child(Spinner::new().small().color(palette::emerald()))
                                                .into_any_element(),
                                }),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded(px(4.0))
                                                .bg(palette::surface_input())
                                                .text_size(px(10.0))
                                                .font_family("Cascadia Mono")
                                                .text_color(palette::text_secondary())
                                                .child("Title Change"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(palette::text_muted())
                                                .child(format!(
                                                    "{} · {} views · {}",
                                                    tc.channel_title,
                                                    format_compact_count(tc.views_at_change),
                                                    tc.changed_at.format("%Y-%m-%d")
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::text_muted())
                                        .child(format!("Before: {}", tc.old_title)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(palette::emerald())
                                        .child(format!("After:  {}", tc.new_title)),
                                ),
                        )
                }))
                .into_any_element()
        })
}

// ---------------------------------------------------------------------------
// 5. My Channel (own channel stats + YouTube Studio AI recommendation!)
// ---------------------------------------------------------------------------

pub fn render_my_channel_view(
    app: &OutlierRadarApp,
    window: &mut gpui_kit::Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let my_ch = app
        .channels
        .iter()
        .find(|c| c.channel_id == app.settings.my_channel_id);
    let my_vids: Vec<_> = app
        .videos
        .iter()
        .filter(|v| v.channel_id == app.settings.my_channel_id)
        .collect();
    let now = Utc::now();
    let viewport_w: f32 = window.viewport_size().width.into();
    let avail_w = (viewport_w - 56.0 - 48.0).max(280.0);
    let cols = ((avail_w + 16.0) / 272.0).floor().clamp(1.0, 5.0) as usize;
    let card_w = ((avail_w - 16.0 * (cols.saturating_sub(1) as f32)) / cols as f32).max(200.0);

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "My Channel",
            "Connect your own YouTube channel to inspect your baselines and outlier videos.",
            format!("{} videos", my_vids.len()),
        ))
        // Connect input bar
        .child(
            h_flex()
                .w_full()
                .max_w(px(580.0))
                .gap_2()
                .child(div().flex_1().child(uiverse_input_field(&app.my_channel_input)))
                .child(
                    Button::new("connect-my-channel")
                        .small()
                        .primary()
                        .label(if app.is_syncing {
                            "Loading…"
                        } else {
                            "Load My Channel"
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_my_channel_from_input(window, cx);
                        })),
                ),
        )
        // Channel summary
        .child(if let Some(ch) = my_ch {
            let avatar = app.avatar_paths.get(&ch.channel_id).cloned();
            let initial = ch
                .title
                .chars()
                .next()
                .unwrap_or('?')
                .to_ascii_uppercase()
                .to_string();
            h_flex()
                .w_full()
                .p_4()
                .gap_4()
                .rounded(px(10.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .items_center()
                .justify_between()
                .flex_wrap()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(channel_avatar(avatar, initial, 48.0))
                        .child(
                            v_flex()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(palette::text_primary())
                                        .child(ch.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_muted())
                                        .child(format!("{} · {}", ch.handle, ch.channel_id)),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .child(stat_col(
                            "Long median",
                            format_compact_count(ch.median_long_views.round() as u64),
                        ))
                        .child(stat_col(
                            "Short median",
                            format_compact_count(ch.median_short_views.round() as u64),
                        ))
                        .child(stat_col("Early VPH", format_vph(ch.early_vph_median))),
                )
                .into_any_element()
        } else {
            empty_state(
                "No channel connected yet",
                "Enter your channel name, @handle, or UC… ID above and click Load My Channel.",
            )
        })
        // Own videos in the exact same card grid format as the main Outliers Feed
        .child(
            h_flex()
                .w_full()
                .gap_4()
                .flex_wrap()
                .items_start()
                .children(my_vids.into_iter().map(|v| {
                    let is_saved = app.is_saved_video(&v.video_id);
                    let is_fav_ch = app.is_favorite_channel(&v.channel_id);
                    let menu_open = app.open_menu_video_id.as_deref() == Some(v.video_id.as_str());
                    let thumb = app.thumb_paths.get(&v.video_id).cloned();
                    let avatar = app.avatar_paths.get(&v.channel_id).cloned();
                    let channel_subs = app.channel_subscriber_count(&v.channel_id);
                    let channel_avg = app.channel_avg_views(&v.channel_id, v.is_short);
                    let thumb_h = (card_w * 9.0 / 16.0).round();
                    render_video_card(
                        v.clone(),
                        card_w,
                        thumb_h,
                        is_saved,
                        is_fav_ch,
                        true,
                        menu_open,
                        thumb,
                        avatar,
                        channel_subs,
                        channel_avg,
                        now,
                        cx,
                    )
                })),
        )
        // Recommendation banner at the bottom for YouTube Studio AI
        .child(
            h_flex()
                .w_full()
                .p_4()
                .gap_4()
                .rounded(px(10.0))
                .border_1()
                .border_color(palette::emerald_border())
                .bg(palette::surface_elevated())
                .items_center()
                .justify_between()
                .flex_wrap()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(palette::text_primary())
                                .child("Recommended: Use YouTube Studio AI for deeper insights"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette::text_secondary())
                                .child("For private retention curves, thumbnail CTR, and audience ideas powered by your real Studio data, open YouTube Studio → Analytics / Inspiration."),
                        ),
                )
                .child(
                    Button::new("open-yt-studio")
                        .small()
                        .primary()
                        .label("Open YouTube Studio")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_youtube_studio(window, cx);
                        })),
                ),
        )
}

// ---------------------------------------------------------------------------
// 6. Early Breakouts (Trends)
// ---------------------------------------------------------------------------

pub fn render_trends_view(app: &OutlierRadarApp) -> impl IntoElement {
    let mut breakouts: Vec<_> = app.videos.iter().filter(|v| v.age_adjusted_flag).collect();
    breakouts.sort_by(|a, b| {
        b.vph
            .partial_cmp(&a.vph)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Early Breakouts",
            "Recent videos (< 72h) outpacing their channel's typical early velocity by ≥ 1.5x.",
            format!("{} breakouts", breakouts.len()),
        ))
        .child(if breakouts.is_empty() {
            empty_state(
                "No < 72h early breakout videos detected yet",
                "Run Scrape or Sync to refresh recent uploads.",
            )
        } else {
            v_flex()
                .w_full()
                .border_t_1()
                .border_color(palette::hairline())
                .children(breakouts.into_iter().map(|v| {
                    h_flex()
                        .w_full()
                        .py_3()
                        .px_2()
                        .gap_4()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(palette::hairline())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(palette::text_primary())
                                        .truncate()
                                        .child(v.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::text_muted())
                                        .child(v.channel_title.clone()),
                                ),
                        )
                        .child(
                            div()
                                .font_family("Cascadia Mono")
                                .text_xs()
                                .text_color(palette::emerald())
                                .child(format!("{:.1}x", v.outlier_score)),
                        )
                        .child(
                            div()
                                .w(px(80.0))
                                .flex()
                                .justify_end()
                                .font_family("Cascadia Mono")
                                .text_xs()
                                .text_color(palette::text_primary())
                                .child(format_vph(v.vph)),
                        )
                }))
                .into_any_element()
        })
}


// 8. Cleanup & Tracked Channels Manager
// ---------------------------------------------------------------------------

pub fn render_cleanup_view(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let mut lang_counts = std::collections::BTreeMap::<String, usize>::new();
    let mut ch_counts = std::collections::BTreeMap::<String, usize>::new();
    for v in &app.videos {
        *lang_counts.entry(v.language.clone()).or_insert(0) += 1;
        *ch_counts.entry(v.channel_id.clone()).or_insert(0) += 1;
    }

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_6()
        .overflow_y_scrollbar()
        .child(page_header(
            "Cleanup & Tracked Channels",
            "Manage all tracked channels, favorite creators, and bulk-delete entries by language or channel.",
            format!(
                "{} ch · {} vids · {}",
                app.channels.len(),
                app.videos.len(),
                crate::models::format_db_size(app.db_size_bytes)
            ),
        ))
        // Track channel bar (moved cleanly from removed Watchlists tab)
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(div().w(px(290.0)).child(uiverse_input_field(&app.add_channel_input)))
                .child(
                    Button::new("cleanup-add-channel")
                        .small()
                        .primary()
                        .label("Track Channel")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_channel_from_input(window, cx);
                        })),
                )
                .child(
                    Button::new("cleanup-prune-30")
                        .small()
                        .outline()
                        .label("Prune > 30d")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.prune_old_snapshots(30, window, cx);
                        })),
                )
                .child(
                    Button::new("cleanup-vacuum")
                        .small()
                        .outline()
                        .label("Vacuum DB")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.vacuum_db(window, cx);
                        })),
                )
                .child(
                    Button::new("cleanup-backup")
                        .small()
                        .ghost()
                        .label("Backup (.db)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.backup_db_snapshot(window, cx);
                        })),
                ),
        )
        // Clean by Language
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(palette::text_primary())
                        .child("Clean by Language"),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .children(lang_counts.into_iter().map(|(lang, count)| {
                            let lang_rm = lang.clone();
                            h_flex()
                                .gap_2()
                                .px_3()
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(palette::hairline())
                                .bg(palette::surface_elevated())
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_primary())
                                        .child(format!("{lang} · {count} vids")),
                                )
                                .child(
                                    Button::new(gpui_kit::ElementId::Name(
                                        format!("cl-lang-{lang}").into(),
                                    ))
                                    .ghost()
                                    .xsmall()
                                    .label("Delete")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_videos_by_language(&lang_rm, window, cx);
                                    })),
                                )
                        })),
                ),
        )
        // Clean & Manage by Channel
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(palette::text_primary())
                        .child("Tracked Channels"),
                )
                .child(
                    v_flex()
                        .w_full()
                        .border_t_1()
                        .border_color(palette::hairline())
                        .children(app.channels.iter().map(|ch| {
                            let count = ch_counts.get(&ch.channel_id).copied().unwrap_or(0);
                            let ch_clr = ch.channel_id.clone();
                            let ch_rm = ch.channel_id.clone();
                            let ch_fav = ch.channel_id.clone();
                            let ch_view = ch.channel_id.clone();
                            let ch_title = ch.title.clone();
                            let is_fav = app.is_favorite_channel(&ch.channel_id);
                            let avatar = app.avatar_paths.get(&ch.channel_id).cloned();
                            let initial = ch
                                .title
                                .chars()
                                .next()
                                .unwrap_or('?')
                                .to_ascii_uppercase()
                                .to_string();

                            h_flex()
                                .w_full()
                                .py_2()
                                .px_2()
                                .gap_3()
                                .items_center()
                                .justify_between()
                                .border_b_1()
                                .border_color(palette::hairline())
                                .child(channel_avatar(avatar, initial, 28.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_sm()
                                        .text_color(palette::text_primary())
                                        .truncate()
                                        .child(ch.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family("Cascadia Mono")
                                        .text_color(palette::text_muted())
                                        .child(format!("{count} vids")),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .child(
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("cl-fav-{}", ch.channel_id).into(),
                                            ))
                                            .ghost()
                                            .xsmall()
                                            .label(if is_fav { "★" } else { "☆" })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.toggle_favorite_channel(
                                                    ch_fav.clone(),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .child(
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("cl-view-{}", ch.channel_id).into(),
                                            ))
                                            .ghost()
                                            .xsmall()
                                            .label("Videos")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.view_channel_videos(
                                                    ch_view.clone(),
                                                    ch_title.clone(),
                                                    cx,
                                                );
                                            })),
                                        )
                                        .child(
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("cl-ch-vids-{}", ch.channel_id).into(),
                                            ))
                                            .ghost()
                                            .xsmall()
                                            .label("Clear Videos")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.remove_videos_by_channel(&ch_clr, window, cx);
                                            })),
                                        )
                                        .child(
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("cl-ch-rm-{}", ch.channel_id).into(),
                                            ))
                                            .ghost()
                                            .xsmall()
                                            .label("Remove")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.remove_channel(&ch_rm, window, cx);
                                            })),
                                        ),
                                )
                        })),
                ),
        )
}

// ---------------------------------------------------------------------------
// 8b. Export & External AI Import (Gemini / Claude / ChatGPT workflow)
// ---------------------------------------------------------------------------

pub fn render_export_import_view(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Export & AI Import",
            "Export your outliers as JSON or TXT (automatically copies a ready prompt), send it to Gemini / Claude / ChatGPT, and paste the returned JSON back to populate Trending Formats.",
            format!("{} videos", app.videos.len()),
        ))
        .child(
            v_flex()
                .max_w(px(680.0))
                .p_5()
                .gap_3()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child("Step 1 — Export database & copy prompt"),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("export-ai-json-btn")
                                .small()
                                .primary()
                                .label("Export JSON + Copy Prompt")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.export_db_for_ai(true, window, cx);
                                })),
                        )
                        .child(
                            Button::new("copy-json-and-prompt-btn")
                                .small()
                                .outline()
                                .label("Copy JSON + Prompt")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.copy_json_with_prompt(window, cx);
                                })),
                        )
                        .child(
                            Button::new("export-ai-txt-btn")
                                .small()
                                .outline()
                                .label("Export TXT + Copy Prompt")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.export_db_for_ai(false, window, cx);
                                })),
                        )
                        .child(
                            Button::new("copy-ai-prompt-only-btn")
                                .small()
                                .ghost()
                                .label("Copy Prompt Only")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.copy_external_ai_prompt(window, cx);
                                })),
                        ),
                ),
        )
        .child(
            v_flex()
                .max_w(px(680.0))
                .p_5()
                .gap_3()
                .rounded(px(16.0))
                .border_1()
                .border_color(palette::hairline())
                .bg(palette::surface_elevated())
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child("Step 2 — Paste AI JSON response to add Trending Formats"),
                )
                .child(uiverse_input_field(&app.import_formats_input))
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("import-ai-formats-btn")
                                .small()
                                .primary()
                                .label("Import Pasted JSON")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_ai_formats_from_input(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-ai-clip-btn")
                                .small()
                                .outline()
                                .label("Paste Clipboard & Import")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_ai_formats_from_clipboard(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-ai-file-btn")
                                .small()
                                .ghost()
                                .label("Import JSON File…")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_ai_formats_from_file(window, cx);
                                })),
                        ),
                ),
        )
}

// ---------------------------------------------------------------------------
// 9. Settings (categorized horizontal tab bar: General | API | AI | Database)
// ---------------------------------------------------------------------------

pub fn render_settings_view(
    app: &OutlierRadarApp,
    window: &mut gpui_kit::Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let db_path = app.db.path().display().to_string();
    let entity_model = cx.entity();
    let entity_model_sel = entity_model.clone();
    let model_options: Vec<(String, String)> = app
        .available_ai_models
        .iter()
        .map(|m| (m.clone(), m.clone()))
        .collect();
    let active_model_label = if app.settings.ai_model.trim().is_empty() {
        "Select a model…".to_string()
    } else {
        app.settings.ai_model.clone()
    };

    v_flex()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        .p_6()
        .gap_5()
        .overflow_y_scrollbar()
        .child(page_header(
            "Settings",
            "Organized into General, API, AI, and Database categories.",
            format!("{} DB", crate::models::format_db_size(app.db_size_bytes)),
        ))
        // Horizontal category tab bar
        .child(
            h_flex()
                .gap_2()
                .pb_3()
                .border_b_1()
                .border_color(palette::hairline())
                .flex_wrap()
                .children(SettingsTab::ALL.into_iter().map(|tab| {
                    let active = app.active_settings_tab == tab;
                    Button::new(gpui_kit::ElementId::Name(
                        format!("set-tab-{}", tab.label()).into(),
                    ))
                    .small()
                    .outline()
                    .selected(active)
                    .label(tab.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_settings_tab = tab;
                        cx.notify();
                    }))
                })),
        )
        // Category body
        .child(match app.active_settings_tab {
            SettingsTab::General => v_flex()
                .max_w(px(640.0))
                .gap_4()
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette::text_secondary())
                                .child("Home Feed Random Rotation Interval"),
                        )
                        .child(
                            h_flex().w_full().gap_2().flex_wrap().children(
                                [3u32, 6, 12, 24].into_iter().map(|hrs| {
                                    let active = app.settings.home_rotation_hours == hrs;
                                    Button::new(gpui_kit::ElementId::Name(
                                        format!("home-rot-{hrs}h").into(),
                                    ))
                                    .xsmall()
                                    .outline()
                                    .selected(active)
                                    .label(format!("Every {hrs}h"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_home_rotation_hours(hrs, cx);
                                    }))
                                }),
                            ),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(palette::text_secondary())
                                .child("Search & Scrape Languages (default: English & Hindi)"),
                        )
                        .child(
                            h_flex().w_full().gap_2().flex_wrap().children(
                                AVAILABLE_LANGUAGES.iter().map(|&(code, name)| {
                                    let active = app
                                        .settings
                                        .selected_languages
                                        .iter()
                                        .any(|l| l == code);
                                    Button::new(gpui_kit::ElementId::Name(
                                        format!("lang-opt-{code}").into(),
                                    ))
                                    .xsmall()
                                    .outline()
                                    .selected(active)
                                    .label(if active {
                                        format!("✓ {name} ({code})")
                                    } else {
                                        format!("{name} ({code})")
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_language(code, cx);
                                    }))
                                }),
                            ),
                        ),
                )
                .child(
                    Switch::new("pre-reset-auto-scrape-toggle")
                        .label(format!(
                            "Auto-scrape remaining quota at 23:30 PT ({} local) · Windows Task Scheduler · 0 MB idle RAM",
                            crate::models::pre_reset_hh_mm_in_offset(
                                Utc::now(),
                                *chrono::Local::now().offset()
                            )
                        ))
                        .checked(app.settings.auto_scrape_before_reset)
                        .on_change(cx.listener(|this, checked, window, cx| {
                            this.sync_windows_reset_task(*checked, window, cx);
                        })),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("save-settings-gen")
                                .small()
                                .primary()
                                .label("Save Settings")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_settings_from_inputs(window, cx);
                                })),
                        )
                        .child(
                            Button::new("reopen-api-guide")
                                .small()
                                .outline()
                                .label("Open API Setup Guide")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.onboarding_step = 0;
                                    this.show_onboarding = true;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element(),

            SettingsTab::Api => v_flex()
                .max_w(px(640.0))
                .gap_4()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_end()
                                .child(
                                    div().flex_1().child(setting_row(
                                        "YouTube Data API v3 Key",
                                        Input::new(&app.yt_api_key_input).small().mask_toggle(),
                                    )),
                                )
                                .child(
                                    Button::new("validate-yt-key-btn")
                                        .small()
                                        .outline()
                                        .label(if app.is_validating_yt_key {
                                            "Checking…"
                                        } else {
                                            "Validate Key"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.validate_youtube_key(cx);
                                        })),
                                ),
                        )
                        .children(app.yt_key_status.as_ref().map(|status| {
                            let (color, text) = match status {
                                Ok(msg) => (palette::emerald(), format!("✓ {msg}")),
                                Err(err) => (gpui_kit::rgb(0xF87171).into(), format!("✗ {err}")),
                            };
                            div()
                                .text_xs()
                                .font_family("Cascadia Mono")
                                .text_color(color)
                                .child(text)
                        })),
                )
                .child(
                    Button::new("save-settings-api")
                        .small()
                        .primary()
                        .label("Save API Settings")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_settings_from_inputs(window, cx);
                        })),
                )
                .into_any_element(),

            SettingsTab::Ai => v_flex()
                .max_w(px(640.0))
                .gap_4()
                .child(
                    Switch::new("ai-enabled-master-toggle")
                        .label("Enable AI features (turn OFF to completely disable automatic & manual AI)")
                        .checked(app.settings.ai_enabled)
                        .on_change(cx.listener(|this, checked, _, cx| {
                            this.settings.ai_enabled = *checked;
                            let _ = this.db.save_settings(&this.settings);
                            cx.notify();
                        })),
                )
                .child(setting_row(
                    "Primary AI Base URL (OmniRoute / OpenAI / Gemini / any OpenAI-compat API)",
                    Input::new(&app.ai_base_url_input).small(),
                ))
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_end()
                                .child(
                                    div().flex_1().child(setting_row(
                                        "Primary AI API Key",
                                        Input::new(&app.ai_api_key_input).small().mask_toggle(),
                                    )),
                                )
                                .child(
                                    Button::new("validate-ai-key-btn")
                                        .small()
                                        .outline()
                                        .label(if app.is_validating_ai_key {
                                            "Checking…"
                                        } else {
                                            "Validate & Fetch Models"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.validate_ai_key_and_load_models(cx);
                                        })),
                                ),
                        )
                        .children(app.ai_key_status.as_ref().map(|status| {
                            let (color, text) = match status {
                                Ok(msg) => (palette::emerald(), format!("✓ {msg}")),
                                Err(err) => (gpui_kit::rgb(0xF87171).into(), format!("✗ {err}")),
                            };
                            div()
                                .text_xs()
                                .font_family("Cascadia Mono")
                                .text_color(color)
                                .child(text)
                        })),
                )
                .child(if !app.available_ai_models.is_empty() {
                    setting_row(
                        "Primary AI Model (fetched from your API)",
                        uiverse_select_dropdown(
                            "ai-model-select",
                            active_model_label,
                            app.ai_model_dropdown_open,
                            model_options,
                            move |hovered, _, cx| {
                                let _ = entity_model.update(cx, |this, cx| {
                                    this.ai_model_dropdown_open = *hovered;
                                    cx.notify();
                                });
                            },
                            move |val, _, window, cx| {
                                let _ = entity_model_sel.update(cx, |this, cx| {
                                    this.settings.ai_model = val.clone();
                                    this.ai_model_input.update(cx, |inp, cx| {
                                        inp.set_value(val, window, cx);
                                    });
                                    this.ai_model_dropdown_open = false;
                                    let _ = this.db.save_settings(&this.settings);
                                    cx.notify();
                                });
                            },
                            window,
                            cx,
                        ),
                    )
                    .into_any_element()
                } else {
                    div()
                        .text_xs()
                        .text_color(palette::text_muted())
                        .child("Validate your AI API key above to reveal the model dropdown.")
                        .into_any_element()
                })
                .child(setting_row(
                    "Local AI Fallback Base URL (Ollama / LM Studio)",
                    Input::new(&app.local_ai_base_url_input).small(),
                ))
                .child(setting_row(
                    "Local AI Fallback Model",
                    Input::new(&app.local_ai_model_input).small(),
                ))
                .child(
                    Button::new("save-settings-ai")
                        .small()
                        .primary()
                        .label("Save AI Settings")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_settings_from_inputs(window, cx);
                        })),
                )
                .into_any_element(),

            SettingsTab::Database => v_flex()
                .max_w(px(640.0))
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(format!("Database: {db_path}")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(palette::text_secondary())
                        .child("Google Drive-safe SQLite mode: PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;"),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("pick-db-folder")
                                .small()
                                .outline()
                                .label("Choose Sync Folder…")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.choose_sync_folder(window, cx);
                                })),
                        )
                        .child(
                            Button::new("link-old-db")
                                .small()
                                .outline()
                                .label("Link Old Database…")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.link_old_database(window, cx);
                                })),
                        )
                        .child(
                            Button::new("backup-db")
                                .small()
                                .outline()
                                .label("Backup Snapshot (.db)")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.backup_db_snapshot(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
        })
}

// ---------------------------------------------------------------------------
// Shared View Helpers
// ---------------------------------------------------------------------------

fn page_header(
    title: &'static str,
    subtitle: &'static str,
    count_label: String,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_3()
        .flex_wrap()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(palette::text_secondary())
                        .child(subtitle),
                ),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_family("Cascadia Mono")
                .text_color(palette::text_muted())
                .child(count_label),
        )
}

fn empty_state(title: &'static str, body: &'static str) -> gpui_kit::AnyElement {
    v_flex()
        .w_full()
        .py_16()
        .gap_2()
        .items_center()
        .border_t_1()
        .border_color(palette::hairline())
        .child(
            div()
                .text_sm()
                .text_color(palette::text_secondary())
                .child(title),
        )
        .child(div().text_xs().text_color(palette::text_muted()).child(body))
        .into_any_element()
}

fn channel_avatar(
    path: Option<std::path::PathBuf>,
    initial: String,
    size_px: f32,
) -> gpui_kit::AnyElement {
    match path {
        Some(p) => gpui_kit::img(p)
            .size(px(size_px))
            .flex_shrink_0()
            .rounded_full()
            .object_fit(gpui_kit::ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .size(px(size_px))
            .flex_shrink_0()
            .rounded_full()
            .bg(palette::surface_input())
            .border_1()
            .border_color(palette::hairline())
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(palette::text_secondary())
            .child(initial)
            .into_any_element(),
    }
}

fn setting_row(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette::text_secondary())
                .child(label),
        )
        .child(control)
}

fn stat_col(label: &'static str, value: String) -> impl IntoElement {
    v_flex()
        .w(px(90.0))
        .items_end()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(palette::text_muted())
                .child(label),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_family("Cascadia Mono")
                .text_color(palette::text_primary())
                .child(value),
        )
}
