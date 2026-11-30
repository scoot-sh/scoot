//! Times the notification center's layout and repaint: the evidence behind
//! "opening the panel costs a layout, a scroll or a hover costs one repaint,
//! and neither allocates past the first frame".
//!
//! ```sh
//! cargo run --release -p scootnotify --example bench_center -- --font /path/to/font.ttf
//! ```
//!
//! Prints one line per row: the history size, the scale, and the median
//! (and the 95th percentile) of the layout, a full repaint (the chrome
//! painted too), the center's repaint (the kept chrome copied in, then the
//! rows), a scrolled one, a dismissal (the layout without one entry,
//! then the center's repaint of it) and one frame of the dismissal's
//! motion (the row sliding out, the rows under it closing the gap), in
//! microseconds. Dev tooling only: never part of the shipped
//! binary. Release builds only: a debug build says nothing about a repaint.

use std::time::{Duration, Instant};

use ab_glyph::{FontArc, FontVec};
use scootnotify::bus::hints::Urgency;
use scootnotify::bus::notify::Action;
use scootnotify::center::groups::group;
use scootnotify::center::layout::RowKey;
use scootnotify::center::layout::{Input, MOON_PX, layout};
use scootnotify::center::motion::Motion;
use scootnotify::center::nav::Target;
use scootnotify::center::render::{Marks, Moon, Moving, Scene, paint, paint_chrome};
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

fn percentiles(mut samples: Vec<Duration>) -> (f64, f64) {
    samples.sort();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e6;
    (at(0.5), at(0.95))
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
    let wall = Wall::utc();
    println!(
        "entries scale layout_us(p50/p95) full_repaint_us(p50/p95) repaint_us(p50/p95) scrolled_us(p50/p95) dismiss_us(p50/p95) motion_frame_us(p50/p95) height"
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
        let panel = layout(&input, &text, &look, &wall);
        // The same history with its newest entry dismissed: what the
        // center lays out and paints after a dismissal.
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
        // The motion from the full panel to the one without that entry,
        // a third of the way in.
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
        for scale in [Scale::Integer(1), Scale::Integer(2)] {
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
            // The chrome the center keeps (shadow, ring, fill), painted once.
            let mut chrome = vec![0u8; pixels.len()];
            {
                let mut canvas = Canvas::new(&mut chrome, dims.0, dims.1).expect("a canvas");
                paint_chrome(&mut canvas, &panel, &config, &look, None, Dev::new(scale));
            }
            // `based`: the center's repaint (the kept chrome copied in,
            // then the rows); otherwise a full repaint, chrome included.
            let mut run = |scroll: u32, based: bool| {
                let start = Instant::now();
                if based {
                    pixels.copy_from_slice(&chrome);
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
                    based,
                );
                start.elapsed()
            };
            run(0, false);
            let full: Vec<Duration> = (0..200).map(|_| run(0, false)).collect();
            let still: Vec<Duration> = (0..200).map(|_| run(0, true)).collect();
            let max = panel.max_scroll().max(1);
            let scrolled: Vec<Duration> = (0..200).map(|i| run((i * 37) % max, true)).collect();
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
                        true,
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
                        true,
                    );
                    begin.elapsed()
                })
                .collect();
            let (l50, l95) = percentiles(layouts.clone());
            let (d50, d95) = percentiles(dismissed);
            let (m50, m95) = percentiles(moving);
            let (f50, f95) = percentiles(full);
            let (r50, r95) = percentiles(still);
            let (s50, s95) = percentiles(scrolled);
            println!(
                "{count} {scale:?} {l50:.1}/{l95:.1} {f50:.1}/{f95:.1} {r50:.1}/{r95:.1} {s50:.1}/{s95:.1} {d50:.1}/{d95:.1} {m50:.1}/{m95:.1} {}",
                panel.height
            );
        }
    }
}
