use chrono::Utc;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
    component::{
        Icon, IconName, Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::{FormatFilter, NavSection, format_compact_count};
use crate::theme::palette;
use crate::ui::feed::render_video_card;

pub fn render_home_view(
    app: &OutlierRadarApp,
    window: &mut gpui_kit::Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let total_count = app.cached_home_indices.len();
    let scroll_y: f32 = app.home_scroll_handle.base_handle().offset().y.into();
    let is_at_top = scroll_y >= -8.0 && !app.home_scrolled_down;
    let rotation_hours = app.settings.home_rotation_hours;

    let viewport_w: f32 = window.viewport_size().width.into();
    let avail_w = (viewport_w - 56.0 - 48.0).max(280.0);
    let card_w: f32 = 256.0;
    let gap: f32 = 16.0;
    let auto_cols = ((avail_w + gap) / (card_w + gap)).floor().clamp(1.0, 6.0) as usize;
    let cols = app.filter.column_override.unwrap_or(auto_cols).clamp(1, 6);
    let actual_card_w =
        ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(180.0);

    v_flex()
        .relative()
        .size_full()
        .min_w_0()
        .bg(palette::bg())
        // Clean centered hero headline (no search bar)
        .child(
            v_flex()
                .w_full()
                .items_center()
                .pt_6()
                .pb_4()
                .px_6()
                .gap_4()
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
                // Control bar replacing search bar: All Outliers button + format pills + refresh
                .child(
                    h_flex()
                        .w_full()
                        .max_w(px(760.0))
                        .gap_2()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .child(
                            Button::new("home-goto-all-outliers")
                                .small()
                                .primary()
                                .rounded_full()
                                .icon(Icon::new(IconName::LayoutDashboard).xsmall())
                                .label("All Outliers")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_section = NavSection::OutliersFeed;
                                    this.ensure_filtered_cache();
                                    cx.notify();
                                })),
                        )
                        .child(div().w(px(8.0)))
                        .children(
                            [FormatFilter::All, FormatFilter::LongForm, FormatFilter::Shorts]
                                .into_iter()
                                .map(|fmt| {
                                    let active = app.home_format_filter == fmt;
                                    Button::new(gpui_kit::ElementId::Name(
                                        format!("home-fmt-{:?}", fmt).into(),
                                    ))
                                    .small()
                                    .outline()
                                    .rounded_full()
                                    .selected(active)
                                    .label(fmt.label())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_home_format_filter(fmt, cx);
                                    }))
                                }),
                        )
                        .child(div().w(px(8.0)))
                        .child(
                            Button::new("home-refresh-random")
                                .small()
                                .outline()
                                .rounded_full()
                                .icon(Icon::new(gpui_kit::assets::IconName::RefreshCw).xsmall())
                                .label("Refresh")
                                .tooltip("Shuffle feed with a new random order")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_home_random_order(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family("Cascadia Mono")
                        .text_color(palette::text_muted())
                        .child(format!(
                            "{} randomized outliers · auto-rotates every {rotation_hours}h",
                            format_compact_count(total_count as u64)
                        )),
                ),
        )
        // Virtualized randomized outlier grid
        .child(if total_count == 0 {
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
                        .child("No videos available for this format filter"),
                )
                .child(
                    Button::new("home-empty-goto-all")
                        .small()
                        .outline()
                        .rounded_full()
                        .label("Open All Outliers")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_section = NavSection::OutliersFeed;
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else {
            let row_count = total_count.div_ceil(cols);
            let thumb_h = (actual_card_w * 9.0 / 16.0).round();
            let row_height = px(thumb_h + 108.0);
            let item_sizes = std::rc::Rc::new(vec![gpui_kit::size(px(avail_w), row_height); row_count]);
            let scroll_handle = app.home_scroll_handle.clone();

            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .px_6()
                .py_2()
                .on_scroll(cx.listener(|this, _, _, cx| {
                    let y: f32 = this.home_scroll_handle.base_handle().offset().y.into();
                    let scrolled = y < -8.0;
                    if scrolled != this.home_scrolled_down {
                        this.home_scrolled_down = scrolled;
                        cx.notify();
                    }
                }))
                .child(
                    gpui_kit::component::v_virtual_list(
                        cx.entity(),
                        "home-random-card-grid",
                        item_sizes,
                        move |view, range, _window, cx| {
                            view.ensure_home_cache();
                            let total = view.cached_home_indices.len();
                            let now = Utc::now();
                            let mut rendered_rows = Vec::with_capacity(range.len());
                            let mut visible_missing_thumbs = Vec::new();
                            for row_idx in range {
                                let start = row_idx * cols;
                                let end = (start + cols).min(total);
                                let mut row_cards = Vec::with_capacity(cols);
                                for &vid_idx in &view.cached_home_indices[start..end] {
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
                                    let avatar_path =
                                        view.avatar_paths.get(&video.channel_id).cloned();
                                    let channel_subs =
                                        view.channel_subscriber_count(&video.channel_id);
                                    let channel_avg =
                                        view.channel_avg_views(&video.channel_id, video.is_short);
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
                            Button::new("home-scroll-top-btn")
                                .outline()
                                .small()
                                .rounded_full()
                                .bg(palette::surface_elevated())
                                .border_color(palette::glass_rim_strong())
                                .icon(Icon::new(IconName::ArrowUp).xsmall())
                                .tooltip("Move to top")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.home_scrolled_down = false;
                                    this.home_scroll_handle
                                        .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("home-scroll-bottom-btn")
                            .outline()
                            .small()
                            .rounded_full()
                            .bg(palette::surface_elevated())
                            .border_color(palette::glass_rim_strong())
                            .icon(Icon::new(gpui_kit::assets::IconName::ArrowDown).xsmall())
                            .tooltip("Move to bottom")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.home_scrolled_down = true;
                                this.home_scroll_handle.scroll_to_bottom();
                                cx.notify();
                            })),
                    ),
            )
        })
}
