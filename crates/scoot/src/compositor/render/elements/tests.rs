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
use crate::compositor::decorations::{Appearance, Decorations};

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
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let appearance = Appearance {
        focus_ring_width: 2,
        focus_ring_glow: 0.35,
        corner_radius: radius,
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
