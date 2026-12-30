use chrono::Utc;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, deferred, div,
    prelude::FluentBuilder as _, px,
    base::spring,
    component::{
        ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        spinner::Spinner,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::{
    AgeFilter, FILTER_MAX_DURATION_SEC, FILTER_MAX_OUTLIER, FILTER_MAX_SUBS, FILTER_MAX_VIEWS,
    FormatFilter, SortField, Video, format_age, format_compact_count, format_duration, format_vph,
};
use crate::theme::palette;
use crate::ui::glass_fx::{
    conic_progress_ring_canvas, dual_range_slider, f64_to_log_norm, glass_shell_gradient,
    glass_well_gradient, log_norm_to_f64, specular_rim_canvas,
};
use crate::ui::uiverse_input::uiverse_search_input;
use crate::ui::uiverse_select::uiverse_select_dropdown;

pub fn render_feed_view(
    app: &OutlierRadarApp,
    window: &mut gpui_kit::Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let total_count = app.cached_filtered_indices.len();
    let high_signal_count = app.cached_high_signal_count;
    let scroll_y: f32 = app.feed_scroll_handle.base_handle().offset().y.into();
    let is_at_top = scroll_y >= -8.0 && !app.feed_scrolled_down;

    // Full-width viewport minus ONLY the collapsed 56px rail (sidebar floats as overlay!).
    let viewport_w: f32 = window.viewport_size().width.into();
    let avail_w = (viewport_w - 56.0 - 48.0).max(280.0);
    let card_w: f32 = 256.0;
    let gap: f32 = 16.0;
    let auto_cols = ((avail_w + gap) / (card_w + gap)).floor().clamp(1.0, 6.0) as usize;
    let cols = app.filter.column_override.unwrap_or(auto_cols).clamp(1, 6);
    let actual_card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(180.0);

    v_flex()
        .relative()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        // 1px inline sync progress line
        .child(render_progress_line(app))
        // Live ETA strip while scraping
        .when(app.is_syncing, |el| {
            let pct = (app.sync_progress * 100.0).round() as u32;
            let eta_text = match app.sync_eta_secs {
                Some(s) if s > 0 => format!("ETA ~{s}s"),
                _ => "Calculating ETA…".to_string(),
            };
            el.child(
                h_flex()
                    .w_full()
                    .px_6()
                    .py_1()
                    .justify_between()
                    .items_center()
                    .bg(palette::surface_elevated())
                    .border_b_1()
                    .border_color(palette::hairline())
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(conic_progress_ring_canvas(app.sync_progress * 100.0, 14.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_family("Cascadia Mono")
                                    .text_color(palette::emerald())
                                    .child({
                                        let phase_suffix = if app.scrape_phase.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" · {}", app.scrape_phase)
                                        };
                                        if app.sync_updated_count > 0 {
                                            format!(
                                                "Scraping… {pct}%{phase_suffix} · {} new · {} updated · {eta_text}",
                                                app.sync_loaded_count,
                                                app.sync_updated_count
                                            )
                                        } else {
                                            format!(
                                                "Scraping… {pct}%{phase_suffix} · {} new · {eta_text}",
                                                app.sync_loaded_count
                                            )
                                        }
                                    }),
                            ),
                    )
                    .child(
                        Button::new("stop-scrape-btn")
                            .ghost()
                            .xsmall()
                            .label("Stop")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_active_scrape(cx);
                            })),
                    ),
            )
        })
        // Copyable scrape error banner (shown when a scrape fails or hits errors)
        .when_some(app.scrape_error.clone(), |el, err_text| {
            let preview_lines: Vec<String> = err_text
                .lines()
                .map(|l| l.to_string())
                .collect();
            el.child(
                v_flex()
                    .w_full()
                    .px_6()
                    .py_3()
                    .gap_2()
                    .bg(gpui_kit::rgba(0x7F1D1D33))
                    .border_b_1()
                    .border_color(gpui_kit::rgb(0xEF4444))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(gpui_kit::rgb(0xFCA5A5))
                                    .child("Scrape Error — see details below"),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Button::new("copy-scrape-error-btn")
                                            .outline()
                                            .xsmall()
                                            .rounded_full()
                                            .label("Copy Error")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.copy_scrape_error(window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("dismiss-scrape-error-btn")
                                            .ghost()
                                            .xsmall()
                                            .label("Dismiss")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.dismiss_scrape_error(cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .max_h(px(140.0))
                            .overflow_y_scrollbar()
                            .p_2()
                            .gap_0p5()
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(gpui_kit::rgba(0xEF444444))
                            .bg(palette::surface_input())
                            .children(preview_lines.into_iter().map(|line| {
                                div()
                                    .text_size(px(11.0))
                                    .font_family("Cascadia Mono")
                                    .text_color(palette::text_primary())
                                    .child(line)
                            })),
                    ),
            )
        })
        // Centered 1of10 Hero Header + Pill Search Bar
        .child(render_hero_header(app, cx))
        // Section header ("Outliers" + "Filters" pill)
        .child(render_section_bar(app, total_count, high_signal_count, cx))
        // Inline Scrape Quota confirmation bar
        .when(app.show_scrape_dialog, |el| {
            el.child(render_scrape_quota_bar(app, cx))
        })
        // Full-width virtualized card grid (unloads offscreen rows automatically)
        .child({
            if app.is_syncing && total_count == 0 {
                let skeletons = (0..(cols * 2))
                    .map(|_| render_skeleton_card(actual_card_w))
                    .collect::<Vec<_>>();
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .px_6()
                    .py_4()
                    .child(h_flex().w_full().gap_4().flex_wrap().children(skeletons))
                    .into_any_element()
            } else if total_count == 0 {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .py_16()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(palette::text_secondary())
                            .child("No videos match the current filters"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette::text_muted())
                            .child("Press Enter to search any topic, paste a YouTube URL, or loosen your Filters."),
                    )
                    .into_any_element()
            } else {
                let total_videos = total_count;
                let row_count = total_videos.div_ceil(cols);
                let thumb_h = (actual_card_w * 9.0 / 16.0).round();
                let row_height = px(thumb_h + 108.0);
                let item_sizes = std::rc::Rc::new(vec![
                    gpui_kit::size(px(avail_w), row_height);
                    row_count
                ]);
                let scroll_handle = app.feed_scroll_handle.clone();

                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px_6()
                    .py_2()
                    .on_scroll(cx.listener(|this, _, _, cx| {
                        let y: f32 = this.feed_scroll_handle.base_handle().offset().y.into();
                        let scrolled = y < -8.0;
                        if scrolled != this.feed_scrolled_down {
                            this.feed_scrolled_down = scrolled;
                            cx.notify();
                        }
                    }))
                    .child(
                        gpui_kit::component::v_virtual_list(
                            cx.entity(),
                            "outliers-card-grid",
                            item_sizes,
                            move |view, range, _window, cx| {
                                view.ensure_filtered_cache();
                                let total = view.cached_filtered_indices.len();
                                let remaining_below = total.saturating_sub(range.end * cols);
                                if remaining_below <= 50 {
                                    view.maybe_fetch_more_on_scroll(remaining_below, cx);
                                }

                                let now = Utc::now();
                                let mut rendered_rows = Vec::with_capacity(range.len());
                                let mut visible_missing_thumbs = Vec::new();
                                for row_idx in range {
                                    let start = row_idx * cols;
                                    let end = (start + cols).min(total);
                                    let mut row_cards = Vec::with_capacity(cols);
                                    for &vid_idx in &view.cached_filtered_indices[start..end] {
                                        let Some(video) = view.videos.get(vid_idx) else {
                                            continue;
                                        };
                                        let is_saved = view.is_saved_video(&video.video_id);
                                        let is_fav_ch = view.is_favorite_channel(&video.channel_id);
                                        let is_tracked = view.is_channel_tracked(&video.channel_id);
                                        let menu_open = view.open_menu_video_id.as_deref()
                                            == Some(video.video_id.as_str());
                                        let thumb_path = view.thumb_paths.get(&video.video_id).cloned();
                                        if thumb_path.is_none()
                                            && !view.in_flight_thumbs.contains(&video.video_id)
                                            && !view.failed_thumbs.contains(&video.video_id)
                                        {
                                            visible_missing_thumbs.push(video.video_id.clone());
                                        }
                                        let avatar_path = view.avatar_paths.get(&video.channel_id).cloned();
                                        let channel_subs = view.channel_subscriber_count(&video.channel_id);
                                        let channel_avg = view.channel_avg_views(&video.channel_id, video.is_short);
                                        row_cards.push(render_video_card(
                                            video.clone(),
                                            actual_card_w,
                                            thumb_h,
                                            is_saved,
                                            is_fav_ch,
                                            is_tracked,
                                            menu_open,
                                            thumb_path,
                                            avatar_path,
                                            channel_subs,
                                            channel_avg,
                                            now,
                                            cx,
                                        ));
                                    }
                                    rendered_rows.push(
                                        h_flex()
                                            .w_full()
                                            .h(row_height)
                                            .gap_4()
                                            .items_start()
                                            .children(row_cards),
                                    );
                                }
                                if !visible_missing_thumbs.is_empty() {
                                    view.prefetch_thumbnails_priority(&visible_missing_thumbs, cx);
                                }
                                rendered_rows
                            },
                        )
                        .track_scroll(&scroll_handle),
                    )
                    .into_any_element()
            }
        })
        // Floating bottom-right quick-scroll buttons (Top disappears when at the top)
        .when(total_count > 0, |el| {
            el.child(
                h_flex()
                    .absolute()
                    .bottom_5()
                    .right_6()
                    .gap_2()
                    .items_center()
                    .occlude()
                    .when(!is_at_top, |row| {
                        row.child(
                            Button::new("feed-scroll-top-btn")
                                .outline()
                                .small()
                                .rounded_full()
                                .bg(palette::surface_elevated())
                                .border_color(palette::glass_rim_strong())
                                .icon(Icon::new(IconName::ArrowUp).xsmall())
                                .tooltip("Move to top")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.feed_scrolled_down = false;
                                    this.feed_scroll_handle
                                        .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("feed-scroll-bottom-btn")
                            .outline()
                            .small()
                            .rounded_full()
                            .bg(palette::surface_elevated())
                            .border_color(palette::glass_rim_strong())
                            .icon(Icon::new(gpui_kit::assets::IconName::ArrowDown).xsmall())
                            .tooltip("Move to bottom")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.feed_scrolled_down = true;
                                this.feed_scroll_handle.scroll_to_bottom();
                                cx.notify();
                            })),
                    ),
            )
        })
}

