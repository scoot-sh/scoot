//! Where the focused ring's glow lands in a frame's rings ([`push_glow`]):
//! at the end of the strip's rings for a tiled window, and at the end of
//! its own run in the floating list (under its own ring, never in another
//! floating window's run) for a floating one, with that run's span grown to
//! match. Square and rounded sessions alike.

use std::collections::{HashMap, HashSet};

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::utils::Rectangle;

use super::{Elements, FrameContext, Rings, ring_elements};
use crate::compositor::decorations::{
    Appearance, Decorations, GLOW_TILES, SHADOW_TILES, WindowShadow,
};

const OUTPUT: OutputId = OutputId(1);

fn placement(id: u64, rect: Rect, floating: bool) -> Placement {
    Placement {
        id: WindowId(id),
        output: OUTPUT,
        rect,
        visible: true,
        fullscreen: false,
        maximized: false,
        floating,
        requested: Some(rect.size()),
    }
}

/// One tiled window (1) and two floating ones (2 under 3), `focused` one
/// focused.
fn arrangement(focused: u64) -> Arrangement {
    Arrangement {
        placements: vec![
            placement(1, Rect::new(12, 12, 300, 500), false),
            placement(2, Rect::new(200, 100, 300, 200), true),
            placement(3, Rect::new(260, 160, 300, 200), true),
        ],
        focused: Some(WindowId(focused)),
        focused_output: Some(OUTPUT),
    }
}

fn rings(focused: u64, radius: i32) -> Rings<PixmanRenderer> {
    rings_with(focused, radius, WindowShadow::None)
}

fn rings_with(focused: u64, radius: i32, shadow: WindowShadow) -> Rings<PixmanRenderer> {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let appearance = Appearance {
        focus_ring_width: 2,
        focus_ring_glow: 0.35,
        corner_radius: radius,
        window_shadow: shadow,
        ..Appearance::default()
    };
    let frame = FrameContext {
        size: (800, 600),
        scale: 1.0,
        geometry: Some(Rectangle::new((0, 0).into(), (800, 600).into())),
        output: Some(OUTPUT),
        locked: false,
        gesture_dx: 0,
    };
    ring_elements(
        &mut decorations,
        &appearance,
        &HashMap::new(),
        &HashSet::new(),
        Some(&arrangement(focused)),
        &frame,
        &mut renderer,
        &[],
        &[],
        &[],
        std::time::Instant::now(),
    )
}

fn glows(elements: &[Elements<PixmanRenderer>]) -> Vec<bool> {
    elements
        .iter()
        .map(|element| matches!(element, Elements::Glow(_)))
        .collect()
}

#[test]
fn a_tiled_windows_glow_closes_the_strips_rings() {
    for radius in [0, 12] {
        let rings = rings(1, radius);
        let tiled = glows(&rings.tiled);
        assert!(tiled.len() > 8, "radius {radius}: rings and the glow");
        assert!(
            tiled[tiled.len() - 8..].iter().all(|&glow| glow),
            "radius {radius}: the glow is last, under every ring: {tiled:?}"
        );
        assert!(
            tiled[..tiled.len() - 8].iter().all(|&glow| !glow),
            "radius {radius}: no glow among the rings: {tiled:?}"
        );
        assert!(
            glows(&rings.floating).iter().all(|&glow| !glow),
            "radius {radius}: no glow on the floating windows"
        );
    }
}

/// Each floating window's run, in the list's top-first order.
fn runs(rings: &Rings<PixmanRenderer>) -> Vec<(WindowId, Vec<bool>)> {
    let flags = glows(&rings.floating);
    assert_eq!(
        rings.spans.iter().map(|(_, len)| len).sum::<usize>(),
        flags.len(),
        "the spans cover the floating list exactly"
    );
    let mut at = 0;
    rings
        .spans
        .iter()
        .map(|&(id, len)| {
            let run = flags[at..at + len].to_vec();
            at += len;
            (id, run)
        })
        .collect()
}

#[test]
fn a_floating_windows_glow_ends_its_own_run() {
    for radius in [0, 12] {
        for focused in [2, 3] {
            let rings = rings(focused, radius);
            assert!(
                glows(&rings.tiled).iter().all(|&glow| !glow),
                "radius {radius}, focused {focused}: no glow under the strip"
            );
            let runs = runs(&rings);
            assert_eq!(
                runs.iter().map(|(id, _)| id.0).collect::<Vec<_>>(),
                [3, 2],
                "top of the floating stack first"
            );
            for (id, run) in runs {
                let lit = run.iter().filter(|&&glow| glow).count();
                if id.0 == focused {
                    assert_eq!(lit, 8, "radius {radius}: {id:?} carries the glow");
                    assert!(
                        run[run.len() - 8..].iter().all(|&glow| glow),
                        "radius {radius}: the glow is under {id:?}'s ring: {run:?}"
                    );
                } else {
                    assert_eq!(lit, 0, "radius {radius}: {id:?} is not focused: {run:?}");
                }
            }
        }
    }
}

