//! The keystroke-to-frame paint cost and the bake cost, outside Wayland:
//! what `lock/output.rs` does per key (restore the card's box in a band
//! buffer from the frame, repaint the card there) and once per output
//! (cover, then `bake::bake`: solve, scrim, glow).
//!
//! `cargo run --release -p scootlock --example bench_frame -- FONT [PICTURE.png]`

use std::time::Instant;

use scootlock::auth::policy::UiState;
use scootlock::band::{self, Owed, Repaint, Scene};
use scootlock::layout::{self, Side};
use scootlock::look::Look;
use scootlock::view::{self, CardContent, Kit};
use scootlock::{backdrop, bake};
use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{MessageLine, PasswordEntry};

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
        // The card's band: the frame stays as baked; a key repaints the
        // card in a band-sized buffer, restoring from the frame.
        let card_band = band::split(&l, scale, w, h)
            .into_iter()
            .find(|b| b.holds.card)
            .expect("a card band");
        let band_box = card_band.rect;
        let local = l.within(band_box);
        let mut buffer = vec![0u8; (band_box.w * band_box.h * 4) as usize];
        let kit = Kit::new(&look, true, scale, &card);
        let inks = view::Inks::new(&look, look.background, true);
        let clock = scootlock::clock::ClockText::default();
        // The worst avatar: a picture, scaled for this size up front.
        let mut avatar = scootui::entry::Avatar::new("ada", "Ada Lovelace").with_picture(
            scootui::entry::AvatarPicture::new(&[200u8, 120, 60, 255].repeat(256 * 256), 256, 256)
                .expect("picture"),
        );
        avatar.prepare(kit.avatar_diameter());
        let line = MessageLine::new(LOCK_MESSAGE);
        let mut store = [0u8; 64];
        let mut entry = PasswordEntry::new(&mut store[..]);
        let mut frame =
            |typed: usize, text: &mut scootui::text::Text, scene: &[u8], buffer: &mut Vec<u8>| {
                // The field as typed so far: `typed` characters.
                entry.clear();
                for _ in 0..typed {
                    entry.insert_text("x");
                }
                let content = CardContent {
                    name: "Ada Lovelace",
                    entry: &entry,
                    field: view::field_view(UiState::Typing, true, Some("US")),
                    message: &line,
                };
                let paint = Scene {
                    look: &look,
                    layout: &local,
                    clock: &clock,
                    inks,
                    card: Some((&content, &kit, &avatar)),
                };
                band::paint(
                    buffer,
                    card_band,
                    scene,
                    w,
                    Owed::Regions(Repaint {
                        clock: false,
                        card: true,
                    }),
                    Some(text),
                    &paint,
                );
            };
        for typed in 0..5 {
            frame(typed, &mut text, &scene, &mut buffer);
        }
        let keys = 500;
        let t = Instant::now();
        for i in 0..keys {
            frame(i % 24, &mut text, &scene, &mut buffer);
        }
        let per_key_us = t.elapsed().as_secs_f64() * 1e6 / keys as f64;
        println!(
            "{w}x{h}@{scale}: bake {bake_ms:.2} ms/output; keystroke band repaint {per_key_us:.1} us ({}x{} px card region, {}x{} px band)",
            card.rect.w, card.rect.h, band_box.w, band_box.h
        );
    }
}
