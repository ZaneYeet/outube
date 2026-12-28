// From Uiverse.io by reglobby - https://uiverse.io/reglobby/hard-warthog-73
// MIT License, Copyright (c) reglobby (murphyy)

use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
    hsla, px, rgba,
    component::{Icon, IconName, Sizable as _, h_flex, input::Input, input::InputState},
    Entity,
};

use crate::theme::palette;

/// Exact accent color from the Uiverse.io CSS (`#4A9DEC`).
const UIVERSE_BLUE: u32 = 0x4A9DECff;
/// Exact soft outer glow ring from the Uiverse.io CSS (`rgb(74, 157, 236, 20%)`).
const UIVERSE_BLUE_RING: u32 = 0x4A9DEC33;

/// Adapted Uiverse.io input box built natively with GPUI Kit.
///
/// Mirrors the original CSS look, hover/focus border (`#4A9DEC`), 7px outer
/// halo ring (`rgba(74, 157, 236, 20%)`), `10px` radius, and smooth fill shift
/// while staying crisp and readable on OuTube's dark obsidian canvas.
pub fn uiverse_search_input<T: 'static>(
    state: &Entity<InputState>,
    placeholder_icon: bool,
    cx: &Context<T>,
) -> impl IntoElement {
    let input = Input::new(state)
        .appearance(false)
        .cleanable(true);
    let input = if placeholder_icon {
        input.prefix(Icon::new(IconName::Search).xsmall())
    } else {
        input
    };
    let _ = cx;

    // Outer halo ring container replicates CSS `box-shadow: 0 0 0 7px rgba(74, 157, 236, 20%)`
    div()
        .w_full()
        .min_w_0()
        .rounded(px(20.0))
        .p(px(4.0))
        .bg(hsla(0.0, 0.0, 0.0, 0.0))
        .hover(|s| s.bg(rgba(UIVERSE_BLUE_RING)))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .h(px(42.0))
                .px_3()
                .gap_2()
                .items_center()
                .overflow_hidden()
                .rounded(px(16.0))
                .bg(palette::surface_input())
                .border_2()
                .border_color(palette::hairline())
                .text_color(palette::text_primary())
                .hover(|s| {
                    s.border_color(rgba(UIVERSE_BLUE))
                        .bg(palette::surface_elevated())
                })
                .child(div().flex_1().min_w_0().child(input)),
        )
}

/// Compact variant for inline search/channel inputs in secondary pages.
pub fn uiverse_input_field(state: &Entity<InputState>) -> impl IntoElement {
    div()
        .w_full()
        .min_w_0()
        .rounded(px(16.0))
        .p(px(3.0))
        .bg(hsla(0.0, 0.0, 0.0, 0.0))
        .hover(|s| s.bg(rgba(UIVERSE_BLUE_RING)))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .h(px(36.0))
                .px_3()
                .items_center()
                .overflow_hidden()
                .rounded(px(13.0))
                .bg(palette::surface_input())
                .border_2()
                .border_color(palette::hairline())
                .hover(|s| {
                    s.border_color(rgba(UIVERSE_BLUE))
                        .bg(palette::surface_elevated())
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(state).appearance(false).cleanable(true)),
                ),
        )
}
