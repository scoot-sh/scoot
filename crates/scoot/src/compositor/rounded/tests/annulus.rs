//! The focus ring as a true concentric annulus: at every corner, the ring's
//! radial thickness equals the straight-edge thickness within one device
//! pixel, with no ring-colored pixel outside the outer arc and none inside
//! the window clip.
//!
//! This is the test that was missing through six earlier corner fixes. The
//! painted ring itself (`paint_ring`) has always been concentric; what broke
//! it was the CSD backdrop: four solid `max(radius, 24)` squares drawn under
//! unbound windows. A square sticks out past a rounded outer arc by
//! `(sqrt(2) - 1) * radius_outer` along the diagonal, so every unbound window
//! -- including the golden suite's own magenta client, which never binds
//! `xdg-decoration` -- grew a filled wedge ~8px thick where the ring should
//! be 2px. The committed goldens blessed the wedge, and every existing pixel
//! suite checked the outer edge only on bound (SSD, backdrop-free) windows,
//! so nothing failed.
//!
//! The sweep below renders a focused window in the headless harness and, for
//! each corner, bins the ring-colored pixels by polar angle around the arcs'
//! shared centre and measures their radial extent. It covers radii x
//! thicknesses x scales x both client kinds (bound square via `Window`,
//! unbound square via `Framed` with zero margin -- same opaque pixels, no
//! decoration object, so the CSD rule backs it). A second test pins the real
//! CSD behavior that must survive: a self-rounding client's crescent still
//! reads as ring color, but nothing ring-colored leaves the outer arc.

use super::*;
use crate::compositor::decorations::Color;
use smithay::utils::{Physical, Point, Rectangle};

fn pixel_at(pixels: &[u8], x: i32, y: i32) -> Option<[u8; 4]> {
    if x < 0 || y < 0 || x >= CANVAS || y >= CANVAS {
        return None;
    }
    Some(
        pixels[(y * CANVAS + x) as usize * 4..][..4]
            .try_into()
            .expect("in bounds"),
    )
}

/// Asserts the annulus for one focused window on an already-mapped fixture,
/// mutating only the appearance: reuses one client mapping across a sweep of
/// radii and thicknesses so the 90-combo gate finishes well under nextest's
/// timeout. The window stays mapped; only the ring paint inputs change, which
/// is exactly what the key (and the repaint) covers. `unbound` selected the
/// client kind at map time: bound square (`Window`, SSD, no backdrop) or
/// unbound square (`Framed` with zero margin -- same opaque pixels, never
/// creates the decoration object, so the CSD rule backs it, the golden
/// client's shape).
fn assert_annulus_on_fixture(
    fixture: &mut Fixture,
    drawn: Rect,
    configured: i32,
    thickness: i32,
    scale: f64,
    unbound: bool,
    what: &str,
) {
    fixture.state.appearance.corner_radius = configured;
    fixture.state.appearance.focus_ring_width = thickness;
    fixture.settle();
    let pixels = fixture.render();

    let clip = clip_rect(drawn, scale);
    let radius_inner = physical_radius(configured, CornerProfile::Circular, clip, scale);
    assert!(
        radius_inner > 1,
        "{what}: needs a radius that cuts (got {radius_inner})"
    );
    let thickness_phys = (f64::from(thickness) * scale).round() as i32;
    assert!(thickness_phys > 0, "{what}: needs a visible ring band");
    let radius_outer = radius_inner + thickness_phys.max(0);
    let (ring_loc, _, canvas) = ring_layout(drawn, thickness, scale);
    let origin: Point<i32, Physical> = ring_loc.to_i32_round();
    let outer = Rectangle::new(origin, canvas);
    assert!(
        radius_outer * 2 <= canvas.h.min(canvas.w),
        "{what}: outer corners must not meet"
    );

    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    assert_ne!(bg, WINDOW_BGRA, "{what}: background sample");
    let color = fixture.state.appearance.focus_ring_active_color;
    let ring = color.to_argb8888();
    // An unbound client gets the CSD backdrop, and a translucent ring over a
    // backdrop gets no fringe (see `Decorations::push_painted`).
    let fringe = !(unbound && ring[3] < u8::MAX);
    let inner = CornerMask::new(radius_inner, CornerProfile::Circular);
    let outer_mask = CornerMask::new(radius_outer, CornerProfile::Circular);
    let model = CornerModel {
        clip,
        inner: &inner,
        outer_rect: outer,
        outer: &outer_mask,
        window: WINDOW_BGRA,
        ring,
        bg,
        fringe,
        at_alpha: true,
    };
    // Every pixel of the eight corner squares, plus a 5px margin around the
    // outer ones (a wedge would sit there), against the model: the band is
    // the ring at the outer arc's coverage, nothing ring-colored leaves the
    // outer arc, the window's edge is the ring blended over it at the
    // uncovered fraction, and nothing of the ring shows where the window
    // covers fully. That pins concentricity per pixel rather than per ray.
    for square in corner_squares_of(outer, radius_outer)
        .into_iter()
        .chain(corner_squares_of(clip, radius_inner))
    {
        for py in square.loc.y - 5..square.loc.y + square.size.h + 5 {
            for px in square.loc.x - 5..square.loc.x + square.size.w + 5 {
                if pixel_at(&pixels, px, py).is_none() {
                    continue;
                }
                assert_near(&pixels, px, py, model.expected(px, py), what);
            }
        }
    }
}

