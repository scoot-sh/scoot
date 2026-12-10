//! Times the notification center's layout and repaint: the evidence behind
//! "opening the panel costs a layout, a scroll or a hover costs one repaint,
//! and neither allocates past the first frame".
//!
//! ```sh
//! cargo run --release -p scootnotify --example bench_center -- --font /path/to/font.ttf
//! ```
//!
//! Prints one line per history size and scale: the median, the 95th
//! percentile and the worst (max) of the layout, a full repaint (the chrome
//! painted too), the center's repaint at rest (the kept blocks layer
//! copied in, then the rows), a scrolled one, a dismissal (the layout
//! without one entry, then the center's repaint of it), one frame of the
//! dismissal's motion (the row sliding out, the rows under it closing the
//! gap), the building of the kept blocks layer a hover repaints over, the
//! chrome, the body layer's band, and an open (the chrome painted, then the
//! frame painted over it with the blocks in the frame: the body layer is
//! built on the next frame or the scroll, never the open), in microseconds.
//! The scales include 3:2, where the body layer does not apply: its row is
//! the fallback the center then paints. Dev tooling only: never part of the
//! shipped binary. Release builds only: a debug build says nothing about a
//! repaint.

use std::time::{Duration, Instant};

use ab_glyph::{FontArc, FontVec};
use scootnotify::bus::hints::Urgency;
use scootnotify::bus::notify::Action;
use scootnotify::center::groups::group;
use scootnotify::center::layout::RowKey;
use scootnotify::center::layout::{Input, MOON_PX, layout};
use scootnotify::center::motion::Motion;
use scootnotify::center::nav::Target;
use scootnotify::center::render::{
    Base, Marks, Moon, Moving, Scene, cut_rows, paint, paint_blocks, paint_body_band, paint_chrome,
};
use scootnotify::config::Config;
use scootnotify::look::Look;
use scootnotify::model::dnd::{Dnd, Source, Status};
use scootnotify::model::history::{History, HistoryEntry};
use scootnotify::view::clock::Wall;
use scootnotify::view::dev::Dev;
use scootui::density::Scale;
use scootui::motion::{Curve, Timing};
use scootui::output::Size;
use scootui::paint::{Canvas, Pad};
use scootui::text::Text;

/// `count` entries over seven apps, a third of them open with actions.
fn history(count: usize) -> History {
    let mut history = History::default();
    for i in 0..count {
        let open = i % 3 == 0;
        history.push(
            HistoryEntry {
                key: 0,
                id: i as u32 + 1,
                open,
                sender: String::from(":1.1"),
                actions: if open {
                    vec![
                        Action {
                            key: "reply".into(),
                            label: "Reply".into(),
                        },
                        Action {
                            key: "read".into(),
                            label: "Mark read".into(),
                        },
                    ]
                } else {
                    Vec::new()
                },
                resident: false,
                app_name: [
                    "Signal", "foot", "Calendar", "Mail", "Files", "Steam", "Firefox",
                ][i % 7]
                    .to_owned(),
                summary: format!("Message {i}"),
                body: String::from("A body long enough to wrap onto a second line of the panel"),
                urgency: Urgency::Normal,
                category: String::new(),
                desktop_entry: String::new(),
                icon: None,
                tile: None,
                value: None,
                origin: Vec::new(),
                created_ms: 1_000,
                seen: i % 2 == 0,
            },
            256,
            drop,
        );
    }
    history
}

