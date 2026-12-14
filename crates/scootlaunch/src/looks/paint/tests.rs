use scootui::color::Color;

use super::super::geometry::{Geometry, Input};
use super::super::model::tests::eight;
use super::super::model::{Model, Original};
use super::*;

fn text() -> (tempfile::TempDir, Text) {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("test.ttf");
    std::fs::write(&path, scootui::testfont::build()).expect("font");
    let text = scootui::font::text(Some(&path), &[]).expect("text");
    (dir, text)
}

fn chrome() -> Chrome {
    Chrome {
        surface: Color {
            r: 0x1b,
            g: 0x1d,
            b: 0x1c,
        },
        foreground: Color {
            r: 0xf1,
            g: 0xef,
            b: 0xea,
        },
        dim: Color {
            r: 0x8e,
            g: 0x91,
            b: 0x8d,
        },
        accent: Color {
            r: 0xfd,
            g: 0x8c,
            b: 0x60,
        },
        radius: 22,
    }
}

fn geometry(model: &Model, width: u32) -> Geometry {
    Geometry::new(Input {
        pane_width: width,
        aspect: (16, 9),
        max_height: 2000,
        shown: model.shown().len(),
        focus: model.focus().unwrap_or(0),
        wallpapers: model.wallpaper_count(),
        wall: model.wall(),
    })
}

fn inks() -> super::super::inks::Inks {
    let c = chrome();
    super::super::inks::inks(c.surface, c.foreground, c.dim)
}

thread_local! {
    static INKS: super::super::inks::Inks = inks();
}

fn paint_once(
    model: &Model,
    scale: f64,
    painter: &mut Painter,
    thumbs: &mut Thumbs,
    text: &mut Text,
) -> Geometry {
    let g = geometry(model, 1896);
    let frame = Frame {
        model,
        geometry: &g,
        scale: Scale(scale),
        chrome: chrome(),
        inks: INKS.with(|inks| *inks),
        has_bold: false,
    };
    painter.paint(&frame, thumbs, text);
    g
}

#[test]
fn the_pane_paints_at_every_scale_with_its_corners_cut() {
    let (_dir, mut text) = text();
    let model = Model::new(eight(), Original::default());
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut painter = Painter::new();
        let mut thumbs = Thumbs::new(model.looks().len());
        let g = paint_once(&model, scale, &mut painter, &mut thumbs, &mut text);
        let (w, h) = Painter::pane_dims(&g, Scale(scale));
        let px = painter.pane();
        assert_eq!(px.len(), (w * h * 4) as usize, "{scale}");
        // The corner pixel is outside the rounded pane: transparent.
        assert_eq!(&px[..4], &[0, 0, 0, 0], "{scale}");
        let mid = ((h / 8) as usize * w as usize + (w / 2) as usize) * 4;
        assert_eq!(px[mid + 3], 255, "{scale}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_repaint_after_a_key_allocates_nothing() {
    let (_dir, mut text) = text();
    let mut model = Model::new(eight(), Original::default());
    let mut painter = Painter::new();
    let mut thumbs = Thumbs::new(model.looks().len());
    // Warm every buffer, glyph and miniature the moves below reach.
    INKS.with(|_| ());
    for _ in 0..2 {
        for dx in [1, 1, -1, -1] {
            model.move_look(dx);
            paint_once(&model, 1.0, &mut painter, &mut thumbs, &mut text);
        }
    }
    let (_, allocs) = scootbg_mem::count_allocations(|| {
        model.move_look(1);
        paint_once(&model, 1.0, &mut painter, &mut thumbs, &mut text);
        model.move_look(-1);
        paint_once(&model, 1.0, &mut painter, &mut thumbs, &mut text);
    });
    assert_eq!(allocs, 0);
}

#[test]
fn no_match_and_one_look_paint() {
    let (_dir, mut text) = text();
    let mut model = Model::new(eight(), Original::default());
    model.set_query("zzz");
    let mut painter = Painter::new();
    let mut thumbs = Thumbs::new(8);
    paint_once(&model, 1.0, &mut painter, &mut thumbs, &mut text);
    let solo = Model::new(
        vec![super::super::model::tests::look("solo", "Solo")],
        Original::default(),
    );
    let mut thumbs = Thumbs::new(1);
    paint_once(&solo, 2.0, &mut painter, &mut thumbs, &mut text);
}

#[test]
fn the_surface_holds_the_pane_and_its_shadow() {
    let pane = vec![255u8; 4 * 4 * 4];
    let mut surface = vec![9u8; 10 * 8 * 4];
    let shadow = scootui::paint::Shadow::new(scootui::paint::ShadowSpec {
        offset_x: 0,
        offset_y: 2,
        blur: 2,
        alpha: 120,
    });
    let mut prepared = shadow;
    prepared.prepare(1, [(4, 4)]);
    present(&mut surface, 10, 8, &pane, (4, 4), 3, Some((&prepared, 1)));
    let at = |x: usize, y: usize| &surface[(y * 10 + x) * 4..(y * 10 + x) * 4 + 4];
    assert_eq!(at(4, 1), &[255, 255, 255, 255], "the pane");
    assert_eq!(at(0, 0), &[0, 0, 0, 0], "cleared around it");
    assert!(at(4, 5)[3] > 0, "the shadow under it");
    let mut short = vec![1u8; 3];
    present(&mut short, 10, 8, &pane, (4, 4), 3, None);
    assert_eq!(short, [1, 1, 1]);
}

/// Per-keypress paint cost: `cargo test --release -p scootlaunch --
/// --ignored --nocapture a_keypress_repaint_costs`. A move between looks
/// repaints the whole pane, thumbnails sampled, at 1080p (scale 1) and 4K
/// (scale 2); prints the median and worst of 200 repaints.
#[test]
#[ignore = "a benchmark: run it in release with --nocapture"]
fn a_keypress_repaint_costs() {
    let (_dir, mut text) = text();
    for scale in [1.0, 2.0] {
        let mut model = Model::new(eight(), Original::default());
        let mut painter = Painter::new();
        let mut thumbs = Thumbs::new(model.looks().len());
        let edge = (264.0 * scale) as u32;
        for look in 0..model.looks().len() {
            let (w, h) = (edge, edge * 9 / 16);
            let rgb = (0..w * h * 3)
                .map(|i| (i * 7 + look as u32 * 31) as u8)
                .collect();
            thumbs.arrived(
                look,
                Some(super::super::thumbs::Sampled {
                    width: w,
                    height: h,
                    rgb,
                }),
            );
        }
        for dx in [1, 1, -1, -1] {
            model.move_look(dx);
            paint_once(&model, scale, &mut painter, &mut thumbs, &mut text);
        }
        let mut times = Vec::with_capacity(200);
        for i in 0..200 {
            model.move_look(if i % 2 == 0 { 1 } else { -1 });
            let start = std::time::Instant::now();
            let g = paint_once(&model, scale, &mut painter, &mut thumbs, &mut text);
            times.push(start.elapsed());
            std::hint::black_box(&g);
        }
        times.sort();
        let g = geometry(&model, 1896);
        let (w, h) = Painter::pane_dims(&g, Scale(scale));
        println!(
            "repaint scale {scale} pane {w}x{h}: median {:?} p95 {:?} max {:?}",
            times[100], times[190], times[199]
        );
    }
}

#[test]
fn columns_scrolled_out_on_either_side_paint_without_wrapping() {
    // Narrow panes scroll the strip: with the focus at either end, columns
    // lie wholly or partly left of the view (negative strip x) and right
    // of it. Every scale and width paints; a debug build would panic on a
    // wrapped coordinate.
    let (_dir, mut text) = text();
    for width in [420u32, 700, 1256, 1896] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let mut model = Model::new(eight(), Original::default());
            let mut painter = Painter::new();
            let mut thumbs = Thumbs::new(model.looks().len());
            for step in 0..20 {
                let dx = if step < 10 { 1 } else { -1 };
                model.move_look(dx);
                let g = geometry(&model, width);
                let frame = Frame {
                    model: &model,
                    geometry: &g,
                    scale: Scale(scale),
                    chrome: chrome(),
                    inks: INKS.with(|inks| *inks),
                    has_bold: true,
                };
                painter.paint(&frame, &mut thumbs, &mut text);
                let (w, h) = Painter::pane_dims(&g, Scale(scale));
                assert_eq!(painter.pane().len(), (w * h * 4) as usize);
            }
        }
    }
}