/// What each element of a ring list is: a ring, the glow, or a shadow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ring,
    Glow,
    Shadow,
}

fn kinds(elements: &[Elements<PixmanRenderer>]) -> Vec<Kind> {
    elements
        .iter()
        .map(|element| match element {
            Elements::Glow(_) => Kind::Glow,
            Elements::Shadow(_) => Kind::Shadow,
            _ => Kind::Ring,
        })
        .collect()
}

#[test]
fn a_tiled_windows_shadow_closes_the_strips_rings_under_the_glow() {
    for radius in [0, 12] {
        let rings = rings_with(1, radius, WindowShadow::Soft);
        let tiled = kinds(&rings.tiled);
        let n = tiled.len();
        assert!(n > 16, "radius {radius}: rings, glow and shadow: {tiled:?}");
        assert!(
            tiled[n - 8..].iter().all(|&kind| kind == Kind::Shadow),
            "radius {radius}: the shadow is last, under the glow: {tiled:?}"
        );
        assert!(
            tiled[n - 16..n - 8].iter().all(|&kind| kind == Kind::Glow),
            "radius {radius}: the glow is right over it: {tiled:?}"
        );
        assert!(
            tiled[..n - 16].iter().all(|&kind| kind == Kind::Ring),
            "radius {radius}: only rings before: {tiled:?}"
        );
    }
}

#[test]
fn a_floating_windows_shadow_ends_its_own_run() {
    for radius in [0, 12] {
        for focused in [2, 3] {
            let rings = rings_with(focused, radius, WindowShadow::Deep);
            let flags = kinds(&rings.floating);
            assert_eq!(
                rings.spans.iter().map(|(_, len)| len).sum::<usize>(),
                flags.len(),
                "the spans cover the floating list exactly"
            );
            assert_eq!(
                kinds(&rings.tiled)
                    .iter()
                    .filter(|&&kind| kind == Kind::Shadow)
                    .count(),
                8,
                "radius {radius}: only the tiled window's shadow is under the strip"
            );
            let mut at = 0;
            for &(id, len) in &rings.spans {
                let run = &flags[at..at + len];
                at += len;
                assert!(
                    run.len() >= 8 && run[run.len() - 8..].iter().all(|&k| k == Kind::Shadow),
                    "radius {radius}: {id:?}'s shadow ends its run, under its ring: {run:?}"
                );
                assert_eq!(
                    run.iter().filter(|&&k| k == Kind::Shadow).count(),
                    8,
                    "radius {radius}: {id:?} carries its own shadow only"
                );
                if id.0 == focused {
                    assert!(
                        run[run.len() - 16..run.len() - 8]
                            .iter()
                            .all(|&k| k == Kind::Glow),
                        "radius {radius}: the glow sits over {id:?}'s shadow: {run:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn no_window_shadow_adds_no_element() {
    for radius in [0, 12] {
        let rings = rings_with(1, radius, WindowShadow::None);
        assert!(
            kinds(&rings.tiled)
                .iter()
                .chain(kinds(&rings.floating).iter())
                .all(|&kind| kind != Kind::Shadow),
            "radius {radius}"
        );
    }
}

/// Neither ring list grows past the room `ring_elements` reserves for it:
/// with a tiled window focused (its glow in the strip's list) and two
/// floating windows casting shadows, every list keeps the capacity it was
/// built with, so the frame allocates each list once and never again.
#[test]
fn shadows_and_the_glow_fit_the_room_reserved_for_them() {
    let rings_only = |elements: &[Elements<PixmanRenderer>]| {
        kinds(elements)
            .iter()
            .filter(|&&kind| kind == Kind::Ring)
            .count()
    };
    for radius in [0, 12] {
        for focused in [1, 2, 3] {
            for shadow in [WindowShadow::Soft, WindowShadow::Deep, WindowShadow::Glow] {
                let rings = rings_with(focused, radius, shadow);
                let tiled_room = rings_only(&rings.tiled) + GLOW_TILES + SHADOW_TILES;
                assert!(
                    rings.tiled.capacity() <= tiled_room,
                    "radius {radius}, focus {focused}, {shadow:?}: the strip's list grew to {} past its room {tiled_room}",
                    rings.tiled.capacity()
                );
                let floating_room = rings_only(&rings.floating) + GLOW_TILES + 2 * SHADOW_TILES;
                assert!(
                    rings.floating.capacity() <= floating_room,
                    "radius {radius}, focus {focused}, {shadow:?}: the floating list grew to {} past its room {floating_room}",
                    rings.floating.capacity()
                );
            }
        }
    }
}
