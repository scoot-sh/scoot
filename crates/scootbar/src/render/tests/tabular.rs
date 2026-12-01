//! Tabular digits through the bar: a clock in a font with proportional
//! digits keeps its span all day, so a minute tick repaints and damages
//! the clock's span only, never the whole bar. Counted over the 1,440
//! minutes of a day, with the clock's digits proportional (what the bar
//! did before) and tabular (what the numeric modules set now).
//!
//! The ignored bench beside the counts times the same day through the real
//! paint path, release:
//!
//! ```sh
//! taskset -c 2 cargo test -p scootbar --release --bin scootbar -- --ignored --nocapture minute_ticks
//! ```

use std::cell::Cell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ab_glyph::{FontArc, FontVec};
use rustix::event::PollFlags;

use crate::density::Scale;
use crate::layout::Section;
use crate::modules::{Module, OutputView, Placed, Sources, Update, View};
use crate::outputs::{Frame, Size};
use crate::paint::{Canvas, Span};
use crate::render::{Record, Scene, Style, damage, paint};
use crate::testfont;
use crate::text::{Digits, Text};
use crate::theme::Theme;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 36;
const MINUTES: u32 = 24 * 60;

/// A clock showing `HH:MM` for the minute of the day it is set to, its
/// digits as given; or fixed text (`label`), like any other module.
struct Clock {
    minute: Option<Rc<Cell<u32>>>,
    label: &'static str,
    digits: Digits,
}

impl Module for Clock {
    fn sources<'fd>(&'fd self, _: &mut Sources<'_, 'fd>) {}

    fn on_ready(&mut self, _: usize, _: PollFlags) -> Update {
        Update::Changed
    }

    fn view(&self, _: &OutputView<'_>, view: &mut View) {
        match &self.minute {
            Some(minute) => {
                let m = minute.get();
                let _ = write!(view.text_mut(), "{:02}:{:02}", m / 60 % 24, m % 60);
            }
            None => {
                let _ = view.text_mut().write_str(self.label);
            }
        }
        view.set_digits(self.digits);
    }
}

struct Day {
    placed: Vec<Placed>,
    minute: Rc<Cell<u32>>,
    scene: Scene,
    text: Text,
    style: Style,
    frame: Frame,
    pixels: Vec<u8>,
    /// What the buffer shows (one buffer: the surface's record is the
    /// same).
    record: Record,
    /// What the compositor was told.
    shown: Record,
    damage: Vec<Span>,
}

/// What a day of minute ticks did.
#[derive(Debug, PartialEq, Eq)]
struct Tally {
    /// Ticks whose damage was the whole bar.
    whole: u32,
    /// Ticks that damaged only the clock's span.
    span: u32,
    /// Times the layout's revision moved.
    relayouts: u64,
}

impl Day {
    /// A bar like a real one: a label on the left, the clock in the
    /// center, a percent on the right, all in `font`, the clock's digits
    /// `digits`.
    fn new(font: Vec<u8>, digits: Digits) -> Self {
        let minute = Rc::new(Cell::new(0));
        let modules: [(Section, Clock); 3] = [
            (
                Section::Left,
                Clock {
                    minute: None,
                    label: "1 2 3",
                    digits: Digits::Proportional,
                },
            ),
            (
                Section::Center,
                Clock {
                    minute: Some(minute.clone()),
                    label: "",
                    digits,
                },
            ),
            (
                Section::Right,
                Clock {
                    minute: None,
                    label: "84%",
                    digits,
                },
            ),
        ];
        let sections: Vec<Section> = modules.iter().map(|(s, _)| *s).collect();
        let placed = modules
            .into_iter()
            .map(|(_, module)| Placed {
                bindings: Default::default(),
                id: "fixed",
                module: Box::new(module),
                revision: 0,
            })
            .collect();
        let font = FontArc::new(FontVec::try_from_vec(font).unwrap());
        let scale = Scale::Integer(1);
        Self {
            placed,
            minute,
            scene: Scene::all(&sections),
            text: Text::new(font),
            style: Style {
                theme: Theme::default(),
                font_size: 14,
                padding: 4,
                spacing: 6,
                separator: 0,
                radius: 0,
                popup_radius: 0,
                opacity: u8::MAX,
                shadow: scootui::effects::ShadowStyle::None,
                fill: scootui::effects::FillStyle::Solid,
                timing: scootui::motion::Timing::NONE,
                shape: crate::render::BarShape::Span,
                chrome: crate::render::Chrome::None,
            },
            frame: Frame {
                size: Size {
                    width: WIDTH,
                    height: HEIGHT,
                },
                scale,
            },
            pixels: vec![0; (WIDTH * HEIGHT * 4) as usize],
            record: Record::new(3),
            shown: Record::new(3),
            damage: Vec::new(),
        }
    }

    /// One frame, as the daemon draws one: update, paint, damage. `true`
    /// when the whole bar was damaged.
    fn draw(&mut self) -> bool {
        self.scene.update(
            &self.placed,
            &OutputView { name: None },
            Some(&self.text),
            &self.style,
            self.frame.scale,
            self.frame.size,
        );
        let mut canvas = Canvas::new(&mut self.pixels, WIDTH, HEIGHT).unwrap();
        paint(
            &mut canvas,
            &mut self.record,
            &self.scene,
            &self.placed,
            Some(&mut self.text),
            &self.style,
            self.frame,
            &OutputView { name: None },
        );
        damage(&mut self.shown, &self.scene, self.frame, &mut self.damage)
    }

