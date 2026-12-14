//! The message line: untrusted text bounded on arrival, the lockout's
//! countdown and who may see PAM's lockout text, the fades and when they
//! wake, the wrap onto two lines, the damage a change repaints at
//! fractional scales, the row it shares with the field, no allocation
//! after it is made, and its goldens.

use scootbg_mem::count_allocations;

use super::field::{FieldPainter, PasswordFieldState, RowShare};
use super::field_tests::{afterglow, linen, text, view};
use super::message::{
    Account, FAILED, LOCKOUT_OVER, MessageKind, MessageLine, MessagePainter, STILL_CHECKING,
    UNLOCKING, lockout_wake_ms, newest_messages,
};
use crate::bound_text::{GREETER_MESSAGE, LOCK_MESSAGE};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{MESSAGE_IN_MS, MESSAGE_OUT_MS, REDUCED_MS};

const BACKDROP: Color = Color {
    r: 36,
    g: 40,
    b: 48,
};
const FAILLOCK: &str =
    "Account temporarily locked due to 3 failed logins (10 minutes left to unlock)";

/// A line set at 0 and observed until its fade lands.
fn settled(bound: crate::bound_text::Bound, kind: MessageKind, words: &str) -> MessageLine {
    let mut line = MessageLine::new(bound);
    line.set(0, kind, words);
    line.observe(1000);
    line
}

/// `line` painted at `scale` into a fresh canvas washed with the backdrop:
/// the row's first line at `(x, top)`, the last's two lines below it.
fn paint(line: &MessageLine, scale: f32, (w, h): (u32, u32), (x, top): (u32, u32)) -> Vec<u8> {
    let painter = MessagePainter::new(&afterglow(), scale, false);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
        let last = top + (20.0 * scale).round() as u32;
        painter.paint(&mut canvas, &mut text(), line, x, (top, last));
    }
    pixels
}

fn diff_inside(a: &[u8], b: &[u8], w: u32, rect: Rect, what: &str) -> usize {
    let mut n = 0;
    for (i, (pa, pb)) in a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
    {
        if pa != pb {
            n += 1;
            let (x, y) = (i as u32 % w, i as u32 / w);
            assert!(
                x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height,
                "{what}: ({x}, {y}) changed outside {rect:?}"
            );
        }
    }
    n
}

/// The rows (y) holding any ink.
fn inked_rows(px: &[u8], w: u32) -> Vec<u32> {
    let bg = [BACKDROP.b, BACKDROP.g, BACKDROP.r];
    px.chunks_exact((w * 4) as usize)
        .enumerate()
        .filter(|(_, row)| row.as_chunks::<4>().0.iter().any(|p| p[..3] != bg))
        .map(|(y, _)| y as u32)
        .collect()
}

/// The row's two lines read back from pixels: `line` (read first: an
/// error or a lockout) painted at scale 3 (a 42 px em on 60 px lines,
/// where the test font's segments are whole pixels wide), as wide as the
/// field (`compact` or not). Letters other than `a`, `p` and `m` read as
/// `?`, and so does "…".
fn read_lines(line: &MessageLine, compact: bool) -> [String; 2] {
    const SCALE: f32 = 3.0;
    let painter = MessagePainter::new(&afterglow(), SCALE, compact);
    let (w, h, x, top, band) = (1100u32, 200u32, 20u32, 10u32, 60u32);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
        painter.paint(&mut canvas, &mut text(), line, x, (top, top + band));
    }
    let em = 14.0 * SCALE;
    let baseline = text().metrics(em).baseline(band);
    [0u32, 1].map(|i| {
        let rows = top + i * band..top + (i + 1) * band;
        let ink = |x: i64, y: i64| {
            x >= 0
                && x < i64::from(w)
                && rows.contains(&(y as u32))
                && y >= 0
                && pixels[((y as u32 * w + x as u32) * 4) as usize] > 128
        };
        let columns: Vec<i64> = (0..i64::from(w))
            .filter(|&c| rows.clone().any(|y| ink(c, i64::from(y))))
            .collect();
        match (columns.first(), columns.last()) {
            (Some(&left), Some(&right)) => crate::testfont::decode(
                ink,
                left,
                right,
                i64::from(rows.start) + baseline,
                f64::from(em),
            ),
            _ => String::new(),
        }
    })
}

/// `n` words of "mmmm", which the test font draws and reads back.
fn words(n: usize) -> String {
    vec!["mmmm"; n].join(" ")
}

