//! The corner fringe through a look change's chrome cross-fade: every step
//! is a new ring color, and each window repaints its own fringe images in
//! place (same buffers, same textures, nothing cached) rather than painting
//! and caching a fresh set per step; the first pass after the fade puts the
//! window back on the shared cache at the landed color. Every step and the
//! landing must draw exactly what a fresh, non-fading render of the same
//! colors draws.

use std::sync::Arc;

use scoot_core::WindowId;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::memory::{
    MemoryRenderBuffer, MemoryRenderBufferRenderElement,
};
use smithay::backend::renderer::element::solid::SolidColorBuffer;
use smithay::backend::renderer::element::{Element, Id, Kind};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::utils::Transform;

use super::ring_damage::{H, W, appearance, arrangement, gather, render};
use super::{Appearance, Color, Decorations};
use crate::compositor::rounded::fringe::{FringeCache, FringeImages, FringeKey};
use crate::compositor::rounded::mask::CornerMask;

const RADIUS: i32 = 12;
const STEPS: u32 = 30;

/// The appearance at step `step` of a fade: both ring colors move every
/// step, the way `chrome_fade.rs` steps them.
fn step(step: u32) -> Appearance {
    let v = step as f32 / STEPS as f32;
    Appearance {
        focus_ring_active_color: Color::new(1.0 - v, 0.2, v, 1.0),
        focus_ring_inactive_color: Color::new(0.1, 1.0 - v * 0.5, 0.3, 1.0),
        ..appearance(RADIUS)
    }
}

fn buffers() -> [SolidColorBuffer; 2] {
    [
        SolidColorBuffer::new((140, 140), [0.0, 0.0, 1.0, 1.0]),
        SolidColorBuffer::new((140, 140), [1.0, 1.0, 1.0, 1.0]),
    ]
}

/// One image's pixels, read through the buffer's own render context (a
/// draw reporting no damage changes nothing).
fn pixels(image: &MemoryRenderBuffer) -> Vec<u8> {
    let mut out = Vec::new();
    image
        .clone()
        .render()
        .draw(|mem| {
            out.extend_from_slice(mem);
            Ok::<_, ()>(Vec::new())
        })
        .expect("a readable buffer");
    out
}

/// The buffer ids behind a window's four images, as an element built from
/// each reports them.
fn buffer_ids(renderer: &mut PixmanRenderer, images: &FringeImages) -> Vec<Id> {
    images
        .iter()
        .map(|image| {
            MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                (0.0, 0.0),
                image,
                None,
                None,
                None,
                Kind::Unspecified,
            )
            .expect("pixman imports memory")
            .id()
            .clone()
        })
        .collect()
}

/// A window's fringe key and images this frame.
fn fringe(decorations: &Decorations, window: u64) -> (FringeKey, FringeImages) {
    let entry = &decorations.painted[&WindowId(window)];
    (
        entry.fringe.key.expect("a painted ring keys its fringe"),
        Arc::clone(entry.images.as_ref().expect("an opaque ring fringes")),
    )
}

/// `images` hold exactly what a fresh paint of `key` holds.
fn assert_fresh(images: &FringeImages, key: FringeKey, what: &str) {
    let mask = CornerMask::new(key.radius, key.profile);
    let fresh = FringeCache::default().get(key, &mask).expect("in range");
    for (corner, (got, want)) in images.iter().zip(fresh.iter()).enumerate() {
        assert_eq!(pixels(got), pixels(want), "{what}: corner {corner}");
    }
}