/// The median, 95th percentile and maximum of `samples`, in microseconds.
fn percentiles(mut samples: Vec<Duration>) -> (f64, f64, f64) {
    samples.sort();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e6;
    (at(0.5), at(0.95), at(1.0))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let font = args
        .windows(2)
        .find(|pair| pair[0] == "--font")
        .map(|pair| pair[1].clone())
        .expect("--font PATH");
    let bytes = std::fs::read(&font).expect("the font reads");
    let mut text = Text::new(FontArc::new(FontVec::try_from_vec(bytes).expect("a font")));
    let look = Look::default();
    let config = Config::default();
    let flat = scootnotify::center::body::flat(&look);
    let wall = Wall::utc();
    println!(
        "entries scale layout layout_cold full_repaint repaint scrolled dismiss motion rebase chrome band open height"
    );
    for count in [5usize, 64, 256] {
        let history = history(count);
        let groups = group(&history);
        let input = Input {
            groups: &groups,
            collapsed: &[],
            fresh: &[],
            dnd: Status {
                dnd: Dnd::On,
                source: Source::Manual,
                until: None,
            },
            schedule: None,
            width: 400,
            border: 1,
            radius: 12,
            max_height: 1000,
            min_height: 0,
            pad: Pad::ZERO,
            now_ms: 2_000,
            time_style: scootnotify::config::TimeStyle::Relative,
        };
        let layouts: Vec<Duration> = (0..200)
            .map(|_| {
                let start = Instant::now();
                let panel = layout(&input, &text, &look, &wall);
                let took = start.elapsed();
                std::hint::black_box(panel);
                took
            })
            .collect();
        // The first layout after a font change: no character resolved yet.
        let layouts_cold: Vec<Duration> = (0..200)
            .map(|_| {
                text.clear_advance_cache();
                let start = Instant::now();
                let panel = layout(&input, &text, &look, &wall);
                let took = start.elapsed();
                std::hint::black_box(panel);
                took
            })
            .collect();
        let panel = layout(&input, &text, &look, &wall);
        let mut fewer = history.clone();
        let newest = fewer.iter().last().map(|entry| entry.key);
        if let Some(key) = newest {
            fewer.remove(key);
        }
        let fewer_groups = group(&fewer);
        let fewer_input = Input {
            groups: &fewer_groups,
            ..input
        };
        let timing = Timing::new(Curve::Spring, 240, 0.15);
        let exit = timing.without_overshoot();
        let start = Instant::now();
        let mut motion = Motion::default();
        let mut old = layout(&input, &text, &look, &wall);
        let after = layout(&fewer_input, &text, &look, &wall);
        motion.retarget(&mut old, &after, &timing, start, |key| {
            newest.is_some_and(|newest| key == RowKey::Entry(newest))
        });
        let mid = start + Duration::from_millis(80);
        for scale in [Scale::Integer(1), Scale::Integer(2), Scale::Fractional(150)] {
            let dims = scale
                .buffer(Size {
                    width: panel.width,
                    height: panel.height,
                })
                .expect("a size");
            let mut pixels = vec![0u8; (dims.0 * dims.1 * 4) as usize];
            let moon = Moon::at(Dev::new(scale).len(MOON_PX));
            let focus = panel
                .rows
                .get(1)
                .and_then(|row| row.targets.first())
                .map(|(t, _)| t.clone());
            let marks = Marks {
                focus: focus.as_ref(),
                hover: Some(&Target::Dnd),
            };
            let mut chrome = vec![0u8; pixels.len()];
            let paint_chrome_into = |chrome: &mut [u8]| {
                let mut canvas = Canvas::new(chrome, dims.0, dims.1).expect("a canvas");
                paint_chrome(
                    &mut canvas,
                    &panel,
                    &config,
                    &look,
                    None,
                    Dev::new(scale),
                    &mut scootnotify::view::under::Flat::default().under(),
                );
            };
            paint_chrome_into(&mut chrome);
            // The blocks the center keeps at a scroll (chrome and blocks at
            // rest), built on the second frame there: its cost is `rebase`.
            let mut blocks = vec![0u8; pixels.len()];
            let rebase = |blocks: &mut Vec<u8>| {
                let start = Instant::now();
                blocks.copy_from_slice(&chrome);
                let mut canvas = Canvas::new(blocks, dims.0, dims.1).expect("a canvas");
                paint_blocks(
                    &mut canvas,
                    &panel,
                    &config,
                    &look,
                    &Scene::default(),
                    Dev::new(scale),
                );
                start.elapsed()
            };
            let rebases: Vec<Duration> = (0..200).map(|_| rebase(&mut blocks)).collect();
            // `base`: what the center copies in first (the kept blocks for
            // a hover at rest, the kept chrome for a scroll), or nothing
            // (a full repaint, chrome included).
            let mut run = |scroll: u32, base: Base| {
                let start = Instant::now();
                match base {
                    Base::Blocks => pixels.copy_from_slice(&blocks),
                    Base::Chrome | Base::Body => pixels.copy_from_slice(&chrome),
                    Base::Nothing => {}
                }
                let mut canvas = Canvas::new(&mut pixels, dims.0, dims.1).expect("a canvas");
                paint(
                    &mut canvas,
                    &mut text,
                    &panel,
                    &config,
                    &look,
                    None,
                    &moon,
                    &Scene {
                        marks,
                        scroll,
                        ..Scene::default()
                    },
                    Dev::new(scale),
                    base,
                );
                start.elapsed()
            };
            run(0, Base::Nothing);
            let full: Vec<Duration> = (0..200).map(|_| run(0, Base::Nothing)).collect();
            let still: Vec<Duration> = (0..200).map(|_| run(0, Base::Blocks)).collect();
            // The chrome alone: the once-per-open paint the center keeps.
            let chromes: Vec<Duration> = (0..200)
                .map(|_| {
                    let start = Instant::now();
                    paint_chrome_into(&mut chrome);
                    start.elapsed()
                })
                .collect();
            // A scroll: the body layer (painted once per band, see
            // `center::body`) spliced over the chrome, then the cut blocks,
            // the halos and the rows. The layer's own paint is in the
            // frames that move its band, as in the center.
            let max = panel.max_scroll().max(1);
            let mut body = scootnotify::center::body::Body::<u8>::default();
            let scrolled: Vec<Duration> = (0..200)
                .map(|i| {
                    let scroll = ((i * 37) % max).min(panel.max_scroll());
                    let start = Instant::now();
                    let ready = body.prepare(
                        0,
                        &chrome,
                        dims,
                        scale,
                        &panel,
                        flat,
                        scroll,
                        |canvas, band| {
                            paint_body_band(canvas, &panel, &config, &look, Dev::new(scale), band);
                        },
                    );
                    let holes = cut_rows(&panel, scroll, Dev::new(scale));
                    let base = if ready && body.splice(scroll, &chrome, &mut pixels, &holes) {
                        Base::Body
                    } else {
                        pixels.copy_from_slice(&chrome);
                        Base::Chrome
                    };
                    let mut canvas = Canvas::new(&mut pixels, dims.0, dims.1).expect("a canvas");
                    paint(
                        &mut canvas,
                        &mut text,
                        &panel,
                        &config,
                        &look,
                        None,
                        &moon,
                        &Scene {
                            marks,
                            scroll,
                            ..Scene::default()
                        },
                        Dev::new(scale),
                        base,
                    );
                    start.elapsed()
                })
                .collect();
            // The body layer's band, built for a new layout (three bodies
            // and the chrome's row).
            let mut band_body = scootnotify::center::body::Body::<u64>::default();
            let band_times: Vec<Duration> = (0..200u64)
                .map(|key| {
                    let start = Instant::now();
                    let ready = band_body.prepare(
                        key,
                        &chrome,
                        dims,
                        scale,
                        &panel,
                        flat,
                        0,
                        |canvas, band| {
                            paint_body_band(canvas, &panel, &config, &look, Dev::new(scale), band);
                        },
                    );
                    std::hint::black_box(ready);
                    start.elapsed()
                })
                .collect();
            // An open (or a content change): the chrome painted once, then
            // the frame painted over a copy of it, the blocks into the
            // frame. The body layer is built on the next frame (or the
            // scroll), never on this one.
            let opens: Vec<Duration> = (0..200)
                .map(|_| {
                    let start = Instant::now();
                    paint_chrome_into(&mut chrome);
                    pixels.copy_from_slice(&chrome);
                    let mut canvas = Canvas::new(&mut pixels, dims.0, dims.1).expect("a canvas");
                    paint(
                        &mut canvas,
                        &mut text,
                        &panel,
                        &config,
                        &look,
                        None,
                        &moon,
                        &Scene {
                            marks,
                            scroll: 0,
                            ..Scene::default()
                        },
                        Dev::new(scale),
                        Base::Chrome,
                    );
                    start.elapsed()
                })
                .collect();
            let dismissed: Vec<Duration> = (0..200)
                .map(|_| {
                    let start = Instant::now();
                    let after = layout(&fewer_input, &text, &look, &wall);
                    pixels.copy_from_slice(&chrome);
                    let mut canvas = Canvas::new(&mut pixels, dims.0, dims.1).expect("a canvas");
                    paint(
                        &mut canvas,
                        &mut text,
                        &after,
                        &config,
                        &look,
                        None,
                        &moon,
                        &Scene::default(),
                        Dev::new(scale),
                        Base::Chrome,
                    );
                    start.elapsed()
                })
                .collect();
            let moving: Vec<Duration> = (0..200)
                .map(|_| {
                    let begin = Instant::now();
                    pixels.copy_from_slice(&chrome);
                    let mut canvas = Canvas::new(&mut pixels, dims.0, dims.1).expect("a canvas");
                    paint(
                        &mut canvas,
                        &mut text,
                        &after,
                        &config,
                        &look,
                        None,
                        &moon,
                        &Scene {
                            moving: Some(Moving {
                                motion: &motion,
                                timing,
                                exit,
                                now: mid,
                                side: 1.0,
                            }),
                            ..Scene::default()
                        },
                        Dev::new(scale),
                        Base::Chrome,
                    );
                    begin.elapsed()
                })
                .collect();
            let row = |(a, b, c): (f64, f64, f64)| format!("{a:.1}/{b:.1}/{c:.1}");
            println!(
                "{count} {scale:?} {} {} {} {} {} {} {} {} {} {} {} {}",
                row(percentiles(layouts.clone())),
                row(percentiles(layouts_cold.clone())),
                row(percentiles(full)),
                row(percentiles(still)),
                row(percentiles(scrolled)),
                row(percentiles(dismissed)),
                row(percentiles(moving)),
                row(percentiles(rebases)),
                row(percentiles(chromes)),
                row(percentiles(band_times)),
                row(percentiles(opens)),
                panel.height
            );
        }
    }
}
