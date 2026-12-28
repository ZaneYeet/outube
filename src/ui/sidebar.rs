use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    base::spring,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
};

use crate::app::OutlierRadarApp;
use crate::models::{NavSection, format_compact_count, format_db_size};
use crate::theme::palette;
use crate::ui::glass_fx::{glass_shell_gradient, specular_rim_canvas};

fn section_icon(section: NavSection) -> IconName {
    match section {
        NavSection::Home => IconName::LayoutDashboard,
        NavSection::OutliersFeed => IconName::Search,
        NavSection::Saved => IconName::Star,
        NavSection::Favorites => IconName::Heart,
        NavSection::ThumbnailGame => IconName::Eye,
        NavSection::OutlierGame => IconName::Star,
        NavSection::TrendingFormats => IconName::ArrowUp,
        NavSection::WordAnalyzer => IconName::Search,
        NavSection::Changes => IconName::Eye,
        NavSection::MyChannel => IconName::User,
        NavSection::Trends => IconName::Globe,
        NavSection::ExportImport => IconName::ExternalLink,
        NavSection::Cleanup => IconName::Delete,
        NavSection::Settings => IconName::Settings,
    }
}

const SIDEBAR_GROUPS: &[(&str, &[NavSection])] = &[
    (
        "Outliers",
        &[
            NavSection::Home,
            NavSection::OutliersFeed,
            NavSection::Saved,
            NavSection::Trends,
        ],
    ),
    (
        "Games",
        &[NavSection::ThumbnailGame, NavSection::OutlierGame],
    ),
    (
        "Analyze",
        &[
            NavSection::TrendingFormats,
            NavSection::WordAnalyzer,
            NavSection::Changes,
            NavSection::ExportImport,
        ],
    ),
    (
        "Tracked",
        &[NavSection::Favorites, NavSection::MyChannel],
    ),
    (
        "System",
        &[NavSection::Cleanup, NavSection::Settings],
    ),
];

