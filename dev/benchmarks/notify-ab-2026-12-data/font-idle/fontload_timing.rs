//! Scratch timing (recorded in dev/benchmarks, not shipped): what the lazy
//! stack text adds to the first card of a burst, under the shipped
//! allocator. Usage: fontload_timing FONT_FILE [FAMILY]
//! - "load, resolved file": what each burst does (the files the first
//!   build resolved, no directory walk);
//! - "load, family walk": the first build for a look that names a family
//!   with no font-file (once at start and per look change);
//! - layout and paint of one card on a cold, then a warm glyph cache.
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

#[global_allocator]
static ALLOC: scootbg_mem::CompactLargeAlloc = scootbg_mem::CompactLargeAlloc;

fn note() -> Notification {
    Notification {
        id: 1, app_name: "Mail".into(), sender: ":1.1".into(), icon: Icon::None, image: Icon::None,
        summary: "hello summary".into(), body: "body text here".into(), plain_body: "body text here".into(),
        actions: Vec::new(), urgency: Urgency::Normal, category: String::new(), desktop_entry: String::new(),
        transient: false, resident: false, keep_history: true, output: None, value: None, seq: 1,
        timeout_ms: Some(10_000), created_ms: 1_000, shown_ms: None, origin: Vec::new(), clock: Clock::waiting(),
    }
}

fn stats(name: &str, v: &mut [u128]) {
    v.sort();
    println!("{name}: median {} us, p95 {} us, min {} us (n={})", v[v.len() / 2], v[v.len() * 95 / 100], v[0], v.len());
}

fn main() {
    let font = std::env::args().nth(1).expect("font path");
    let family = std::env::args().nth(2);
    let look = Look::default();
    let config = Config::default();
    let weights = [look.title_weight, scootui::text::face::BOLD];
    let spec = scootui::font::Spec {
        file: Some(Path::new(&font)),
        family: family.as_deref().unwrap_or(""),
        weights: &weights,
        italic: true,
        ..scootui::font::Spec::default()
    };
    let n = note();
    let urg = HashMap::from([(1, Urgency::Normal)]);
    let (mut load, mut cold, mut warm, mut walk) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..200 {
        let t0 = Instant::now();
        let (mut text, _, _) = scootui::font::text_resolved_in(&spec, || panic!("walked")).unwrap();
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
        drop(text);
        load.push((t1 - t0).as_micros());
        cold.push((t2 - t1).as_micros());
        warm.push((t3 - t2).as_micros());
        if let Some(family) = family.as_deref() {
            let by_name = scootui::font::Spec { file: None, family, ..spec };
            let t4 = Instant::now();
            let built = scootui::font::text_resolved_in(&by_name, scootui::font::family::font_dirs).unwrap();
            walk.push(t4.elapsed().as_micros());
            drop(built);
        }
    }
    stats("load, resolved file (each burst)", &mut load);
    stats("layout+paint one card, cold glyph cache", &mut cold);
    stats("layout+paint one card, warm", &mut warm);
    if !walk.is_empty() {
        stats("load, family walk (start and look change only)", &mut walk);
    }
}