/// The ring is a concentric annulus for both client kinds: bound (SSD, no
/// backdrop) and unbound square (CSD rule, backdrop clipped to the outer
/// arc). Sweeps radii x thicknesses x scales.
#[test]
fn ring_corner_annulus() {
    // One mapping per scale x client kind; radii and thicknesses mutate only
    // the appearance and repaint. A fresh fixture per combo would remap the
    // window 90 times and time out under nextest; this maps 10 windows.
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        for unbound in [false, true] {
            let mut fixture = Fixture::with_radius_at_scale(8, 1, scale);
            if unbound {
                fixture.run(Step::Framed {
                    color: WINDOW_BGRA,
                    frame: [0x00, 0x00, 0x00, 0xFF],
                    margin: 0,
                    band: Band::Floor,
                });
            } else {
                fixture.run(Step::Window { color: WINDOW_BGRA });
            }
            for configured in [8, 12, 16] {
                for thickness in [1, 2, 4] {
                    let drawn = fixture.placement();
                    assert_annulus_on_fixture(
                        &mut fixture,
                        drawn,
                        configured,
                        thickness,
                        scale,
                        unbound,
                        &format!(
                            "radius {configured} thickness {thickness} scale {scale} {}",
                            if unbound { "unbound" } else { "bound" }
                        ),
                    );
                }
            }
        }
    }
}

/// A self-rounding client keeps its crescent (the backdrop's reason to
/// exist) and still gets no wedge: the crescent reads as ring color, the
/// outer cut reads as background.
#[test]
fn csd_crescent_without_wedge() {
    for scale in [1.0, 1.5, 2.0] {
        let mut fixture = Fixture::with_radius_at_scale(10, 4, scale);
        fixture.run(Step::SelfRounded {
            color: WINDOW_BGRA,
            decorate: false,
        });
        let drawn = fixture.placement();
        let pixels = fixture.render();
        let clip = clip_rect(drawn, scale);
        let radius_inner = physical_radius(10, CornerProfile::Circular, clip, scale);
        let thickness_phys = (4.0 * scale).round() as i32;
        let radius_outer = radius_inner + thickness_phys;
        let (ring_loc, _, canvas) = ring_layout(drawn, 4, scale);
        let origin: Point<i32, Physical> = ring_loc.to_i32_round();
        let outer = Rectangle::new(origin, canvas);
        let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
        let (x, y, w, _h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
        let ring: [u8; 4] = pixels
            [((y - thickness_phys / 2 - 1) * CANVAS + x + w / 2) as usize * 4..][..4]
            .try_into()
            .expect("in bounds");
        // The crescent: the first pixels the compositor keeps past its own
        // staircase but inside the client's wider curve.
        let cut_inner = cut_width(radius_inner, 0);
        let cut_client = cut_width((f64::from(CLIENT_RADIUS) * scale).round() as i32, 0);
        assert!(
            cut_inner + 1 < cut_client,
            "scale {scale}: the client must round wider than the compositor"
        );
        for (px, py) in [(x + cut_inner, y), (x + cut_inner + 1, y)] {
            assert_pixel(
                &pixels,
                CANVAS,
                px,
                py,
                ring,
                &format!("scale {scale}: the crescent must read as ring"),
            );
        }
        // No wedge: every outer-corner pixel the arc does not touch at all
        // (left of its smooth cut) is background.
        let outer_mask = CornerMask::new(radius_outer, CornerProfile::Circular);
        for row in 0..radius_outer {
            let cut = outer_mask.smooth(row);
            if cut == 0 {
                continue;
            }
            for py in [origin.y + row, origin.y + canvas.h - 1 - row] {
                assert_pixel(
                    &pixels,
                    CANVAS,
                    origin.x + cut - 1,
                    py,
                    bg,
                    &format!("scale {scale}: outer row {row}, no wedge on the left"),
                );
                assert_pixel(
                    &pixels,
                    CANVAS,
                    origin.x + canvas.w - cut,
                    py,
                    bg,
                    &format!("scale {scale}: outer row {row}, no wedge on the right"),
                );
            }
        }
        let _ = outer;
    }
}

/// Half-transparent orange: over the dark background it blends to a color
/// distinct from both, so a double-blended overlap would read as a different
/// pixel from the band.
const TRANSLUCENT_RING: Color = Color::new(1.0, 0.5, 0.0, 0.5);

/// Which of the three things a pixel can be in the self-rounded corner
/// model: outside the ring's outer arc, ring (the band plus the crescent
/// the backdrop fills), or the client's own opaque content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    Background,
    Ring,
    Window,
    /// A partly covered pixel on an anti-aliased edge: a blend, never
    /// steady, so never pinned to one color.
    Edge,
}