#[test]
fn a_fades_frames_recolor_each_fringe_in_place_and_cache_nothing() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let windows = buffers();
    let arrangement = arrangement(Some(1));
    gather(
        &mut decorations,
        &mut renderer,
        &arrangement,
        &step(0),
        &windows,
    );
    assert_eq!(
        decorations.fringes.len(),
        2,
        "active and inactive, before the fade"
    );

    decorations.set_chrome_fading(true);
    let mut first: Vec<(FringeImages, Vec<Id>)> = Vec::new();
    for at in 1..STEPS {
        let shown = step(at);
        gather(
            &mut decorations,
            &mut renderer,
            &arrangement,
            &shown,
            &windows,
        );
        assert_eq!(
            decorations.fringes.len(),
            2,
            "step {at}: a fade step caches no fringe"
        );
        for window in [1, 2] {
            let (key, images) = fringe(&decorations, window);
            let ids = buffer_ids(&mut renderer, &images);
            match first.get((window - 1) as usize) {
                None => first.push((Arc::clone(&images), ids)),
                Some((images_then, ids_then)) => {
                    assert!(
                        Arc::ptr_eq(images_then, &images),
                        "step {at}, window {window}: the same image set"
                    );
                    assert_eq!(
                        ids_then, &ids,
                        "step {at}, window {window}: no new buffer id"
                    );
                }
            }
            assert_fresh(&images, key, &format!("step {at}, window {window}"));
        }
    }

    decorations.set_chrome_fading(false);
    let landed = step(STEPS);
    gather(
        &mut decorations,
        &mut renderer,
        &arrangement,
        &landed,
        &windows,
    );
    assert_eq!(
        decorations.fringes.len(),
        4,
        "the landed colors join the two from before; no step was kept"
    );
    for window in [1, 2] {
        let (key, images) = fringe(&decorations, window);
        assert!(
            decorations.painted[&WindowId(window)].own_fringe.is_none(),
            "window {window}: the fade's own images are dropped once it lands"
        );
        let mask = CornerMask::new(key.radius, key.profile);
        let cached = decorations.fringes.get(key, &mask).expect("in range");
        assert!(
            Arc::ptr_eq(&cached, &images),
            "window {window}: the landed fringe is the shared cached set"
        );
        assert_fresh(&images, key, &format!("landed, window {window}"));
    }
}

/// The step before the landing can round to the landed color's bytes, so the
/// fringe key does not change on the landing pass: the window must still go
/// back onto the shared cache.
#[test]
fn a_landing_at_the_last_steps_color_still_returns_to_the_cache() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let windows = buffers();
    let arrangement = arrangement(Some(1));
    let shown = step(STEPS);
    decorations.set_chrome_fading(true);
    gather(
        &mut decorations,
        &mut renderer,
        &arrangement,
        &shown,
        &windows,
    );
    let (_, fading) = fringe(&decorations, 1);
    decorations.set_chrome_fading(false);
    gather(
        &mut decorations,
        &mut renderer,
        &arrangement,
        &shown,
        &windows,
    );
    let (key, landed) = fringe(&decorations, 1);
    assert!(
        !Arc::ptr_eq(&fading, &landed),
        "off the window's own images"
    );
    assert!(decorations.painted[&WindowId(1)].own_fringe.is_none());
    let mask = CornerMask::new(key.radius, key.profile);
    let cached = decorations.fringes.get(key, &mask).expect("in range");
    assert!(Arc::ptr_eq(&cached, &landed));
    assert_eq!(decorations.fringes.len(), 2);
}

/// Every frame of a fade reads exactly what a fresh, non-fading session
/// draws at the same colors (both full repaints), and drawn through one
/// damage tracker at age 1 (the `--tty` dumb tier's real age) every pixel
/// that changed from the frame before is in the damage: the in-place
/// repaint reaches the textures and reports itself. Each frame is read back
/// from a fresh buffer, so a changed pixel left out of the damage reads as
/// clear and fails.
#[test]
fn every_fade_frame_draws_exactly_what_a_fresh_render_draws() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let windows = buffers();
    let arrangement = arrangement(Some(1));
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let full = |renderer: &mut PixmanRenderer, elements: &[_]| {
        render(
            &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
            renderer,
            0,
            elements,
        )
        .1
    };
    let mut previous: Option<Vec<u8>> = None;
    for at in 0..=STEPS {
        // Step 0 is the frame before the fade, the last the landing.
        decorations.set_chrome_fading(at > 0 && at < STEPS);
        let shown = step(at);
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement,
            &shown,
            &windows,
        );
        let drawn = full(&mut renderer, &elements);

        let mut fresh = Decorations::default();
        let truth_elements = gather(&mut fresh, &mut renderer, &arrangement, &shown, &windows);
        let truth = full(&mut renderer, &truth_elements);
        assert!(
            drawn == truth,
            "step {at}: the frame differs from a fresh render"
        );

        let age = if at == 0 { 0 } else { 1 };
        let (_, tracked) = render(&mut tracker, &mut renderer, age, &elements);
        if let Some(before) = &previous {
            let mut changed = 0;
            for (index, ((was, now), got)) in before
                .as_chunks::<4>()
                .0
                .iter()
                .zip(truth.as_chunks::<4>().0.iter())
                .zip(tracked.as_chunks::<4>().0.iter())
                .enumerate()
            {
                if was != now {
                    changed += 1;
                    assert_eq!(
                        got,
                        now,
                        "step {at}: pixel ({}, {}) changed but was not repainted",
                        index as i32 % W,
                        index as i32 / W
                    );
                }
            }
            assert!(changed > 0, "step {at}: the frame must change");
        }
        previous = Some(truth);
    }
}
