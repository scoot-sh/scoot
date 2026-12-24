//! Draws the password screen with scootui, as a script says, and compares
//! every frame with the one the Blood program wrote for the same script.
//!
//! `lock-pixels SCRIPT compare < blood.out`, `lock-pixels SCRIPT write > out`
//! or `lock-pixels SCRIPT time ROUNDS`.

use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use scootui::auth_screen::band::{self, Band, Owed, Repaint, Scene};
use scootui::auth_screen::clock::ClockText;
use scootui::auth_screen::layout::{self, Layout};
use scootui::auth_screen::look::{self, Look};
use scootui::auth_screen::picture::{self, Picture};
use scootui::auth_screen::view::{self, CardContent, Inks, Kit};
use scootui::auth_screen::{account_picture, bake};
use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{
    Account, Avatar, AvatarPicture, FieldClock, FieldMotion, FieldView, HourCycle, MessageKind, MessageLine,
    PasswordEntry, PasswordFieldState, RowShare, SecretBuf,
};
use scootui::font;
use scootui::text::Text;

struct Screen {
    frame: Vec<u8>,
    size: (u32, u32),
    scale: u32,
    layout: Layout,
    inks: Inks,
    bands: [Band; 2],
    places: [Layout; 2],
    pixels: [Vec<u8>; 2],
    kit: Option<Kit>,
    field: FieldClock,
    row: MessageLine,
}

enum Row {
    Empty,
    Line(MessageKind, String),
    Lockout(u32, Option<String>),
}

struct State {
    look: Look,
    text: Option<Text>,
    picture: Option<Picture>,
    clock: ClockText,
    name: String,
    avatar: Avatar,
    card: bool,
    state: PasswordFieldState,
    elapsed: u32,
    entry: PasswordEntry<SecretBuf>,
    caps: bool,
    layout: Option<String>,
    row: Row,
    still: bool,
    screen: Option<Screen>,
}

struct Frame<'a> {
    rect: [u32; 4],
    damage: [u32; 4],
    wake: i32,
    pixels: &'a [u8],
}

fn load(path: &str, look: &Look) -> Option<Text> {
    let dark = bake::is_dark(look.background);
    let spec = font::Spec {
        file: Some(Path::new(path)),
        weights: &view::WEIGHTS,
        display: &[view::time_weight(dark)],
        ..font::Spec::default()
    };
    font::text_with(&spec).ok().map(|(text, _)| text)
}

/// A picture no codec is needed for: slow waves with a little noise.
fn noise(width: u32, height: u32, mut seed: u32) -> Picture {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = seed & 0x0f0f0f;
            let r = (x * 255 / width) & 0xf0;
            let g = (y * 255 / height) & 0xf0;
            let b = ((x + y) / 3) & 0xf0;
            pixels.push(0xff00_0000 | ((r << 16 | g << 8 | b) + n));
        }
    }
    Picture { width, height, pixels }
}

fn fit(s: &State, width: u32, height: u32, scale: u32) -> Screen {
    let mut frame = vec![0u8; (width * height * 4) as usize];
    match &s.picture {
        Some(p) => picture::cover(p, width, height, &mut frame),
        None => {
            let pixel = s.look.background.xrgb8888().to_le_bytes();
            frame.chunks_exact_mut(4).for_each(|px| px.copy_from_slice(&pixel));
        }
    }
    let dark = bake::is_dark(s.look.background);
    let mut layout = layout::layout(width, height, scale, s.look.side, true);
    if let Some(text) = &s.text {
        layout.fit_clock(text.measure_run(None, "00:00", view::time_run(layout.time.em, dark)));
    }
    let colors = bake::Colors {
        background: s.look.background,
        foreground: s.look.foreground,
        accent: s.look.accent,
    };
    bake::bake(&mut frame, (width, height), &layout, colors, s.look.high_contrast);
    let average = view::average(&frame, width, layout.clock).unwrap_or(s.look.background);
    let inks = Inks::new(&s.look, average, dark);
    let bands = band::split(&layout, scale, width, height);
    let places = bands.map(|b| layout.within(b.rect));
    let pixels = bands.map(|b| {
        let mut out = vec![0u8; (b.rect.w * b.rect.h * 4) as usize];
        let whole = layout::Rect { x: 0, y: 0, w: b.rect.w, h: b.rect.h };
        band::restore(&mut out, b.rect, &frame, width, whole);
        out
    });
    let mut row = MessageLine::new(LOCK_MESSAGE);
    row.set_reduced_motion(s.still);
    Screen {
        frame,
        size: (width, height),
        scale,
        layout,
        inks,
        bands,
        places,
        pixels,
        kit: None,
        field: FieldClock::new(),
        row,
    }
}

