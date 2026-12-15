//! `[appearance] window_shadow` on a live `State`: which windows cast it.
//! A window that decorates itself (it never created a
//! `zxdg_toplevel_decoration_v1` object, as GTK does not) draws its own
//! shadow in its geometry margin, which shows only while scoot draws the
//! window unclipped (square corners): there it casts none. With rounded
//! corners scoot clips that margin away, so it casts scoot's like every
//! other window. Read back from the framebuffer under whichever renderer
//! the suite runs on.

use super::*;
use crate::compositor::decorations::WindowShadow;

/// Maps one window (`decorate`: the SSD twin) under `window_shadow =
/// "soft"` with no ring and returns whether the gap just under it is
/// darker than the frame's background.
fn shaded_under(radius: i32, decorate: bool) -> bool {
    let mut fixture = Harness::headless(
        Appearance {
            corner_radius: radius,
            focus_ring_width: 0,
            focus_ring_inactive_width: Some(0),
            window_shadow: WindowShadow::Soft,
            ..Appearance::default()
        },
        CANVAS,
    );
    fixture.spawn(run_client);
    fixture.run(Step::SelfRounded {
        color: WINDOW_BGRA,
        decorate,
    });
    let pixels = fixture.render();
    let drawn = fixture.placement();
    let background = pixel(&pixels, CANVAS, 0, 0);
    let under = pixel(
        &pixels,
        CANVAS,
        drawn.x + drawn.w / 2,
        drawn.y + drawn.h + 2,
    );
    (0..3).all(|channel| under[channel] < background[channel])
}

#[test]
fn a_server_decorated_window_casts_the_shadow_square_or_rounded() {
    assert!(shaded_under(0, true), "square");
    assert!(shaded_under(10, true), "rounded");
}

#[test]
fn a_self_decorated_window_drawn_unclipped_casts_none() {
    assert!(!shaded_under(0, false));
}

#[test]
fn a_self_decorated_window_clipped_by_rounded_corners_casts_the_shadow() {
    assert!(shaded_under(10, false));
}