fn hash(pixels: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in pixels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[test]
fn untrusted_text_is_bounded_when_it_arrives() {
    let line = settled(
        LOCK_MESSAGE,
        MessageKind::Error,
        "\u{1b}[31mbad\u{202e}  news\u{200b}!",
    );
    assert_eq!(line.text(), Some("[31mbad news!"));
    // The lock keeps two lines; the greeter folds to one and cuts at 512
    // bytes.
    let line = settled(LOCK_MESSAGE, MessageKind::Info, "one\ntwo\nthree");
    assert_eq!(line.text(), Some("one\ntwo…"));
    let long = "x".repeat(4000);
    let line = settled(GREETER_MESSAGE, MessageKind::Info, &long);
    let shown = line.text().unwrap();
    assert!(
        shown.len() <= 512 && shown.ends_with('…'),
        "{}",
        shown.len()
    );
    // Text that bounds to nothing clears the line.
    let mut line = settled(LOCK_MESSAGE, MessageKind::Info, "hello");
    line.set(2000, MessageKind::Info, "\u{7}\u{200b} \n");
    assert_eq!(line.text(), None);
}

#[test]
fn the_greeter_shows_the_newest_four_messages() {
    let all = ["a", "b", "c", "d", "e", "f"];
    assert_eq!(newest_messages(&all), &["c", "d", "e", "f"]);
    assert_eq!(newest_messages(&all[..2]), &["a", "b"]);
    assert!(newest_messages::<&str>(&[]).is_empty());
}

#[test]
fn a_typed_username_never_shows_pams_lockout_text() {
    let mut line = MessageLine::new(GREETER_MESSAGE);
    line.set_lockout(0, 600_000, Account::Typed, Some(FAILLOCK));
    assert_eq!(
        line.text(),
        Some("Too many attempts. Try again in 10 minutes.")
    );
    // The same for an unknown account, a wrong password or a locked one:
    // the line never says which.
    let mut other = MessageLine::new(GREETER_MESSAGE);
    other.set_lockout(0, 600_000, Account::Typed, None);
    assert_eq!(other.text(), line.text());
    // A known account may show PAM's own text, bounded.
    let mut known = MessageLine::new(LOCK_MESSAGE);
    known.set_lockout(0, 600_000, Account::Known, Some(FAILLOCK));
    assert_eq!(known.text(), Some(FAILLOCK));
    // Without it (or with text that bounds to nothing), scoot's line.
    known.set_lockout(0, 600_000, Account::Known, Some("\u{1b}\u{200b}"));
    assert_eq!(known.text(), line.text());
}

#[test]
fn the_countdown_speaks_minutes_then_seconds_and_wakes_only_when_it_changes() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set_lockout(1000, 600_000, Account::Typed, None);
    let mut now = 1000;
    let mut texts = Vec::new();
    let mut wakes = 0;
    loop {
        let frame = line.observe(now);
        let text = line.text().unwrap().to_owned();
        if texts.last() != Some(&text) {
            texts.push(text);
        }
        if frame.expired {
            assert_eq!(line.text(), Some(LOCKOUT_OVER));
            assert_eq!(
                frame.wake_ms.filter(|&w| w > 0),
                None,
                "nothing after the end"
            );
            break;
        }
        // Skip the fades' frames: count the countdown's own wakes.
        let wake = match frame.wake_ms {
            Some(0) => 16,
            Some(ms) => {
                wakes += 1;
                ms
            }
            None => panic!("a running lockout always wakes"),
        };
        now += wake;
        assert!(now < 1000 + 700_000, "the lockout ends");
    }
    assert_eq!(
        texts.first().unwrap(),
        "Too many attempts. Try again in 10 minutes."
    );
    assert!(texts.contains(&"Too many attempts. Try again in 2 minutes.".to_owned()));
    assert!(texts.contains(&"Too many attempts. Try again in 1 minute.".to_owned()));
    assert!(texts.contains(&"Too many attempts. Try again in 59 seconds.".to_owned()));
    assert!(texts.contains(&"Too many attempts. Try again in 1 second.".to_owned()));
    // Nine minute steps, then sixty seconds: a wake per change, not per
    // frame or per second above the last minute.
    assert!((60..=75).contains(&wakes), "{wakes} wakes");
    // Reported once.
    assert!(!line.observe(now + 10_000).expired);
}

#[test]
fn the_wake_steps_back_from_the_lockouts_end() {
    assert_eq!(lockout_wake_ms(0), None);
    assert_eq!(lockout_wake_ms(600_000), Some(60_000));
    assert_eq!(lockout_wake_ms(61_000), Some(1000));
    assert_eq!(lockout_wake_ms(60_500), Some(500));
    assert_eq!(lockout_wake_ms(60_000), Some(1000));
    assert_eq!(lockout_wake_ms(1), Some(1));
    assert_eq!(lockout_wake_ms(u32::MAX), Some(u32::MAX % 60_000));
}

#[test]
fn pams_lockout_text_only_wakes_at_the_end() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set_lockout(0, 600_000, Account::Known, Some(FAILLOCK));
    line.observe(0);
    let frame = line.observe(1000);
    assert_eq!(frame.wake_ms, Some(599_000));
    let frame = line.observe(600_000);
    assert!(frame.expired);
    assert_eq!(
        line.text(),
        Some(FAILLOCK),
        "PAM's text stays until replaced"
    );
    assert_eq!(line.observe(600_100).wake_ms, None);
}

#[test]
fn a_lockout_longer_than_a_day_is_clamped() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set_lockout(0, u32::MAX, Account::Typed, None);
    assert_eq!(
        line.text(),
        Some("Too many attempts. Try again in 1440 minutes.")
    );
    // A clock that wraps mid-lockout counts on.
    line.set_lockout(u32::MAX - 500, 2000, Account::Typed, None);
    assert!(!line.observe(1000).expired);
    assert!(line.observe(1600).expired);
}

/// A frame stamped a little before the lockout began (two clocks read
/// out of order) is not its end; an ended lockout stays ended when the
/// clock wraps.
#[test]
fn a_lockout_neither_ends_early_nor_restarts() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set_lockout(1000, 5000, Account::Typed, None);
    let frame = line.observe(999);
    assert!(!frame.expired, "ended before it began");
    assert_eq!(
        line.text(),
        Some("Too many attempts. Try again in 5 seconds.")
    );
    assert!(line.observe(6000).expired);
    assert_eq!(line.text(), Some(LOCKOUT_OVER));
    // 2^32 ms on, the clock reads 2.5 s into the lockout again.
    let frame = line.observe(3500);
    assert!(!frame.expired);
    assert_eq!(line.text(), Some(LOCKOUT_OVER), "the countdown restarted");
}