/// Pins a self-rounded (unbound) window's whole frame against the model:
/// background outside the outer rounded rect, window color inside the
/// client's own rounded rect, ring color everywhere between -- the compositor
/// band and the crescent where the client rounds wider than the clip.
///
/// Every pixel is checked except those with a differently-classified
/// neighbour: fractional scales shift each staircase by up to a pixel (the
/// ring origin and the clip round separately), so a boundary pixel may land
/// on either side. A wedge, a background sliver in the crescent, or a
/// missing backdrop moves whole interior regions, which this still catches.
/// `client_radius` is logical, scaled the way the client scales it; `fringe`
/// is whether the window carries the anti-aliasing fringe (an opaque ring;
/// a translucent one over the backdrop gets none). Returns
/// how many steady ring pixels sit inside the clip rect (the crescent), so
/// a caller can require the case to have bitten.
#[allow(clippy::too_many_arguments)]
fn assert_self_rounded_frame(
    pixels: &[u8],
    drawn: Rect,
    scale: f64,
    configured: i32,
    thickness: i32,
    client_radius: i32,
    fringe: bool,
    what: &str,
) -> usize {
    let clip = clip_rect(drawn, scale);
    let radius_inner = physical_radius(configured, CornerProfile::Circular, clip, scale);
    let thickness_phys = (f64::from(thickness) * scale).round() as i32;
    let radius_outer = radius_inner + thickness_phys;
    let (ring_loc, _, canvas) = ring_layout(drawn, thickness, scale);
    let origin: Point<i32, Physical> = ring_loc.to_i32_round();
    let outer = Rectangle::new(origin, canvas);
    let client_phys = (f64::from(client_radius) * scale).round() as i32;

    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    let xx = clip.loc.x + clip.size.w / 2;
    let ring = (outer.loc.y..clip.loc.y)
        .rev()
        .map(|yy| pixel(pixels, CANVAS, xx, yy))
        .find(|px| *px != bg && *px != WINDOW_BGRA)
        .unwrap_or_else(|| panic!("{what}: a ring pixel above the clip"));

    let outer_mask = CornerMask::new(radius_outer, CornerProfile::Circular);
    let inner_mask = CornerMask::new(radius_inner, CornerProfile::Circular);
    // Coverage of `(x, y)` by `rect` rounded by `mask`: 0 outside it.
    let coverage = |mask: &CornerMask, rect: Rectangle<i32, Physical>, x: i32, y: i32| -> u8 {
        match corner_local(rect, mask.radius(), x, y) {
            None => 0,
            Some(None) => 255,
            Some(Some((cx, cy))) => mask.coverage(cx, cy),
        }
    };
    let zone = |x: i32, y: i32| -> Zone {
        match coverage(&outer_mask, outer, x, y) {
            0 => return Zone::Background,
            255 => {}
            _ => return Zone::Edge,
        }
        let row = y - clip.loc.y;
        if row < 0 || row >= clip.size.h {
            return Zone::Ring;
        }
        let edge = row.min(clip.size.h - 1 - row);
        let cut = if client_phys > 0 && edge < client_phys {
            cut_width(client_phys, edge)
        } else {
            0
        };
        // Content shows where the client drew it and the compositor's own
        // clip keeps it whole: the client's curve intersected with the
        // clip's. The clip's anti-aliased edge pixels blend ring over
        // whatever the client drew there, so they are edges, not zones.
        // Where the client left its pixel transparent, the backdrop under
        // it reads as ring whatever the clip does (a fringe over it adds the
        // same opaque ring); where the client drew, a fringe blends.
        let client = x >= clip.loc.x + cut && x < clip.loc.x + clip.size.w - cut;
        match coverage(&inner_mask, clip, x, y) {
            _ if !client => Zone::Ring,
            0 => Zone::Ring,
            255 => Zone::Window,
            _ if fringe => Zone::Edge,
            _ => Zone::Window,
        }
    };
    let mut crescent_pixels = 0;
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let here = zone(x, y);
            let steady = here != Zone::Edge
                && (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
                    .all(|(dx, dy)| zone(x + dx, y + dy) == here);
            if !steady {
                continue;
            }
            let want = match here {
                Zone::Background => bg,
                Zone::Ring => ring,
                Zone::Window => WINDOW_BGRA,
                Zone::Edge => unreachable!("edges are never steady"),
            };
            assert_pixel(
                pixels,
                CANVAS,
                x,
                y,
                want,
                &format!("{what}: ({x}, {y}) should read as {here:?}"),
            );
            // Ring inside the clip rect and past the compositor's own
            // staircase: the crescent the backdrop is for.
            if here == Zone::Ring
                && x >= clip.loc.x
                && x < clip.loc.x + clip.size.w
                && y >= clip.loc.y
                && y < clip.loc.y + clip.size.h
            {
                crescent_pixels += 1;
            }
        }
    }
    crescent_pixels
}

