use std::path::Path;

use scoot_look::Origin;
use scoot_look::catalog::discover_ordered;
use scootui::color::Color;

use super::*;

/// Every shipped look's inks hold 4.5:1 over any wallpaper, on the field
/// and on a focused column's lift.
#[test]
fn every_shipped_look_reads_at_4_5_everywhere() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = discover_ordered(&[(root, Origin::Shipped)]);
    let (looks, _) = super::super::catalog::load(&catalog);
    assert!(looks.len() >= 8);
    for look in &looks {
        let p = look.palette;
        let inks = inks(p.surface, p.foreground, p.dim);
        assert!(inks.tint >= FROSTED.tint, "{}", look.name);
        for (what, ink) in [("foreground", p.foreground), ("quiet", inks.quiet)] {
            let (ratio, ground) = worst(ink, p.surface, inks.tint).expect("measured");
            assert!(
                ratio >= BAR,
                "{} {what} over any wallpaper: {ratio}",
                look.name
            );
            assert!(
                ink.contrast_ratio(inks.field) >= BAR,
                "{} {what} on the field",
                look.name
            );
            assert!(
                ink.contrast_ratio(ground.mix(p.foreground, LIFT_ALPHA)) >= BAR,
                "{} {what} on the lift",
                look.name
            );
        }
        assert!(
            p.foreground.contrast_ratio(inks.sel) >= BAR,
            "{} on a selected row",
            look.name
        );
    }
}

#[test]
fn a_dim_that_already_reads_is_kept() {
    let surface = Color {
        r: 0x10,
        g: 0x10,
        b: 0x10,
    };
    let foreground = Color {
        r: 0xf0,
        g: 0xf0,
        b: 0xf0,
    };
    let dim = Color {
        r: 0xd0,
        g: 0xd0,
        b: 0xd0,
    };
    assert_eq!(inks(surface, foreground, dim).quiet, dim);
}

#[test]
fn a_dim_that_cannot_read_is_stepped_toward_the_foreground() {
    let surface = Color {
        r: 0x20,
        g: 0x20,
        b: 0x20,
    };
    let foreground = Color {
        r: 0xf0,
        g: 0xf0,
        b: 0xf0,
    };
    let dim = Color {
        r: 0x50,
        g: 0x50,
        b: 0x50,
    };
    let out = inks(surface, foreground, dim);
    assert_ne!(out.quiet, dim);
    assert!(out.quiet.contrast_ratio(out.field) >= BAR);
}

#[test]
fn an_impossible_palette_still_ends() {
    let grey = Color {
        r: 0x80,
        g: 0x80,
        b: 0x80,
    };
    let out = inks(grey, grey, grey);
    assert_eq!(out.tint, 255);
}