/// Weeks without a frame (the outputs asleep mid-fade) end the fade and
/// the lockout: the next frame sees them over, and nothing asks for
/// another frame.
#[test]
fn weeks_without_a_frame_end_the_fade_and_the_lockout() {
    const DAYS_25: u32 = 25 * 86_400_000;
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set(1000, MessageKind::Info, "hello");
    let frame = line.observe(1000 + DAYS_25);
    assert!(frame.changed);
    assert_eq!(frame.wake_ms, None, "still fading 25 days on");
    assert_eq!(line.observe(1000 + DAYS_25 + 16).wake_ms, None);

    let mut lockout = MessageLine::new(LOCK_MESSAGE);
    lockout.set_lockout(1000, 30_000, Account::Typed, None);
    let frame = lockout.observe(1000 + DAYS_25);
    assert!(frame.expired, "a 30 s lockout still running 25 days on");
    assert_eq!(lockout.text(), Some(LOCKOUT_OVER));
    // Its fade to the last line runs, then nothing.
    let frame = lockout.observe(1000 + DAYS_25 + MESSAGE_IN_MS.max(MESSAGE_OUT_MS));
    assert_eq!(frame.wake_ms, None);
}

#[test]
fn a_line_fades_in_and_then_sleeps() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    assert_eq!(line.observe(0).wake_ms, None);
    line.set(100, MessageKind::Info, UNLOCKING);
    let frame = line.observe(100);
    assert!(frame.changed);
    assert_eq!(frame.wake_ms, Some(0));
    assert_eq!(line.observe(100 + MESSAGE_IN_MS - 1).wake_ms, Some(0));
    let frame = line.observe(100 + MESSAGE_IN_MS);
    assert!(frame.changed, "the last step lands");
    assert_eq!(frame.wake_ms, None);
    let frame = line.observe(100 + MESSAGE_IN_MS + 500);
    assert!(!frame.changed);
    assert_eq!(frame.wake_ms, None);
    // The same text again is no change.
    line.set(900, MessageKind::Info, UNLOCKING);
    assert!(!line.observe(900).changed);
    // Clearing fades it out over the shorter time.
    line.clear(1000);
    assert_eq!(line.text(), None);
    assert_eq!(line.observe(1000 + MESSAGE_OUT_MS - 1).wake_ms, Some(0));
    assert_eq!(line.observe(1000 + MESSAGE_OUT_MS).wake_ms, None);
}

#[test]
fn reduced_motion_fades_within_its_bound() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set_reduced_motion(true);
    line.set(0, MessageKind::Error, FAILED);
    assert_eq!(line.observe(REDUCED_MS - 1).wake_ms, Some(0));
    assert_eq!(line.observe(REDUCED_MS).wake_ms, None);
}

#[test]
fn a_new_line_never_flashes_before_its_first_observe() {
    let mut line = settled(LOCK_MESSAGE, MessageKind::Info, UNLOCKING);
    let shown = paint(&line, 1.0, (400, 120), (10, 10));
    line.set(2000, MessageKind::Error, FAILED);
    // Painted before any observe: the old line where its fade-out begins
    // (full), the new one where its fade-in begins (nothing). The error's
    // line moves the field's quieter place down a line; the leaving line
    // stays where it was.
    let painter = MessagePainter::new(&afterglow(), 1.0, false);
    let mut pixels = vec![0u8; 400 * 120 * 4];
    {
        let mut canvas = Canvas::new(&mut pixels, 400, 120).unwrap();
        canvas.fill_rect(Span { x: 0, width: 400 }, 0, 120, BACKDROP);
        painter.paint(&mut canvas, &mut text(), &line, 10, (10, 50));
    }
    assert_eq!(pixels, shown);
}

#[test]
fn a_replaced_line_fades_out_from_where_it_had_got() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set(0, MessageKind::Info, UNLOCKING);
    line.observe(0);
    let half = paint(&line, 1.0, (400, 120), (10, 10));
    line.observe(40);
    let mid = paint(&line, 1.0, (400, 120), (10, 10));
    // Replaced at 40 ms: the old line starts out at its level then (the
    // frame shows the same old ink at the same strength, under the new
    // line's first, invisible step).
    line.set(40, MessageKind::Info, STILL_CHECKING);
    line.observe(40);
    let swapped = paint(&line, 1.0, (400, 120), (10, 10));
    assert_ne!(half, mid);
    assert_eq!(mid, swapped, "no jump when a line is replaced");
}