/// Maps an unbound self-rounded window (radius `client_radius`, drawn at
/// most `max_size`) and returns the fixture with the rect it really drew.
fn self_rounded_fixture(
    scale: f64,
    client_radius: i32,
    max_size: Option<(i32, i32)>,
) -> (Fixture, Rect) {
    let mut fixture = Fixture::with_radius_at_scale(8, 1, scale);
    fixture.run(Step::SelfRoundedCustom {
        color: WINDOW_BGRA,
        radius: client_radius,
        max_size,
        decorate: false,
    });
    let slot = fixture.placement();
    let drawn = match max_size {
        Some((mw, mh)) => Rect::new(slot.x, slot.y, slot.w.min(mw), slot.h.min(mh)),
        None => slot,
    };
    (fixture, drawn)
}

/// A translucent ring color reads as one uniform band: the backdrop and the
/// band overlap in the strips, and a double-blended overlap would show as a
/// different pixel (and fail the "ring-colored" bins). Bound and unbound
/// square clients, so the backdrop is both absent and present.
#[test]
fn a_translucent_ring_is_one_uniform_annulus() {
    for scale in [1.0, 1.5, 2.0] {
        for unbound in [false, true] {
            let mut fixture = Fixture::with_radius_at_scale(8, 1, scale);
            fixture.state.appearance.focus_ring_active_color = TRANSLUCENT_RING;
            if unbound {
                fixture.run(Step::Framed {
                    color: WINDOW_BGRA,
                    frame: [0x00, 0x00, 0x00, 0xFF],
                    margin: 0,
                    band: Band::Floor,
                });
            } else {
                fixture.run(Step::Window { color: WINDOW_BGRA });
            }
            for configured in [8, 16] {
                for thickness in [2, 4] {
                    let drawn = fixture.placement();
                    assert_annulus_on_fixture(
                        &mut fixture,
                        drawn,
                        configured,
                        thickness,
                        scale,
                        unbound,
                        &format!(
                            "translucent: radius {configured} thickness {thickness} scale {scale} {}",
                            if unbound { "unbound" } else { "bound" }
                        ),
                    );
                }
            }
        }
    }
}

