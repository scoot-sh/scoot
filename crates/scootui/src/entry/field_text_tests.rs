//! The field's text: the chip in its semibold face, an echoed prompt
//! (its text, the newest end in view, its caret and selection), the
//! prompt's label above the field and the row under it, read back from
//! pixels; hostile strings stay inside the field; nothing allocates.

use ab_glyph::{FontArc, FontVec};
use scootbg_mem::count_allocations;

use super::field::{FieldPainter, FieldView, MaskState, PasswordFieldState};
use super::field_motion::FieldClock;
use super::field_tests::{BACKDROP, afterglow, linen, text, view};
use super::field_text::join;
use super::line::Entry;
use super::password::PasswordEntry;
use crate::class::MAX_TEXT;
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{
    FIELD_HEIGHT, FIELD_WIDTH, LABEL_GAP, LABEL_LINE, MESSAGE_GAP, MESSAGE_LINE,
};
use crate::testfont;
use crate::text::Text;

const W: u32 = 460;
const H: u32 = 200;
const X: u32 = 40;
const Y: u32 = 64;

/// The field's lead at 1x: 0.42 of its height.
const LEAD: u32 = 20;

fn font(bytes: Vec<u8>) -> FontArc {
    FontArc::new(FontVec::try_from_vec(bytes).unwrap())
}

fn canvas_pixels() -> Vec<u8> {
    vec![0u8; (W * H * 4) as usize]
}

fn wash(canvas: &mut Canvas<'_>) {
    canvas.fill_rect(Span { x: 0, width: W }, 0, H, BACKDROP);
}

fn px(pixels: &[u8], x: u32, y: u32) -> Color {
    let i = ((y * W + x) * 4) as usize;
    Color {
        r: pixels[i + 2],
        g: pixels[i + 1],
        b: pixels[i],
    }
}

/// How many pixels in `area` are within 24 of `c` on every channel.
fn count_near(pixels: &[u8], area: Rect, c: Color) -> usize {
    let mut n = 0;
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            let p = px(pixels, x, y);
            let close =
                p.r.abs_diff(c.r) <= 24 && p.g.abs_diff(c.g) <= 24 && p.b.abs_diff(c.b) <= 24;
            n += usize::from(close);
        }
    }
    n
}

/// How many pixels in `area` differ from the backdrop.
fn inked(pixels: &[u8], area: Rect) -> usize {
    (area.y..area.y + area.height)
        .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x, y)))
        .filter(|&(x, y)| px(pixels, x, y) != BACKDROP)
        .count()
}

fn render(text: &mut Text, chars: usize, v: &FieldView<'_>) -> Vec<u8> {
    let painter = FieldPainter::new(afterglow(), 1.0);
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    for _ in 0..chars {
        entry.insert_text("x");
    }
    let mut pixels = canvas_pixels();
    {
        let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
        wash(&mut canvas);
        painter.paint(&mut canvas, text, &entry, v, X, Y);
    }
    pixels
}

fn render_echo(entry: &Entry, v: &FieldView<'_>) -> Vec<u8> {
    let painter = FieldPainter::new(afterglow(), 1.0);
    let mut pixels = canvas_pixels();
    {
        let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
        wash(&mut canvas);
        painter.paint_echo(&mut canvas, &mut text(), entry, v, X, Y);
    }
    pixels
}

/// The lifted field's center row.
const CY: u32 = Y - 4 + FIELD_HEIGHT / 2;

#[test]
fn the_chip_label_draws_in_the_semibold_face() {
    // The 600 face is the proportional test font, the regular the plain
    // one: the chip drawn with both matches the chip drawn with the
    // proportional font alone, glyph for glyph.
    let semibold = Text::new(font(testfont::build())).with_face(
        600,
        false,
        font(testfont::build_proportional()),
    );
    let only = Text::new(font(testfont::build_proportional()));
    let regular = text();
    let mut v = view(PasswordFieldState::Typing);
    v.layout = Some("18");
    let chip = Rect {
        x: X + 280,
        y: CY - 11,
        width: FIELD_WIDTH - 280 - 16,
        height: 22,
    };
    let [a, b, c] = [semibold, only, regular].map(|mut t| render(&mut t, 2, &v));
    let same = |p: &[u8], q: &[u8]| {
        (chip.y..chip.y + chip.height)
            .all(|y| (chip.x..chip.x + chip.width).all(|x| px(p, x, y) == px(q, x, y)))
    };
    assert!(same(&a, &b), "the chip is the 600 face's");
    assert!(!same(&a, &c), "and not the regular one's");
}

