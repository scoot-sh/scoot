//! The panel's repaint: allocation-free after the first, every scale,
//! scrolled rows cut at the body's edges, the entrance's fade and slide.

use scootui::density::Scale;
use scootui::paint::{Canvas, Pad};

use super::*;
use crate::center::groups::group;
use crate::center::layout::{Input, Panel, layout};
use crate::center::test_support::{entry, history, sample, text};
use crate::look::Look;
use crate::model::dnd::{Dnd, Source, Status};
use crate::view::clock::Wall;

fn panel(history: &crate::model::history::History, max_height: u32) -> Panel {
    let groups = group(history);
    let input = Input {
        groups: &groups,
        collapsed: &[],
        fresh: &[],
        dnd: Status {
            dnd: Dnd::On,
            source: Source::Manual,
            until: None,
        },
        schedule: None,
        width: 400,
        border: 1,
        radius: 12,
        max_height,
        pad: Pad::ZERO,
        now_ms: 2_000,
    };
    layout(&input, &text(), &Look::default(), &Wall::utc())
}

fn paint_into(panel: &Panel, scale: Scale, scroll: u32, marks: Marks<'_>) -> Vec<u8> {
    let (w, h) = scale
        .buffer(scootui::output::Size {
            width: panel.width,
            height: panel.height,
        })
        .expect("a size");
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).expect("a canvas");
    let moon = Moon::at(Dev::new(scale).len(crate::center::layout::MOON_PX));
    paint(
        &mut canvas,
        &mut text(),
        panel,
        &crate::config::Config::default(),
        &Look::default(),
        None,
        &moon,
        marks,
        scroll,
        Dev::new(scale),
        false,
    );
    pixels
}

#[test]
fn a_repaint_allocates_nothing() {
    let panel = panel(&sample(), 0);
    let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
    let mut glyphs = text();
    let moon = Moon::at(crate::center::layout::MOON_PX);
    let config = crate::config::Config::default();
    let look = Look::default();
    let focus = Target::Entry(4);
    let marks = Marks {
        focus: Some(&focus),
        hover: Some(&Target::Dnd),
    };
    let once = |pixels: &mut [u8], glyphs: &mut scootui::text::Text| {
        let mut canvas = Canvas::new(pixels, panel.width, panel.height).unwrap();
        paint(
            &mut canvas,
            glyphs,
            &panel,
            &config,
            &look,
            None,
            &moon,
            marks,
            0,
            Dev::UNIT,
            false,
        );
    };
    // The first paint warms the glyph cache.
    once(&mut pixels, &mut glyphs);
    let (_, allocs) = scootbg_mem::count_allocations(|| once(&mut pixels, &mut glyphs));
    assert_eq!(allocs, 0, "a repaint allocates");
}

#[test]
fn the_panel_paints_at_every_scale_and_scroll() {
    let entries = (0..30)
        .map(|i| entry("foot", &format!("run {i}"), i % 4 == 0, &["again"], false))
        .collect();
    let tall = panel(&history(entries), 400);
    for scale in [
        Scale::Integer(1),
        Scale::Integer(2),
        Scale::Fractional(150),
        Scale::Fractional(125),
    ] {
        for scroll in [0, 7, tall.max_scroll() / 2, tall.max_scroll()] {
            let pixels = paint_into(&tall, scale, scroll, Marks::default());
            assert!(
                pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0),
                "something drew at {scale:?}"
            );
        }
    }
}

#[test]
fn rows_scrolled_out_draw_nothing_past_the_body() {
    let entries = (0..30)
        .map(|i| entry("foot", &format!("run {i}"), false, &[], true))
        .collect();
    let tall = panel(&history(entries), 400);
    let a = paint_into(&tall, Scale::Integer(1), 0, Marks::default());
    let b = paint_into(
        &tall,
        Scale::Integer(1),
        tall.max_scroll(),
        Marks::default(),
    );
    // Above the body (the title row) the two frames are the same pixels.
    let rows = tall.body.y as usize;
    let stride = tall.width as usize * 4;
    assert_eq!(
        a[..rows * stride],
        b[..rows * stride],
        "scrolling never reaches the title row"
    );
    assert_ne!(a, b, "the body moved");
}

#[test]
fn the_moon_has_ink_and_fade_scales_alpha() {
    let moon = Moon::at(20);
    assert_eq!(moon.coverage.len(), 400);
    assert!(moon.coverage.iter().any(|c| *c > 200), "the crescent fills");
    assert!(moon.coverage.contains(&0), "and leaves its hollow");
    let mut pixels = [255u8, 128, 0, 255];
    fade(&mut pixels, 255);
    assert_eq!(pixels, [255, 128, 0, 255], "255 is the identity");
    fade(&mut pixels, 0);
    assert_eq!(pixels, [0; 4]);
    let mut half = [200u8; 4];
    fade(&mut half, 128);
    assert!(half.iter().all(|b| (99..=101).contains(b)), "{half:?}");
}

/// A group's wash covers its header row only: a collapsed group's peek
/// line (body ink) sits on the plain row, never under the wash.
#[test]
fn the_group_wash_stops_at_the_header_row() {
    use crate::center::layout::{GROUP_H, PEEK_H};
    let row = Rect {
        x: 30,
        y: 100,
        width: 300,
        height: GROUP_H + PEEK_H,
    };
    let wash = super::wash_rect(30, 300, row);
    assert_eq!(
        (wash.y, wash.height),
        (100, GROUP_H),
        "collapsed: header only"
    );
    assert_eq!(wash.x, 30 - FOCUS_INSET);
    assert_eq!(wash.width, 300 + 2 * FOCUS_INSET);
    let open = super::wash_rect(
        30,
        300,
        Rect {
            height: GROUP_H,
            ..row
        },
    );
    assert_eq!(open.height, GROUP_H);
    // A narrow content start never underflows.
    assert_eq!(super::wash_rect(2, 10, row).x, 0);
}
