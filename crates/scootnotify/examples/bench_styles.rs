//! Times the card stack's repaint and layout under each card style (the
//! accent marker, the pill, the per-app accent, the title weight and
//! spacing): the evidence behind "a look that sets none costs what it did,
//! and a style costs a few microseconds a repaint".
//!
//! ```sh
//! cargo run --release -p scootnotify --example bench_styles -- --font /path/to/font.ttf [--bold-font /path/to/bold.ttf]
//! ```
//!
//! Dev tooling only: never part of the shipped binary. Release builds only:
//! a debug build says nothing about a repaint.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ab_glyph::{FontArc, FontVec};
use scootnotify::bus::hints::Urgency;
use scootnotify::bus::notify::Action;
use scootnotify::config::Config;
use scootnotify::look::{CardMark, CardShape, Look, ShadowStyle};
use scootnotify::model::expiry::Clock;
use scootnotify::model::store::{Icon, Notification};
use scootnotify::view::layout;
use scootnotify::view::render::paint;
use scootui::paint::{Canvas, Pad, Shadow};
use scootui::text::Text;

fn note(id: u32, summary: &str, body: &str) -> Notification {
    Notification {
        id,
        app_name: ["Firefox", "Slack", "Calendar", "Mail", "Files"][id as usize % 5].to_owned(),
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

fn main() {
    let mut args = std::env::args().skip(1);
    let mut font_path = None;
    let mut bold_path = None;
    let mut iters = 1000usize;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--font" => font_path = args.next(),
            "--bold-font" => bold_path = args.next(),
            "--iters" => iters = args.next().and_then(|v| v.parse().ok()).unwrap_or(iters),
            other => panic!("unknown argument {other}"),
        }
    }
    let font_bytes = match font_path.as_deref() {
        Some(path) => std::fs::read(path).expect("the font reads"),
        None => scootui::testfont::build(),
    };
    let font = FontArc::new(FontVec::try_from_vec(font_bytes).expect("a usable font"));
    let bold = bold_path.map(|path| {
        let bytes = std::fs::read(path).expect("the bold font reads");
        FontArc::new(FontVec::try_from_vec(bytes).expect("a usable bold font"))
    });
    // With `--font`, the text the daemon builds: the faces beside it for
    // the title's weight, bold and italic (a variable font instanced, or
    // the files named for their weight). Else the test font. And the bold
    // face when one was given.
    let weights = [
        scootnotify::look::style::DEFAULT_TITLE_WEIGHT,
        scootui::text::face::BOLD,
    ];
    let text_of = |font: &FontArc| {
        let text = match font_path.as_deref() {
            Some(path) => {
                let spec = scootui::font::Spec {
                    given: Some(std::path::Path::new(path)),
                    weights: &weights,
                    italic: true,
                    ..scootui::font::Spec::default()
                };
                scootui::font::text_with(&spec).expect("the font loads").0
            }
            None => Text::new(font.clone()),
        };
        match &bold {
            Some(bold) => text.with_bold(bold.clone()),
            None => text,
        }
    };
    // Five cards in a list with absolute times, fixed so the numbers
    // compare across versions.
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

    let styles: Vec<(&str, Look)> = vec![
        ("default", Look::default()),
        (
            "stripe",
            Look {
                mark: CardMark::Stripe,
                ..Look::default()
            },
        ),
        (
            "dot",
            Look {
                mark: CardMark::Dot,
                ..Look::default()
            },
        ),
        (
            "badge",
            Look {
                mark: CardMark::Badge,
                ..Look::default()
            },
        ),
        (
            "badge+app-accent",
            Look {
                mark: CardMark::Badge,
                app_accent: true,
                ..Look::default()
            },
        ),
        (
            "pill",
            Look {
                shape: CardShape::Pill,
                ..Look::default()
            },
        ),
        (
            "pill+soft+badge+accent",
            Look {
                shape: CardShape::Pill,
                shadow: ShadowStyle::Soft,
                mark: CardMark::Badge,
                app_accent: true,
                ..Look::default()
            },
        ),
        (
            "title-regular",
            Look {
                title_weight: 400,
                ..Look::default()
            },
        ),
        (
            "title-heavy+spacing",
            Look {
                title_weight: 900,
                title_spacing: 2,
                ..Look::default()
            },
        ),
    ];
    println!("style surface paint-median-us paint-p5-us layout-median-us (best of 9 rounds)");
    let mut best: Vec<Option<(Duration, Duration, Duration)>> = vec![None; styles.len()];
    let mut size = vec![(0u32, 0u32); styles.len()];
    for _round in 0..9 {
        for (slot, (_, look)) in styles.iter().enumerate() {
            let text = text_of(&font);
            let mut shadow =
                scootnotify::view::render::card_shadow(look, scootnotify::view::dev::Dev::UNIT);
            let pad = shadow.as_ref().map_or(Pad::ZERO, Shadow::pad);
            // Layout: what a content change costs (the accent's hash and
            // contrast search run here, once per card).
            let mut layout_samples = Vec::with_capacity(200);
            let mut stack = None;
            for _ in 0..200 {
                let start = Instant::now();
                let laid = layout::layout_styled(
                    &live,
                    &config,
                    &text,
                    look.font_size_px,
                    2_000,
                    look,
                    &scootnotify::view::clock::Wall::utc(),
                );
                layout_samples.push(start.elapsed());
                stack = Some(laid);
            }
            layout_samples.sort_unstable();
            let layout_median = layout_samples[layout_samples.len() / 2];
            let stack = layout::inset(stack.expect("laid out"), pad);
            if let Some(shadow) = shadow.as_mut() {
                shadow.prepare(
                    look.card_radius(config.radius),
                    stack.cards.iter().map(|c| (c.rect.width, c.rect.height)),
                );
            }
            let mut text = text_of(&font);
            let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
            let mut run = |pixels: &mut Vec<u8>| {
                let mut canvas = Canvas::new(pixels, stack.width, stack.height).expect("canvas");
                paint(
                    &mut canvas,
                    &mut text,
                    &stack,
                    &config,
                    look,
                    &urgencies,
                    None,
                    &icons,
                    shadow.as_ref(),
                    scootnotify::view::dev::Dev::UNIT,
                    &mut scootnotify::view::under::Flat::default().under(),
                    None,
                    false,
                );
            };
            for _ in 0..20 {
                run(&mut pixels);
            }
            let mut samples = Vec::with_capacity(iters);
            for _ in 0..iters {
                let start = Instant::now();
                run(&mut pixels);
                samples.push(start.elapsed());
            }
            let (median, p5) = median_and_p5(&mut samples);
            best[slot] = Some(match best[slot] {
                Some((m, p, l)) => (m.min(median), p.min(p5), l.min(layout_median)),
                None => (median, p5, layout_median),
            });
            size[slot] = (stack.width, stack.height);
        }
    }
    for (slot, (name, _)) in styles.iter().enumerate() {
        let (median, p5, layout) = best[slot].expect("measured");
        println!(
            "{name} {}x{} {:.1} {:.1} {:.1}",
            size[slot].0,
            size[slot].1,
            median.as_secs_f64() * 1e6,
            p5.as_secs_f64() * 1e6,
            layout.as_secs_f64() * 1e6,
        );
    }
    thesis_rows(&|| text_of(&font), &notes, &urgencies, iters);
}