#[test]
fn an_echoed_prompt_draws_its_text_and_the_caret_after_it() {
    let s = afterglow();
    let mut entry = Entry::new(64);
    entry.insert_text("123");
    let v = view(PasswordFieldState::Typing);
    let pixels = render_echo(&entry, &v);
    // The text starts at the lead: foreground ink in the first glyphs'
    // box, none before it.
    let glyphs = Rect {
        x: X + LEAD,
        y: CY - 8,
        width: 30,
        height: 16,
    };
    assert!(count_near(&pixels, glyphs, s.foreground) > 20);
    let before = Rect {
        x: X + 4,
        y: CY - 8,
        width: LEAD - 8,
        height: 16,
    };
    assert_eq!(count_near(&pixels, before, s.foreground), 0);
    // No mask dots: the echo replaces them.
    let masked = render(&mut text(), 3, &v);
    assert_ne!(pixels, masked);
    // The caret 3 px after the text: three 16 px glyphs of 0.6 em plus
    // 0.02 em each, 29.76 px.
    let caret = X + LEAD + 30 + 3;
    let at = px(&pixels, caret, CY);
    assert!(
        at.r.abs_diff(s.accent.r) <= 4 && at.g.abs_diff(s.accent.g) <= 4,
        "{at:?}"
    );
    // Home: centered on the text's start.
    entry.move_home();
    let home = render_echo(&entry, &v);
    let at = px(&home, X + LEAD - 1, CY);
    assert!(at.r.abs_diff(s.accent.r) <= 4, "{at:?}");
    assert_ne!(px(&home, caret, CY), s.accent);
}

#[test]
fn a_long_echo_keeps_its_newest_end_in_view_inside_the_field() {
    let s = afterglow();
    let mut entry = Entry::new(256);
    entry.insert_text(&"1234567890".repeat(8));
    let pixels = render_echo(&entry, &view(PasswordFieldState::Typing));
    // Ink up to the room's end (the dots' right, less the caret's room)...
    let g = FieldPainter::new(s, 1.0).geometry(&view(PasswordFieldState::Typing));
    let end = Rect {
        x: X + g.right - 20,
        y: CY - 8,
        width: 12,
        height: 16,
    };
    assert!(count_near(&pixels, end, s.foreground) > 10);
    // ... and none left of the lead, where the start scrolled out.
    let before = Rect {
        x: X + 2,
        y: CY - 8,
        width: LEAD - 3,
        height: 16,
    };
    assert_eq!(count_near(&pixels, before, s.foreground), 0);
    // The caret at the end keeps its room: its right edge is the room's,
    // not past it.
    let accent = |x: u32| {
        let at = px(&pixels, x, CY);
        at.r.abs_diff(s.accent.r) <= 4 && at.g.abs_diff(s.accent.g) <= 4
    };
    assert!(accent(X + g.right - 1), "the caret ends at the room's end");
    assert!(!accent(X + g.right + 1), "nothing of it past the room");
    // A selection sits on accent.
    entry.select_all();
    let selected = render_echo(&entry, &view(PasswordFieldState::Typing));
    let band = Rect {
        x: X + LEAD + 4,
        y: CY - 2,
        width: 100,
        height: 4,
    };
    assert!(count_near(&selected, band, s.accent) > 200);
}