fn render_hero_header(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let q = app.filter.query.trim().to_string();
    let is_video_url = crate::security::extract_youtube_video_id(&q).is_some();
    let is_channel_url = crate::security::extract_youtube_channel_query(&q).is_some();

    v_flex()
        .w_full()
        .items_center()
        .pt_6()
        .pb_4()
        .px_6()
        .gap_4()
        // Bold centered headline matching reference screenshot
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .text_size(px(28.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(palette::text_primary())
                        .child("Research Your Next"),
                )
                .child(
                    div()
                        .text_size(px(28.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(palette::emerald())
                        .child("Outlier"),
                ),
        )
        // Centered search bar using adapted Uiverse.io input (reglobby/hard-warthog-73)
        .child(
            h_flex()
                .w_full()
                .max_w(px(640.0))
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(uiverse_search_input(&app.search_input, true, cx)),
                )
                .child(
                    Button::new("hero-channel-search")
                        .ghost()
                        .xsmall()
                        .disabled(app.is_syncing)
                        .label("Channel")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search_channel_from_homepage(window, cx);
                        })),
                )
                .child(
                    Button::new("hero-primary-action")
                        .small()
                        .primary()
                        .disabled(app.is_syncing)
                        .label(if app.is_syncing {
                            "Working…".to_string()
                        } else if is_video_url {
                            "+ Add Video".to_string()
                        } else if is_channel_url {
                            "+ Track Channel".to_string()
                        } else if !q.is_empty() {
                            "Search".to_string()
                        } else {
                            format!("Scrape ({}%)", app.settings.scrape_quota_percent)
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            let cur = this.filter.query.trim().to_string();
                            if crate::security::extract_youtube_video_id(&cur).is_some() {
                                this.add_video_by_url(&cur, window, cx);
                            } else if crate::security::extract_youtube_channel_query(&cur).is_some() {
                                this.add_channel_by_url(&cur, window, cx);
                            } else if !cur.is_empty() {
                                this.trigger_quota_scrape(window, cx);
                            } else {
                                this.show_scrape_dialog = !this.show_scrape_dialog;
                                cx.notify();
                            }
                        })),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .font_family("Cascadia Mono")
                .text_color(palette::text_muted())
                .child("Search tips: \"exact word\" · -exclude · word1 OR word2"),
        )
}

