//! The field's motion on the lock: the look's curve, the failure shake,
//! the spinner, reduced motion, and frames that allocate nothing.

use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{Avatar, FieldClock, MessageLine, PasswordEntry};
use scootui::motion::Curve;
use scootui::paint::Canvas;
use scootui::surface::auth::{BUSY_DELAY_MS, SHAKE};
use scootui::text::Text;

use super::*;
use crate::auth::policy::{Progress, UiState};
use crate::layout::{self, Rect, Side};
use crate::look::Look;

const W: u32 = 1920;
const H: u32 = 1080;
const FAILED_STATE: UiState = UiState::Failed { failures: 1 };
const CHECKING: UiState = UiState::Checking {
    progress: Progress::Working,
};

fn test_text() -> Text {
    let path =
        std::env::temp_dir().join(format!("scootlock-motion-font-{}.ttf", std::process::id()));
    static WRITTEN: std::sync::Once = std::sync::Once::new();
    WRITTEN.call_once(|| std::fs::write(&path, scootui::testfont::build()).unwrap());
    scootui::font::text(Some(&path), &[]).unwrap()
}

fn look_with(motion: Curve) -> Look {
    Look {
        motion,
        bounce: 0.15,
        ..Look::default()
    }
}

/// The field through a clock: typing until 1000 ms, then `state`, painted
/// `elapsed` ms into it. Returns the scene, the card, and the wake.
fn moved(
    look: &Look,
    text: &mut Text,
    state: UiState,
    elapsed: u32,
) -> (Vec<u8>, layout::Card, Option<u32>) {
    let l = layout::layout(W, H, 1, Side::Left, true);
    let card = l.card.unwrap();
    let kit = Kit::new(look, true, 1, &card);
    let mut store = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut store[..]);
    let mut line = MessageLine::new(LOCK_MESSAGE);
    show_row(&mut line, 0, Row::Empty);
    line.observe(1);
    let mut clock = FieldClock::new();
    let view = |state, elapsed_ms| FieldView {
        elapsed_ms,
        reduced_motion: look.reduced_motion(),
        ..field_view(state, false, None)
    };
    entry.insert_text("xxxx");
    let mut typing = CardContent {
        name: "Ada",
        entry: &entry,
        field: view(UiState::Typing, 0),
        message: &line,
    };
    observe_field(&mut clock, 0, text, &card, &mut typing, &kit);
    if !matches!(state, UiState::Checking { .. }) {
        entry.clear();
    }
    entry.set_disabled(matches!(state, UiState::Checking { .. }));
    let mut content = CardContent {
        name: "Ada",
        entry: &entry,
        field: view(state, 0),
        message: &line,
    };
    // The state lands at 1000 ms; frames follow every 10 ms.
    let mut wake = observe_field(&mut clock, 1000, text, &card, &mut content, &kit);
    let mut at = 0;
    while at < elapsed {
        at = (at + 10).min(elapsed);
        content.field = view(state, at);
        wake = observe_field(&mut clock, 1000 + at, text, &card, &mut content, &kit);
    }
    let mut scene = vec![0u8; (W * H * 4) as usize];
    let mut canvas = Canvas::new(&mut scene, W, H).unwrap();
    let avatar = Avatar::new("ada", "Ada");
    paint_card(
        &mut canvas,
        Some(text),
        look,
        &card,
        &content,
        &kit,
        &avatar,
    );
    (scene, card, wake)
}

