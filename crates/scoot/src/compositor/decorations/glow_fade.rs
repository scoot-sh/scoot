//! The ring glow through a look change's chrome cross-fade: every step is
//! a new ring color and strength, drawn from one scratch tile set repainted
//! in place at the untrimmed reach (`glow.rs`). Every step and the landing
//! must draw exactly what a fresh, non-fading render of the same appearance
//! draws, and every step must be in the frame's damage: each frame goes
//! through a real [`OutputDamageTracker`] at age 1 on pixman and is compared
//! pixel for pixel against a full repaint by a fresh `Decorations`.

use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::utils::Transform;

use super::glow_damage::{H, W, appearance, arrangement, at, gather, render, window_buffers};
use super::{Appearance, Color, Decorations};

const STEPS: u32 = 30;

/// Step `step` of a fade from a white ring glowing at 0.35 to an orange
/// one with no glow, the glow going out as the ring recolors.
fn step(step: u32) -> Appearance {
    let v = step as f32 / STEPS as f32;
    appearance(
        0.35 * (1.0 - v),
        Color::new(1.0, 1.0 - v * 0.5, 1.0 - v, 1.0),
    )
}

#[test]
fn every_fade_step_draws_a_fresh_render_and_is_in_the_damage() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let buffers = window_buffers();
    let arranged = arrangement(Some(1), 230);
    let mut decorations = Decorations::default();
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let first = gather(
        &mut decorations,
        &mut renderer,
        &arranged,
        &step(0),
        &buffers,
    );
    render(&mut tracker, &mut renderer, 0, &first);
    drop(first);

    let mut previous: Option<Vec<u8>> = None;
    for index in 1..=STEPS {
        // The last step is the landing frame: the fade is over.
        decorations.set_chrome_fading(index < STEPS);
        let appearance = step(index);
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arranged,
            &appearance,
            &buffers,
        );
        // Each frame renders into a fresh buffer, so at age 1 only what
        // the tracker damaged is drawn: a changed pixel left out of the
        // damage reads as clear.
        let tracked = render(&mut tracker, &mut renderer, 1, &elements);
        let drawn = render(
            &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
            &mut renderer,
            0,
            &elements,
        );
        drop(elements);
        let mut fresh = Decorations::default();
        let elements = gather(&mut fresh, &mut renderer, &arranged, &appearance, &buffers);
        let truth = render(
            &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
            &mut renderer,
            0,
            &elements,
        );
        let mut changed = 0;
        for y in 0..H {
            for x in 0..W {
                assert_eq!(
                    at(&drawn, x, y),
                    at(&truth, x, y),
                    "step {index}: ({x}, {y}) differs from a fresh render"
                );
                if previous
                    .as_ref()
                    .is_some_and(|before| at(before, x, y) != at(&truth, x, y))
                {
                    changed += 1;
                    assert_eq!(
                        at(&tracked, x, y),
                        at(&truth, x, y),
                        "step {index}: ({x}, {y}) changed but was not repainted"
                    );
                }
            }
        }
        assert!(
            previous.is_none() || changed > 0,
            "step {index}: the frame must change"
        );
        previous = Some(truth);
    }
    assert!(
        !decorations.glow.has_scratch(),
        "the glow went out: nothing is held"
    );
}