fn render_section_bar(
    app: &OutlierRadarApp,
    total_count: usize,
    high_signal_count: usize,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .px_6()
        .py_2()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette::text_primary())
                        .child(match &app.active_channel_filter {
                            Some((_, title)) => format!("{title}"),
                            None => "Outliers".to_string(),
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(format!("{total_count} videos · {high_signal_count} ≥3x")),
                )
                .when(app.active_channel_filter.is_some(), |el| {
                    el.child(
                        Button::new("clear-channel-filter")
                            .ghost()
                            .xsmall()
                            .label("Clear channel ×")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_channel_filter(cx);
                            })),
                    )
                }),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Button::new("sync-now")
                        .small()
                        .ghost()
                        .disabled(app.is_syncing)
                        .label(if app.is_syncing { "Syncing…" } else { "Sync" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.trigger_sync(cx);
                        })),
                )
                .child(
                    Button::new("toggle-filters-panel")
                        .small()
                        .outline()
                        .selected(app.show_filters_panel)
                        .label("Filters")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_filters_panel = !this.show_filters_panel;
                            cx.notify();
                        })),
                ),
        )
}

/// Floating centered frosted-glass dialog for Filters & Views.
///
/// Modeled on the dark glass panel aesthetic (`gpui-glass` style): translucent
/// multi-layer scrim, outer optical refraction aura, crisp specular top-edge
/// highlight, inner hairline borders, spring entrance, and click-outside dismiss.
pub fn render_filters_dialog(
    app: &OutlierRadarApp,
    window: &mut gpui_kit::Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let view_options: Vec<(String, String)> = {
        let mut opts = vec![("__all".to_string(), "All languages".to_string())];
        for code in &app.settings.selected_languages {
            opts.push((code.clone(), code.to_uppercase()));
        }
        opts
    };
    let active_lang_label = match &app.active_language_filter {
        Some(code) => code.to_uppercase(),
        None => "All languages".to_string(),
    };
    let entity = cx.entity();
    let entity_sel = entity.clone();
    let ent_outlier = entity.clone();
    let ent_views = entity.clone();
    let ent_subs = entity.clone();
    let ent_dur = entity.clone();

    let outlier_min_n = f64_to_log_norm(app.filter.min_outlier_score.max(0.1), 0.1, FILTER_MAX_OUTLIER);
    let outlier_max_n = f64_to_log_norm(app.filter.max_outlier_score.max(0.1), 0.1, FILTER_MAX_OUTLIER);
    let outlier_readout = format!(
        "{:.1}x – {:.0}x",
        app.filter.min_outlier_score, app.filter.max_outlier_score
    );

    let views_min_n = f64_to_log_norm(app.filter.min_views.max(1_000) as f64, 1_000.0, FILTER_MAX_VIEWS as f64);
    let views_max_n = f64_to_log_norm(app.filter.max_views.max(1_000) as f64, 1_000.0, FILTER_MAX_VIEWS as f64);
    let views_readout = format!(
        "{} – {}",
        if app.filter.min_views == 0 {
            "1K".to_string()
        } else {
            format_compact_count(app.filter.min_views)
        },
        format_compact_count(app.filter.max_views),
    );

    let subs_min_n = f64_to_log_norm(app.filter.min_subs.max(900) as f64, 900.0, FILTER_MAX_SUBS as f64);
    let subs_max_n = f64_to_log_norm(app.filter.max_subs.max(900) as f64, 900.0, FILTER_MAX_SUBS as f64);
    let subs_readout = format!(
        "{} – {}",
        if app.filter.min_subs == 0 {
            "900".to_string()
        } else {
            format_compact_count(app.filter.min_subs)
        },
        format_compact_count(app.filter.max_subs),
    );

    let dur_min_n = f64_to_log_norm(app.filter.min_duration_sec.max(30) as f64, 30.0, FILTER_MAX_DURATION_SEC as f64);
    let dur_max_n = f64_to_log_norm(app.filter.max_duration_sec.max(30) as f64, 30.0, FILTER_MAX_DURATION_SEC as f64);
    let dur_readout = format!(
        "{} – {}",
        if app.filter.min_duration_sec == 0 {
            "0:00".to_string()
        } else {
            format_duration(app.filter.min_duration_sec)
        },
        format_duration(app.filter.max_duration_sec),
    );

    let anim = spring(
        gpui_kit::ElementId::Name("filters-glass-dialog".into()),
        if app.show_filters_panel { 1.0 } else { 0.0 },
        cx.theme().motion_tokens().spring_control,
        window,
        cx,
    )
    .clamp(0.0, 1.0);

    // Full-screen translucent glass scrim (occludes all clicks/scrolls behind it; click outside to dismiss)
    div()
        .id("filters-glass-scrim")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .occlude()
        .bg(palette::glass_scrim())
        .opacity(anim)
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_scroll(|_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.show_filters_panel = false;
            this.lang_dropdown_open = false;
            cx.notify();
        }))
        // Outer optical refraction aura shell (layered subtle edge bloom)
        .child(
            div()
                .id("filters-glass-aura")
                .max_w(px(820.0))
                .w_full()
                .p(px(2.0))
                .rounded(px(28.0))
                .occlude()
                .shadow_lg()
                .bg(palette::glass_aura())
                .border_1()
                .border_color(palette::glass_rim_strong())
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                // Main frosted dark glass panel (Vloader-GPUI directional gradient + corner-aware rim)
                .child(
                    v_flex()
                        .relative()
                        .w_full()
                        .p_6()
                        .gap_5()
                        .overflow_hidden()
                        .rounded(px(26.0))
                        .bg(glass_shell_gradient())
                        .border_1()
                        .border_color(palette::glass_rim())
                        // Corner-aware 1px specular top rim highlight
                        .child(specular_rim_canvas(26.0, 0.25))
                        // Header row
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_start()
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_size(px(17.0))
                                                .font_weight(gpui_kit::FontWeight::BOLD)
                                                .text_color(palette::text_primary())
                                                .child("Filters & Views"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(palette::text_secondary())
                                                .child("Make changes to your search filters here. Changes apply live."),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            Button::new("reset-all-filters")
                                                .ghost()
                                                .xsmall()
                                                .label("Reset Filters")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.filter = crate::models::FeedFilter::default();
                                                    this.active_language_filter = None;
                                                    this.active_channel_filter = None;
                                                    this.favorites_only = false;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("close-filters-dialog")
                                                .ghost()
                                                .xsmall()
                                                .label("×")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.show_filters_panel = false;
                                                    this.lang_dropdown_open = false;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        // Body: Left Search Filters glass card + Right View Preferences glass card
                        .child(
                            h_flex()
                                .w_full()
                                .gap_4()
                                .flex_wrap()
                                .items_start()
                                // Left card: Search Filters (2-way dual-handle sliders matching 1of10)
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w(px(420.0))
                                        .p_4()
                                        .gap_4()
                                        .rounded(px(18.0))
                                        .border_1()
                                        .border_color(palette::glass_rim())
                                        .bg(glass_well_gradient())
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_size(px(12.5))
                                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                        .text_color(palette::text_primary())
                                                        .child("Search Filters"),
                                                )
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .child(
                                                            Button::new("sort-filter")
                                                                .xsmall()
                                                                .outline()
                                                                .label(format!("Sort: {}", app.filter.sort.label()))
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    let idx = SortField::ALL
                                                                        .iter()
                                                                        .position(|s| *s == this.filter.sort)
                                                                        .unwrap_or(0);
                                                                    this.filter.sort =
                                                                        SortField::ALL[(idx + 1) % SortField::ALL.len()];
                                                                    cx.notify();
                                                                })),
                                                        )
                                                        .child(
                                                            Button::new("sort-dir-toggle")
                                                                .xsmall()
                                                                .ghost()
                                                                .label(if app.filter.sort_asc { "↑ Asc" } else { "↓ Desc" })
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.filter.sort_asc = !this.filter.sort_asc;
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                ),
                                        )
                                        // 2x2 grid of dual-handle range sliders
                                        .child(
                                            h_flex()
                                                .gap_3()
                                                .flex_wrap()
                                                .child(dual_range_slider(
                                                    "outlier",
                                                    "Outlier Score",
                                                    "1x",
                                                    "500x",
                                                    outlier_readout,
                                                    outlier_min_n,
                                                    outlier_max_n,
                                                    move |lo, hi, _, cx| {
                                                        let _ = ent_outlier.update(cx, |this, cx| {
                                                            this.filter.min_outlier_score = if lo <= 0.01 {
                                                                0.0
                                                            } else {
                                                                (log_norm_to_f64(lo, 0.1, FILTER_MAX_OUTLIER) * 10.0).round() / 10.0
                                                            };
                                                            this.filter.max_outlier_score = if hi >= 0.99 {
                                                                FILTER_MAX_OUTLIER
                                                            } else {
                                                                (log_norm_to_f64(hi, 0.1, FILTER_MAX_OUTLIER) * 10.0).round() / 10.0
                                                            };
                                                            cx.notify();
                                                        });
                                                    },
                                                ))
                                                .child(dual_range_slider(
                                                    "views",
                                                    "Views",
                                                    "1K",
                                                    "1B",
                                                    views_readout,
                                                    views_min_n,
                                                    views_max_n,
                                                    move |lo, hi, _, cx| {
                                                        let _ = ent_views.update(cx, |this, cx| {
                                                            this.filter.min_views = if lo <= 0.01 {
                                                                0
                                                            } else {
                                                                log_norm_to_f64(lo, 1_000.0, FILTER_MAX_VIEWS as f64).round() as u64
                                                            };
                                                            this.filter.max_views = if hi >= 0.99 {
                                                                FILTER_MAX_VIEWS
                                                            } else {
                                                                log_norm_to_f64(hi, 1_000.0, FILTER_MAX_VIEWS as f64).round() as u64
                                                            };
                                                            cx.notify();
                                                        });
                                                    },
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_3()
                                                .flex_wrap()
                                                .child(dual_range_slider(
                                                    "subs",
                                                    "Subscribers",
                                                    "900",
                                                    "250M",
                                                    subs_readout,
                                                    subs_min_n,
                                                    subs_max_n,
                                                    move |lo, hi, _, cx| {
                                                        let _ = ent_subs.update(cx, |this, cx| {
                                                            this.filter.min_subs = if lo <= 0.01 {
                                                                0
                                                            } else {
                                                                log_norm_to_f64(lo, 900.0, FILTER_MAX_SUBS as f64).round() as u64
                                                            };
                                                            this.filter.max_subs = if hi >= 0.99 {
                                                                FILTER_MAX_SUBS
                                                            } else {
                                                                log_norm_to_f64(hi, 900.0, FILTER_MAX_SUBS as f64).round() as u64
                                                            };
                                                            cx.notify();
                                                        });
                                                    },
                                                ))
                                                .child(dual_range_slider(
                                                    "duration",
                                                    "Video Duration",
                                                    "0:00",
                                                    "7:00:00",
                                                    dur_readout,
                                                    dur_min_n,
                                                    dur_max_n,
                                                    move |lo, hi, _, cx| {
                                                        let _ = ent_dur.update(cx, |this, cx| {
                                                            this.filter.min_duration_sec = if lo <= 0.01 {
                                                                0
                                                            } else {
                                                                log_norm_to_f64(lo, 30.0, FILTER_MAX_DURATION_SEC as f64).round() as u32
                                                            };
                                                            this.filter.max_duration_sec = if hi >= 0.99 {
                                                                FILTER_MAX_DURATION_SEC
                                                            } else {
                                                                log_norm_to_f64(hi, 30.0, FILTER_MAX_DURATION_SEC as f64).round() as u32
                                                            };
                                                            cx.notify();
                                                        });
                                                    },
                                                )),
                                        )
                        // Publication date pills (exact match to screenshot 3)
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(palette::text_muted())
                                        .child("Publication date"),
                                )
                                .child(
                                    h_flex().gap_2().flex_wrap().children(
                                        AgeFilter::ALL.into_iter().map(|age| {
                                            let active = app.filter.age == age;
                                            Button::new(gpui_kit::ElementId::Name(
                                                format!("pub-{}", age.label()).into(),
                                            ))
                                            .xsmall()
                                            .outline()
                                            .selected(active)
                                            .label(age.label())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.filter.age = age;
                                                cx.notify();
                                            }))
                                        }),
                                    ),
                                ),
                        ),
                )
                // Right card: View Preferences + Uiverse Language Dropdown
                .child(
                    v_flex()
                        .w(px(280.0))
                        .p_4()
                        .gap_3()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(palette::hairline())
                        .bg(palette::bg())
                        // Details / Thumbnails view toggle
                        .child(
                            h_flex()
                                .gap_1()
                                .child(
                                    Button::new("view-details")
                                        .xsmall()
                                        .outline()
                                        .selected(!app.filter.thumbnails_only)
                                        .label("Details")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.filter.thumbnails_only = false;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("view-thumbs")
                                        .xsmall()
                                        .outline()
                                        .selected(app.filter.thumbnails_only)
                                        .label("Thumbnails")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.filter.thumbnails_only = true;
                                            cx.notify();
                                        })),
                                ),
                        )
                        // Column count stepper
                        .child(filter_stepper(
                            "Columns",
                            "cols-dec",
                            "cols-inc",
                            app.filter
                                .column_override
                                .map(|c| c.to_string())
                                .unwrap_or_else(|| "Auto".to_string()),
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.filter.column_override = match this.filter.column_override {
                                    None => Some(4),
                                    Some(c) if c > 2 => Some(c - 1),
                                    _ => None,
                                };
                                cx.notify();
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.filter.column_override = match this.filter.column_override {
                                    None => Some(3),
                                    Some(c) if c < 6 => Some(c + 1),
                                    Some(c) => Some(c),
                                };
                                cx.notify();
                            }),
                        ))
                        // Video type (All / Long / Short)
                        .child(
                            h_flex().gap_1().children(
                                [FormatFilter::All, FormatFilter::LongForm, FormatFilter::Shorts]
                                    .into_iter()
                                    .map(|fmt| {
                                        let active = app.filter.format == fmt;
                                        Button::new(gpui_kit::ElementId::Name(
                                            format!("vt-{}", fmt.label()).into(),
                                        ))
                                        .xsmall()
                                        .outline()
                                        .selected(active)
                                        .label(fmt.label())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.filter.format = fmt;
                                            cx.notify();
                                        }))
                                    }),
                            ),
                        )
                        // Uiverse.io animated Language radio dropdown
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(palette::text_muted())
                                        .child("Language"),
                                )
                                .child(uiverse_select_dropdown(
                                    "filter-lang",
                                    active_lang_label,
                                    app.lang_dropdown_open,
                                    view_options,
                                    move |hovered, _, cx| {
                                        let _ = entity.update(cx, |this, cx| {
                                            this.lang_dropdown_open = *hovered;
                                            cx.notify();
                                        });
                                    },
                                    move |val, _, _, cx| {
                                        let _ = entity_sel.update(cx, |this, cx| {
                                            this.active_language_filter =
                                                if val == "__all" { None } else { Some(val) };
                                            this.lang_dropdown_open = false;
                                            cx.notify();
                                        });
                                    },
                                    window,
                                    cx,
                                )),
                        ),
                ),
        )
                        // Footer: Apply changes button
                        .child(
                            h_flex()
                                .w_full()
                                .justify_end()
                                .pt_1()
                                .child(
                                    Button::new("apply-filters-dialog")
                                        .small()
                                        .primary()
                                        .label("✓ Apply changes")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_filters_panel = false;
                                            this.lang_dropdown_open = false;
                                            cx.notify();
                                        })),
                                ),
                        ),
                ),
        )
}

