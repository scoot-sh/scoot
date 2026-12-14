//! The maths the field and the controls share: one spinner step for both,
//! one rect grow for every ring and damage box, and the focus ring's fade.

use super::button::busy_turn;
use super::field::spinner_turn;
use super::field_tests::{BACKDROP, afterglow, linen};
use super::maths::{grow, grown, spinner_frames, spun_turn};
use super::ring::FocusRing;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{BUSY_DELAY_MS, BUSY_STOP_MS, SPINNER_FPS, SPINNER_REV_MS};

#[test]
fn the_field_and_a_button_show_the_same_turn_the_same_time_into_spinning() {
    for spun in 0..BUSY_STOP_MS - BUSY_DELAY_MS {
        let turn = spun_turn(spun);
        assert_eq!(busy_turn(spun, false), turn, "the button at {spun} ms");
        assert_eq!(
            spinner_turn(BUSY_DELAY_MS + spun),
            Some(turn),
            "the field at {spun} ms"
        );
    }
}

#[test]
fn the_spinner_steps_at_its_frame_rate_one_turn_per_revolution() {
    let frames = spinner_frames();
    assert_eq!(frames, (SPINNER_REV_MS * SPINNER_FPS).div_ceil(1000));
    assert_eq!(spun_turn(0), 0.0);
    assert_eq!(spun_turn(SPINNER_REV_MS), 0.0, "a whole turn is back at 0");
    let mut seen: Vec<f32> = (0..SPINNER_REV_MS).map(spun_turn).collect();
    seen.dedup();
    assert_eq!(seen.len(), frames as usize, "one picture per frame");
    assert!(seen.iter().all(|turn| (0.0..360.0).contains(turn)));
    // Hours in, the step neither overflows nor leaves the circle.
    assert!((0.0..360.0).contains(&spun_turn(u32::MAX)));
}

#[test]
fn the_spinners_keep_their_own_start_and_stop() {
    // The field waits out its delay; a button was pressed and spins at once.
    assert_eq!(spinner_turn(BUSY_DELAY_MS - 1), None);
    assert_eq!(busy_turn(0, false), 0.0);
    assert_ne!(busy_turn(SPINNER_REV_MS / 2, false), 0.0);
    // Both hold the static arc from the stop, and the button under reduced
    // motion.
    assert_eq!(spinner_turn(BUSY_STOP_MS), Some(0.0));
    assert_eq!(busy_turn(BUSY_STOP_MS, false), 0.0);
    assert_eq!(busy_turn(SPINNER_REV_MS / 2, true), 0.0);
}

#[test]
fn a_rect_grows_alike_on_every_side_and_stops_at_the_origin() {
    let rect = Rect {
        x: 10,
        y: 20,
        width: 30,
        height: 40,
    };
    let by = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    assert_eq!(grow(rect, 4), by(6, 16, 38, 48));
    assert_eq!(grow(rect, 4), grown(rect, (4, 4, 4, 4)));
    assert_eq!(grown(rect, (1, 2, 3, 4)), by(9, 18, 34, 46));
    // Past the origin the box stops there; its far edges still move out.
    assert_eq!(grow(rect, 15), by(0, 5, 55, 70));
    assert_eq!(grow(rect, 0), rect);
    // At the far end of u32 the edges saturate instead of overflowing.
    let far = by(u32::MAX - 2, u32::MAX - 2, 2, 2);
    assert_eq!(grow(far, 10), by(u32::MAX - 12, u32::MAX - 12, 12, 12));
}

const W: u32 = 160;
const H: u32 = 90;

fn washed() -> Vec<u8> {
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    Canvas::new(&mut pixels, W, H)
        .unwrap()
        .fill_rect(Span { x: 0, width: W }, 0, H, BACKDROP);
    pixels
}

const CONTROL: Rect = Rect {
    x: 30,
    y: 25,
    width: 100,
    height: 40,
};

#[test]
fn a_focus_ring_faded_in_fully_draws_what_paint_draws() {
    for style in [afterglow(), linen()] {
        for scale in [1.0, 1.5] {
            let ring = FocusRing {
                tone: style.accent,
                gap: style.surface,
                gap_alpha: 230,
            };
            let (mut painted, mut faded) = (washed(), washed());
            ring.paint(
                &mut Canvas::new(&mut painted, W, H).unwrap(),
                CONTROL,
                20,
                &style,
                scale,
            );
            ring.paint_faded(
                &mut Canvas::new(&mut faded, W, H).unwrap(),
                CONTROL,
                20,
                &style,
                scale,
                255,
            );
            assert!(painted != washed(), "the ring draws");
            assert!(painted == faded, "full fade is the plain paint");
        }
    }
}

#[test]
fn a_focus_ring_faded_out_draws_nothing_and_halfway_draws_lighter() {
    let style = afterglow();
    let ring = FocusRing {
        tone: style.accent,
        gap: style.surface,
        gap_alpha: 255,
    };
    let draw = |alpha| {
        let mut pixels = washed();
        ring.paint_faded(
            &mut Canvas::new(&mut pixels, W, H).unwrap(),
            CONTROL,
            20,
            &style,
            1.0,
            alpha,
        );
        pixels
    };
    assert!(draw(0) == washed(), "faded out: untouched");
    // The ring's middle row, left side: past the 2 px gap, in the 2 px band.
    let at = |pixels: &[u8]| {
        let i = (((CONTROL.y + CONTROL.height / 2) * W + CONTROL.x - 3) * 4) as usize;
        [pixels[i + 2], pixels[i + 1], pixels[i]]
    };
    let (half, full) = (at(&draw(128)), at(&draw(255)));
    let back = [BACKDROP.r, BACKDROP.g, BACKDROP.b];
    let accent = [style.accent.r, style.accent.g, style.accent.b];
    assert_eq!(full, accent, "the band at full is the tone");
    for k in 0..3 {
        let (lo, hi) = (back[k].min(accent[k]), back[k].max(accent[k]));
        assert!(
            half[k] > lo && half[k] < hi,
            "halfway lies between the backdrop and the tone: {half:?}"
        );
    }
}
