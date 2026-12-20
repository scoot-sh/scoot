//! The field's tweens: their lengths, curves and reversals on the
//! caller's clock, the dots scaling in, ⇪'s fade, the layout hint's four
//! seconds; and, frame by frame through a whole session at fractional
//! scales, that every pixel that changes lies inside the clock's damage
//! and that a frame the clock calls idle changes nothing.

use scootbg_mem::count_allocations;

use super::field::{FieldPainter, FieldStyle, FieldView, MaskState, PasswordFieldState, RowShare};
use super::field_motion::{FieldClock, FieldFrame, FieldMotion};
use super::field_tests::{BACKDROP, afterglow, linen, text, view};
use super::password::PasswordEntry;
use crate::motion::Curve;
use crate::paint::{Canvas, Span};
use crate::surface::auth::{
    BUSY_DELAY_MS, DOT_MS, LAYOUT_HINT_MS, MESSAGE_OUT_MS, REDUCED_MS, REST_MS, REVEAL_MS,
};
use crate::text::Text;

/// A canvas with room for the label above the field and the row under it.
const W: u32 = 460;
const H: u32 = 200;
const X: u32 = 40;
const Y: u32 = 64;

fn spring() -> FieldStyle {
    FieldStyle {
        curve: Curve::Spring,
        bounce: 1.0,
        ..afterglow()
    }
}

fn mask(chars: usize) -> MaskState {
    MaskState::new(chars, chars, false)
}

/// Observes `view` over `chars` at `now` with a painter of `style`.
fn observe(
    clock: &mut FieldClock,
    style: FieldStyle,
    now: u32,
    view: &FieldView<'_>,
    chars: usize,
) -> FieldFrame {
    let painter = FieldPainter::new(style, 1.0);
    clock.observe(&painter, now, view, mask(chars), (X, Y))
}

#[test]
fn the_reveal_runs_its_length_on_the_looks_curve_and_the_return_eases_out() {
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    let first = observe(&mut clock, spring(), 1000, &idle, 0);
    // The first frame starts settled: the field appears as it is.
    assert_eq!(first.motion, FieldMotion::SETTLED);
    assert_eq!(first.wake_ms, None);
    let start = observe(&mut clock, spring(), 2000, &typing, 1);
    assert_eq!(start.motion.reveal, Some(0.0));
    assert_eq!(start.wake_ms, Some(0));
    // The spring overshoots on its way in, and lands on time.
    let peak = (0..REVEAL_MS)
        .step_by(5)
        .filter_map(|ms| {
            observe(&mut clock, spring(), 2000 + ms, &typing, 1)
                .motion
                .reveal
        })
        .fold(0.0f32, f32::max);
    assert!(peak > 1.05 && peak < 1.1, "{peak}");
    assert_eq!(
        observe(&mut clock, spring(), 2000 + REVEAL_MS, &typing, 1)
            .motion
            .reveal,
        None
    );
    // Back to rest: 150 ms, ease-out (no overshoot below 0).
    let back = observe(&mut clock, spring(), 3000, &idle, 0);
    assert_eq!(back.motion.reveal, Some(1.0));
    let mid = observe(&mut clock, spring(), 3000 + REST_MS / 2, &idle, 0);
    let level = mid.motion.reveal.unwrap();
    // Ease-out cubic at half way: 1 − 0.875.
    assert!((level - 0.125).abs() < 0.01, "{level}");
    for ms in (0..REST_MS).step_by(5) {
        let level = observe(&mut clock, spring(), 3000 + ms, &idle, 0)
            .motion
            .reveal
            .unwrap();
        assert!((0.0..=1.0).contains(&level), "{ms}: {level}");
    }
    assert_eq!(
        observe(&mut clock, spring(), 3000 + REST_MS, &idle, 0)
            .motion
            .reveal,
        None
    );
}