#[test]
fn a_long_message_wraps_onto_two_lines_and_ends_in_an_ellipsis() {
    let w = 420;
    let row = |line: &MessageLine| {
        let rows = inked_rows(&paint(line, 1.0, (w, 140), (10, 10)), w);
        (*rows.first().unwrap(), *rows.last().unwrap())
    };
    let short = settled(LOCK_MESSAGE, MessageKind::Error, "pam");
    let long = settled(LOCK_MESSAGE, MessageKind::Error, FAILLOCK);
    let (s0, s1) = row(&short);
    let (l0, l1) = row(&long);
    assert_eq!(s0, l0);
    assert!(
        s1 < 30 && (30..50).contains(&l1),
        "one line, then two: {s1} {l1}"
    );
    let painter = MessagePainter::new(&afterglow(), 1.0, false);
    let text = text();
    assert_eq!(painter.lines(&text, &short), 1);
    assert_eq!(painter.lines(&text, &long), 2);
    // Far more than two lines: still two, never past the second.
    let huge = settled(GREETER_MESSAGE, MessageKind::Info, &"word ".repeat(100));
    assert_eq!(painter.lines(&text, &huge), 2);
    let (_, h1) = row(&huge);
    // Information reads after Caps Lock: a line lower than the error.
    assert!((50..70).contains(&h1), "the second line's band: {h1}");
    // One word wider than the field breaks between its characters.
    let wide = settled(GREETER_MESSAGE, MessageKind::Info, &"m".repeat(90));
    assert_eq!(painter.lines(&text, &wide), 2);

    // Read back: 8 words of "mmmm" fill a 42-character line, and the
    // second line of 30 words ends in "…" where it was cut.
    let [first, second] = read_lines(
        &settled(GREETER_MESSAGE, MessageKind::Error, &words(30)),
        false,
    );
    assert_eq!(first, "m".repeat(32));
    assert!(second.ends_with('?'), "no ellipsis: {second}");
    assert!(second.trim_end_matches('?').chars().all(|c| c == 'm'));
    // Two lines' worth exactly: no ellipsis.
    let [_, second] = read_lines(
        &settled(GREETER_MESSAGE, MessageKind::Error, &words(16)),
        false,
    );
    assert_eq!(second, "m".repeat(32));
}

/// A first paragraph that fills both lines leaves the next one out, and
/// says so with "…": pam_faillock's wait time comes after a line break.
#[test]
fn a_second_paragraph_left_out_is_marked_with_an_ellipsis() {
    for (compact, per_line) in [(false, 8), (true, 7)] {
        // Ten words: a full line and a short one.
        let alone = settled(LOCK_MESSAGE, MessageKind::Error, &words(10));
        let with_more = settled(
            LOCK_MESSAGE,
            MessageKind::Error,
            &format!("{}\n10 mmmm", words(10)),
        );
        let short = "m".repeat(4 * (10 - per_line));
        assert_eq!(
            read_lines(&alone, compact),
            ["m".repeat(4 * per_line), short.clone()]
        );
        assert_eq!(
            read_lines(&with_more, compact),
            ["m".repeat(4 * per_line), format!("{short}?")],
            "compact {compact}"
        );
        // pam_faillock's own message at both widths.
        let faillock = "The account is locked due to 3 failed logins, please wait before \
                        trying again.\n(10 minutes left to unlock)";
        let first_para = faillock.split('\n').next().unwrap();
        let [a1, a2] = read_lines(
            &settled(LOCK_MESSAGE, MessageKind::Error, first_para),
            compact,
        );
        let [b1, b2] = read_lines(
            &settled(LOCK_MESSAGE, MessageKind::Error, faillock),
            compact,
        );
        assert_eq!(a1, b1);
        assert!(!a2.is_empty(), "the first paragraph takes both lines");
        if compact {
            // In the test font's wide letters the paragraph alone is cut
            // already: the same "…" either way.
            assert_eq!(a2, b2);
        } else {
            // It fits alone, so the "…" is all that marks the wait time.
            assert_eq!(
                b2,
                format!("{a2}?"),
                "the wait time vanished without a mark"
            );
        }
    }
}

#[test]
fn errors_and_lockouts_read_first_and_the_rest_after_caps_lock() {
    let painter = MessagePainter::new(&afterglow(), 1.0, false);
    let text = text();
    let share = |kind, words| painter.row_share(&text, &settled(LOCK_MESSAGE, kind, words));
    assert_eq!(share(MessageKind::Error, FAILED), RowShare::First(1));
    assert_eq!(share(MessageKind::Error, FAILLOCK), RowShare::First(2));
    assert_eq!(share(MessageKind::Info, UNLOCKING), RowShare::Last);
    assert_eq!(share(MessageKind::Hint, "hint"), RowShare::Last);
    assert_eq!(share(MessageKind::Warning, "warn"), RowShare::Last);
    let mut lockout = MessageLine::new(LOCK_MESSAGE);
    lockout.set_lockout(0, 1000, Account::Typed, None);
    assert_eq!(painter.row_share(&text, &lockout), RowShare::First(1));
    lockout.clear(10);
    // Fading out it keeps its share; then nothing.
    assert_eq!(painter.row_share(&text, &lockout), RowShare::First(1));
    lockout.observe(10 + MESSAGE_OUT_MS);
    assert_eq!(painter.row_share(&text, &lockout), RowShare::None);

    // The field's own lines follow a first line, and a last line takes
    // the layout hint's place.
    let field = FieldPainter::new(afterglow(), 1.0);
    let mut v = view(PasswordFieldState::Failed);
    v.caps_lock = true;
    let (first, last) = field.message_tops(&v, 100);
    assert_eq!(first, 100 + 48 + 12);
    assert_eq!(last, first + 20, "after Caps Lock");
    v.row = RowShare::First(2);
    let (first2, last2) = field.message_tops(&v, 100);
    assert_eq!((first2, last2), (first, first + 60));
    v.caps_lock = false;
    v.row = RowShare::Last;
    assert_eq!(field.message_tops(&v, 100), (first, first));
}

