//! The keystroke-to-frame paint cost and the bake cost, outside Wayland:
//! what `lock/output.rs` does per key (restore the card's strip, repaint
//! the card) and once per output (cover, solve, scrim, glow).
//!
//! `cargo run --release -p scootlock --example bench_frame -- FONT [PICTURE.png]`

use std::time::Instant;

use scootlock::auth::policy::UiState;
use scootlock::layout::{self, Side};
use scootlock::look::Look;
use scootlock::view::{self, CardContent, Inks};
use scootlock::{backdrop, bake};
use scootui::paint::Canvas;

fn main() {
    let mut args = std::env::args().skip(1);
    let font = args.next().expect("usage: bench_frame FONT [PICTURE.png]");
    let picture = args
        .next()
        .map(|p| backdrop::load_picture(std::path::Path::new(&p)).expect("picture"));
    let mut text = scootui::font::text(Some(std::path::Path::new(&font)), &[]).expect("font");
    let look = Look::default();
    for (w, h, scale) in [(1920u32, 1080u32, 1u32), (3840, 2160, 2)] {
        let l = layout::layout(w, h, scale, Side::Left, true);
        let card = l.card.unwrap();
        let mut scene = vec![0u8; (w * h * 4) as usize];
        // The bake.
        let runs = 5;
        let t = Instant::now();
        for _ in 0..runs {
            match &picture {
                Some(p) => backdrop::cover(p, w, h, &mut scene),
                None => scene.fill(0x20),
            }
            let scrim = bake::solve(
                &scene,
                w,
                l.column,
                look.foreground,
                look.background,
                bake::base(true, l.side),
            );
            bake::apply_scrim(&mut scene, w, h, l.side, scrim, look.background);
            let c = l.column;
            bake::glow(
                &mut scene,
                w,
                h,
                (c.x + c.w / 2, c.y + c.h / 2),
                c.h.max(c.w),
                look.accent,
                0.1,
            );
        }
        let bake_ms = t.elapsed().as_secs_f64() * 1000.0 / runs as f64;
        let strip = l.dynamic();
        let mut under = vec![0u8; (strip.w * strip.h * 4) as usize];
        view::capture(&scene, w, &mut under, strip);
        let mut buffer = vec![0u8; scene.len()];
        let inks = Inks::new(&look, look.background, true);
        let frame = |typed: usize,
                     text: &mut scootui::text::Text,
                     scene: &mut Vec<u8>,
                     buffer: &mut Vec<u8>| {
            view::restore(scene, w, &under, strip, card.rect);
            let mut canvas = Canvas::new(scene, w, h).unwrap();
            let content = CardContent {
                name: "Ada Lovelace",
                typed,
                state: UiState::Typing,
                message: None,
                caps_lock: true,
                layout: Some("US"),
            };
            view::paint_card(&mut canvas, Some(text), &look, &card, &content, inks);
            // The copy into the wl_shm buffer: the card's rows.
            let stride = w as usize * 4;
            let run = card.rect.w as usize * 4;
            for y in card.rect.y as usize..card.rect.bottom() as usize {
                let at = y * stride + card.rect.x as usize * 4;
                buffer[at..at + run].copy_from_slice(&scene[at..at + run]);
            }
        };
        for typed in 0..5 {
            frame(typed, &mut text, &mut scene, &mut buffer);
        }
        let keys = 500;
        let t = Instant::now();
        for i in 0..keys {
            frame(i % 24, &mut text, &mut scene, &mut buffer);
        }
        let per_key_us = t.elapsed().as_secs_f64() * 1e6 / keys as f64;
        println!(
            "{w}x{h}@{scale}: bake {bake_ms:.2} ms/output; keystroke repaint+copy {per_key_us:.1} us ({}x{} px card region)",
            card.rect.w, card.rect.h
        );
    }
}