/// A frame stamped a little before the tween it follows began (two
/// clocks read out of order) is the tween's start, never its end.
#[test]
fn a_frame_stamped_before_a_tween_is_its_start() {
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, spring(), 1000, &idle, 0);
    observe(&mut clock, spring(), 2000, &typing, 1);
    let early = observe(&mut clock, spring(), 1999, &typing, 1);
    assert_eq!(early.motion.reveal, Some(0.0));
    assert_eq!(early.wake_ms, Some(0));
}

/// Weeks without a frame (the outputs asleep mid-tween) land the tween:
/// the next frame is settled and asks for no other.
#[test]
fn weeks_without_a_frame_land_a_tween() {
    const DAYS_25: u32 = 25 * 86_400_000;
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, spring(), 1000, &idle, 0);
    observe(&mut clock, spring(), 2000, &typing, 1);
    let late = observe(&mut clock, spring(), 2000 + DAYS_25, &typing, 1);
    assert_eq!(late.motion, FieldMotion::SETTLED);
    assert_eq!(late.wake_ms, None);
}

#[test]
fn reduced_motion_eases_out_within_its_bound() {
    let mut idle = view(PasswordFieldState::Idle);
    idle.reduced_motion = true;
    let typing = FieldView {
        state: PasswordFieldState::Typing,
        ..idle
    };
    let mut clock = FieldClock::new();
    observe(&mut clock, spring(), 0, &idle, 0);
    observe(&mut clock, spring(), 10, &typing, 1);
    for ms in (0..REDUCED_MS).step_by(3) {
        let level = observe(&mut clock, spring(), 10 + ms, &typing, 1)
            .motion
            .reveal
            .unwrap();
        assert!((0.0..=1.0).contains(&level), "no overshoot: {level}");
    }
    let done = observe(&mut clock, spring(), 10 + REDUCED_MS, &typing, 1);
    assert_eq!(done.motion, FieldMotion::SETTLED);
    // No dot scales either.
    let key = observe(&mut clock, spring(), 500, &typing, 2);
    assert_eq!(key.motion.dot_scale(1), 1.0);
}

#[test]
fn the_ring_dims_and_turns_urgent_at_once_and_eases_back_to_accent() {
    let s = afterglow();
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &typing, 3);
    let checking = observe(&mut clock, s, 100, &view(PasswordFieldState::Checking), 3);
    assert_eq!(checking.motion.tone, None);
    assert_eq!(checking.motion.ring, None);
    let failed = observe(&mut clock, s, 900, &view(PasswordFieldState::Failed), 3);
    assert_eq!(failed.motion.tone, None);
    // Typing clears the failure: urgent eases back to accent.
    let back = observe(&mut clock, s, 2000, &typing, 4);
    let (from, mix) = back.motion.tone.unwrap();
    assert_eq!((from, mix), (s.urgent, 0.0));
    let (_, mid) = observe(&mut clock, s, 2100, &typing, 4)
        .motion
        .tone
        .unwrap();
    assert!(mid > 0.5 && mid < 1.0, "{mid}");
    assert_eq!(
        observe(&mut clock, s, 2000 + REVEAL_MS, &typing, 4)
            .motion
            .tone,
        None
    );
}

#[test]
fn a_reversal_mid_tween_starts_from_where_it_had_got() {
    let s = afterglow();
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &idle, 0);
    observe(&mut clock, s, 100, &typing, 1);
    let before = observe(&mut clock, s, 160, &typing, 1)
        .motion
        .reveal
        .unwrap();
    let after = observe(&mut clock, s, 160, &idle, 0).motion.reveal.unwrap();
    assert!((before - after).abs() < 1e-6, "{before} then {after}");
    // ... and heads back down from there.
    let later = observe(&mut clock, s, 200, &idle, 0).motion.reveal.unwrap();
    assert!(later < after, "{later} after {after}");
}