/// The color the translucent tests rely on really is a blend: neither the
/// background nor the opaque version of the same hue.
#[test]
fn the_translucent_ring_is_a_blend() {
    let ring_above = |color: Color| {
        let mut fixture = Fixture::with_radius_at_scale(8, 4, 1.0);
        fixture.state.appearance.focus_ring_active_color = color;
        fixture.run(Step::Window { color: WINDOW_BGRA });
        let drawn = fixture.placement();
        let pixels = fixture.render();
        let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
        (
            bg,
            pixel(&pixels, CANVAS, drawn.x + drawn.w / 2, drawn.y - 2),
        )
    };
    let (bg, blend) = ring_above(TRANSLUCENT_RING);
    let (_, opaque) = ring_above(Color::new(1.0, 0.5, 0.0, 1.0));
    assert_ne!(blend, bg, "the translucent ring must draw");
    assert_ne!(blend, opaque, "the translucent ring must not be opaque");
}

/// A translucent ring behind a client that rounds wider than the clip: the
/// crescent (backdrop over the background) must equal the band, not a
/// darker overlap.
#[test]
fn a_translucent_ring_hugs_a_rounder_client_without_a_seam() {
    for scale in [1.0, 1.5] {
        let (mut fixture, drawn) = self_rounded_fixture(scale, 24, None);
        fixture.state.appearance.focus_ring_active_color = TRANSLUCENT_RING;
        // A thin ring on a wide radius: the backdrop square's corner sits
        // well past the outer arc here (by `(sqrt(2) * radius - radius_outer)`
        // along the diagonal), so an unclipped backdrop would show as a
        // wedge. Client radius 24 stays rounder than the configured 16.
        fixture.state.appearance.corner_radius = 16;
        fixture.state.appearance.focus_ring_width = 2;
        let pixels = fixture.render();
        let crescent = assert_self_rounded_frame(
            &pixels,
            drawn,
            scale,
            16,
            2,
            24,
            false,
            &format!("translucent crescent scale {scale}"),
        );
        assert!(crescent > 20, "scale {scale}: only {crescent} crescent px");
    }
}

/// A window smaller than twice the radius: the clamped corners meet, the
/// strip canvases are short and the backdrop side clamps to the window. The
/// ring is still one concentric annulus with nothing outside the outer arc.
#[test]
fn a_window_smaller_than_twice_the_radius_keeps_the_annulus() {
    for scale in [1.0, 1.5, 2.0] {
        for size in [(30, 30), (44, 26)] {
            let (mut fixture, drawn) = self_rounded_fixture(scale, 0, Some(size));
            assert_eq!((drawn.w, drawn.h), size, "the window must draw small");
            for configured in [16, 40] {
                for thickness in [1, 2, 4] {
                    assert_annulus_on_fixture(
                        &mut fixture,
                        drawn,
                        configured,
                        thickness,
                        scale,
                        true,
                        &format!(
                            "small {size:?}: radius {configured} thickness {thickness} scale {scale}"
                        ),
                    );
                }
            }
        }
    }
}

/// The same tiny window with a client rounder than the clamped clip: the
/// backdrop's side clamp must still fill the crescent.
#[test]
fn a_tiny_rounder_client_still_gets_its_crescent() {
    for scale in [1.0, 2.0] {
        let (mut fixture, drawn) = self_rounded_fixture(scale, 24, Some((60, 60)));
        for (configured, thickness) in [(8, 2), (40, 4)] {
            fixture.state.appearance.corner_radius = configured;
            fixture.state.appearance.focus_ring_width = thickness;
            let pixels = fixture.render();
            assert_self_rounded_frame(
                &pixels,
                drawn,
                scale,
                configured,
                thickness,
                24,
                true,
                &format!("tiny radius {configured} thickness {thickness} scale {scale}"),
            );
        }
    }
}

