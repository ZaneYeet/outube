// From Uiverse.io by 3bdel3ziz-T - https://uiverse.io/3bdel3ziz-T/gentle-vampirebat-46
// MIT License, Copyright (c) 3bdel3ziz-T (3bdel3zizT)

use gpui_kit::{
    App, ClickEvent, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, deferred, div,
    prelude::FluentBuilder as _, px, rgb,
    base::spring,
    component::{
        ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, scroll::ScrollableElement as _,
        v_flex,
    },
};

use crate::theme::palette;

/// Solid, 100% opaque elevated popover surface so dropdowns never bleed through siblings.
fn popover_bg() -> gpui_kit::Hsla {
    rgb(0x181822).into()
}

fn popover_border() -> gpui_kit::Hsla {
    rgb(0x3B3B4D).into()
}

fn popover_hover() -> gpui_kit::Hsla {
    rgb(0x282838).into()
}

/// Adapted Uiverse.io hover/click radio dropdown menu built natively with GPUI Kit.
///
/// - Zero-gap hover bridge between trigger pill and menu list so moving the cursor
///   onto the menu never collapses it.
/// - Solid high-contrast opaque popover surface (never transparent or faded out).
/// - Scrollable `max_h(260px)` list so long model/language lists never clip off-screen.
pub fn uiverse_select_dropdown(
    id: impl Into<String>,
    selected_label: impl Into<String>,
    is_open: bool,
    options: Vec<(String, String)>,
    on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static + Clone,
    on_select: impl Fn(String, &ClickEvent, &mut Window, &mut App) + 'static + Clone,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id_str = id.into();
    let label_str = selected_label.into();
    let anim = spring(
        gpui_kit::ElementId::Name(format!("uiverse-sel-{id_str}").into()),
        if is_open { 1.0 } else { 0.0 },
        cx.theme().motion_tokens().spring_control,
        window,
        cx,
    )
    .clamp(0.0, 1.0);

    let on_click_toggle = on_toggle;

    div()
        .relative()
        .id(gpui_kit::ElementId::Name(format!("uiverse-wrap-{id_str}").into()))
        .child(
            // Selected trigger pill (also click-to-toggle for trackpad / mouse convenience)
            h_flex()
                .id(gpui_kit::ElementId::Name(format!("uiverse-trig-{id_str}").into()))
                .min_w(px(200.0))
                .h(px(32.0))
                .px_3()
                .gap_2()
                .justify_between()
                .items_center()
                .cursor_pointer()
                .rounded(px(12.0))
                .bg(popover_bg())
                .border_1()
                .border_color(if is_open {
                    palette::emerald_border()
                } else {
                    popover_border()
                })
                .text_size(px(12.0))
                .text_color(palette::text_primary())
                .hover(|s| s.bg(popover_hover()))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(move |_, w, cx| {
                    cx.stop_propagation();
                    let next = !is_open;
                    on_click_toggle(&next, w, cx);
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(label_str.clone()),
                )
                .child(
                    Icon::new(if anim > 0.45 {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .xsmall()
                    .text_color(palette::text_secondary()),
                ),
        )
        .when(is_open, |el| {
            let mut items = v_flex().w_full().gap(px(2.0));
            for (value, text) in options {
                let is_active = text == label_str;
                let cb = on_select.clone();
                let val_clone = value.clone();
                items = items.child(
                    h_flex()
                        .id(gpui_kit::ElementId::Name(
                            format!("uiverse-opt-{id_str}-{value}").into(),
                        ))
                        .w_full()
                        .px_2()
                        .py(px(6.0))
                        .gap_2()
                        .items_center()
                        .cursor_pointer()
                        .rounded(px(9.0))
                        .bg(if is_active {
                            popover_hover()
                        } else {
                            popover_bg()
                        })
                        .text_size(px(12.0))
                        .text_color(if is_active {
                            palette::emerald()
                        } else {
                            palette::text_primary()
                        })
                        .hover(|s| s.bg(popover_hover()))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(move |ev, w, cx| {
                            cx.stop_propagation();
                            cb(val_clone.clone(), ev, w, cx);
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(text),
                        )
                        .when(is_active, |row| {
                            row.child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(palette::emerald())
                                    .child("✓"),
                            )
                        }),
                );
            }

            // Deferred top-layer popup: ALWAYS paints above all sibling rows,
            // 100% opaque solid surface with iOS squircle corners and shadow.
            el.child(
                deferred(
                    div()
                        .id(gpui_kit::ElementId::Name(format!("uiverse-bridge-{id_str}").into()))
                        .absolute()
                        .top(px(36.0))
                        .left_0()
                        .occlude()
                        .shadow_lg()
                        .rounded(px(14.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_scroll(|_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            v_flex()
                                .min_w(px(260.0))
                                .max_w(px(400.0))
                                .max_h(px(280.0))
                                .p(px(6.0))
                                .rounded(px(14.0))
                                .bg(popover_bg())
                                .border_1()
                                .border_color(popover_border())
                                .overflow_y_scrollbar()
                                .child(items),
                        ),
                )
                .with_priority(20),
            )
        })
}
