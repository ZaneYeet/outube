//! Pure GPUI zero-dependency Liquid Glass rendering primitives.
//!
//! Adapted from Vloader-GPUI's `vloader-glass` (`primitives.rs`):
//! - Directional `linear_gradient` dark-glass shells & wells
//! - Corner-aware `specular_rim_canvas` (`1px` inner top highlight)
//! - Concentric SDF `hover_glow_canvas` radial spotlight
//! - GPU-painted `conic_progress_ring_canvas` for live scrape progress
//! - Interactive 2-way (dual-handle) range sliders using exact canvas bounds

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, ContentMask, Corners, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, Styled as _,
    Window, canvas, div, fill, hsla, linear_color_stop, linear_gradient, px, size,
};

/// Directional smoked-glass shell background (`155deg` top-left lit bevel, crisp high opacity).
pub fn glass_shell_gradient() -> gpui_kit::Background {
    linear_gradient(
        155.0,
        linear_color_stop(hsla(0.62, 0.18, 0.105, 0.96), 0.0),
        linear_color_stop(hsla(0.63, 0.16, 0.055, 0.97), 1.0),
    )
}

/// Recessed darker glass well for nested filter cards inside a glass dialog.
pub fn glass_well_gradient() -> gpui_kit::Background {
    linear_gradient(
        160.0,
        linear_color_stop(hsla(0.63, 0.16, 0.068, 0.92), 0.0),
        linear_color_stop(hsla(0.63, 0.15, 0.042, 0.94), 1.0),
    )
}

/// Corner-aware `1px` specular top rim highlight that never leaks past rounded corners.
pub fn specular_rim_canvas(corner_radius: f32, sweep_phase: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 8.0 || h <= 4.0 {
                return;
            }
            let r = corner_radius.min(w * 0.5).min(h * 0.5);
            let mut pb = PathBuilder::stroke(px(1.0));
            pb.move_to(Point::new(px(x0 + r), px(y0 + 0.5)));
            pb.line_to(Point::new(px(x0 + w - r), px(y0 + 0.5)));
            if let Ok(path) = pb.build() {
                let alpha = 0.20 + 0.16 * (sweep_phase * std::f32::consts::TAU).sin().abs();
                window.paint_path(path, hsla(0.58, 0.65, 0.92, alpha));
            }
        },
    )
    .size_full()
    .absolute()
    .top_0()
    .left_0()
}

/// Concentric GPU SDF radial hover spotlight clipped strictly to the element bounds.
/// Uses layered rounded quads — zero texture-atlas bleeding and zero extra crates.
pub fn hover_glow_canvas(mouse_pos: Option<Point<Pixels>>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
            let Some(mp) = mouse_pos else {
                return;
            };
            let mx = f32::from(mp.x);
            let my = f32::from(mp.y);
            let bx = f32::from(bounds.origin.x);
            let by = f32::from(bounds.origin.y);
            let bw = f32::from(bounds.size.width);
            let bh = f32::from(bounds.size.height);
            if mx < bx || mx > bx + bw || my < by || my > by + bh {
                return;
            }
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let layers: &[(f32, f32)] = &[
                    (170.0, 0.010),
                    (144.0, 0.013),
                    (120.0, 0.015),
                    (98.0, 0.018),
                    (78.0, 0.020),
                    (62.0, 0.022),
                    (48.0, 0.024),
                    (36.0, 0.026),
                    (24.0, 0.024),
                ];
                for &(r, alpha) in layers {
                    let b = Bounds::new(
                        Point::new(px(mx - r), px(my - r)),
                        size(px(r * 2.0), px(r * 2.0)),
                    );
                    window.paint_quad(
                        fill(b, hsla(0.57, 0.72, 0.86, alpha))
                            .corner_radii(Corners::all(px(r))),
                    );
                }
            });
        },
    )
    .size_full()
    .absolute()
    .top_0()
    .left_0()
}