/// While a line fades out for another, the row keeps room for both: the
/// larger share wins until the fade is over.
#[test]
fn a_cross_fade_keeps_the_larger_share() {
    let painter = MessagePainter::new(&afterglow(), 1.0, false);
    let text = text();
    // An error giving way to information keeps its two lines first.
    let mut line = settled(LOCK_MESSAGE, MessageKind::Error, FAILLOCK);
    line.set(2000, MessageKind::Info, UNLOCKING);
    line.observe(2010);
    assert_eq!(painter.row_share(&text, &line), RowShare::First(2));
    line.observe(2000 + MESSAGE_OUT_MS.max(MESSAGE_IN_MS));
    assert_eq!(painter.row_share(&text, &line), RowShare::Last);
    // Information giving way to an error: the error's share at once.
    let mut line = settled(LOCK_MESSAGE, MessageKind::Info, UNLOCKING);
    line.set(2000, MessageKind::Error, FAILED);
    line.observe(2010);
    assert_eq!(painter.row_share(&text, &line), RowShare::First(1));
    // A two-line error giving way to a one-line one: two while it fades.
    let mut line = settled(LOCK_MESSAGE, MessageKind::Error, FAILLOCK);
    line.set(2000, MessageKind::Error, FAILED);
    line.observe(2010);
    assert_eq!(painter.row_share(&text, &line), RowShare::First(2));
    // Cleared mid-fade: the one-line error leaves (the older line is
    // dropped), then nothing once the fade is over.
    line.clear(2050);
    line.observe(2060);
    assert_eq!(painter.row_share(&text, &line), RowShare::First(1));
    line.observe(2050 + MESSAGE_OUT_MS);
    assert_eq!(painter.row_share(&text, &line), RowShare::None);
}

/// A quieter line leaving as an error arrives fades where it was, not a
/// line lower where the field's tops now put a quieter line.
#[test]
fn a_quieter_line_leaving_fades_where_it_was() {
    for caps in [false, true] {
        let painter = MessagePainter::new(&afterglow(), 1.0, false);
        let field = FieldPainter::new(afterglow(), 1.0);
        let text = text();
        let mut v = view(PasswordFieldState::Failed);
        v.caps_lock = caps;
        let (w, h, x, y) = (420u32, 200u32, 20u32, 10u32);
        let mut line = settled(LOCK_MESSAGE, MessageKind::Info, UNLOCKING);
        v.row = painter.row_share(&text, &line);
        let before = field.message_tops(&v, y).1;
        line.set(2000, MessageKind::Error, FAILED);
        // The fades' first frame: the error not yet in, the leaving line
        // at full strength, alone on the canvas.
        line.observe(2000);
        v.row = painter.row_share(&text, &line);
        let tops = field.message_tops(&v, y);
        assert_eq!(tops.1, before + 20, "the quieter place moved down");
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
            painter.paint(&mut canvas, &mut self::text(), &line, x, tops);
        }
        let rows = inked_rows(&pixels, w);
        assert!(!rows.is_empty(), "caps {caps}: the leaving line shows");
        assert!(
            *rows.first().unwrap() >= before && *rows.last().unwrap() < before + 20,
            "caps {caps}: drawn at {rows:?}, it was at {before}"
        );
    }
}

/// A two-line error or lockout arriving over a quieter line moves the
/// quieter place down two lines; the leaving line still fades where it
/// was, two lines up from there, not one.
#[test]
fn a_quieter_line_leaving_a_two_line_arrival_fades_where_it_was() {
    type Arrive = fn(&mut MessageLine);
    let arrivals: [(&str, Arrive); 2] = [
        ("error", |line| line.set(2000, MessageKind::Error, FAILLOCK)),
        ("lockout", |line| {
            line.set_lockout(2000, 600_000, Account::Known, Some(FAILLOCK))
        }),
    ];
    for (what, arrive) in arrivals {
        for caps in [false, true] {
            let painter = MessagePainter::new(&afterglow(), 1.0, false);
            let field = FieldPainter::new(afterglow(), 1.0);
            let text = text();
            let mut v = view(PasswordFieldState::Failed);
            v.caps_lock = caps;
            let (w, h, x, y) = (420u32, 220u32, 20u32, 10u32);
            let mut line = settled(LOCK_MESSAGE, MessageKind::Info, UNLOCKING);
            v.row = painter.row_share(&text, &line);
            let before = field.message_tops(&v, y).1;
            arrive(&mut line);
            line.observe(2000);
            assert_eq!(painter.lines(&text, &line), 2, "{what}: two lines");
            v.row = painter.row_share(&text, &line);
            let tops = field.message_tops(&v, y);
            assert_eq!(tops.1, before + 40, "{what}: the quieter place moved");
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            {
                let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
                canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
                painter.paint(&mut canvas, &mut self::text(), &line, x, tops);
            }
            let rows = inked_rows(&pixels, w);
            assert!(
                !rows.is_empty(),
                "{what}, caps {caps}: the leaving line shows"
            );
            assert!(
                *rows.first().unwrap() >= before && *rows.last().unwrap() < before + 20,
                "{what}, caps {caps}: drawn at {rows:?}, it was at {before}"
            );
        }
    }
}