    fn tick(&mut self, minute: u32) {
        self.minute.set(minute);
        self.placed[1].revision += 1;
    }

    /// The first frame, then a tick for each minute of the day after it.
    fn run(&mut self) -> Tally {
        self.draw();
        let start = self.scene.layout;
        let mut tally = Tally {
            whole: 0,
            span: 0,
            relayouts: 0,
        };
        for minute in 1..=MINUTES {
            self.tick(minute);
            if self.draw() {
                tally.whole += 1;
            } else {
                assert_eq!(self.damage, [self.scene.spans()[1]], "minute {minute}");
                tally.span += 1;
            }
        }
        tally.relayouts = self.scene.layout.wrapping_sub(start);
        tally
    }
}

/// The ticket's case: proportional digits move the clock's span on most
/// minutes, each a relayout and a whole-bar repaint; tabular digits
/// never do, in the same font.
#[test]
fn a_tabular_clock_never_repaints_the_whole_bar() {
    let before = Day::new(testfont::build_proportional(), Digits::Proportional).run();
    let after = Day::new(testfont::build_proportional(), Digits::Tabular).run();
    println!("BENCH font=proportional digits=proportional {before:?}");
    println!("BENCH font=proportional digits=tabular {after:?}");
    assert!(before.whole > 1000, "{before:?}");
    assert_eq!(before.whole as u64, before.relayouts);
    assert_eq!(
        after,
        Tally {
            whole: 0,
            span: MINUTES,
            relayouts: 0,
        }
    );
}

/// A font whose digits are already one width: no whole repaint either
/// way, and tabular draws the same pixels as proportional.
#[test]
fn a_font_with_tabular_digits_repaints_the_same_either_way() {
    let mut proportional = Day::new(testfont::build(), Digits::Proportional);
    let mut tabular = Day::new(testfont::build(), Digits::Tabular);
    let want = Tally {
        whole: 0,
        span: MINUTES,
        relayouts: 0,
    };
    assert_eq!(proportional.run(), want);
    assert_eq!(tabular.run(), want);
    assert_eq!(proportional.pixels, tabular.pixels);
}

/// A clock whose font lacks a digit draws `.notdef` for it at the same
/// width: still no whole repaint.
#[test]
fn a_font_missing_a_digit_still_keeps_the_span() {
    let after = Day::new(
        testfont::build_proportional_without(Some('8')),
        Digits::Tabular,
    )
    .run();
    assert_eq!(after.whole, 0, "{after:?}");
}

/// The bar measures and draws a tabular view alike: its span is the
/// widest digit's advance per digit plus padding, and the ink stays in it.
#[test]
fn the_span_holds_the_tabular_ink() {
    let mut day = Day::new(testfont::build_proportional(), Digits::Tabular);
    day.draw();
    let em = 14.0f32;
    // Four digits at 700 units, the colon at 600, and 4 of padding a side.
    let content = ((4.0 * 700.0 + 600.0) * em / 1000.0).ceil() as u32;
    assert_eq!(day.scene.spans()[1].width, content + 8);
    let background = {
        let c = day.style.theme.background;
        [c.b, c.g, c.r]
    };
    for minute in [0, 11 * 60 + 11, 8 * 60 + 48, 23 * 60 + 59] {
        day.tick(minute);
        day.record = Record::new(3);
        day.draw();
        let span = day.scene.spans()[1];
        let inked = (0..WIDTH).filter(|&x| {
            (0..HEIGHT).any(|y| {
                let i = ((y * WIDTH + x) * 4) as usize;
                day.pixels[i..i + 3] != background
            })
        });
        for x in inked {
            let module = day
                .scene
                .spans()
                .iter()
                .position(|s| x >= s.x && x < s.end());
            assert!(module.is_some(), "ink at {x} outside every span");
            if module == Some(1) {
                assert!(x >= span.x + 4 && x < span.end() - 4, "clock ink at {x}");
            }
        }
    }
}

/// The time a day of minute ticks takes through the real paint path,
/// before (proportional digits) and after (tabular), in a font with
/// proportional digits and one with tabular ones. A measurement: it
/// prints `BENCH` lines and asserts nothing about speed.
#[test]
#[ignore = "a measurement: run it with --ignored only"]
fn minute_ticks_cost() {
    let fonts = [
        ("proportional", testfont::build_proportional()),
        ("tabular", testfont::build()),
    ];
    for (name, font) in fonts {
        for (label, digits) in [
            ("proportional", Digits::Proportional),
            ("tabular", Digits::Tabular),
        ] {
            let mut best: Option<(Duration, Tally)> = None;
            for _ in 0..5 {
                let mut day = Day::new(font.clone(), digits);
                let start = Instant::now();
                let tally = day.run();
                let elapsed = start.elapsed();
                if best.as_ref().is_none_or(|(b, _)| elapsed < *b) {
                    best = Some((elapsed, tally));
                }
            }
            let (elapsed, tally) = best.expect("measured");
            println!(
                "BENCH font={name} digits={label} ticks={MINUTES} whole={} span={} relayouts={} day-us={:.0} per-tick-us={:.2}",
                tally.whole,
                tally.span,
                tally.relayouts,
                elapsed.as_secs_f64() * 1e6,
                elapsed.as_secs_f64() * 1e6 / f64::from(MINUTES),
            );
        }
    }
}
