//! The keystroke-to-frame paint cost and the bake cost, outside Wayland:
//! what `lock/output.rs` does per key (restore the card's strip, repaint
//! the card) and once per output (cover, then `bake::bake`: solve, scrim,
//! glow).
//!
//! `cargo run --release -p scootlock --example bench_frame -- FONT [PICTURE.png]`

use std::time::Instant;

use scootlock::auth::policy::UiState;
use scootlock::layout::{self, Side};
use scootlock::look::Look;
use scootlock::view::{self, CardContent, Kit};
use scootlock::{backdrop, bake};
use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{MessageLine, PasswordEntry};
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
        let runs = 5;
        let t = Instant::now();
        for _ in 0..runs {
            match &picture {
                Some(p) => backdrop::cover(p, w, h, &mut scene),
                None => scene.fill(0x20),
            }
            bake::bake(
                &mut scene,
                (w, h),
                &l,
                bake::Colors {
                    background: look.background,
                    foreground: look.foreground,
                    accent: look.accent,
                },
                false,
            );
        }
        let bake_ms = t.elapsed().as_secs_f64() * 1000.0 / runs as f64;
        let strip = l.dynamic();
        let mut under = vec![0u8; (strip.w * strip.h * 4) as usize];
        view::capture(&scene, w, &mut under, strip);
        let mut buffer = vec![0u8; scene.len()];
        let kit = Kit::new(&look, true, scale, &card);
        // The worst avatar: a picture, scaled for this size up front.
        let mut avatar = scootui::entry::Avatar::new("ada", "Ada Lovelace").with_picture(
            scootui::entry::AvatarPicture::new(&[200u8, 120, 60, 255].repeat(256 * 256), 256, 256)
                .expect("picture"),
        );
        avatar.prepare(kit.avatar_diameter());
        let line = MessageLine::new(LOCK_MESSAGE);
        let mut store = [0u8; 64];
        let mut entry = PasswordEntry::new(&mut store[..]);
        let mut frame = |typed: usize,
                         text: &mut scootui::text::Text,
                         scene: &mut Vec<u8>,
                         buffer: &mut Vec<u8>| {
            // The field as typed so far: `typed` characters.
            entry.clear();
            for _ in 0..typed {
                entry.insert_text("x");
            }
            view::restore(scene, w, &under, strip, card.rect);
            let mut canvas = Canvas::new(scene, w, h).unwrap();
            let content = CardContent {
                name: "Ada Lovelace",
                entry: &entry,
                field: view::field_view(UiState::Typing, true, Some("US")),
                message: &line,
            };
            view::paint_card(
                &mut canvas,
                Some(text),
                &look,
                &card,
                &content,
                &kit,
                &avatar,
            );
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
