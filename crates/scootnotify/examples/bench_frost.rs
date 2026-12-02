//! Times the card stack's repaint with the frosted backdrop against the
//! flat fill, the one-off cost of reading and blurring a backdrop, and
//! what a card's moving layer costs to paint once (the motion's per-frame
//! compose is the same either way: the backdrop is in the layer).
//!
//! ```sh
//! cargo run --release -p scootnotify --example bench_frost -- --font /path/to/font.ttf
//! ```
//!
//! Dev tooling only: never part of the shipped binary. Release builds only:
//! a debug build says nothing about a repaint.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use ab_glyph::{FontArc, FontVec};
use scootnotify::bus::hints::Urgency;
use scootnotify::bus::notify::Action;
use scootnotify::config::Config;
use scootnotify::look::{Look, ShadowStyle};
use scootnotify::model::expiry::Clock;
use scootnotify::model::store::{Icon, Notification};
use scootnotify::view::dev::Dev;
use scootnotify::view::layout;
use scootnotify::view::render::{paint, paint_layer};
use scootnotify::view::under::{Flat, Under};
use scootui::backdrop::{Backdrops, HEADER, MAGIC, Place, VERSION};
use scootui::density::Scale;
use scootui::frost::{Frost, Settings};
use scootui::paint::{Canvas, Pad, Shadow};
use scootui::text::Text;

