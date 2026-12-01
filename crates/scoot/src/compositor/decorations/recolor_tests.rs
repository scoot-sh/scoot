//! A ring color change on a damage-tracked path (focus moving, a look
//! change's chrome cross-fade stepping): the damage is the recolored rings
//! and nothing else, on the square and the painted (rounded) path alike,
//! and the painted path recolors its strips in place (same element ids, so
//! no new buffer or texture per step). Driven through a real
//! [`OutputDamageTracker`] at buffer age 1, the `--tty` dumb tier's real
//! age; `--headless` and `--nested` pass age 0 and repaint fully anyway.

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::{Element, Id};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::utils::{CommitCounter, DamageSet, OpaqueRegions};
use smithay::utils::{Buffer as BufferSpace, Physical, Rectangle, Scale, Transform};

use super::{Appearance, Color, Decorations, RingElement};

const SCREEN: Rect = Rect::new(0, 0, 1200, 800);
const A: Rect = Rect::new(100, 100, 300, 250);
const B: Rect = Rect::new(600, 100, 300, 250);
const RING: i32 = 4;

/// The two ring element kinds as one [`Element`], so one tracker sees a
/// frame's whole ring list.
struct Ring(RingElement<PixmanRenderer>);

impl Element for Ring {
    fn id(&self) -> &Id {
        match &self.0 {
            RingElement::Rect(bar) => bar.id(),
            RingElement::Painted(strip) => strip.id(),
        }
    }

    fn current_commit(&self) -> CommitCounter {
        match &self.0 {
            RingElement::Rect(bar) => bar.current_commit(),
            RingElement::Painted(strip) => strip.current_commit(),
        }
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        match &self.0 {
            RingElement::Rect(bar) => bar.src(),
            RingElement::Painted(strip) => strip.src(),
        }
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        match &self.0 {
            RingElement::Rect(bar) => bar.geometry(scale),
            RingElement::Painted(strip) => strip.geometry(scale),
        }
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        match &self.0 {
            RingElement::Rect(bar) => bar.damage_since(scale, commit),
            RingElement::Painted(strip) => strip.damage_since(scale, commit),
        }
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        match &self.0 {
            RingElement::Rect(bar) => bar.opaque_regions(scale),
            RingElement::Painted(strip) => strip.opaque_regions(scale),
        }
    }
}

fn placement(id: u64, rect: Rect) -> Placement {
    Placement {
        id: WindowId(id),
        output: OutputId(1),
        rect,
        visible: true,
        fullscreen: false,
        maximized: false,
        floating: false,
        requested: Some(rect.size()),
    }
}

fn arrangement(focused: u64) -> Arrangement {
    Arrangement {
        placements: vec![placement(1, A), placement(2, B)],
        focused: Some(WindowId(focused)),
        focused_output: Some(OutputId(1)),
    }
}

fn appearance(radius: i32, active: Color) -> Appearance {
    Appearance {
        focus_ring_width: RING,
        corner_radius: radius,
        focus_ring_active_color: active,
        ..Appearance::default()
    }
}

/// One frame's ring elements: the painted path for a radius, else the
/// square one.
fn frame(
    decorations: &mut Decorations,
    renderer: &mut PixmanRenderer,
    appearance: &Appearance,
    focused: u64,
) -> Vec<Ring> {
    let arrangement = arrangement(focused);
    let drawn = |placement: &Placement| placement.rect;
    if appearance.corner_radius > 0 {
        decorations
            .elements_rounded(
                &arrangement,
                appearance,
                OutputId(1),
                SCREEN,
                1.0,
                drawn,
                renderer,
                |_| None,
            )
            .into_iter()
            .map(Ring)
            .collect()
    } else {
        decorations
            .elements(
                &arrangement,
                appearance,
                OutputId(1),
                SCREEN,
                1.0,
                drawn,
                |_| None,
            )
            .into_iter()
            .map(|bar| Ring(RingElement::Rect(bar)))
            .collect()
    }
}

/// The window's rect grown by the ring: everything its ring may damage.
fn ringed(rect: Rect) -> Rectangle<i32, Physical> {
    Rectangle::new(
        (rect.x - RING, rect.y - RING).into(),
        (rect.w + 2 * RING, rect.h + 2 * RING).into(),
    )
}

fn inside(rect: &Rectangle<i32, Physical>, bound: Rectangle<i32, Physical>) -> bool {
    rect.loc.x >= bound.loc.x
        && rect.loc.y >= bound.loc.y
        && rect.loc.x + rect.size.w <= bound.loc.x + bound.size.w
        && rect.loc.y + rect.size.h <= bound.loc.y + bound.size.h
}

