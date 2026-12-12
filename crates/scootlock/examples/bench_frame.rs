//! The keystroke-to-frame paint cost and the bake cost, outside Wayland:
//! what `lock/output.rs` does per key (restore the card's box in a band
//! buffer from the frame, repaint the card there) and once per output
//! (cover, then `bake::bake`: solve, scrim, glow). The keystroke is timed
//! with the field's clock observed first, as the locker does, and without
//! (the paint alone); a moving field's frame (the failure shake, the
//! spinner) is the same paint.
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
use scootui::entry::{FieldClock, FieldView};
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
        let placed = local.card.expect("the band holds the card");
        let mut clock_ms = 0u32;
        let mut field = FieldClock::new();
        // One frame: the field holding `typed` characters in `state`,
        // `elapsed` ms into it; `observe`: the field's clock moves on
        // first, as the locker's draw does.
        let mut frame = |typed: usize,
                         state: UiState,
                         elapsed_ms: u32,
                         observe: bool,
                         text: &mut scootui::text::Text,
                         scene: &[u8],
                         buffer: &mut Vec<u8>| {
            entry.clear();
            for _ in 0..typed {
                entry.insert_text("x");
            }
            entry.set_disabled(matches!(state, UiState::Checking { .. }));
            let mut content = CardContent {
                name: "Ada Lovelace",
                entry: &entry,
                field: FieldView {
                    elapsed_ms,
                    ..view::field_view(state, true, Some("US"))
                },
                message: &line,
            };
            clock_ms = clock_ms.wrapping_add(16);
            if observe {
                view::observe_field(&mut field, clock_ms, text, &placed, &mut content, &kit);
            }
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
        let typing = UiState::Typing;
        for typed in 0..5 {
            frame(typed, typing, 0, true, &mut text, &scene, &mut buffer);
        }
        let keys = 500;
        let time = |label: &str, f: &mut dyn FnMut(usize)| {
            let t = Instant::now();
            for i in 0..keys {
                f(i);
            }
            let us = t.elapsed().as_secs_f64() * 1e6 / keys as f64;
            println!("{w}x{h}@{scale}: {label} {us:.1} us");
            us
        };
        let per_key_us = time("keystroke, paint only", &mut |i| {
            frame(i % 24, typing, 0, false, &mut text, &scene, &mut buffer)
        });
        time("keystroke, clock observed", &mut |i| {
            frame(i % 24, typing, 0, true, &mut text, &scene, &mut buffer)
        });
        let failed = UiState::Failed { failures: 1 };
        time("shake frame", &mut |i| {
            frame(
                0,
                failed,
                (i as u32 * 16) % 360,
                true,
                &mut text,
                &scene,
                &mut buffer,
            )
        });
        let checking = UiState::Checking {
            progress: scootlock::auth::policy::Progress::Working,
        };
        time("spinner frame", &mut |i| {
            frame(
                8,
                checking,
                300 + (i as u32 * 33) % 9000,
                true,
                &mut text,
                &scene,
                &mut buffer,
            )
        });
        println!(
            "{w}x{h}@{scale}: bake {bake_ms:.2} ms/output; keystroke band repaint {per_key_us:.1} us ({}x{} px card region, {}x{} px band)",
            card.rect.w, card.rect.h, band_box.w, band_box.h
        );
    }
}