/// The backdrop's original job: a client rounder than the configured radius
/// (24 against 8 and 12) leaves a crescent between its curve and the ring,
/// which must stay ring-colored -- no background sliver inside the outer
/// arc, nothing ring-colored outside it.
#[test]
fn a_rounder_client_keeps_a_ring_colored_crescent() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (mut fixture, drawn) = self_rounded_fixture(scale, 24, None);
        for configured in [8, 12] {
            for thickness in [2, 4] {
                fixture.state.appearance.corner_radius = configured;
                fixture.state.appearance.focus_ring_width = thickness;
                let pixels = fixture.render();
                let crescent = assert_self_rounded_frame(
                    &pixels,
                    drawn,
                    scale,
                    configured,
                    thickness,
                    24,
                    true,
                    &format!("radius {configured} thickness {thickness} scale {scale}"),
                );
                assert!(
                    crescent > 20,
                    "radius {configured} thickness {thickness} scale {scale}: only {crescent} crescent px"
                );
            }
        }
    }
}

/// Windows short enough that the ring's top and bottom strips overlap: with a
/// translucent ring, every ring pixel of the rendered frame must read as the
/// single-blend color (the top bar's), so no overlap row is drawn twice.
/// Measured on the frame, not the buffers. CSD (radius 8: the backdrop-grown
/// strips meet) and SSD (radius 40 clamps to half the window: the arc strips
/// meet), at 30 logical pixels tall.
#[test]
fn overlapping_strips_do_not_double_blend_a_translucent_ring() {
    for scale in [1.0, 1.5, 2.0] {
        for (decorate, configured) in [(false, 8), (true, 40)] {
            let mut fixture = Fixture::with_radius_at_scale(configured, 2, scale);
            fixture.state.appearance.focus_ring_active_color = TRANSLUCENT_RING;
            fixture.run(Step::SelfRoundedCustom {
                color: WINDOW_BGRA,
                radius: 0,
                max_size: Some((60, 30)),
                decorate,
            });
            let slot = fixture.placement();
            let drawn = Rect::new(slot.x, slot.y, slot.w.min(60), slot.h.min(30));
            assert_eq!(drawn.h, 30, "the window must draw short");
            let pixels = fixture.render();
            let clip = clip_rect(drawn, scale);
            let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
            let ring = pixel(
                &pixels,
                CANVAS,
                clip.loc.x + clip.size.w / 2,
                clip.loc.y - 1,
            );
            assert_ne!(ring, bg, "the top bar must draw");
            let what = format!("scale {scale} {}", if decorate { "ssd" } else { "csd" });
            // The corners are anti-aliased blends: pin them against the model
            // (which knows the single-blend band), and everything else -- the
            // straight bands, where the strips overlap on a window this short
            // -- against the single-blend ring sampled above.
            let radius_inner = physical_radius(configured, CornerProfile::Circular, clip, scale);
            let thickness_phys = (2.0 * scale).round() as i32;
            let (ring_loc, _, canvas) = ring_layout(drawn, 2, scale);
            let outer = Rectangle::new(ring_loc.to_i32_round(), canvas);
            let inner_mask = CornerMask::new(radius_inner, CornerProfile::Circular);
            let outer_mask =
                CornerMask::new(radius_inner + thickness_phys, CornerProfile::Circular);
            let model = CornerModel {
                clip,
                inner: &inner_mask,
                outer_rect: outer,
                outer: &outer_mask,
                window: WINDOW_BGRA,
                ring: TRANSLUCENT_RING.to_argb8888(),
                bg,
                // CSD (undecorated) carries the backdrop, so no fringe.
                fringe: decorate,
                at_alpha: true,
            };
            let squares: Vec<Rectangle<i32, Physical>> =
                corner_squares_of(outer, outer_mask.radius())
                    .into_iter()
                    .chain(corner_squares_of(clip, radius_inner))
                    .collect();
            let in_square = |x: i32, y: i32| {
                squares.iter().any(|sq| {
                    x >= sq.loc.x
                        && y >= sq.loc.y
                        && x < sq.loc.x + sq.size.w
                        && y < sq.loc.y + sq.size.h
                })
            };
            let mut ring_pixels = 0;
            for y in 0..CANVAS {
                for x in 0..CANVAS {
                    if in_square(x, y) {
                        assert_near(&pixels, x, y, model.expected(x, y), &what);
                        continue;
                    }
                    let px = pixel(&pixels, CANVAS, x, y);
                    if px == bg || px == WINDOW_BGRA {
                        continue;
                    }
                    assert_eq!(px, ring, "{what}: ({x}, {y}) is not the single-blend ring");
                    ring_pixels += 1;
                }
            }
            assert!(ring_pixels > 100, "{what}: only {ring_pixels} ring pixels");
        }
    }
}