pub fn render_sidebar(
    app: &OutlierRadarApp,
    window: &mut Window,
    cx: &mut Context<OutlierRadarApp>,
) -> impl IntoElement {
    let target = if app.sidebar_expanded { 1.0 } else { 0.0 };
    let progress = spring(
        "sidebar-expand-spring",
        target,
        cx.theme().motion_tokens().spring_control,
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    let current_width = 56.0 + (228.0 - 56.0) * progress;
    let show_labels = progress > 0.45;
    let channel_count = app.channels.len();
    let video_count = app.videos.len();
    let db_size_label = format_db_size(app.db_size_bytes);
    let quota_used = app.settings.api_quota_used_today;
    let sidebar_bg = gpui_kit::Hsla {
        a: 0.97,
        ..palette::surface_elevated()
    };

    let sidebar_shell = v_flex()
        .id("collapsible-sidebar")
        .relative()
        .w(px(current_width))
        .flex_shrink_0()
        .h_full()
        .overflow_hidden()
        .occlude()
        .border_r_1()
        .border_color(if show_labels {
            palette::glass_rim_strong()
        } else {
            palette::hairline()
        })
        .px_2()
        .py_4()
        .justify_between()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .on_scroll(|_, _, cx| {
            cx.stop_propagation();
        })
        .on_hover(cx.listener(|this, hovered, _, cx| {
            this.on_sidebar_hover(*hovered, cx);
        }));
    let sidebar_shell = if show_labels {
        sidebar_shell
            .bg(glass_shell_gradient())
            .child(specular_rim_canvas(0.0, 0.25))
    } else {
        sidebar_shell.bg(sidebar_bg)
    };

    sidebar_shell
        .child(
            v_flex()
                .gap_4()
                // Brand wordmark (collapses to crisp emerald dot)
                .child(
                    h_flex()
                        .gap_2()
                        .px_2()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .size(px(8.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(palette::emerald()),
                        )
                        .when(show_labels, |el| {
                            el.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(palette::text_primary())
                                    .truncate()
                                    .child("OuTube"),
                            )
                        }),
                )
                // Categorized dropdown navigation groups
                .child(
                    v_flex().gap_2().children(SIDEBAR_GROUPS.iter().map(|&(group_name, items)| {
                        let collapsed = app
                            .collapsed_sidebar_groups
                            .iter()
                            .any(|g| g == group_name);
                        let group_key = group_name.to_string();

                        v_flex()
                            .gap(px(2.0))
                            .when(show_labels, |el| {
                                el.child(
                                    h_flex()
                                        .id(gpui_kit::ElementId::Name(
                                            format!("sb-grp-{group_name}").into(),
                                        ))
                                        .w_full()
                                        .px_2()
                                        .py(px(4.0))
                                        .gap_1()
                                        .items_center()
                                        .justify_between()
                                        .cursor_pointer()
                                        .rounded(px(6.0))
                                        .hover(|s| s.bg(palette::surface_hover()))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.toggle_sidebar_group(&group_key, cx);
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(palette::text_muted())
                                                .child(group_name),
                                        )
                                        .child(
                                            Icon::new(if collapsed {
                                                IconName::ChevronRight
                                            } else {
                                                IconName::ChevronDown
                                            })
                                            .xsmall()
                                            .text_color(palette::text_muted()),
                                        ),
                                )
                            })
                            .when(!show_labels || !collapsed, |el| {
                                el.children(items.iter().copied().map(|section| {
                                    let active = app.active_section == section;
                                    h_flex()
                                        .id(gpui_kit::ElementId::Name(
                                            format!("nav-{}", section.label()).into(),
                                        ))
                                        .w_full()
                                        .h(px(32.0))
                                        .px_2()
                                        .gap(px(10.0))
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .rounded(px(10.0))
                                        .when(active, |el| el.bg(palette::surface_hover()))
                                        .hover(|s| s.bg(palette::surface_hover()))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.active_section = section;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .w(px(2.0))
                                                .h(px(14.0))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .when(active, |el| el.bg(palette::emerald())),
                                        )
                                        .child(
                                            Icon::new(section_icon(section))
                                                .xsmall()
                                                .flex_shrink_0()
                                                .text_color(if active {
                                                    palette::emerald()
                                                } else {
                                                    palette::text_secondary()
                                                }),
                                        )
                                        .when(show_labels, |el| {
                                            el.child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_size(px(12.5))
                                                    .text_color(if active {
                                                        palette::text_primary()
                                                    } else {
                                                        palette::text_secondary()
                                                    })
                                                    .truncate()
                                                    .child(section.label()),
                                            )
                                        })
                                }))
                            })
                    })),
                ),
        )
        // Compact footer metrics (shown only when expanded)
        .when(show_labels, |el| {
            el.child(
                v_flex()
                    .pt_3()
                    .px_2()
                    .gap_1()
                    .border_t_1()
                    .border_color(palette::hairline())
                    .text_size(px(10.5))
                    .font_family("Cascadia Mono")
                    .text_color(palette::text_muted())
                    .child(format!(
                        "{} ch · {} vids",
                        format_compact_count(channel_count as u64),
                        format_compact_count(video_count as u64)
                    ))
                    .child(format!("DB {db_size_label} · DELETE"))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(px(9.5))
                            .text_color(palette::text_muted())
                            .child(app.db.path().display().to_string()),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(format!("Quota {quota_used}/10000"))
                            .child(
                                Button::new("reload-quota-btn")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(gpui_kit::assets::IconName::RefreshCw).xsmall())
                                    .loading(app.is_checking_quota)
                                    .tooltip("Verify API quota (uses 1 unit)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.check_api_quota_live(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(palette::text_muted())
                            .child(crate::models::quota_reset_countdown(chrono::Utc::now())),
                    ),
            )
        })
}