/// No damaged pixel inside a window's body. The square ring sits wholly
/// outside the window; a painted strip also covers the window's top or
/// bottom `radius + ring` rows (its arcs reach behind the cut corners, and
/// the strip is damaged whole), so on that path the body is the window
/// less those rows.
fn clear_of(rect: &Rectangle<i32, Physical>, window: Rect, radius: i32) -> bool {
    let inset = if radius > 0 { radius + RING } else { 0 };
    let body = Rectangle::<i32, Physical>::new(
        (window.x, window.y + inset).into(),
        (window.w, window.h - 2 * inset).into(),
    );
    rect.intersection(body).is_none()
}

fn tracked(radius: i32) -> (Decorations, PixmanRenderer, OutputDamageTracker) {
    let mut decorations = Decorations::default();
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut tracker = OutputDamageTracker::new((SCREEN.w, SCREEN.h), 1.0, Transform::Normal);
    let warm = appearance(radius, Color::new(0.9, 0.5, 0.2, 1.0));
    let elements = frame(&mut decorations, &mut renderer, &warm, 1);
    let (first, _) = tracker.damage_output(0, &elements).expect("a mode");
    assert!(first.is_some(), "the first frame paints whole");
    let elements = frame(&mut decorations, &mut renderer, &warm, 1);
    let (steady, _) = tracker.damage_output(1, &elements).expect("a mode");
    assert_eq!(steady.cloned(), None, "a steady ring damages nothing");
    (decorations, renderer, tracker)
}

#[test]
fn a_ring_color_step_damages_only_the_focused_ring() {
    for radius in [0, 12] {
        let (mut decorations, mut renderer, mut tracker) = tracked(radius);
        let warm = appearance(radius, Color::new(0.9, 0.5, 0.2, 1.0));
        let elements = frame(&mut decorations, &mut renderer, &warm, 1);
        let before: Vec<Id> = elements.iter().map(|ring| ring.id().clone()).collect();
        assert_eq!(
            tracker
                .damage_output(1, &elements)
                .expect("a mode")
                .0
                .cloned(),
            None
        );
        drop(elements);

        // One cross-fade step: the active color moves, nothing else.
        let step = appearance(radius, Color::new(0.6, 0.5, 0.5, 1.0));
        let elements = frame(&mut decorations, &mut renderer, &step, 1);
        let after: Vec<Id> = elements.iter().map(|ring| ring.id().clone()).collect();
        assert_eq!(
            before, after,
            "radius {radius}: the rings keep their element ids"
        );
        let damage = tracker
            .damage_output(1, &elements)
            .expect("a mode")
            .0
            .cloned()
            .unwrap_or_else(|| panic!("radius {radius}: a recolor must damage the ring"));
        for rect in &damage {
            assert!(
                inside(rect, ringed(A)) && clear_of(rect, A, radius),
                "radius {radius}: {rect:?} is not the focused window's ring"
            );
        }
        // And it covers the ring itself: a pixel on its top and its bottom
        // edge (on the painted path, inside the strips recolored in place,
        // which must report their own damage: the side bars' would not
        // reach these rows).
        let centre = A.x + A.w / 2;
        for (edge, y) in [("top", A.y - RING / 2), ("bottom", A.y + A.h + RING / 2)] {
            let pixel = Rectangle::<i32, Physical>::new((centre, y).into(), (1, 1).into());
            assert!(
                damage.iter().any(|rect| rect.contains_rect(pixel)),
                "radius {radius}: the ring's {edge} edge is not damaged: {damage:?}"
            );
        }
    }
}

#[test]
fn a_focus_change_damages_both_rings_and_no_window_content() {
    for radius in [0, 12] {
        let (mut decorations, mut renderer, mut tracker) = tracked(radius);
        let warm = appearance(radius, Color::new(0.9, 0.5, 0.2, 1.0));
        let elements = frame(&mut decorations, &mut renderer, &warm, 2);
        let damage = tracker
            .damage_output(1, &elements)
            .expect("a mode")
            .0
            .cloned()
            .unwrap_or_else(|| panic!("radius {radius}: a focus change must damage"));
        let (mut on_a, mut on_b) = (false, false);
        for rect in &damage {
            assert!(
                clear_of(rect, A, radius) && clear_of(rect, B, radius),
                "radius {radius}: {rect:?}"
            );
            on_a |= inside(rect, ringed(A));
            on_b |= inside(rect, ringed(B));
            assert!(
                inside(rect, ringed(A)) || inside(rect, ringed(B)),
                "radius {radius}: {rect:?} is neither ring"
            );
        }
        assert!(
            on_a && on_b,
            "radius {radius}: both rings repaint: {damage:?}"
        );
    }
}