/// A frame stamped a little before a line was set or cleared (two clocks
/// read out of order) is the fade's start: the new line not yet in, the
/// leaving one still whole, and another frame asked for.
#[test]
fn a_frame_stamped_before_a_change_is_the_fades_start() {
    let blank = paint(&MessageLine::new(LOCK_MESSAGE), 1.0, (400, 120), (10, 10));
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set(1000, MessageKind::Info, UNLOCKING);
    let early = line.observe(995);
    assert_eq!(early.wake_ms, Some(0), "the fade landed early");
    assert_eq!(
        paint(&line, 1.0, (400, 120), (10, 10)),
        blank,
        "the new line showed before it was set"
    );

    let mut line = settled(LOCK_MESSAGE, MessageKind::Info, UNLOCKING);
    let whole = paint(&line, 1.0, (400, 120), (10, 10));
    line.clear(2000);
    let early = line.observe(1995);
    assert_eq!(early.wake_ms, Some(0), "the fade-out landed early");
    assert_eq!(
        paint(&line, 1.0, (400, 120), (10, 10)),
        whole,
        "the leaving line faded before it was cleared"
    );
}

#[test]
fn an_error_pushes_caps_lock_down_a_line() {
    let painter = FieldPainter::new(afterglow(), 1.0);
    let mut backing = [0u8; 16];
    let entry = super::PasswordEntry::new(&mut backing[..]);
    let (w, h) = (420, 200);
    let draw = |row| {
        let mut v = view(PasswordFieldState::Failed);
        v.caps_lock = true;
        v.elapsed_ms = 1000;
        v.row = row;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
            painter.paint(&mut canvas, &mut text(), &entry, &v, 30, 20);
        }
        let rows = inked_rows(&pixels, w);
        *rows.last().unwrap()
    };
    assert_eq!(draw(RowShare::First(1)), draw(RowShare::None) + 20);
    assert_eq!(draw(RowShare::First(2)), draw(RowShare::None) + 40);
}

/// The field's clock repaints its row when the message's share moves the
/// field's own lines (or takes the layout hint's place): every changed
/// pixel inside the frame's damage, at whole and fractional scales.
#[test]
fn the_fields_clock_repaints_its_row_when_a_message_takes_a_share() {
    for scale in [1.0f32, 1.5, 2.25] {
        let painter = FieldPainter::new(afterglow(), scale);
        let mut clock = super::FieldClock::new();
        let mut backing = [0u8; 16];
        let mut entry = super::PasswordEntry::new(&mut backing[..]);
        entry.insert_text("abc");
        let (w, h) = ((460.0 * scale) as u32, (240.0 * scale) as u32);
        let (x, y) = ((30.0 * scale) as u32, (30.0 * scale) as u32);
        let mut v = view(PasswordFieldState::Typing);
        v.caps_lock = true;
        v.layout = Some("en");
        v.layout_name = Some("English (US)");
        let mut before: Option<Vec<u8>> = None;
        let shares = [
            RowShare::None,
            RowShare::First(1),
            RowShare::First(2),
            RowShare::Last,
            RowShare::None,
        ];
        for (i, row) in shares.into_iter().enumerate() {
            v.row = row;
            let frame = clock.observe(
                &painter,
                10 + i as u32,
                &v,
                super::MaskState::of(&entry),
                (x, y),
            );
            v.motion = frame.motion;
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            {
                let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
                canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
                painter.paint(&mut canvas, &mut text(), &entry, &v, x, y);
            }
            if let Some(before) = &before {
                let n = diff_inside(
                    before,
                    &pixels,
                    w,
                    frame.damage,
                    &format!("{scale} {row:?}"),
                );
                assert!(n > 0, "{scale} {row:?}: the row moved");
            }
            before = Some(pixels);
        }
    }
}

#[test]
fn a_hint_is_quieter_than_information() {
    let w = 400;
    let peak = |kind| {
        let px = paint(&settled(LOCK_MESSAGE, kind, "mmm"), 1.0, (w, 80), (10, 10));
        px.as_chunks::<4>().0.iter().map(|p| p[0]).max().unwrap()
    };
    assert!(peak(MessageKind::Hint) < peak(MessageKind::Info));
    // Under high contrast, full strength.
    let mut style = afterglow();
    style.high_contrast = true;
    let painter = MessagePainter::new(&style, 1.0, false);
    let mut pixels = vec![0u8; (w * 80 * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, w, 80).unwrap();
        canvas.fill_rect(Span { x: 0, width: w }, 0, 80, BACKDROP);
        let line = settled(LOCK_MESSAGE, MessageKind::Hint, "mmm");
        painter.paint(&mut canvas, &mut text(), &line, 10, (10, 30));
    }
    let hc = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0])
        .max()
        .unwrap();
    assert_eq!(hc, peak(MessageKind::Info));
}

/// One step of a scripted session: what happens to the line at a time.
type Step = dyn Fn(&mut MessageLine, u32);