fn paint(s: &mut State, now: u32, clock: bool, card: bool, mut out: impl FnMut(Frame<'_>)) {
    let Some(screen) = s.screen.as_mut() else { return };
    let row = &mut screen.row;
    if s.card && card {
        match &s.row {
            Row::Empty => row.clear(now),
            Row::Line(kind, text) => row.set(now, *kind, text),
            Row::Lockout(left, pam) => row.set_lockout(now, *left, Account::Known, pam.as_deref()),
        }
    }
    // A clock over the card brings the card along, as the locker's band does.
    let both = |at: usize| {
        let place = &screen.places[at];
        place.card.is_some_and(|c| !view::intersect(place.clock, c.rect).is_empty())
    };
    let seen = s.card && (card || clock && (both(0) || both(1)));
    let row_wake = if seen { row.observe(now).wake_ms } else { None };
    if card && !s.card {
        screen.field = FieldClock::new();
        *row = MessageLine::new(LOCK_MESSAGE);
        row.set_reduced_motion(s.still);
    }
    for at in 0..2 {
        let band = screen.bands[at];
        if band.rect.is_empty() {
            continue;
        }
        let place = &screen.places[at];
        let owes = band.owes(Repaint { clock, card });
        let mut wake = None;
        let placed = place.card.filter(|_| s.card && band.holds.card);
        let mut content = CardContent {
            name: &s.name,
            entry: &s.entry,
            field: FieldView {
                state: s.state,
                focused: true,
                caps_lock: s.caps,
                layout: s.layout.as_deref().map(view::short_layout),
                layout_name: None,
                layout_switch: None,
                prompt: "",
                elapsed_ms: s.elapsed,
                reduced_motion: s.still,
                compact: false,
                motion: FieldMotion::SETTLED,
                row: RowShare::None,
            },
            message: &screen.row,
        };
        if let Some(placed) = &placed {
            let kit = screen
                .kit
                .get_or_insert_with(|| Kit::new(&s.look, screen.inks.dark, screen.scale, placed));
            s.avatar.prepare(kit.avatar_diameter());
            if owes.card || (owes.clock && !view::intersect(place.clock, placed.rect).is_empty()) {
                // Without a font no words are shown, and none change.
                if let Some(text) = s.text.as_mut() {
                    wake = row_wake;
                    let field = view::observe_field(&mut screen.field, now, text, placed, &mut content, kit);
                    wake = wake.into_iter().chain(field).min();
                }
            }
        }
        let scene = Scene {
            look: &s.look,
            layout: place,
            clock: &s.clock,
            inks: screen.inks,
            card: placed.and(screen.kit.as_ref()).map(|kit| (&content, kit, &s.avatar)),
        };
        let damage = band::paint(
            &mut screen.pixels[at],
            band,
            &screen.frame,
            screen.size.0,
            Owed::Regions(owes),
            s.text.as_mut(),
            &scene,
        );
        let damage = if damage.is_empty() { layout::Rect::default() } else { damage };
        out(Frame {
            rect: [band.rect.x, band.rect.y, band.rect.w, band.rect.h],
            damage: [damage.x, damage.y, damage.w, damage.h],
            wake: wake.map_or(-1, |w| w as i32),
            pixels: &screen.pixels[at],
        });
    }
}

#[derive(Default)]
struct Totals {
    frames: u32,
    differing_frames: u32,
    pixels: u64,
    differing: u64,
    largest: u8,
    other: u32,
    last: HashMap<[u32; 4], Vec<u8>>,
}

fn compare(line: usize, words: &str, frame: &Frame<'_>, input: &mut impl Read, t: &mut Totals) {
    let mut head = [0u8; 36];
    if input.read_exact(&mut head).is_err() {
        println!("{line}: the Blood program wrote no more frames");
        std::process::exit(1);
    }
    let word = |i: usize| i32::from_le_bytes([head[i * 4], head[i * 4 + 1], head[i * 4 + 2], head[i * 4 + 3]]);
    let same_rect = (0..4).all(|i| word(i) == frame.rect[i] as i32);
    let mut theirs = vec![0u8; (word(2) * word(3) * 4) as usize];
    input.read_exact(&mut theirs).expect("a whole frame");
    t.frames += 1;
    if !same_rect {
        println!("{line}: {words}: rect {:?}, Blood {:?}", frame.rect, [word(0), word(1), word(2), word(3)]);
        t.differing_frames += 1;
        return;
    }
    // Blood paints less anew than Rust, but every change must be told.
    let told: [i32; 4] = std::array::from_fn(|i| word(4 + i));
    let last = t.last.insert(frame.rect, theirs.clone()).filter(|_| words.starts_with("paint"));
    let untold = last.is_some_and(|last| {
        let at = |i: usize| ((i as u32 % frame.rect[2]) as i32, (i as u32 / frame.rect[2]) as i32);
        last.chunks_exact(4).zip(theirs.chunks_exact(4)).enumerate().any(|(i, (a, b))| {
            let (x, y) = at(i);
            a != b && !(x >= told[0] && x < told[0] + told[2] && y >= told[1] && y < told[1] + told[3])
        })
    });
    let d = frame.damage.map(|v| v as i32);
    let within = told[2] == 0
        || told[0] >= d[0] && told[1] >= d[1] && told[0] + told[2] <= d[0] + d[2] && told[1] + told[3] <= d[1] + d[3];
    if untold {
        println!("{line}: {words}: changed outside of {told:?}");
    }
    let same_rest = !untold && within && word(8) == frame.wake;
    if !same_rest {
        println!(
            "{line}: {words}: damage {:?} wake {}, Blood {:?} wake {}",
            frame.damage, frame.wake, [word(4), word(5), word(6), word(7)], word(8)
        );
        t.other += 1;
    }
    let (mut n, mut largest, mut first) = (0u64, 0u8, None);
    for (i, (a, b)) in frame.pixels.chunks_exact(4).zip(theirs.chunks_exact(4)).enumerate() {
        if a != b {
            n += 1;
            first.get_or_insert((i as u32 % frame.rect[2], i as u32 / frame.rect[2], a.to_vec(), b.to_vec()));
            largest = a.iter().zip(b).fold(largest, |m, (a, b)| m.max(a.abs_diff(*b)));
        }
    }
    t.pixels += frame.pixels.len() as u64 / 4;
    t.differing += n;
    t.largest = t.largest.max(largest);
    if n > 0 {
        t.differing_frames += 1;
        println!("{line}: {words}: rect {:?}: {n} pixels differ, by {largest} at most, first {first:?}", frame.rect);
    }
}

fn shortest(rounds: u32, mut what: impl FnMut()) -> Duration {
    (0..rounds)
        .map(|_| {
            let start = Instant::now();
            what();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let script = std::fs::read_to_string(&args[1]).expect("a script");
    let mode = args[2].as_str();
    let rounds: u32 = args.get(3).map_or(1, |n| n.parse().expect("a count"));
    let mut input = BufReader::with_capacity(1 << 20, std::io::stdin().lock());
    let mut output = std::io::stdout();
    let mut totals = Totals::default();
    let mut s = State {
        look: Look::default(),
        text: None,
        picture: None,
        clock: ClockText::default(),
        name: "steve".into(),
        avatar: Avatar::new("steve", ""),
        card: true,
        state: PasswordFieldState::Idle,
        elapsed: 0,
        entry: PasswordEntry::new(SecretBuf::new(4096)),
        caps: false,
        layout: None,
        row: Row::Empty,
        still: false,
        screen: None,
    };
    let mut font = String::from("-");
    for (n, words) in script.lines().enumerate() {
        let w: Vec<&str> = words.split('\t').collect();
        let num = |i: usize| w[i].parse::<u32>().expect("a number");
        let mut emit = |frame: Frame<'_>| match mode {
            "compare" => compare(n + 1, words, &frame, &mut input, &mut totals),
            "write" => {
                for v in frame.rect.iter().chain(&frame.damage) {
                    output.write_all(&v.to_le_bytes()).unwrap();
                }
                output.write_all(&frame.wake.to_le_bytes()).unwrap();
                output.write_all(frame.pixels).unwrap();
            }
            _ => {}
        };
        match w[0] {
            "font" => {
                font = w[1].into();
                s.text = if w[1] == "-" { None } else { load(w[1], &s.look) };
            }
            "look" => {
                s.look = if w[1] == "-" {
                    Look::default()
                } else {
                    look::parse(&std::fs::read_to_string(w[1]).expect("a look")).0
                };
                s.still = s.look.reduced_motion();
                if font != "-" {
                    s.text = load(&font, &s.look);
                }
            }
            "contrast" => {
                s.look = s.look.clone().contrasted();
                s.still = s.look.reduced_motion();
                if font != "-" {
                    s.text = load(&font, &s.look);
                }
            }
            "picture" => s.picture = (w[1] != "-").then(|| picture::load_picture(Path::new(w[1])).expect("a picture")),
            "noise" => s.picture = Some(noise(num(1), num(2), num(3))),
            "fit" => {
                totals.last.clear();
                let best = shortest(rounds, || {
                    s.screen = None;
                    s.screen = Some(fit(&s, num(1), num(2), num(3)));
                });
                if mode == "time" {
                    println!("{words}: {best:?}");
                }
            }
            "strip" => {
                let screen = s.screen.as_ref().expect("a fit first");
                let (width, height) = screen.size;
                emit(Frame { rect: [0, 0, width, height], damage: [0; 4], wake: -1, pixels: &screen.frame });
                let _ = &screen.layout;
            }
            "time" => {
                s.clock.set_cycle(if w[7] == "12" { HourCycle::H12 } else { HourCycle::H24 });
                s.clock.update(w[1].parse().expect("a time"), &scoot_rt::tz::tzif::Tz::utc());
            }
            "who" => {
                s.name = w[1].into();
                s.avatar = Avatar::new(w[2], w[3]);
                if w[4] != "-" {
                    let bytes = std::fs::read(w[4]).expect("an avatar");
                    let image = account_picture::decode(&bytes).expect("a picture");
                    let picture = AvatarPicture::new(&image.pixels, image.width, image.height).expect("a size");
                    s.avatar = s.avatar.clone().with_picture(picture);
                }
            }
            "card" => s.card = w[1] == "1",
            "state" => {
                s.state = match w[1] {
                    "Idle" => PasswordFieldState::Idle,
                    "Typing" => PasswordFieldState::Typing,
                    "Checking" => PasswordFieldState::Checking,
                    "Failed" => PasswordFieldState::Failed,
                    "Lockout" => PasswordFieldState::Lockout,
                    _ => PasswordFieldState::Disabled,
                };
                s.elapsed = num(2);
            }
            "mask" => {
                s.entry.clear();
                s.entry.insert_text(&"a".repeat(num(1) as usize));
                for _ in num(2)..num(1) {
                    s.entry.move_left();
                }
                if w[3] == "1" {
                    s.entry.select_all();
                }
            }
            "caps" => s.caps = w[1] == "1",
            "layout" => s.layout = (w[1] != "-").then(|| w[1].into()),
            "row" => {
                s.row = match w[1] {
                    "Empty" => Row::Empty,
                    "Lockout" => Row::Lockout(num(2), (w[3] != "-").then(|| w[3].replace('|', "\n"))),
                    kind => Row::Line(
                        match kind {
                            "Info" => MessageKind::Info,
                            "Hint" => MessageKind::Hint,
                            "Warning" => MessageKind::Warning,
                            _ => MessageKind::Error,
                        },
                        w[2].replace('|', "\n"),
                    ),
                }
            }
            "paint" => {
                let best = shortest(rounds, || paint(&mut s, num(1), w[2] == "1", w[3] == "1", &mut emit));
                if mode == "time" {
                    println!("{words}: {best:?}");
                }
            }
            "" | "#" => {}
            other => panic!("no such line: {other}"),
        }
    }
    if mode == "compare" {
        println!(
            "{} frames, {} pixels: {} frames differ, {} pixels differ, by {} at most; {} other differences",
            totals.frames, totals.pixels, totals.differing_frames, totals.differing, totals.largest, totals.other
        );
    }
}