#[test]
fn an_echo_edit_repaints_within_the_interior() {
    let s = linen();
    let painter = FieldPainter::new(s, 1.5);
    let v = view(PasswordFieldState::Typing);
    let g = painter.geometry(&v);
    let (w, h) = ((W as f32 * 1.5) as u32, (H as f32 * 1.5) as u32);
    let (x, y) = (60, 96);
    let draw = |entry: &Entry| {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
            painter.paint_echo(&mut canvas, &mut text(), entry, &v, x, y);
        }
        pixels
    };
    let mut entry = Entry::new(256);
    entry.insert_text("12");
    let edits: [fn(&mut Entry); 4] = [
        |e| {
            e.insert_text("3");
        },
        |e| e.move_left(),
        |e| e.select_all(),
        |e| {
            e.insert_text(&"9".repeat(60));
        },
    ];
    for edit in edits {
        let before = MaskState::of_text(&entry);
        let a = draw(&entry);
        edit(&mut entry);
        let after = MaskState::of_text(&entry);
        let b = draw(&entry);
        let damage = g.keystroke_damage(x, y, before, after);
        assert_eq!(damage, g.interior(x, y));
        for (i, (p, q)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
            if p != q {
                let (px, py) = (i as u32 % w, i as u32 / w);
                assert!(
                    px >= damage.x
                        && px < damage.x + damage.width
                        && py >= damage.y
                        && py < damage.y + damage.height,
                    "({px}, {py}) outside {damage:?}"
                );
            }
        }
    }
}

#[test]
fn the_prompt_is_the_placeholder_and_a_label_unless_it_asks_for_the_password() {
    let mut v = view(PasswordFieldState::Idle);
    assert_eq!(v.placeholder(), "Password");
    assert_eq!(v.label_text(), None);
    v.prompt = "PASSWORD";
    assert_eq!(v.label_text(), None);
    v.prompt = "Verification code";
    assert_eq!(v.placeholder(), "Verification code");
    assert_eq!(v.label_text(), Some("Verification code"));
    v.prompt = "Username";
    assert_eq!((v.placeholder(), v.label_text()), ("Username", None));
    v.state = PasswordFieldState::Lockout;
    // Who names the prompt keeps it: the login screen's own wait says
    // nothing of the account.
    v.prompt = "Password";
    assert_eq!(v.placeholder(), "Password");
    v.prompt = "";
    assert_eq!(v.placeholder(), "Locked");

    // The label's line, above the ring's reach on the lifted field.
    let band = Rect {
        x: X,
        y: Y - LABEL_GAP - LABEL_LINE,
        width: FIELD_WIDTH,
        height: LABEL_LINE - 2,
    };
    let mut v = view(PasswordFieldState::Typing);
    v.prompt = "123";
    let labelled = render(&mut text(), 2, &v);
    assert!(inked(&labelled, band) > 20);
    for (state, prompt) in [
        (PasswordFieldState::Typing, "Password"),
        (PasswordFieldState::Typing, ""),
        (PasswordFieldState::Lockout, "123"),
    ] {
        v.state = state;
        v.prompt = prompt;
        let bare = render(&mut text(), 2, &v);
        assert_eq!(inked(&bare, band), 0, "{state:?} {prompt:?}");
    }
}

#[test]
fn the_row_says_caps_lock_then_the_layout_hint() {
    let s = afterglow();
    let line = |n: u32| Rect {
        x: X,
        y: Y + FIELD_HEIGHT + MESSAGE_GAP + n * MESSAGE_LINE,
        width: FIELD_WIDTH,
        height: MESSAGE_LINE,
    };
    let ink = |pixels: &[u8], n| count_near(pixels, line(n), s.foreground);
    let mut v = view(PasswordFieldState::Typing);
    v.layout = Some("en");
    v.layout_name = Some("1");
    let mut clock = FieldClock::new();
    let painter = FieldPainter::new(s, 1.0);
    let hint = clock
        .observe(&painter, 0, &v, MaskState::new(2, 2, false), (X, Y))
        .motion;
    assert!(hint.hint);
    // Neither line.
    let plain = render(&mut text(), 2, &v);
    assert_eq!((ink(&plain, 0), ink(&plain, 1)), (0, 0));
    // The hint alone sits on the first line.
    v.motion = hint;
    let hinted = render(&mut text(), 2, &v);
    assert!(ink(&hinted, 0) > 20);
    assert_eq!(ink(&hinted, 1), 0);
    // Caps Lock first, the hint under it.
    v.caps_lock = true;
    let both = render(&mut text(), 2, &v);
    assert!(ink(&both, 0) > 20 && ink(&both, 1) > 20);
    assert_ne!(both, hinted);
    // A failure takes the hint's place (the caller's line); unfocused,
    // no Caps Lock line.
    v.state = PasswordFieldState::Failed;
    v.focused = false;
    v.elapsed_ms = 1000;
    let quiet = render(&mut text(), 2, &v);
    assert_eq!((ink(&quiet, 0), ink(&quiet, 1)), (0, 0));
}