/// Every frame of a fade, a replacement, a countdown step and a clear
/// changes only pixels inside the painter's damage, at whole and
/// fractional scales.
#[test]
fn every_change_repaints_only_inside_its_damage_at_fractional_scales() {
    for scale in [1.0f32, 1.25, 1.5, 2.25] {
        let painter = MessagePainter::new(&linen(), scale, false);
        let (w, h) = ((440.0 * scale) as u32, (180.0 * scale) as u32);
        let (x, top) = ((20.0 * scale) as u32, (16.0 * scale) as u32);
        let damage = painter.damage(x, top);
        let mut line = MessageLine::new(LOCK_MESSAGE);
        let mut before = paint(&line, scale, (w, h), (x, top));
        let mut changes = 0;
        let script: [(u32, &Step); 6] = [
            (0, &|l, t| l.set(t, MessageKind::Info, UNLOCKING)),
            (400, &|l, t| l.set(t, MessageKind::Error, FAILLOCK)),
            (800, &|l, t| l.set_lockout(t, 2_500, Account::Typed, None)),
            (3_500, &|_, _| {}),
            (3_600, &|l, t| l.set(t, MessageKind::Hint, "hint")),
            (4_000, &|l, t| l.clear(t)),
        ];
        let mut now = 0;
        for (at, act) in script {
            while now < at {
                let frame = line.observe(now);
                // The frame loop's own pace: every 8 ms while a fade
                // runs, else straight to the next wake or event.
                let next = match frame.wake_ms {
                    Some(0) => now + 8,
                    Some(ms) => (now + ms).min(at),
                    None => at,
                };
                let after = paint(&line, scale, (w, h), (x, top));
                let n = diff_inside(&before, &after, w, damage, &format!("{scale} at {now}"));
                if n > 0 {
                    assert!(frame.changed, "{scale} at {now}: pixels moved unreported");
                    changes += 1;
                }
                before = after;
                now = next;
            }
            act(&mut line, now);
        }
        assert!(changes > 20, "{scale}: {changes} changed frames");
    }
}

/// The row at its tallest: a two-line error read first, "Caps Lock is
/// on", and a two-line line fading out after it. Every frame's changed
/// pixels lie in the damage, with the tops from the field's own
/// `message_tops` as the share moves, at whole and fractional scales.
#[test]
fn the_damage_covers_the_tallest_row() {
    // Twelve words: two lines at any scale.
    const LONG: &str = "mmmm mmmm mmmm mmmm mmmm mmmm mmmm mmmm mmmm mmmm mmmm mmmm";
    for scale in [1.0f32, 1.25, 1.5, 2.25] {
        let painter = MessagePainter::new(&linen(), scale, false);
        let field = FieldPainter::new(linen(), scale);
        let text = text();
        let (w, h) = ((440.0 * scale) as u32, (240.0 * scale) as u32);
        let (x, y) = ((20.0 * scale) as u32, (4.0 * scale) as u32);
        let mut v = view(PasswordFieldState::Failed);
        v.caps_lock = true;
        let mut line = MessageLine::new(LOCK_MESSAGE);
        let draw = |line: &MessageLine, v: &super::FieldView<'_>| {
            let tops = field.message_tops(v, y);
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            {
                let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
                canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
                painter.paint(&mut canvas, &mut self::text(), line, x, tops);
            }
            (pixels, tops.0)
        };
        let (mut before, _) = draw(&line, &v);
        let mut deepest = 0;
        let script: [(u32, &Step); 6] = [
            (0, &|l, t| l.set(t, MessageKind::Info, LONG)),
            // Mid-fade: a two-line error takes the row's first lines.
            (60, &|l, t| l.set(t, MessageKind::Error, LONG)),
            (600, &|l, t| l.set(t, MessageKind::Info, LONG)),
            (660, &|l, t| l.set(t, MessageKind::Error, FAILED)),
            (1200, &|l, t| l.clear(t)),
            (1600, &|_, _| {}),
        ];
        let mut now = 0;
        for (at, act) in script {
            while now < at {
                line.observe(now);
                v.row = painter.row_share(&text, &line);
                let (after, row_top) = draw(&line, &v);
                let damage = painter.damage(x, row_top);
                diff_inside(&before, &after, w, damage, &format!("{scale} at {now}"));
                if let Some(&last) = inked_rows(&after, w).last() {
                    deepest = deepest.max(last);
                }
                before = after;
                now += 8;
            }
            act(&mut line, now);
        }
        // The two-line line leaving really did reach the fifth line.
        let row_top = field.message_tops(&v, y).0;
        let line_px = (20.0 * scale).round() as u32;
        assert!(
            deepest >= row_top + 4 * line_px,
            "{scale}: the row never reached its fifth line ({deepest})"
        );
    }
}

#[test]
fn nothing_allocates_after_the_line_is_made() {
    let painter = MessagePainter::new(&afterglow(), 2.0, false);
    let mut text = text();
    let mut line = MessageLine::new(LOCK_MESSAGE);
    let (w, h) = (900, 300);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    // Past the bound's read limit (480 · 8 + 64 bytes): the most the
    // sanitizer ever holds.
    let long = "Account temporarily locked due to 3 failed logins ".repeat(200);
    // Warm the glyph cache.
    for words in [
        UNLOCKING,
        FAILLOCK,
        long.as_str(),
        "Too many attempts. 0123456789",
    ] {
        line.set(0, MessageKind::Error, words);
        line.observe(1000);
        painter.paint(&mut canvas, &mut text, &line, 20, (20, 40));
    }
    let (_, allocs) = count_allocations(|| {
        let mut now = 2000u32;
        for i in 0..40u32 {
            match i % 4 {
                0 => line.set(now, MessageKind::Info, UNLOCKING),
                1 => line.set(now, MessageKind::Error, &long),
                2 => line.set_lockout(now, 90_000 + i, Account::Typed, Some(FAILLOCK)),
                _ => line.set_lockout(now, 5000, Account::Known, Some(FAILLOCK)),
            }
            for _ in 0..30 {
                line.observe(now);
                let _ = painter.row_share(&text, &line);
                painter.paint(&mut canvas, &mut text, &line, 20, (20, 40));
                now += 16;
            }
        }
        line.clear(now);
        line.observe(now + 500);
    });
    assert_eq!(allocs, 0, "the line owns its buffers from the start");
}