#[test]
fn each_new_dot_scales_in_from_sixty_percent_over_its_own_ninety_ms() {
    let s = afterglow();
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &typing, 2);
    let key = observe(&mut clock, s, 1000, &typing, 3);
    assert_eq!(key.motion.dot_scale(2), 0.6);
    assert_eq!(key.motion.dot_scale(1), 1.0);
    // A second key 30 ms on: each dot keeps its own clock.
    let two = observe(&mut clock, s, 1030, &typing, 4);
    let (third, fourth) = (two.motion.dot_scale(2), two.motion.dot_scale(3));
    assert!(third > 0.6 && third < 1.0, "{third}");
    assert_eq!(fourth, 0.6);
    let landed = observe(&mut clock, s, 1000 + DOT_MS, &typing, 4);
    assert_eq!(landed.motion.dot_scale(2), 1.0);
    assert!(landed.motion.dot_scale(3) < 1.0);
    // A paste scales all its dots together.
    let paste = observe(&mut clock, s, 2000, &typing, 9);
    for i in 4..9 {
        assert_eq!(paste.motion.dot_scale(i), 0.6, "dot {i}");
    }
    // Erased dots take their batch with them; a new key starts afresh.
    observe(&mut clock, s, 2010, &typing, 5);
    let again = observe(&mut clock, s, 2020, &typing, 6);
    assert_eq!(again.motion.dot_scale(5), 0.6);
    assert!(again.motion.dot_scale(4) > 0.6);
    // Five keys inside one scale: the oldest batch lands at once.
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &typing, 0);
    for k in 1..=5u32 {
        observe(&mut clock, s, k * 10, &typing, k as usize);
    }
    let five = observe(&mut clock, s, 50, &typing, 5);
    assert_eq!(five.motion.dot_scale(0), 1.0);
    assert!(five.motion.dot_scale(1) < 1.0);
}

/// A frame stamped a little before the key it follows (two clocks read
/// out of order) shows the new dot at its first size, not landed.
#[test]
fn a_frame_stamped_before_a_key_shows_its_dot_at_the_start() {
    let s = afterglow();
    let typing = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &typing, 2);
    assert_eq!(
        observe(&mut clock, s, 1000, &typing, 3).motion.dot_scale(2),
        0.6
    );
    let early = observe(&mut clock, s, 995, &typing, 3);
    assert_eq!(early.motion.dot_scale(2), 0.6, "the dot landed early");
    assert_eq!(early.wake_ms, Some(0));
    // And it still scales in on time afterwards.
    let mid = observe(&mut clock, s, 1000 + DOT_MS / 2, &typing, 3);
    let size = mid.motion.dot_scale(2);
    assert!(size > 0.6 && size < 1.0, "{size}");
}

#[test]
fn caps_lock_shows_at_once_and_fades_out_over_its_time() {
    let s = linen();
    let mut v = view(PasswordFieldState::Typing);
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &v, 2);
    v.caps_lock = true;
    assert_eq!(observe(&mut clock, s, 100, &v, 2).motion.caps, None);
    v.caps_lock = false;
    assert_eq!(observe(&mut clock, s, 200, &v, 2).motion.caps, Some(1.0));
    let mid = observe(&mut clock, s, 200 + MESSAGE_OUT_MS / 2, &v, 2)
        .motion
        .caps
        .unwrap();
    assert!(mid > 0.0 && mid < 0.5, "{mid}");
    assert_eq!(
        observe(&mut clock, s, 200 + MESSAGE_OUT_MS, &v, 2)
            .motion
            .caps,
        None
    );
}

