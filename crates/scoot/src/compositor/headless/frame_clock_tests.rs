//! The render loop's one frame clock: an animation dropped after a frame is
//! dropped at the moment that frame drew it.
//!
//! `State::render_at` takes the frame's `now` so these tests can draw a frame
//! at one moment while the wall clock is already past the animation's end:
//! exactly the interleaving where the frame draws an animation mid-flight and
//! the animation ends before the loop's upkeep looks at it. Each animation is
//! backdated so that, by the wall clock, it ended a second ago; the frame
//! clock alone decides whether it is still in flight. No sleeps.
//!
//! The pixel-level pins for the open fade live beside its real client, in
//! `animation/fade_close_tests.rs`; the swipe settle's in `gesture/tests.rs`.

use std::time::{Duration, Instant};

use scoot_core::{OutputId, WindowId};

use super::add_output;
use crate::compositor::animation::{Easing, Slide, ViewportSlide};
use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::Harness;

type Fixture = Harness<(), ()>;

const CANVAS: i32 = 200;

const DURATION: Duration = Duration::from_millis(200);

/// A start that, by the wall clock, ended a second ago.
fn ended_by_the_wall_clock() -> Instant {
    Instant::now()
        .checked_sub(DURATION + Duration::from_secs(1))
        .expect("an instant that far back")
}

fn fixture() -> Fixture {
    let mut fixture = Fixture::headless(Appearance::default(), CANVAS);
    fixture.state.animation.enabled = true;
    fixture.state.animation.duration = DURATION;
    fixture
}

fn slide(start: Instant) -> Slide {
    Slide {
        id: WindowId(1),
        from_x: 0,
        to_x: 100,
        from_y: 0,
        to_y: 0,
        start,
        duration: DURATION,
        easing: Easing::default(),
    }
}

fn viewport_slide(output: OutputId, start: Instant) -> ViewportSlide {
    ViewportSlide {
        output,
        from_x: CANVAS,
        start,
        duration: DURATION,
        easing: Easing::default(),
    }
}

/// Draws one frame at `now` without asking for it, the way the frame timer
/// does: a frame nothing owes is not drawn.
fn frame_timer_tick(fixture: &mut Fixture, now: Instant) {
    fixture.state.render_at(now);
}

#[test]
fn a_slide_that_ends_between_draw_and_upkeep_still_gets_its_landed_frame() {
    let mut fixture = fixture();
    let start = ended_by_the_wall_clock();
    fixture.state.slides.push(slide(start));
    fixture.state.request_render();
    fixture.state.render_at(start + DURATION / 2);
    assert_eq!(
        fixture.state.slides.len(),
        1,
        "a slide the frame drew mid-flight must not be dropped by a later clock"
    );
    assert!(
        fixture.state.needs_render,
        "a slide drawn mid-flight must owe the frame that lands it"
    );
    frame_timer_tick(&mut fixture, start + DURATION);
    assert!(fixture.state.slides.is_empty(), "the landed frame drops it");
    assert!(
        !fixture.state.needs_render,
        "and the compositor idles after it"
    );
}

#[test]
fn a_slide_already_over_when_drawn_lands_in_that_frame_and_idles() {
    let mut fixture = fixture();
    let start = ended_by_the_wall_clock();
    fixture.state.slides.push(slide(start));
    fixture.state.request_render();
    fixture
        .state
        .render_at(start + DURATION + Duration::from_millis(1));
    assert!(fixture.state.slides.is_empty());
    assert!(
        !fixture.state.needs_render,
        "a frame that drew the landed slide owes no other"
    );
}

#[test]
fn a_workspace_slide_that_ends_between_draw_and_upkeep_still_gets_its_landed_frame() {
    let mut fixture = fixture();
    let output = fixture.state.outputs.primary_id().expect("an output");
    let start = ended_by_the_wall_clock();
    fixture
        .state
        .viewport_slides
        .push(viewport_slide(output, start));
    fixture.state.request_render();
    fixture.state.render_at(start + DURATION / 2);
    assert_eq!(fixture.state.viewport_slides.len(), 1);
    assert!(fixture.state.needs_render);
    frame_timer_tick(&mut fixture, start + DURATION);
    assert!(fixture.state.viewport_slides.is_empty());
    assert!(!fixture.state.needs_render);
}

#[test]
fn a_workspace_slide_on_the_last_output_drawn_still_gets_its_landed_frame() {
    // Two outputs, the slide on the one drawn last: every output of the frame
    // and the upkeep after it share one clock, so drawing a second output
    // first never moves the moment the slide is judged at.
    let mut fixture = fixture();
    add_output(&mut fixture.state, "HEADLESS-2", CANVAS, CANVAS).expect("a second output");
    let second = fixture
        .state
        .outputs
        .at(1)
        .map(|(id, _)| id)
        .expect("the second output");
    let start = ended_by_the_wall_clock();
    fixture
        .state
        .viewport_slides
        .push(viewport_slide(second, start));
    fixture.state.request_render();
    fixture.state.render_at(start + DURATION / 2);
    assert_eq!(fixture.state.viewport_slides.len(), 1);
    assert!(fixture.state.needs_render);
    frame_timer_tick(&mut fixture, start + DURATION);
    assert!(fixture.state.viewport_slides.is_empty());
    assert!(!fixture.state.needs_render);
}
