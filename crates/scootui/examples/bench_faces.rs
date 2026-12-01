//! Loads a font with the weights and italic an app asks for and reports
//! which faces came, how each is held, what the load costs, and what text
//! costs to draw in each face: the evidence behind "weights cost nothing
//! per frame" (`crate::font::faces`).
//!
//! ```sh
//! cargo run --release -p scootui --example bench_faces -- \
//!     --font /path/to/Inter-Regular.otf [--body 500] [--weights 600,700] [--italic] [--iters 200]
//! ```
//!
//! Dev tooling only: never part of a shipped binary. Release builds only:
//! a debug build says nothing about a draw.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use scootui::color::Color;
use scootui::font::{Spec, text_with};
use scootui::paint::{Canvas, Span};
use scootui::text::{Face, Text};

const LINE: &str = "Notifications 12:34 · Build finished in 3m 12s";

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut font = None;
    let mut body = 400u16;
    let mut weights: Vec<u16> = Vec::new();
    let mut italic = false;
    let mut iters = 200usize;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--font" => font = args.next().map(PathBuf::from),
            "--body" => body = args.next().and_then(|v| v.parse().ok()).expect("--body N"),
            "--weights" => {
                weights = args
                    .next()
                    .expect("--weights N,N")
                    .split(',')
                    .map(|w| w.parse().expect("a weight"))
                    .collect();
            }
            "--italic" => italic = true,
            "--iters" => iters = args.next().and_then(|v| v.parse().ok()).expect("--iters N"),
            other => panic!("unknown argument {other}"),
        }
    }
    let font = font.expect("--font PATH");
    let spec = Spec {
        given: Some(&font),
        body,
        weights: &weights,
        italic,
        ..Spec::default()
    };
    let held = scootui::font::load(&font)
        .map(|f| f.held)
        .expect("the font loads");
    // Load: the whole text, as a start or a reload builds it.
    let mut loads = Vec::with_capacity(iters);
    let mut text = None;
    for _ in 0..iters {
        let start = Instant::now();
        let (built, _) = text_with(&spec).expect("the font loads");
        loads.push(start.elapsed());
        text = Some(built);
    }
    let mut text: Text = text.expect("at least one load");
    // The regular face alone, for the load's baseline.
    let plain = Spec {
        body: 400,
        weights: &[],
        italic: false,
        ..spec
    };
    let mut plain_loads = Vec::with_capacity(iters);
    for _ in 0..iters {
        let start = Instant::now();
        let _ = text_with(&plain).expect("the font loads");
        plain_loads.push(start.elapsed());
    }
    println!("font: {} ({held:?})", font.display());
    println!("faces: {:?}", text.faces().collect::<Vec<_>>());
    println!(
        "load: regular only {:?}, with faces {:?} (median of {iters})",
        median(plain_loads),
        median(loads)
    );
    let em = 15.0;
    let mut pixels = vec![0u8; 800 * 24 * 4];
    let clip = Span { x: 0, width: 800 };
    let white = Color {
        r: 0xff,
        g: 0xff,
        b: 0xff,
    };
    let mut faces = vec![("body", Face::BODY)];
    for &w in &weights {
        faces.push(("weight", Face::weight(w)));
    }
    if italic {
        faces.push(("italic", Face::BODY.with_italic(true)));
    }
    for (label, face) in faces {
        let width = text.measure_face(None, LINE, em, face);
        let mut draws = Vec::with_capacity(iters);
        for _ in 0..iters {
            let mut canvas = Canvas::new(&mut pixels, 800, 24).expect("a canvas");
            let start = Instant::now();
            text.draw_tracked(&mut canvas, None, LINE, (em, face, 0.0), 4, 17, white, clip);
            draws.push(start.elapsed());
        }
        println!(
            "{label} {:?} -> drawn {}: width {width} px, cached draw {:?}",
            text.weight_of(face),
            text.drawn_weight(face),
            median(draws)
        );
    }
}