#[test]
fn the_layout_hint_shows_four_seconds_from_the_first_focus_and_never_again() {
    let s = afterglow();
    let mut v = view(PasswordFieldState::Idle);
    v.focused = false;
    v.layout = Some("en");
    v.layout_name = Some("English (US)");
    let mut clock = FieldClock::new();
    assert!(!observe(&mut clock, s, 0, &v, 0).motion.hint);
    v.focused = true;
    let shown = observe(&mut clock, s, 500, &v, 0);
    assert!(shown.motion.hint);
    assert_eq!(shown.wake_ms, Some(LAYOUT_HINT_MS));
    let late = observe(&mut clock, s, 500 + LAYOUT_HINT_MS - 1, &v, 0);
    assert!(late.motion.hint);
    assert_eq!(late.wake_ms, Some(1));
    let over = observe(&mut clock, s, 500 + LAYOUT_HINT_MS, &v, 0);
    assert!(!over.motion.hint);
    assert_eq!(over.wake_ms, None);
    // Focus again: once in the field's life.
    v.focused = false;
    observe(&mut clock, s, 9000, &v, 0);
    v.focused = true;
    assert!(!observe(&mut clock, s, 9100, &v, 0).motion.hint);
    // No name, no hint (and no clock started for it).
    let mut clock = FieldClock::new();
    v.layout_name = None;
    assert!(!observe(&mut clock, s, 0, &v, 0).motion.hint);
    v.layout_name = Some("Deutsch");
    assert!(observe(&mut clock, s, 7000, &v, 0).motion.hint);
}

/// A frame stamped a little before the field's first focused frame (two
/// clocks read out of order) still shows the layout hint, with its whole
/// time left.
#[test]
fn a_frame_stamped_before_the_first_focus_keeps_the_layout_hint() {
    let s = afterglow();
    let mut v = view(PasswordFieldState::Idle);
    v.focused = true;
    v.layout = Some("en");
    v.layout_name = Some("English (US)");
    let mut clock = FieldClock::new();
    assert!(observe(&mut clock, s, 1000, &v, 0).motion.hint);
    let early = observe(&mut clock, s, 990, &v, 0);
    assert!(early.motion.hint, "the hint ended before it began");
    assert_eq!(early.wake_ms, Some(LAYOUT_HINT_MS));
    assert!(
        observe(&mut clock, s, 1000 + LAYOUT_HINT_MS - 1, &v, 0)
            .motion
            .hint
    );
    assert!(
        !observe(&mut clock, s, 1000 + LAYOUT_HINT_MS, &v, 0)
            .motion
            .hint
    );
}

/// Once its four seconds are over the layout hint stays over, even when
/// the clock comes round to read just after the focus again.
#[test]
fn the_layout_hint_never_returns_when_the_clock_comes_round() {
    let s = afterglow();
    let mut v = view(PasswordFieldState::Idle);
    v.focused = true;
    v.layout = Some("en");
    v.layout_name = Some("English (US)");
    let mut clock = FieldClock::new();
    assert!(observe(&mut clock, s, 500, &v, 0).motion.hint);
    assert!(
        !observe(&mut clock, s, 500 + LAYOUT_HINT_MS, &v, 0)
            .motion
            .hint
    );
    observe(&mut clock, s, 1 << 31, &v, 0);
    // 2^32 ms after the focus the clock reads 100 ms past it again.
    let round = observe(&mut clock, s, 600, &v, 0);
    assert!(!round.motion.hint, "the hint came back");
    assert_eq!(round.wake_ms, None);
}

#[test]
fn the_clock_wakes_for_the_spinner_and_the_shake_and_sleeps_after() {
    let s = afterglow();
    let mut clock = FieldClock::new();
    let mut v = view(PasswordFieldState::Typing);
    observe(&mut clock, s, 0, &v, 3);
    assert_eq!(observe(&mut clock, s, 10, &v, 3).wake_ms, None);
    v.state = PasswordFieldState::Checking;
    v.elapsed_ms = 0;
    assert_eq!(
        observe(&mut clock, s, 20, &v, 3).wake_ms,
        Some(BUSY_DELAY_MS)
    );
    v.elapsed_ms = BUSY_DELAY_MS;
    // 27 frames a 900 ms turn: the next 34 ms on.
    assert_eq!(observe(&mut clock, s, 320, &v, 3).wake_ms, Some(34));
    v.elapsed_ms = 20_000;
    assert_eq!(observe(&mut clock, s, 20_020, &v, 3).wake_ms, None);
    v.state = PasswordFieldState::Failed;
    v.elapsed_ms = 0;
    assert_eq!(observe(&mut clock, s, 20_100, &v, 3).wake_ms, Some(0));
    v.elapsed_ms = 400;
    assert_eq!(observe(&mut clock, s, 20_500, &v, 3).wake_ms, None);
    v.reduced_motion = true;
    v.state = PasswordFieldState::Checking;
    v.elapsed_ms = 500;
    let reduced = observe(&mut clock, s, 30_000, &v, 3);
    assert_eq!(reduced.motion.ring, None);
    assert_eq!(observe(&mut clock, s, 31_000, &v, 3).wake_ms, None);
}