#[test]
fn debug_names_the_kind_not_the_words() {
    let line = settled(LOCK_MESSAGE, MessageKind::Error, "secret-ish account name");
    let debug = format!("{line:?}");
    assert!(!debug.contains("secret"), "{debug}");
    assert!(debug.contains("Error"), "{debug}");
}

#[test]
fn a_tiny_canvas_and_a_far_row_clip_without_panicking() {
    let line = settled(LOCK_MESSAGE, MessageKind::Error, FAILLOCK);
    let mut text = text();
    for scale in [1.0, 4.0, f32::NAN, 0.0] {
        let painter = MessagePainter::new(&afterglow(), scale, true);
        for (w, h) in [(1u32, 1u32), (3, 400), (400, 3)] {
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            for at in [(0, (0, 0)), (u32::MAX, (u32::MAX, u32::MAX)), (w, (h, 0))] {
                painter.paint(&mut canvas, &mut text, &line, at.0, at.1);
                let _ = painter.damage(at.0, at.1.0);
            }
        }
    }
}

const GOLDEN_ERROR_TWO_LINES: u64 = 10096104538262744834;
const GOLDEN_LOCKOUT_MID_CROSSFADE: u64 = 16820906554603472744;
const GOLDEN_HINT_AT_ONE_AND_A_HALF: u64 = 15801255114134797037;

#[test]
fn golden_lines() {
    let mut wrong = Vec::new();
    let mut golden = |name: &str, actual: u64, want: u64| {
        if actual != want {
            wrong.push(format!("{name}: golden is {want}, drawn {actual}"));
        }
    };
    let line = settled(LOCK_MESSAGE, MessageKind::Error, FAILLOCK);
    golden(
        "an error on two lines",
        hash(&paint(&line, 1.0, (420, 100), (20, 10))),
        GOLDEN_ERROR_TWO_LINES,
    );
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set_lockout(0, 61_000, Account::Typed, None);
    line.observe(500);
    line.observe(1000);
    line.observe(1060);
    golden(
        "a lockout's step, 60 ms into the crossfade",
        hash(&paint(&line, 1.0, (420, 100), (20, 10))),
        GOLDEN_LOCKOUT_MID_CROSSFADE,
    );
    let line = settled(LOCK_MESSAGE, MessageKind::Hint, "a map");
    golden(
        "a hint at 1.5",
        hash(&paint(&line, 1.5, (640, 150), (30, 15))),
        GOLDEN_HINT_AT_ONE_AND_A_HALF,
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a clock tick, a message frame and the observes cost, at 1x and
/// 2x: printed, not checked.
#[test]
#[ignore = "timing; run by hand in release"]
fn clock_and_message_paint_timing() {
    use super::clock::{ClockAlign, ClockLayout, ClockPainter, ClockTime, ClockView, HourCycle};
    let mut text = text();
    for scale in [1.0f32, 2.0] {
        let (w, h) = ((900.0 * scale) as u32, (400.0 * scale) as u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        let style = afterglow();
        let clock = ClockPainter::new(style.foreground, true, 160, scale);
        let at = |m: u32| ClockView {
            time: ClockTime::new((m / 60 % 24) as u8, (m % 60) as u8, 2, 12, 1).unwrap(),
            cycle: HourCycle::H24,
            layout: ClockLayout::Kicker,
            align: ClockAlign::Left,
        };
        clock.paint(&mut canvas, &mut text, &at(0), 40, 20);
        let n = 500u32;
        let start = std::time::Instant::now();
        for m in 0..n {
            clock.paint(&mut canvas, &mut text, &at(m), 40, 20);
        }
        eprintln!("scale {scale}: clock tick paint: {:?}", start.elapsed() / n);

        let painter = MessagePainter::new(&style, scale, false);
        let mut line = MessageLine::new(LOCK_MESSAGE);
        line.set(0, MessageKind::Error, FAILLOCK);
        line.observe(1000);
        painter.paint(&mut canvas, &mut text, &line, 40, (300, 340));
        let n = 2000u32;
        let start = std::time::Instant::now();
        for _ in 0..n {
            painter.paint(&mut canvas, &mut text, &line, 40, (300, 340));
        }
        eprintln!(
            "scale {scale}: message paint (two lines): {:?}",
            start.elapsed() / n
        );
        let start = std::time::Instant::now();
        let mut now = 2000;
        line.set_lockout(now, 600_000, Account::Typed, None);
        for _ in 0..n {
            std::hint::black_box(line.observe(now));
            now += 16;
        }
        eprintln!(
            "scale {scale}: message observe (countdown): {:?}",
            start.elapsed() / n
        );
        // Mid cross-fade: both lines' shares, a frame's worst case.
        line.set(now, MessageKind::Error, FAILLOCK);
        line.set(now + 10, MessageKind::Info, UNLOCKING);
        line.observe(now + 20);
        let start = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(painter.row_share(&text, &line));
        }
        eprintln!(
            "scale {scale}: row share (cross-fade): {:?}",
            start.elapsed() / n
        );
    }
}
