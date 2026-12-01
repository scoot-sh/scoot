//! The frosted fill under a card: painted where the card sits on its
//! output, at the look's tint, and never when transparency is reduced.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use scootui::backdrop::{Backdrops, HEADER, MAGIC, Place, VERSION};
use scootui::density::Scale;
use scootui::frost::{Frost, Settings};
use scootui::paint::Canvas;

use super::*;

/// Backdrops for `DP-1`, a 400×200 logical output whose left half is red
/// and right half blue.
fn split_backdrops(name: &str) -> (PathBuf, Backdrops) {
    let parent =
        std::env::temp_dir().join(format!("scootnotify-under-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&parent);
    let dir = parent.join("scootbg-t.backdrop");
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let mut bytes = Vec::with_capacity(HEADER + 40 * 20 * 4);
    for field in [u32::from_le_bytes(MAGIC), VERSION, 400, 200, 40, 20] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    for _ in 0..20 {
        for x in 0..40 {
            bytes.extend_from_slice(if x < 20 {
                &[0, 0, 255, 255]
            } else {
                &[255, 0, 0, 255]
            });
        }
    }
    let file = dir.join("output-1.bgra");
    fs::write(&file, bytes).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(dir.join("index"), format!("DP-1\t{}\n", file.display())).unwrap();
    fs::set_permissions(dir.join("index"), fs::Permissions::from_mode(0o600)).unwrap();
    (
        parent.clone(),
        Backdrops::at(parent, OsString::from("scootbg-t.backdrop"), 0),
    )
}

/// The card fill in these tests. The frosted tint below is 0, so a
/// frosted pixel is the backdrop itself and the tests read where it was
/// sampled.
const INK: scootui::color::Color = scootui::color::Color { r: 0, g: 0, b: 0 };

const FROSTED: Settings = Settings {
    frosted: true,
    tint: 0,
    blur: 0,
};

fn rect() -> Rect {
    Rect {
        x: 2,
        y: 2,
        width: 16,
        height: 8,
    }
}

fn pixel(buffer: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * 20 + x) * 4) as usize;
    [buffer[at], buffer[at + 1], buffer[at + 2], buffer[at + 3]]
}

#[test]
fn a_card_on_the_left_of_its_output_frosts_over_the_left_of_the_wallpaper() {
    let (parent, backdrops) = split_backdrops("left");
    let mut frost = Frost::with_backdrops(FROSTED, backdrops);
    for (surface_x, expect) in [(10.0, [0, 0, 255, 255]), (300.0, [255, 0, 0, 255])] {
        let mut buffer = vec![0; 20 * 12 * 4];
        let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
        let place = Place {
            x: surface_x,
            y: 20.0,
            scale: 1.0,
        };
        let mut under = Under::new(&mut frost, Some("DP-1"), Some(place));
        let alpha = under.fill(&mut canvas, rect(), 4, Dev::UNIT, 0.5, (INK, INK));
        assert_eq!(alpha, 0, "the tint, not the opacity");
        assert!(under.opaque());
        assert_eq!(pixel(&buffer, 10, 6), expect, "{surface_x}");
    }
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_layer_samples_from_its_corner_on_the_surface() {
    let (parent, backdrops) = split_backdrops("layer");
    let mut frost = Frost::with_backdrops(FROSTED, backdrops);
    let mut buffer = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
    // The surface sits at x 150 (left half); the layer's corner is 100
    // logical pixels into it: the right half.
    let place = Place {
        x: 150.0,
        y: 20.0,
        scale: 2.0,
    };
    let mut under = Under::new(&mut frost, Some("DP-1"), Some(place));
    let dev = Dev::new(Scale::Integer(2)).from_origin(100, 0);
    under.fill(&mut canvas, rect(), 4, dev, 1.0, (INK, INK));
    // A canvas starting rows down the surface: the same column.
    let mut other = vec![0; 20 * 12 * 4];
    let mut lower = Canvas::new(&mut other, 20, 12).unwrap();
    let mut below = under.below(40);
    below.fill(&mut lower, rect(), 4, dev, 1.0, (INK, INK));
    assert_eq!(pixel(&buffer, 10, 6), [255, 0, 0, 255]);
    assert_eq!(pixel(&other, 10, 6), [255, 0, 0, 255]);
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn reduced_transparency_fills_opaque_with_nothing_behind() {
    let (parent, backdrops) = split_backdrops("reduce");
    let mut frost = Frost::with_backdrops(FROSTED, backdrops);
    frost.set_reduce_transparency(true);
    let mut buffer = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
    let place = Place {
        x: 10.0,
        y: 20.0,
        scale: 1.0,
    };
    let mut under = Under::new(&mut frost, Some("DP-1"), Some(place));
    assert_eq!(
        under.fill(&mut canvas, rect(), 4, Dev::UNIT, 0.5, (INK, INK)),
        255
    );
    assert!(under.opaque());
    assert_eq!(
        pixel(&buffer, 10, 6),
        [0, 0, 0, 255],
        "the fill alone, opaque"
    );
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn the_flat_under_is_the_cards_own_opacity() {
    let mut flat = Flat::default();
    let mut under = flat.under();
    let mut buffer = vec![0; 20 * 12 * 4];
    let mut canvas = Canvas::new(&mut buffer, 20, 12).unwrap();
    assert_eq!(
        under.fill(&mut canvas, rect(), 4, Dev::UNIT, 0.5, (INK, INK)),
        128
    );
    assert!(!under.opaque(), "a translucent flat fill is not opaque");
    assert_eq!(
        under.fill(&mut canvas, rect(), 4, Dev::UNIT, 7.0, (INK, INK)),
        255,
        "clamped"
    );
    assert_eq!(
        pixel(&buffer, 10, 6),
        [0, 0, 0, 255],
        "the fill alone, last at full alpha"
    );
}