#[test]
fn a_clock_that_wraps_keeps_its_tweens() {
    let s = afterglow();
    let mut clock = FieldClock::new();
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    let start = u32::MAX - 49;
    observe(&mut clock, s, start - 10, &idle, 0);
    observe(&mut clock, s, start, &typing, 1);
    let before = observe(&mut clock, s, u32::MAX, &typing, 1)
        .motion
        .reveal
        .unwrap();
    let after = observe(&mut clock, s, 50, &typing, 1)
        .motion
        .reveal
        .unwrap();
    assert!(after > before, "{before} then {after}");
    assert_eq!(
        observe(&mut clock, s, REVEAL_MS, &typing, 1).motion.reveal,
        None
    );
}

#[test]
fn the_clock_and_its_frames_say_nothing_of_the_entry() {
    let s = afterglow();
    let typing = view(PasswordFieldState::Typing);
    let frames = [3usize, 27].map(|chars| {
        let mut clock = FieldClock::new();
        observe(&mut clock, s, 0, &typing, chars - 1);
        let frame = observe(&mut clock, s, 1000, &typing, chars);
        (format!("{clock:?}"), format!("{frame:?}"))
    });
    // The same keys at the same times, two lengths: the same words.
    assert_eq!(frames[0], frames[1]);
    assert!(
        !frames[0].0.chars().any(|c| c.is_ascii_digit()),
        "{}",
        frames[0].0
    );
    assert!(frames[0].1.contains("damaged: true"), "{}", frames[0].1);
}

/// One frame of the session below: the field as the caller holds it.
#[derive(Clone, Copy)]
struct Scene {
    state: PasswordFieldState,
    since: u32,
    focused: bool,
    caps: bool,
    chars: usize,
    caret_home: bool,
    selected: bool,
    prompt: &'static str,
    reduced: bool,
}

/// What happens at `ms` into the session.
fn script(ms: u32, scene: &mut Scene) {
    use PasswordFieldState::*;
    let state = |scene: &mut Scene, to| {
        scene.state = to;
        scene.since = ms;
    };
    match ms {
        100 => {
            state(scene, Typing);
            scene.chars = 1;
        }
        140 | 160 | 180 => scene.chars += 1,
        // Reduced motion turned on and off under a settled, lifted field.
        300 | 360 => scene.reduced = !scene.reduced,
        400 => scene.caps = true,
        600 => scene.caps = false,
        700 => state(scene, Checking),
        1160 => state(scene, Failed),
        1600 => {
            state(scene, Typing);
            scene.chars = 1;
        }
        1700 => scene.caret_home = true,
        1760 => scene.caret_home = false,
        1900 => scene.selected = true,
        1960 => {
            scene.selected = false;
            scene.chars = 0;
        }
        2100 => scene.focused = false,
        2300 => state(scene, Idle),
        2500 => {
            scene.focused = true;
            scene.prompt = "Verification code";
        }
        2700 => state(scene, Lockout),
        3000 => {
            state(scene, Disabled);
            scene.prompt = "";
        }
        3300 => state(scene, Idle),
        _ => {}
    }
}

/// The session's last moment: past the hint's four seconds.
const SESSION_MS: u32 = 4300;
const STEP_MS: u32 = 20;