#[test]
fn a_quiet_field_holds_no_dots() {
    let v = view(PasswordFieldState::Disabled);
    let with = render(&mut text(), 6, &v);
    let without = render(&mut text(), 0, &v);
    assert_eq!(with, without);
    let lock = view(PasswordFieldState::Lockout);
    assert_eq!(render(&mut text(), 6, &lock), render(&mut text(), 0, &lock));
}

#[test]
fn hostile_strings_stay_inside_the_field_and_never_panic() {
    let s = afterglow();
    let long = "8".repeat(10_000);
    let wide = "\u{10FFFF}".repeat(3000);
    let mut v = view(PasswordFieldState::Typing);
    v.layout = Some(&wide);
    v.layout_name = Some(&long);
    v.layout_switch = Some(&wide);
    v.prompt = &long;
    v.caps_lock = true;
    let mut clock = FieldClock::new();
    let painter = FieldPainter::new(s, 1.0);
    v.motion = clock
        .observe(&painter, 0, &v, MaskState::new(3, 3, false), (X, Y))
        .motion;
    let pixels = render(&mut text(), 3, &v);
    // Nothing past the field's right edge but its ring, halo and shadow.
    let beyond = Rect {
        x: X + FIELD_WIDTH + 12,
        y: 0,
        width: W - X - FIELD_WIDTH - 12,
        height: H,
    };
    for y in beyond.y..beyond.y + beyond.height {
        for x in beyond.x..beyond.x + beyond.width {
            assert_eq!(px(&pixels, x, y), BACKDROP, "({x}, {y})");
        }
    }
    let mut buf = [0u8; MAX_TEXT];
    let joined = join(&["Layout: ", &wide, " · "], &mut buf);
    assert!(joined.len() <= MAX_TEXT && joined.starts_with("Layout: "));
}

#[test]
fn painting_an_echo_and_the_rows_allocates_nothing() {
    let painter = FieldPainter::new(afterglow(), 1.0);
    let mut text = text();
    let mut entry = Entry::new(64);
    let mut pixels = canvas_pixels();
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    let mut v = view(PasswordFieldState::Typing);
    v.layout = Some("de");
    v.layout_name = Some("1");
    v.layout_switch = Some("2");
    v.prompt = "3";
    v.caps_lock = true;
    let mut clock = FieldClock::new();
    v.motion = clock
        .observe(&painter, 0, &v, MaskState::of_text(&entry), (X, Y))
        .motion;
    entry.insert_text("12");
    // Warm the glyph cache.
    painter.paint_echo(&mut canvas, &mut text, &entry, &v, X, Y);
    entry.clear();
    painter.paint_echo(&mut canvas, &mut text, &entry, &v, X, Y);
    let (_, allocs) = count_allocations(|| {
        for i in 0..40 {
            entry.insert_text(if i % 2 == 0 { "1" } else { "2" });
            if i % 5 == 0 {
                entry.move_left();
            }
            painter.paint_echo(&mut canvas, &mut text, &entry, &v, X, Y);
        }
    });
    assert_eq!(allocs, 0, "the echo, the label and the row own no heap");
}

#[test]
fn a_cut_measures_in_its_runs_face() {
    use crate::ellipsis::{Cut, cut, cut_run};
    use crate::text::{Face, Run};
    let text = Text::new(font(testfont::build())).with_face(
        600,
        false,
        font(testfont::build_proportional()),
    );
    let (mut a, mut b) = ([0u8; MAX_TEXT], [0u8; MAX_TEXT]);
    // Eight `1`s at a 10 px em: 48 px in the regular face, 32 in the
    // proportional 600 one.
    let plain = match cut(&text, "11111111", 10.0, 40, &mut a) {
        Cut::Shown(s) => s.to_owned(),
        _ => panic!("the regular face needs a cut"),
    };
    match cut_run(&text, "11111111", Run::new(10.0), 40, &mut b) {
        Cut::Shown(s) => assert_eq!(s, plain),
        _ => panic!("a plain run is the plain cut"),
    }
    let semibold = Run::new(10.0).with_face(Face::weight(600));
    assert!(matches!(
        cut_run(&text, "11111111", semibold, 40, &mut b),
        Cut::Fits
    ));
}
