// Run 1 (superseded): installed no global allocator, so it timed glibc's, not the shipped CompactLargeAlloc.
//! Scratch (not committed): the cost the lazy stack text adds to the
//! first card after idle: loading the text as `popup::build_text` does,
//! and one card's layout and paint on a cold glyph cache, against warm.
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use scootnotify::bus::hints::Urgency;
use scootnotify::config::Config;
use scootnotify::look::Look;
use scootnotify::model::expiry::Clock;
use scootnotify::model::store::{Icon, Notification};
use scootnotify::view::layout;
use scootnotify::view::render::paint;
use scootui::paint::Canvas;

fn note() -> Notification {
    Notification {
        id: 1, app_name: "Mail".into(), sender: ":1.1".into(), icon: Icon::None, image: Icon::None,
        summary: "hello summary".into(), body: "body text here".into(), plain_body: "body text here".into(),
        actions: Vec::new(), urgency: Urgency::Normal, category: String::new(), desktop_entry: String::new(),
        transient: false, resident: false, keep_history: true, output: None, value: None, seq: 1,
        timeout_ms: Some(10_000), created_ms: 1_000, shown_ms: None, origin: Vec::new(), clock: Clock::waiting(),
    }
}

fn main() {
    let font = std::env::args().nth(1).expect("font path");
    let look = Look::default();
    let config = Config::default();
    let spec = scootui::font::Spec {
        given: Some(Path::new(&font)),
        file: None, family: "", fallbacks: &[],
        weights: &[look.title_weight, scootui::text::face::BOLD],
        italic: true,
        ..scootui::font::Spec::default()
    };
    let n = note();
    let urg = HashMap::from([(1, Urgency::Normal)]);
    let mut load = Vec::new();
    let mut cold = Vec::new();
    let mut warm = Vec::new();
    for _ in 0..200 {
        let t0 = Instant::now();
        let (mut text, _) = scootui::font::text_with(&spec).unwrap();
        let t1 = Instant::now();
        let mut frame = |text: &mut scootui::text::Text| {
            let stack = layout::layout(&[&n], &config, text, look.font_size_px, 2_000);
            let mut px = vec![0u8; stack.width as usize * stack.height as usize * 4];
            let mut canvas = Canvas::new(&mut px, stack.width, stack.height).unwrap();
            paint(&mut canvas, text, &stack, &config, &look, &urg, None, &HashMap::new(), None,
                scootnotify::view::dev::Dev::UNIT, &mut scootnotify::view::under::Flat::default().under(), None, false);
        };
        frame(&mut text);
        let t2 = Instant::now();
        frame(&mut text);
        let t3 = Instant::now();
        load.push((t1 - t0).as_micros());
        cold.push((t2 - t1).as_micros());
        warm.push((t3 - t2).as_micros());
    }
    for (name, v) in [("load text", &mut load), ("layout+paint, cold glyph cache", &mut cold), ("layout+paint, warm", &mut warm)] {
        v.sort();
        println!("{name}: median {} us, p95 {} us, min {} us (n={})", v[v.len()/2], v[v.len()*95/100], v[0], v.len());
    }
}