/// Sleek GPU-painted circular progress ring for live scraping / background sync.
pub fn conic_progress_ring_canvas(percent: f32, size_px: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let radius =
                (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5) - 1.5;
            if radius <= 2.0 {
                return;
            }

            let steps = 32usize;
            let mut track = PathBuilder::stroke(px(1.8));
            for i in 0..=steps {
                let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                let pt = Point::new(px(cx + a.cos() * radius), px(cy + a.sin() * radius));
                if i == 0 {
                    track.move_to(pt);
                } else {
                    track.line_to(pt);
                }
            }
            if let Ok(p) = track.build() {
                window.paint_path(p, hsla(0.0, 0.0, 1.0, 0.14));
            }

            let frac = (percent / 100.0).clamp(0.04, 1.0);
            let arc_steps = ((steps as f32 * frac).ceil() as usize).max(2);
            let start = -std::f32::consts::FRAC_PI_2;
            let mut arc = PathBuilder::stroke(px(2.0));
            for i in 0..=arc_steps {
                let t = i as f32 / arc_steps as f32;
                let a = start + t * frac * std::f32::consts::TAU;
                let pt = Point::new(px(cx + a.cos() * radius), px(cy + a.sin() * radius));
                if i == 0 {
                    arc.move_to(pt);
                } else {
                    arc.line_to(pt);
                }
            }
            if let Ok(p) = arc.build() {
                window.paint_path(p, hsla(0.43, 0.68, 0.52, 0.96));
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px))
    .flex_shrink_0()
}

/// Convert a normalized slider position `0..=1` into a log-scaled value `min..=max`.
pub fn log_norm_to_f64(t: f32, min_val: f64, max_val: f64) -> f64 {
    let t = (t.clamp(0.0, 1.0)) as f64;
    let lo = min_val.max(0.0001).ln();
    let hi = max_val.max(min_val + 0.0001).ln();
    (lo + t * (hi - lo)).exp()
}

/// Convert a value `min..=max` into a normalized log-scaled slider position `0..=1`.
pub fn f64_to_log_norm(val: f64, min_val: f64, max_val: f64) -> f32 {
    let lo = min_val.max(0.0001).ln();
    let hi = max_val.max(min_val + 0.0001).ln();
    ((val.clamp(min_val, max_val).ln() - lo) / (hi - lo)).clamp(0.0, 1.0) as f32
}