fn filter_stepper(
    label: &'static str,
    dec_id: &'static str,
    inc_id: &'static str,
    value: String,
    emerald: bool,
    on_dec: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
    on_inc: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    h_flex()
        .gap_1()
        .items_center()
        .px_2()
        .h(px(28.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(palette::hairline())
        .bg(palette::surface_input())
        .child(
            div()
                .text_size(px(11.0))
                .text_color(palette::text_muted())
                .child(label),
        )
        .child(
            div()
                .id(dec_id)
                .px_1()
                .text_size(px(13.0))
                .text_color(palette::text_secondary())
                .hover(|s| s.text_color(palette::text_primary()))
                .on_click(on_dec)
                .child("−"),
        )
        .child(
            div()
                .text_size(px(11.0))
                .font_family("Cascadia Mono")
                .text_color(if emerald {
                    palette::emerald()
                } else {
                    palette::text_primary()
                })
                .child(value),
        )
        .child(
            div()
                .id(inc_id)
                .px_1()
                .text_size(px(13.0))
                .text_color(palette::text_secondary())
                .hover(|s| s.text_color(palette::text_primary()))
                .on_click(on_inc)
                .child("+"),
        )
}

fn render_scrape_quota_bar(
    app: &OutlierRadarApp,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let remaining = 10_000u32.saturating_sub(app.settings.api_quota_used_today);
    let budget = app.scrape_budget_units();
    let langs_label = app.settings.selected_languages.join(", ");

    h_flex()
        .w_full()
        .px_6()
        .py_3()
        .gap_3()
        .flex_wrap()
        .items_center()
        .justify_between()
        .bg(palette::surface_elevated())
        .border_t_1()
        .border_b_1()
        .border_color(palette::emerald_border())
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(palette::text_primary())
                        .child("Select scrape quota:"),
                )
                .children([10u8, 25, 50, 75, 100].into_iter().map(|pct| {
                    let active = app.settings.scrape_quota_percent == pct;
                    Button::new(gpui_kit::ElementId::Name(format!("quota-preset-{pct}").into()))
                        .xsmall()
                        .outline()
                        .selected(active)
                        .label(format!("{pct}%"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_scrape_percent(pct, cx);
                        }))
                }))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::emerald())
                        .child(format!(
                            "≈ {} / {} remaining · langs: {}",
                            format_compact_count(budget as u64),
                            format_compact_count(remaining as u64),
                            langs_label
                        )),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("cancel-scrape-dialog")
                        .small()
                        .ghost()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_scrape_dialog = false;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("confirm-scrape-start")
                        .small()
                        .primary()
                        .label("Start Scrape")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.trigger_quota_scrape(window, cx);
                        })),
                ),
        )
}

