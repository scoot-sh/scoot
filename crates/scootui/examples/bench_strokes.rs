//! What the alpha strokes, the lit top edge and a laddered popup cost to
//! paint, against the fill and the opaque stroke they sit beside
//! (`dev/benches/scootui-alpha`). Each case paints into one pooled buffer;
//! 20 warm-up paints, then `--iters` timed paints per round, 9 rounds, and
//! the best round's median and 5th percentile.
//!
//! ```sh
//! cargo build --release -p scootui --example bench_strokes
//! taskset -c 3 target/release/examples/bench_strokes --font DejaVuSans.ttf --iters 500
//! ```

use std::path::PathBuf;
use std::time::Instant;

use scootui::paint::Canvas;
use scootui::popup::{Content, Interaction, Layout, Round};
use scootui::region::Rect;
use scootui::theme::{StateColors, Theme};

fn time(iters: usize, rounds: usize, mut f: impl FnMut()) -> (f64, f64) {
    for _ in 0..20 {
        f();
    }
    let mut best = (f64::MAX, f64::MAX);
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..rounds {
        samples.clear();
        for _ in 0..iters {
            let start = Instant::now();
            f();
            samples.push(start.elapsed().as_secs_f64() * 1e6);
        }
        samples.sort_by(f64::total_cmp);
        let median = samples[iters / 2];
        let p5 = samples[iters / 20];
        if median < best.0 {
            best.0 = median;
        }
        if p5 < best.1 {
            best.1 = p5;
        }
    }
    best
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut font = None;
    let mut iters = 500usize;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--font" => font = args.next().map(PathBuf::from),
            "--iters" => iters = args.next().and_then(|v| v.parse().ok()).unwrap_or(iters),
            _ => {}
        }
    }
    let rounds = 9;
    let (w, h) = (520u32, 282u32);
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let rect = Rect {
        x: 0,
        y: 0,
        width: w,
        height: h,
    };
    let theme = Theme::default();
    let report = |name: &str, (median, p5): (f64, f64)| {
        println!("{name:<28} median {median:>8.2} us  p5 {p5:>8.2} us");
    };

    let mut case = |name: &str, paint: &mut dyn FnMut(&mut Canvas<'_>)| {
        report(
            name,
            time(iters, rounds, || {
                let mut c = Canvas::new(&mut buf, w, h).unwrap();
                paint(&mut c);
            }),
        );
    };
    case("fill 520x282 r12", &mut |c| {
        c.fill_rounded_gradient(rect, 12, theme.background, theme.background, 255);
    });
    case("stroke 1px opaque", &mut |c| {
        c.stroke_rounded(rect, 12, 1, theme.dim, 255);
    });
    case("stroke 1px alpha 26", &mut |c| {
        c.stroke_rounded(rect, 12, 1, theme.foreground, 26);
    });
    case("edge_light 520 r12", &mut |c| {
        c.edge_light(rect, 12, theme.foreground, 15);
    });

    let Some(font) = font else { return };
    let mut text = scootui::font::text(Some(&font), &[]).expect("font");
    let mut content = Content::default();
    for i in 0..6 {
        content.button(
            format_args!("Network {i}"),
            "connect",
            Some(i),
            i == 2,
            true,
        );
    }
    let em = 14.0;
    let (pad, frame) = (8, 1);
    let mut layout = Layout::default();
    layout.compute(&content, &text, em, pad, frame);
    let (pw, ph) = (layout.width, layout.height);
    let round = Round::new(8, frame, pw, ph);
    let mut interaction = Interaction::default();
    let _ = interaction.motion(&content, &layout, i64::from(pw / 2), i64::from(ph / 2));
    let mut pbuf = vec![0u8; (pw * ph * 4) as usize];
    println!("popup {pw}x{ph}");
    let laddered = Theme {
        state: Some(StateColors::ladder(theme.background, theme.foreground)),
        ..theme
    };
    for (name, theme) in [
        ("popup paint (default)", &theme),
        ("popup paint (ladder)", &laddered),
    ] {
        report(
            name,
            time(iters, rounds, || {
                let mut c = Canvas::new(&mut pbuf, pw, ph).unwrap();
                scootui::popup::paint(
                    &mut c,
                    &mut text,
                    theme,
                    &content,
                    &layout,
                    &interaction,
                    em,
                    &round,
                );
            }),
        );
    }
}