fn note(id: u32, summary: &str, body: &str) -> Notification {
    Notification {
        id,
        app_name: "bench".to_owned(),
        sender: ":1.1".to_owned(),
        icon: Icon::None,
        image: Icon::None,
        summary: summary.to_owned(),
        body: body.to_owned(),
        plain_body: body.to_owned(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        transient: false,
        resident: false,
        keep_history: true,
        output: None,
        value: None,
        seq: u64::from(id),
        timeout_ms: Some(10_000),
        created_ms: 1_000,
        shown_ms: None,
        origin: Vec::new(),
        clock: Clock::waiting(),
    }
}

/// Five visible cards, the way a busy desktop shows them: mixed heights, a
/// progress bar, buttons, three urgencies.
fn notes() -> Vec<Notification> {
    let mut notes: Vec<Notification> = (1..=5)
        .map(|id| {
            note(
                id,
                &format!("Message {id}"),
                "A body long enough to wrap onto a second line in a 360 px card",
            )
        })
        .collect();
    notes[1].urgency = Urgency::Low;
    notes[4].urgency = Urgency::Critical;
    notes[4].value = Some(60);
    notes[4].actions = vec![
        Action {
            key: "open".to_owned(),
            label: "Open".to_owned(),
        },
        Action {
            key: "later".to_owned(),
            label: "Later".to_owned(),
        },
    ];
    notes
}

/// The median and the 5th percentile of `samples`: the median is the
/// typical frame, the 5th percentile what the code costs when the machine
/// is not interrupting it (a shared VM's noise comes in bursts, which move
/// the median and leave the low tail alone).
fn median_and_p5(samples: &mut [Duration]) -> (Duration, Duration) {
    samples.sort_unstable();
    (samples[samples.len() / 2], samples[samples.len() / 20])
}

/// A scootbg backdrop directory in `dir` for output `DP-1`, `logical`
/// pixels, with a 480-wide picture of smooth color (a wallpaper's).
fn publish(dir: &std::path::Path, logical: (u32, u32)) {
    let dims = (480_u32, 480 * logical.1 / logical.0);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut bytes = Vec::with_capacity(HEADER + (dims.0 * dims.1 * 4) as usize);
    for field in [
        u32::from_le_bytes(MAGIC),
        VERSION,
        logical.0,
        logical.1,
        dims.0,
        dims.1,
    ] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    for y in 0..dims.1 {
        for x in 0..dims.0 {
            bytes.extend_from_slice(&[(x / 2) as u8, (y / 2) as u8, ((x + y) / 4) as u8, 255]);
        }
    }
    let file = dir.join("output-1.bgra");
    std::fs::write(&file, bytes).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::write(dir.join("index"), format!("DP-1\t{}\n", file.display())).unwrap();
    std::fs::set_permissions(dir.join("index"), std::fs::Permissions::from_mode(0o600)).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut font_path = None;
    let mut iters = 1000usize;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--font" => font_path = args.next(),
            "--iters" => iters = args.next().and_then(|v| v.parse().ok()).unwrap_or(iters),
            other => panic!("unknown argument {other}"),
        }
    }
    let font_bytes = match font_path {
        Some(path) => std::fs::read(path).expect("the font reads"),
        None => scootui::testfont::build(),
    };
    let font = FontArc::new(FontVec::try_from_vec(font_bytes).expect("a usable font"));
    let config = Config {
        max_visible: 5,
        stack: scootnotify::config::StackStyle::List,
        time_style: scootnotify::config::TimeStyle::Absolute,
        ..Config::default()
    };
    let notes = notes();
    let live: Vec<&Notification> = notes.iter().collect();
    let urgencies: HashMap<u32, Urgency> = notes.iter().map(|n| (n.id, n.urgency)).collect();
    let icons = HashMap::new();
    let parent = std::env::temp_dir().join(format!("bench-frost-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let name = OsString::from("scootbg-bench.backdrop");

    // The one-off cost: reading the file and blurring it, per change.
    println!("backdrop output picture blur read+blur-ms(median of 21)");
    for logical in [(1920_u32, 1080_u32), (3840, 2160)] {
        publish(&parent.join(&name), logical);
        for sigma in [0_u32, 24, 30] {
            let mut samples = Vec::new();
            for _ in 0..21 {
                let mut backdrops = Backdrops::at(parent.clone(), name.clone(), sigma);
                let start = Instant::now();
                assert!(backdrops.picture("DP-1").is_some());
                samples.push(start.elapsed());
            }
            samples.sort_unstable();
            println!(
                "{}x{} 480x{} {} {:.2}",
                logical.0,
                logical.1,
                480 * logical.1 / logical.0,
                sigma,
                samples[10].as_secs_f64() * 1e3
            );
        }
    }
    publish(&parent.join(&name), (1920, 1080));

    println!(
        "scale fill surface-px repaint-median-us(best of 9 rounds) repaint-p5-us layer-paint-median-us"
    );
    let look = Look {
        shadow: ShadowStyle::Soft,
        ..Look::default()
    };
    let settings = Settings {
        frosted: true,
        tint: 209,
        blur: 30,
    };
    let mut frost =
        Frost::with_backdrops(settings, Backdrops::at(parent.clone(), name.clone(), 30));
    for factor in [1_u32, 2] {
        let scale = Scale::Integer(factor);
        let dev = Dev::new(scale);
        let mut shadow = scootnotify::view::render::card_shadow(&look, dev);
        let pad = shadow.as_ref().map_or(Pad::ZERO, Shadow::pad);
        let text = Text::new(font.clone());
        let stack = layout::inset(
            layout::layout(&live, &config, &text, look.font_size_px, 2_000),
            pad,
        );
        if let Some(shadow) = shadow.as_mut() {
            shadow.prepare(
                dev.len(look.card_radius(config.radius)),
                stack
                    .cards
                    .iter()
                    .map(|c| (dev.len(c.rect.width), dev.len(c.rect.height))),
            );
        }
        let (w, h) = (dev.len(stack.width), dev.len(stack.height));
        let place = Place {
            x: (1920 - stack.width - 12) as f32,
            y: 44.0,
            scale: factor as f32,
        };
        let mut text = Text::new(font.clone());
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        for frosted in [false, true] {
            let mut best: Option<(Duration, Duration)> = None;
            for _round in 0..9 {
                let mut run = |pixels: &mut Vec<u8>, frost: &mut Frost| {
                    let mut canvas = Canvas::new(pixels, w, h).expect("canvas");
                    let mut flat = Flat::default();
                    let mut under = if frosted {
                        Under::new(frost, Some("DP-1"), Some(place))
                    } else {
                        flat.under()
                    };
                    paint(
                        &mut canvas,
                        &mut text,
                        &stack,
                        &config,
                        &look,
                        &urgencies,
                        None,
                        &icons,
                        shadow.as_ref(),
                        dev,
                        &mut under,
                    );
                };
                for _ in 0..20 {
                    run(&mut pixels, &mut frost);
                }
                let mut samples = Vec::with_capacity(iters);
                for _ in 0..iters {
                    let start = Instant::now();
                    run(&mut pixels, &mut frost);
                    samples.push(start.elapsed());
                }
                let (median, p5) = median_and_p5(&mut samples);
                best = Some(best.map_or((median, p5), |(m, p)| (m.min(median), p.min(p5))));
            }
            // One card's moving layer, painted once when it starts moving.
            let card = &stack.cards[0];
            let (lw, lh) = (
                dev.len(card.rect.width + 2 * 28),
                dev.len(card.rect.height + 2 * 40),
            );
            let local = card.translated(
                card.rect.x.saturating_sub(28),
                card.rect.y.saturating_sub(40),
            );
            let mut layer_px = vec![0u8; lw as usize * lh as usize * 4];
            let mut layer_samples = Vec::with_capacity(iters);
            for i in 0..iters + 20 {
                let start = Instant::now();
                let mut canvas = Canvas::new(&mut layer_px, lw, lh).expect("canvas");
                canvas.clear();
                let mut flat = Flat::default();
                let mut under = if frosted {
                    Under::new(&mut frost, Some("DP-1"), Some(place))
                } else {
                    flat.under()
                };
                paint_layer(
                    &mut canvas,
                    &mut text,
                    &local,
                    &config,
                    &look,
                    Urgency::Normal,
                    None,
                    &icons,
                    shadow.as_ref(),
                    dev.from_origin(
                        card.rect.x.saturating_sub(28),
                        card.rect.y.saturating_sub(40),
                    ),
                    &mut under,
                );
                if i >= 20 {
                    layer_samples.push(start.elapsed());
                }
            }
            let (layer, _) = median_and_p5(&mut layer_samples);
            let (median, p5) = best.expect("measured");
            println!(
                "{factor} {} {} {:.1} {:.1} {:.1}",
                if frosted { "frosted" } else { "flat" },
                u64::from(w) * u64::from(h),
                median.as_secs_f64() * 1e6,
                p5.as_secs_f64() * 1e6,
                layer.as_secs_f64() * 1e6,
            );
        }
    }
    let _ = std::fs::remove_dir_all(&parent);
}