fn session(style: FieldStyle, scale: f32, reduced: bool) {
    let painter = FieldPainter::new(style, scale);
    let mut text = text();
    let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
    let (x, y) = ((X as f32 * scale) as u32, (Y as f32 * scale) as u32);
    let mut clock = FieldClock::new();
    let mut scene = Scene {
        state: PasswordFieldState::Idle,
        since: 0,
        focused: true,
        caps: false,
        chars: 0,
        caret_home: false,
        selected: false,
        prompt: "",
        reduced,
    };
    let mut before: Option<(Vec<u8>, FieldFrame)> = None;
    let mut now = 0;
    // Frames that changed, and frames the clock let sleep through.
    let (mut moved, mut idle) = (0, 0);
    while now <= SESSION_MS {
        let was = (
            scene.state,
            scene.focused,
            scene.caps,
            scene.chars,
            scene.caret_home,
        );
        let was = (was, scene.selected, scene.prompt, scene.reduced);
        for ms in now.saturating_sub(STEP_MS - 1)..=now {
            if ms > 0 || now == 0 {
                script(ms, &mut scene);
            }
        }
        let event = was
            != (
                (
                    scene.state,
                    scene.focused,
                    scene.caps,
                    scene.chars,
                    scene.caret_home,
                ),
                scene.selected,
                scene.prompt,
                scene.reduced,
            );
        let mut backing = [0u8; 64];
        let mut entry = PasswordEntry::new(&mut backing[..]);
        for _ in 0..scene.chars {
            entry.insert_text("x");
        }
        if scene.caret_home {
            entry.move_home();
        }
        if scene.selected {
            entry.select_all();
        }
        let mut v = FieldView {
            state: scene.state,
            focused: scene.focused,
            caps_lock: scene.caps,
            layout: Some("de"),
            layout_name: Some("1"),
            layout_switch: Some("2"),
            prompt: scene.prompt,
            elapsed_ms: now - scene.since,
            reduced_motion: scene.reduced,
            compact: false,
            motion: FieldMotion::SETTLED,
            row: RowShare::None,
        };
        let frame = clock.observe(&painter, now, &v, MaskState::of(&entry), (x, y));
        v.motion = frame.motion;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
            painter.paint(&mut canvas, &mut text, &entry, &v, x, y);
        }
        if let Some((old, last)) = &before {
            let d = frame.damage;
            let mut out = 0;
            let mut changed = 0;
            // Row by row, so a row with no change is one comparison rather
            // than a walk of its pixels (slow in the unoptimized build).
            let stride = w as usize * 4;
            for (py, (ra, rb)) in old.chunks(stride).zip(pixels.chunks(stride)).enumerate() {
                if ra == rb {
                    continue;
                }
                for (px, (a, b)) in ra.chunks(4).zip(rb.chunks(4)).enumerate() {
                    if a != b {
                        changed += 1;
                        let (px, py) = (px as u32, py as u32);
                        let inside =
                            px >= d.x && px < d.x + d.width && py >= d.y && py < d.y + d.height;
                        out += usize::from(!inside);
                    }
                }
            }
            assert_eq!(
                out, 0,
                "at {now} ms, scale {scale}, reduced {reduced}: {out} of {changed} changed px outside {d:?}"
            );
            // A frame the clock let sleep through changes nothing.
            let slept = last.wake_ms.is_none_or(|ms| ms > STEP_MS);
            if slept && !event {
                assert_eq!(changed, 0, "at {now} ms, scale {scale}: changed while idle");
                idle += 1;
            }
            moved += usize::from(changed > 0);
        }
        before = Some((pixels, frame));
        now += STEP_MS;
    }
    assert!(
        moved > 40 && idle > 40,
        "{moved} moving and {idle} idle frames"
    );
}

#[test]
fn every_changed_pixel_of_a_session_lies_in_the_clocks_damage() {
    for scale in [1.0f32, 1.5, 2.25] {
        session(spring(), scale, false);
    }
    session(linen(), 1.25, false);
    session(afterglow(), 1.0, true);
}