/// Interactive pure-GPUI 2-way (dual-handle) range slider matching the 1of10 layout.
///
/// Clicking anywhere on the track moves whichever handle (`min` or `max`) is
/// closest to the pointer, keeping `min <= max`. Uses exact `canvas` bounds
/// captured during layout/paint so clicks land accurately at any window size.
pub fn dual_range_slider(
    id: impl Into<String>,
    label: &'static str,
    min_bound_label: &'static str,
    max_bound_label: &'static str,
    current_range_label: String,
    min_norm: f32,
    max_norm: f32,
    on_change: impl Fn(f32, f32, &mut Window, &mut App) + 'static + Clone,
) -> impl IntoElement {
    let id_str = id.into();
    let min_n = min_norm.clamp(0.0, 1.0);
    let max_n = max_norm.clamp(min_n, 1.0);
    let track_geom: Rc<Cell<(f32, f32)>> = Rc::new(Cell::new((0.0, 160.0)));
    let track_geom_paint = track_geom.clone();
    let track_geom_click = track_geom.clone();
    let on_drag = on_change.clone();

    div()
        .w(px(198.0))
        .p(px(10.0))
        .rounded(px(14.0))
        .bg(hsla(0.62, 0.16, 0.095, 0.94))
        .border_1()
        .border_color(hsla(0.0, 0.0, 1.0, 0.08))
        .flex()
        .flex_col()
        .gap(px(5.0))
        // Top row: filter label + active range readout
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(hsla(0.0, 0.0, 0.80, 1.0))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_family("Cascadia Mono")
                        .text_color(hsla(0.43, 0.68, 0.56, 1.0))
                        .child(current_range_label),
                ),
        )
        // Bounds row (e.g. 1x ... 500x)
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_family("Cascadia Mono")
                        .text_color(hsla(0.0, 0.0, 0.50, 1.0))
                        .child(min_bound_label),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_family("Cascadia Mono")
                        .text_color(hsla(0.0, 0.0, 0.50, 1.0))
                        .child(max_bound_label),
                ),
        )
        // Interactive dual-handle track
        .child(
            div()
                .id(gpui_kit::ElementId::Name(format!("dual-track-{id_str}").into()))
                .relative()
                .w_full()
                .h(px(22.0))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                    cx.stop_propagation();
                    let (ox, tw) = track_geom_click.get();
                    if tw <= 1.0 {
                        return;
                    }
                    let t = ((f32::from(ev.position.x) - ox) / tw).clamp(0.0, 1.0);
                    let dist_min = (t - min_n).abs();
                    let dist_max = (t - max_n).abs();
                    let (new_min, new_max) = if dist_min <= dist_max {
                        (t.min(max_n), max_n)
                    } else {
                        (min_n, t.max(min_n))
                    };
                    on_change(new_min, new_max, window, cx);
                })
                .on_mouse_move(move |ev, window, cx| {
                    if ev.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    cx.stop_propagation();
                    let (ox, tw) = track_geom.get();
                    if tw <= 1.0 {
                        return;
                    }
                    let t = ((f32::from(ev.position.x) - ox) / tw).clamp(0.0, 1.0);
                    let dist_min = (t - min_n).abs();
                    let dist_max = (t - max_n).abs();
                    let (new_min, new_max) = if dist_min <= dist_max {
                        (t.min(max_n), max_n)
                    } else {
                        (min_n, t.max(min_n))
                    };
                    on_drag(new_min, new_max, window, cx);
                })
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                            let ox = f32::from(bounds.origin.x) + 7.0;
                            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                            let tw = (f32::from(bounds.size.width) - 14.0).max(20.0);
                            track_geom_paint.set((ox, tw));

                            // Background track
                            let bg_b = Bounds::new(
                                Point::new(px(ox), px(cy - 2.0)),
                                size(px(tw), px(4.0)),
                            );
                            window.paint_quad(
                                fill(bg_b, hsla(0.0, 0.0, 1.0, 0.14))
                                    .corner_radii(Corners::all(px(2.0))),
                            );

                            // Active emerald segment between handles
                            let lx = ox + min_n * tw;
                            let rx = ox + max_n * tw;
                            let act_b = Bounds::new(
                                Point::new(px(lx), px(cy - 2.0)),
                                size(px((rx - lx).max(4.0)), px(4.0)),
                            );
                            window.paint_quad(
                                fill(act_b, hsla(0.43, 0.68, 0.52, 0.92))
                                    .corner_radii(Corners::all(px(2.0))),
                            );

                            // Dual handles (crisp white glass ring + emerald core)
                            for hx in [lx, rx] {
                                let outer = Bounds::new(
                                    Point::new(px(hx - 7.0), px(cy - 7.0)),
                                    size(px(14.0), px(14.0)),
                                );
                                window.paint_quad(
                                    fill(outer, hsla(0.0, 0.0, 0.96, 1.0))
                                        .corner_radii(Corners::all(px(7.0))),
                                );
                                let inner = Bounds::new(
                                    Point::new(px(hx - 3.5), px(cy - 3.5)),
                                    size(px(7.0), px(7.0)),
                                );
                                window.paint_quad(
                                    fill(inner, hsla(0.43, 0.68, 0.45, 1.0))
                                        .corner_radii(Corners::all(px(3.5))),
                                );
                            }
                        },
                    )
                    .size_full(),
                ),
        )
}