fn sample() -> Option<Sampled> {
    Some(Sampled {
        width: 1,
        height: 1,
        rgb: vec![1, 2, 3],
    })
}

#[test]
fn thumbnails_are_drawn_only_after_every_sample_lands_and_a_frame_shows_them() {
    let mut thumbs = Thumbs::new(3);
    assert_eq!(thumbs.pending(), 3, "nothing has come back yet");
    thumbs.painted();
    assert!(
        !thumbs.drawn(),
        "a frame before the samples is not the thumbnails"
    );
    thumbs.arrived(0, sample());
    thumbs.arrived(1, sample());
    thumbs.painted();
    assert_eq!(thumbs.pending(), 1);
    assert!(!thumbs.drawn(), "one look still decoding");
    thumbs.arrived(2, sample());
    assert_eq!(thumbs.pending(), 0);
    assert!(!thumbs.drawn(), "landed but not yet on screen");
    thumbs.painted();
    assert!(thumbs.drawn());
}

#[test]
fn a_refused_sample_or_a_look_with_no_image_still_settles() {
    let mut thumbs = Thumbs::new(2);
    thumbs.arrived(0, None);
    thumbs.settle(1);
    assert_eq!(thumbs.pending(), 0);
    thumbs.painted();
    assert!(thumbs.drawn(), "the fill color is final");
}

#[test]
fn a_late_arrival_or_a_new_size_takes_drawn_back_until_the_next_frame() {
    let mut thumbs = Thumbs::new(2);
    thumbs.arrived(0, sample());
    thumbs.arrived(1, sample());
    thumbs.painted();
    assert!(thumbs.drawn());
    thumbs.arrived(1, sample());
    assert!(!thumbs.drawn(), "a new sample is not on screen yet");
    thumbs.painted();
    assert!(thumbs.drawn());
    thumbs.restart();
    assert_eq!(thumbs.pending(), 2, "a new size samples every look again");
    assert!(thumbs.requested.iter().all(|r| !r));
    thumbs.painted();
    assert!(!thumbs.drawn());
}

#[test]
fn an_out_of_range_look_changes_nothing() {
    let mut thumbs = Thumbs::new(1);
    thumbs.arrived(5, sample());
    thumbs.settle(5);
    assert_eq!(thumbs.pending(), 1);
    let mut none = Thumbs::new(0);
    none.painted();
    assert!(none.drawn(), "no looks: nothing to wait for");
}