/// Every pixel painted outside `rect`.
fn outside(scene: &[u8], rect: Rect) -> usize {
    let mut count = 0;
    for y in 0..H {
        for x in 0..W {
            let inside = x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom();
            let at = ((y * W + x) * 4) as usize;
            if !inside && scene[at..at + 3] != [0, 0, 0] {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn the_field_moves_on_the_looks_curve_as_the_lab_does() {
    let spring = field_style(&look_with(Curve::Spring), true);
    assert_eq!(spring.curve, Curve::Spring);
    assert_eq!(spring.bounce, 0.15);
    // `ease-out`, and `none` (reduced: its few fades are ease-out too).
    for curve in [Curve::EaseOut, Curve::None] {
        assert_eq!(field_style(&look_with(curve), true).curve, Curve::EaseOut);
    }
    assert!(look_with(Curve::None).reduced_motion());
    assert!(!look_with(Curve::EaseOut).reduced_motion());
    assert!(!Look::default().reduced_motion(), "afterglow moves");
}

#[test]
fn a_failure_shakes_the_field_then_it_rests_where_it_was() {
    let look = look_with(Curve::Spring);
    let mut text = test_text();
    let (rest, card, wake) = moved(&look, &mut text, FAILED_STATE, 2000);
    assert_eq!(wake, None, "at rest once the shake is over");
    let mut shook = 0;
    for elapsed in (10..SHAKE.ms).step_by(30) {
        let (scene, _, wake) = moved(&look, &mut text, FAILED_STATE, elapsed);
        assert_eq!(wake, Some(0), "{elapsed} ms: the next frame is due");
        shook += usize::from(scene != rest);
        // The card's region holds every offset of the shake.
        assert_eq!(outside(&scene, card.rect), 0, "{elapsed} ms");
    }
    assert!(shook >= 8, "the field moved in {shook} of 12 frames");
}

#[test]
fn a_check_turns_the_spinner_after_its_delay() {
    let look = look_with(Curve::Spring);
    let mut text = test_text();
    let (quiet, _, wake) = moved(&look, &mut text, CHECKING, 100);
    let left = wake.expect("a wake before the spinner shows");
    assert!(left > 0 && left <= BUSY_DELAY_MS - 100 + 16, "{left}");
    let (early, _, _) = moved(&look, &mut text, CHECKING, 200);
    assert_eq!(quiet, early, "nothing turns before the delay");
    let (a, _, wake) = moved(&look, &mut text, CHECKING, 400);
    assert!(wake.is_some_and(|ms| ms <= 34), "the spinner's next step");
    let (b, _, _) = moved(&look, &mut text, CHECKING, 600);
    assert_ne!(quiet, a, "the spinner shows");
    assert_ne!(a, b, "the spinner turns");
}

#[test]
fn reduced_motion_neither_shakes_nor_spins() {
    let look = look_with(Curve::None);
    let mut text = test_text();
    let (rest, _, wake) = moved(&look, &mut text, FAILED_STATE, 2000);
    assert_eq!(wake, None);
    for elapsed in (10..SHAKE.ms).step_by(50) {
        let (scene, _, wake) = moved(&look, &mut text, FAILED_STATE, elapsed + 120);
        assert!(scene == rest, "{elapsed} ms: no shake");
        assert_eq!(wake, None, "{elapsed} ms: nothing to draw");
    }
    let (quiet, _, _) = moved(&look, &mut text, CHECKING, 200);
    let (late, _, wake) = moved(&look, &mut text, CHECKING, 600);
    assert!(quiet == late, "no spinner");
    assert_eq!(wake, None, "no spinner steps to wake for");
}

#[test]
fn a_moving_field_frame_allocates_nothing_after_warm_up() {
    let look = look_with(Curve::Spring);
    let mut text = test_text();
    let l = layout::layout(W, H, 1, Side::Left, true);
    let card = l.card.unwrap();
    let kit = Kit::new(&look, true, 1, &card);
    let avatar = Avatar::new("ada", "Ada");
    let mut scene = vec![0u8; (W * H * 4) as usize];
    let mut store = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut store[..]);
    entry.insert_text("xxxx");
    entry.set_disabled(true);
    let mut line = MessageLine::new(LOCK_MESSAGE);
    let mut clock = FieldClock::new();
    let mut frame =
        |now: u32, state: UiState, elapsed_ms: u32, entry: &PasswordEntry<&mut [u8]>| {
            show_row(&mut line, now, row_for(state, false, None));
            line.observe(now);
            let mut content = CardContent {
                name: "Ada",
                entry,
                field: FieldView {
                    elapsed_ms,
                    ..field_view(state, false, None)
                },
                message: &line,
            };
            observe_field(&mut clock, now, &mut text, &card, &mut content, &kit);
            let mut canvas = Canvas::new(&mut scene, W, H).unwrap();
            paint_card(
                &mut canvas,
                Some(&mut text),
                &look,
                &card,
                &content,
                &kit,
                &avatar,
            );
        };
    // Warm every glyph and line both states draw.
    for at in (0..1200).step_by(16) {
        frame(at, CHECKING, at, &entry);
    }
    entry.clear();
    entry.set_disabled(false);
    for at in (0..SHAKE.ms).step_by(16) {
        frame(1200 + at, FAILED_STATE, at, &entry);
    }
    entry.insert_text("xxxx");
    entry.set_disabled(true);
    let ((), count) = scootbg_mem::count_allocations(|| {
        for at in (0..900).step_by(16) {
            frame(2000 + at, CHECKING, at, &entry);
        }
    });
    assert_eq!(count, 0, "a spinner frame allocated");
    entry.clear();
    entry.set_disabled(false);
    let ((), count) = scootbg_mem::count_allocations(|| {
        for at in (0..SHAKE.ms).step_by(16) {
            frame(3000 + at, FAILED_STATE, at, &entry);
        }
    });
    assert_eq!(count, 0, "a shake frame allocated");
}