#[test]
fn observing_and_painting_a_tween_allocate_nothing() {
    let s = spring();
    let painter = FieldPainter::new(s, 1.0);
    let mut text: Text = text();
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    let mut v = view(PasswordFieldState::Idle);
    v.layout = Some("de");
    v.layout_name = Some("1");
    v.prompt = "2";
    let mut run = |entry: &mut PasswordEntry<&mut [u8]>, text: &mut Text, v: &mut FieldView| {
        let mut clock = FieldClock::new();
        v.state = PasswordFieldState::Idle;
        entry.clear();
        for i in 0..120u32 {
            if i % 7 == 0 {
                entry.insert_text("x");
                v.state = PasswordFieldState::Typing;
            }
            v.caps_lock = i % 40 < 20;
            let frame = clock.observe(&painter, i * 8, v, MaskState::of(entry), (X, Y));
            v.motion = frame.motion;
            painter.paint(&mut canvas, text, entry, v, X, Y);
        }
    };
    // The first run warms the glyph cache.
    run(&mut entry, &mut text, &mut v);
    let (_, allocs) = count_allocations(|| run(&mut entry, &mut text, &mut v));
    assert_eq!(allocs, 0, "the clock and the tweened paint own no heap");
}

#[test]
fn a_tween_frame_draws_between_its_ends() {
    // Half way into the reveal, the field sits between rest and active:
    // the row above its resting top is part-lit by the lift.
    let s = afterglow();
    let painter = FieldPainter::new(s, 1.0);
    let mut text = text();
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    entry.insert_text("x");
    let mut clock = FieldClock::new();
    let render = |v: &FieldView<'_>, text: &mut Text, entry: &PasswordEntry<&mut [u8]>| {
        let mut pixels = vec![0u8; (W * H * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
            canvas.fill_rect(Span { x: 0, width: W }, 0, H, BACKDROP);
            painter.paint(&mut canvas, text, entry, v, X, Y);
        }
        pixels
    };
    let idle = view(PasswordFieldState::Idle);
    let mut typing = view(PasswordFieldState::Typing);
    clock.observe(&painter, 0, &idle, MaskState::default(), (X, Y));
    let start = clock.observe(&painter, 100, &typing, MaskState::of(&entry), (X, Y));
    typing.motion = start.motion;
    let at_start = render(&typing, &mut text, &entry);
    let mid = clock.observe(&painter, 150, &typing, MaskState::of(&entry), (X, Y));
    typing.motion = mid.motion;
    let at_mid = render(&typing, &mut text, &entry);
    typing.motion = FieldMotion::SETTLED;
    let settled = render(&typing, &mut text, &entry);
    // Three rows above the resting top: bare at the start, covered once
    // the field has risen past them.
    let probe = |px: &[u8]| {
        let i = (((Y - 3) * W + X + 180) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };
    let bare = [BACKDROP.b, BACKDROP.g, BACKDROP.r];
    assert_eq!(probe(&at_start), bare);
    assert_ne!(probe(&at_mid), bare);
    assert_ne!(probe(&settled), bare);
    assert_ne!(at_start, at_mid);
    assert_ne!(at_mid, settled);
}

#[test]
fn a_new_dot_lands_small_and_centered_in_its_place() {
    let s = afterglow();
    let painter = FieldPainter::new(s, 1.0);
    let mut text = text();
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    entry.insert_text("xx");
    let mut clock = FieldClock::new();
    let mut v = view(PasswordFieldState::Typing);
    clock.observe(&painter, 0, &v, MaskState::of(&entry), (X, Y));
    entry.insert_text("x");
    v.motion = clock
        .observe(&painter, 500, &v, MaskState::of(&entry), (X, Y))
        .motion;
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
        canvas.fill_rect(Span { x: 0, width: W }, 0, H, BACKDROP);
        painter.paint(&mut canvas, &mut text, &entry, &v, X, Y);
    }
    let at = |x: u32, y: u32| {
        let i = ((y * W + x) * 4) as usize;
        [pixels[i + 2], pixels[i + 1], pixels[i]]
    };
    let fg = [s.foreground.r, s.foreground.g, s.foreground.b];
    // The lifted field's center row; the third dot's box is 48..56 from
    // the field's left, the second's 34..42.
    let cy = Y - 4 + 24;
    assert_eq!(at(X + 52, cy), fg, "the new dot's center is solid");
    assert_ne!(at(X + 48, cy), fg, "its box's edge is not, at 60 %");
    // The dot before it is full size: its edge as the first dot's.
    assert_eq!(at(X + 34, cy), at(X + 20, cy));
    assert_ne!(at(X + 34, cy), at(X + 48, cy));
}