/// The thesis card's own rows: the default deck (five cards collapsed
/// behind the newest, two sheets), and the list with a 44 px image on the
/// newest card. Same measure as the rows above (median of `iters` paints,
/// best of 9 rounds).
fn thesis_rows(
    make: &dyn Fn() -> Text,
    notes: &[Notification],
    urgencies: &HashMap<u32, Urgency>,
    iters: usize,
) {
    use scootnotify::view::render::{Art, IconBits};
    let laid_text = make();
    let text = &laid_text;
    let look = Look::default();
    let wall = scootnotify::view::clock::Wall::utc();
    let deck_config = Config {
        max_visible: 5,
        time_style: scootnotify::config::TimeStyle::Absolute,
        ..Config::default()
    };
    let list_config = Config {
        stack: scootnotify::config::StackStyle::List,
        ..deck_config.clone()
    };
    let live: Vec<&Notification> = notes.iter().collect();
    let critical = |id: u32| {
        notes
            .iter()
            .any(|n| n.id == id && n.urgency == Urgency::Critical)
    };
    let deck = scootnotify::view::deck::collapse(
        layout::layout_styled(
            &live,
            &deck_config,
            text,
            look.font_size_px,
            2_000,
            &look,
            &wall,
        ),
        critical,
        &deck_config,
        &look,
        text,
        look.font_size_px,
    );
    let mut pictured = notes.to_vec();
    let newest = pictured.len() - 1;
    pictured[newest].image = Icon::Path("/bench.png".to_owned());
    let pictured_live: Vec<&Notification> = pictured.iter().collect();
    let image_stack = layout::layout_styled(
        &pictured_live,
        &list_config,
        text,
        look.font_size_px,
        2_000,
        &look,
        &wall,
    );
    let side = layout::IMAGE_PX;
    let art = HashMap::from([(
        pictured[newest].id,
        Art {
            image: Some(IconBits {
                side,
                pixels: [40u8, 80, 160, 255].repeat(side as usize * side as usize),
            }),
            ..Art::default()
        },
    )]);
    let none = HashMap::new();
    for (name, stack, config, icons) in [
        ("thesis-deck", &deck, &deck_config, &none),
        ("thesis-image", &image_stack, &list_config, &art),
    ] {
        let mut best: Option<(Duration, Duration)> = None;
        for _round in 0..9 {
            let mut text = make();
            let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
            let mut run = |pixels: &mut Vec<u8>| {
                let mut canvas = Canvas::new(pixels, stack.width, stack.height).expect("canvas");
                paint(
                    &mut canvas,
                    &mut text,
                    stack,
                    config,
                    &look,
                    urgencies,
                    None,
                    icons,
                    None,
                    scootnotify::view::dev::Dev::UNIT,
                    &mut scootnotify::view::under::Flat::default().under(),
                    None,
                    false,
                );
            };
            for _ in 0..20 {
                run(&mut pixels);
            }
            let mut samples = Vec::with_capacity(iters);
            for _ in 0..iters {
                let start = Instant::now();
                run(&mut pixels);
                samples.push(start.elapsed());
            }
            let (median, p5) = median_and_p5(&mut samples);
            best = Some(best.map_or((median, p5), |(m, p)| (m.min(median), p.min(p5))));
        }
        let (median, p5) = best.expect("measured");
        println!(
            "{name} {}x{} {:.1} {:.1} -",
            stack.width,
            stack.height,
            median.as_secs_f64() * 1e6,
            p5.as_secs_f64() * 1e6,
        );
    }
}