fn render_progress_line(app: &OutlierRadarApp) -> impl IntoElement {
    let pct = if app.is_syncing {
        app.sync_progress.clamp(0.05, 1.0)
    } else {
        0.0
    };
    div()
        .w_full()
        .h(px(2.0))
        .bg(palette::bg())
        .child(
            div()
                .h_full()
                .w(gpui_kit::relative(pct))
                .bg(palette::emerald()),
        )
}

fn render_skeleton_card(card_w: f32) -> impl IntoElement {
    let thumb_h = (card_w * 9.0 / 16.0).round();
    v_flex()
        .w(px(card_w))
        .flex_shrink_0()
        .gap_2()
        .child(
            div()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(10.0))
                .bg(palette::surface_elevated()),
        )
        .child(div().w_full().h(px(13.0)).rounded(px(3.0)).bg(palette::surface_elevated()))
        .child(div().w(px(140.0)).h(px(11.0)).rounded(px(3.0)).bg(palette::surface_input()))
}

#[allow(clippy::too_many_arguments)]
pub fn render_video_card(
    video: Video,
    card_w: f32,
    thumb_h: f32,
    is_saved: bool,
    is_fav_ch: bool,
    is_tracked: bool,
    menu_open: bool,
    thumb_path: Option<std::path::PathBuf>,
    avatar_path: Option<std::path::PathBuf>,
    channel_subscribers: Option<u64>,
    channel_avg_views: Option<u64>,
    now: chrono::DateTime<Utc>,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement + use<> {
    let is_high_signal = video.outlier_score >= 3.0;
    let is_extreme_outlier = video.outlier_score >= 10.0;
    let vid_open = video.url.clone();
    let vid_open_menu = video.url.clone();
    let vid_copy = video.url.clone();
    let vid_save = video.video_id.clone();
    let vid_save_menu = video.video_id.clone();
    let vid_note_menu = video.video_id.clone();
    let vid_short_menu = video.video_id.clone();
    let is_short = video.is_short;
    let vid_menu_toggle = video.video_id.clone();
    let vid_del = video.video_id.clone();
    let ch_click_id = video.channel_id.clone();
    let ch_click_title = video.channel_title.clone();
    let ch_menu_id = video.channel_id.clone();
    let ch_menu_title = video.channel_title.clone();
    let ch_track_id = video.channel_id.clone();
    let ch_track_title = video.channel_title.clone();
    let ch_fav_id = video.channel_id.clone();
    let ch_yt_url = format!("https://www.youtube.com/channel/{}", video.channel_id);
    let ch_initial = video
        .channel_title
        .chars()
        .next()
        .unwrap_or('?')
        .to_ascii_uppercase()
        .to_string();

    v_flex()
        .relative()
        .id(gpui_kit::ElementId::Name(format!("card-{}", video.video_id).into()))
        .w(px(card_w))
        .flex_shrink_0()
        .gap_2()
        // Click card/thumbnail to open video directly on YouTube!
        .child(
            div()
                .relative()
                .id(gpui_kit::ElementId::Name(format!("thumb-{}", video.video_id).into()))
                .w_full()
                .h(px(thumb_h))
                .rounded(px(16.0))
                .overflow_hidden()
                .bg(palette::surface_elevated())
                .border_1()
                .border_color(palette::hairline())
                .hover(|s| s.border_color(palette::emerald_border()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_url_safely(&vid_open, window, cx);
                }))
                .child(match thumb_path {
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
                        .gap_1()
                        .child(Spinner::new().small().color(palette::emerald()))
                        .into_any_element(),
                })
                // Top-right action circles: Save + Three-dot menu
                .child(
                    h_flex()
                        .absolute()
                        .top(px(8.0))
                        .right(px(8.0))
                        .gap_1()
                        .child(
                            div()
                                .id(gpui_kit::ElementId::Name(format!("c-save-{}", video.video_id).into()))
                                .size(px(26.0))
                                .rounded_full()
                                .bg(palette::glass_overlay())
                                .border_1()
                                .border_color(palette::hairline())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .text_color(if is_saved { palette::emerald() } else { palette::text_primary() })
                                .hover(|s| s.bg(palette::surface_hover()))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.toggle_saved_video(vid_save.clone(), window, cx);
                                }))
                                .child(if is_saved { "★" } else { "☆" }),
                        )
                        .child(
                            div()
                                .id(gpui_kit::ElementId::Name(format!("c-menu-{}", video.video_id).into()))
                                .size(px(26.0))
                                .rounded_full()
                                .bg(palette::glass_overlay())
                                .border_1()
                                .border_color(palette::hairline())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(palette::text_primary())
                                .hover(|s| s.bg(palette::surface_hover()))
                                .on_hover(cx.listener({
                                    let hover_id = video.video_id.clone();
                                    move |this, hovered, _, cx| {
                                        this.on_card_menu_hover(hover_id.clone(), *hovered, cx);
                                    }
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if this.open_menu_video_id.as_deref() == Some(vid_menu_toggle.as_str()) {
                                        this.open_menu_video_id = None;
                                    } else {
                                        this.open_menu_video_id = Some(vid_menu_toggle.clone());
                                    }
                                    cx.notify();
                                }))
                                .child("⋯"),
                        ),
                )
                // Duration overlay bottom-right
                .child(
                    div()
                        .absolute()
                        .bottom(px(8.0))
                        .right(px(8.0))
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(palette::glass_overlay())
                        .text_size(px(10.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_primary())
                        .child(if video.is_short {
                            "SHORT".to_string()
                        } else {
                            format_duration(video.duration_sec)
                        }),
                ),
        )
        // Line 1: inline outlier badge + bold title
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(if is_extreme_outlier {
                            palette::glass_red()
                        } else if is_high_signal {
                            palette::glass_emerald()
                        } else {
                            palette::surface_input()
                        })
                        .border_1()
                        .border_color(if is_extreme_outlier {
                            palette::red_border()
                        } else if is_high_signal {
                            palette::emerald_border()
                        } else {
                            palette::hairline()
                        })
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(if is_extreme_outlier {
                            palette::red()
                        } else if is_high_signal {
                            palette::emerald()
                        } else {
                            palette::text_primary()
                        })
                        .child(format!("{:.1}x", video.outlier_score)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(palette::text_primary())
                        .truncate()
                        .child(video.title.clone()),
                ),
        )
        // Line 2: clickable channel icon & name (filters feed to that channel!)
        .child(
            h_flex()
                .id(gpui_kit::ElementId::Name(format!("card-ch-{}", video.video_id).into()))
                .gap_2()
                .items_center()
                .min_w_0()
                .hover(|s| s.text_color(palette::text_primary()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view_channel_videos(ch_click_id.clone(), ch_click_title.clone(), cx);
                }))
                .child(match avatar_path {
                    Some(path) => gpui_kit::img(path)
                        .size(px(18.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .object_fit(gpui_kit::ObjectFit::Cover)
                        .into_any_element(),
                    None => div()
                        .size(px(18.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(palette::surface_input())
                        .border_1()
                        .border_color(palette::hairline())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.0))
                        .text_color(palette::text_secondary())
                        .child(ch_initial)
                        .into_any_element(),
                })
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .items_center()
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(12.0))
                                .text_color(palette::text_secondary())
                                .truncate()
                                .child(video.channel_title.clone()),
                        )
                        .when_some(channel_subscribers, |el, subs| {
                            el.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.0))
                                    .font_family("Cascadia Mono")
                                    .text_color(palette::text_muted())
                                    .child(format!("· {} subs", format_compact_count(subs))),
                            )
                        }),
                ),
        )
        // Line 3: Views · VPH + age
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(match channel_avg_views {
                            Some(avg) => format!(
                                "{} views · {} avg · {}",
                                format_compact_count(video.views),
                                format_compact_count(avg),
                                format_vph(video.vph)
                            ),
                            None => format!(
                                "{} views · {}",
                                format_compact_count(video.views),
                                format_vph(video.vph)
                            ),
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(format_age(video.published_at, now)),
                ),
        )
        // Floating 3-dot dropdown menu (deferred top layer, solid opaque iOS squircle)
        .when(menu_open, |el| {
            let hover_menu_id = video.video_id.clone();
            el.child(
                deferred(
                v_flex()
                    .id(gpui_kit::ElementId::Name(format!("menu-pop-{}", video.video_id).into()))
                    .absolute()
                    .top(px(38.0))
                    .right(px(8.0))
                    .w(px(216.0))
                    .p(px(6.0))
                    .gap(px(2.0))
                    .occlude()
                    .shadow_lg()
                    .rounded(px(14.0))
                    .bg(gpui_kit::rgb(0x181822))
                    .border_1()
                    .border_color(gpui_kit::rgb(0x3B3B4D))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_hover(cx.listener(move |this, hovered, _, cx| {
                        this.on_card_menu_hover(hover_menu_id.clone(), *hovered, cx);
                    }))
                    .child(menu_item(
                        format!("m-save-{}", video.video_id),
                        if is_saved { "★ Unsave Video" } else { "☆ Save Video" },
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.toggle_saved_video(vid_save_menu.clone(), window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-short-{}", video.video_id),
                        if is_short {
                            "Unmark Short (Long-form)"
                        } else {
                            "Mark as Short"
                        },
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.toggle_video_is_short(vid_short_menu.clone(), window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-note-{}", video.video_id),
                        "Add / Edit Note",
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.open_note_editor(vid_note_menu.clone(), window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-chvids-{}", video.video_id),
                        "Filter to Channel Videos",
                        cx.listener(move |this, _, _, cx| {
                            this.open_menu_video_id = None;
                            this.view_channel_videos(ch_menu_id.clone(), ch_menu_title.clone(), cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-track-{}", video.video_id),
                        if is_tracked { "✓ Tracked Channel" } else { "+ Track Channel" },
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            if !is_tracked {
                                this.track_channel_quick(
                                    ch_track_id.clone(),
                                    ch_track_title.clone(),
                                    window,
                                    cx,
                                );
                            }
                        }),
                    ))
                    .child(menu_item(
                        format!("m-fav-{}", video.video_id),
                        if is_fav_ch { "★ Unfavorite Channel" } else { "☆ Favorite Channel" },
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.toggle_favorite_channel(ch_fav_id.clone(), window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-playapp-{}", video.video_id),
                        "Play in App (Beta)",
                        {
                            let vid_play_in_app = vid_open_menu.clone();
                            cx.listener(move |this, _, window, cx| {
                                this.open_menu_video_id = None;
                                this.play_video_in_app(&vid_play_in_app, window, cx);
                            })
                        },
                    ))
                    .child(menu_item(
                        format!("m-openyt-{}", video.video_id),
                        "Open on YouTube",
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.open_url_safely(&vid_open_menu, window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-opench-{}", video.video_id),
                        "Open Channel on YouTube",
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.open_url_safely(&ch_yt_url, window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-copy-{}", video.video_id),
                        "Copy Official URL",
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.copy_url_with_feedback(&vid_copy, window, cx);
                        }),
                    ))
                    .child(menu_item(
                        format!("m-del-{}", video.video_id),
                        "Delete Video",
                        cx.listener(move |this, _, window, cx| {
                            this.open_menu_video_id = None;
                            this.selected_video_id = Some(vid_del.clone());
                            this.delete_selected_video(window, cx);
                        }),
                    )),
                )
                .with_priority(15),
            )
        })
}

fn menu_item(
    id: String,
    label: &'static str,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    div()
        .id(gpui_kit::ElementId::Name(id.into()))
        .w_full()
        .px_2()
        .py(px(6.0))
        .rounded(px(5.0))
        .text_size(px(12.0))
        .text_color(palette::text_primary())
        .hover(|s| s.bg(palette::surface_hover()))
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_click(move |ev, w, cx| {
            cx.stop_propagation();
            on_click(ev, w, cx);
        })
        .child(label)
}