#[test]
fn a_scaling_dot_repaints_exactly_its_columns() {
    for scale in [1.0f32, 1.5, 2.25] {
        let painter = FieldPainter::new(afterglow(), scale);
        let mut text = text();
        let mut backing = [0u8; 64];
        let mut entry = PasswordEntry::new(&mut backing[..]);
        entry.insert_text("xx");
        let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
        let (x, y) = ((X as f32 * scale) as u32, (Y as f32 * scale) as u32);
        let mut clock = FieldClock::new();
        let mut v = view(PasswordFieldState::Typing);
        clock.observe(&painter, 0, &v, MaskState::of(&entry), (x, y));
        clock.observe(&painter, 500, &v, MaskState::of(&entry), (x, y));
        entry.insert_text("x");
        clock.observe(&painter, 1000, &v, MaskState::of(&entry), (x, y));
        let mut render = |v: &FieldView<'_>| {
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            {
                let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
                canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
                painter.paint(&mut canvas, &mut text, &entry, v, x, y);
            }
            pixels
        };
        v.motion = clock
            .observe(
                &painter,
                1000 + DOT_MS / 3,
                &v,
                MaskState::of(&entry),
                (x, y),
            )
            .motion;
        let scaling = render(&v);
        v.motion = FieldMotion::SETTLED;
        let landed = render(&v);
        let (mut left, mut right, mut top, mut bottom) = (u32::MAX, 0, u32::MAX, 0);
        for (i, (a, b)) in scaling.chunks(4).zip(landed.chunks(4)).enumerate() {
            if a != b {
                let (px, py) = (i as u32 % w, i as u32 / w);
                (left, right) = (left.min(px), right.max(px + 1));
                (top, bottom) = (top.min(py), bottom.max(py + 1));
            }
        }
        let rect = painter.geometry(&v).dots_rect(x, y, 2, 3);
        assert_eq!(
            (left, right),
            (rect.x, rect.x + rect.width),
            "at {scale}: {rect:?}"
        );
        assert!(
            top >= rect.y && bottom <= rect.y + rect.height,
            "at {scale}: rows {top}..{bottom} outside {rect:?}"
        );
    }
}

#[test]
fn a_landed_tween_never_replays_when_the_clock_comes_round() {
    let s = afterglow();
    let mut clock = FieldClock::new();
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    observe(&mut clock, s, 0, &idle, 0);
    observe(&mut clock, s, 1000, &typing, 1);
    // Landed, then the clock runs on past u32::MAX and comes round to
    // just after the reveal began.
    observe(&mut clock, s, 1000 + REVEAL_MS, &typing, 1);
    observe(&mut clock, s, 1 << 31, &typing, 1);
    let round = observe(&mut clock, s, 1000 + REVEAL_MS / 2, &typing, 1);
    assert_eq!(round.motion.reveal, None);
    assert_eq!(round.wake_ms, None);

    // The ring's color the same: urgent eased back to accent, landed,
    // and the clock come round.
    let mut clock = FieldClock::new();
    observe(&mut clock, s, 0, &typing, 1);
    observe(&mut clock, s, 100, &view(PasswordFieldState::Failed), 1);
    let back = observe(&mut clock, s, 1000, &typing, 2);
    assert!(back.motion.tone.is_some());
    observe(&mut clock, s, 1000 + REVEAL_MS, &typing, 2);
    observe(&mut clock, s, 1 << 31, &typing, 2);
    let round = observe(&mut clock, s, 1000 + REVEAL_MS / 2, &typing, 2);
    assert_eq!(round.motion.tone, None);
    assert_eq!(round.wake_ms, None);
}
