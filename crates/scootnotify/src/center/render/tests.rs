//! The panel's repaint: allocation-free after the first (rows in motion
//! and halos included), every scale, scrolled rows cut at the body's
//! edges, the blocks, go versus dismiss under the pointer, a leaving row
//! sliding toward the near edge, the entrance's fade.

use scootui::density::Scale;
use scootui::paint::{Canvas, Pad, Span};

use super::*;
use crate::center::groups::group;
use crate::center::layout::{Input, Panel, layout};
use crate::center::test_support::{entry, history, sample, text};
use crate::look::Look;
use crate::model::dnd::{Dnd, Source, Status};
use crate::view::clock::Wall;
use crate::view::layout::Rect;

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
        min_height: 0,
        pad: Pad::ZERO,
        now_ms: 2_000,
        time_style: crate::config::TimeStyle::Relative,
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
        &Scene {
            marks,
            scroll,
            ..Scene::default()
        },
        Dev::new(scale),
        Base::Nothing,
    );
    pixels
}

/// One repaint of `panel` into `pixels` at scale 1 as `scene` shows it.
fn paint_scene(
    pixels: &mut [u8],
    glyphs: &mut scootui::text::Text,
    panel: &Panel,
    scene: &Scene<'_>,
) {
    thread_local! {
        static KEPT: (crate::config::Config, Look, Moon) = (
            crate::config::Config::default(),
            Look::default(),
            Moon::at(crate::center::layout::MOON_PX),
        );
    }
    let mut canvas = Canvas::new(pixels, panel.width, panel.height).unwrap();
    KEPT.with(|(config, look, moon)| {
        paint(
            &mut canvas,
            glyphs,
            panel,
            config,
            look,
            None,
            moon,
            scene,
            Dev::UNIT,
            Base::Nothing,
        );
    });
}

/// The sample with its first Signal entry gone, and the motion from the
/// full sample to it half-way through (the ghost mid-flight, the rows
/// under it still closing the gap).
fn mid_dismissal() -> (
    Panel,
    crate::center::motion::Motion,
    std::time::Instant,
    scootui::motion::Timing,
) {
    use crate::center::layout::RowKey;
    let full = sample();
    let mut old = panel(&full, 0);
    let mut fewer = full.clone();
    let _ = fewer.remove(5);
    let new = panel(&fewer, 0);
    let timing = scootui::motion::Timing::new(scootui::motion::Curve::EaseOut, 240, 0.0);
    let start = std::time::Instant::now();
    let mut motion = crate::center::motion::Motion::default();
    motion.retarget(&mut old, &new, &timing, start, |key| {
        key == RowKey::Entry(5)
    });
    (
        new,
        motion,
        start + std::time::Duration::from_millis(120),
        timing,
    )
}

#[test]
fn a_repaint_allocates_nothing() {
    let (panel, motion, mid, timing) = mid_dismissal();
    let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
    let mut glyphs = text();
    let glows: Vec<Glow> = panel
        .rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Group(group) => Some(Glow {
                color: group.accent.fill,
                bits: crate::view::render::tile_glow(group.accent.fill, false, 12, Dev::UNIT),
            }),
            _ => None,
        })
        .collect();
    // Every group draws an icon, so the repaint that blits them (the fade
    // included) is the one counted.
    let tiles = icon_tiles(&panel, [200, 40, 40]);
    let focus = Target::Entry(4);
    let hover = Target::Dismiss(3);
    let scene = Scene {
        marks: Marks {
            focus: Some(&focus),
            hover: Some(&hover),
        },
        scroll: 0,
        moving: Some(Moving {
            motion: &motion,
            timing,
            exit: timing,
            now: mid,
            side: 1.0,
        }),
        glows: &glows,
        tiles: &tiles,
    };
    // The first paint warms the glyph cache (and the kept config, look and
    // moon).
    paint_scene(&mut pixels, &mut glyphs, &panel, &scene);
    let (_, allocs) =
        scootbg_mem::count_allocations(|| paint_scene(&mut pixels, &mut glyphs, &panel, &scene));
    assert_eq!(allocs, 0, "a repaint allocates");
}

/// The pointer on an entry's text shows where a click goes and the row's
/// dismiss button; on the dismiss button, that button lights and the meta
/// line says the time again.
#[test]
fn hover_shows_go_and_the_dismiss_button() {
    let panel = panel(&sample(), 0);
    let row = &panel.rows[1];
    let RowKind::Entry(entry) = &row.kind else {
        panic!()
    };
    let key = entry.key;
    let mut glyphs = text();
    let frame = |hover: Option<&Target>, glyphs: &mut scootui::text::Text| {
        let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
        paint_scene(
            &mut pixels,
            glyphs,
            &panel,
            &Scene {
                marks: Marks { focus: None, hover },
                ..Scene::default()
            },
        );
        pixels
    };
    let rest = frame(None, &mut glyphs);
    let go = frame(Some(&Target::Entry(key)), &mut glyphs);
    let dismiss = frame(Some(&Target::Dismiss(key)), &mut glyphs);
    let stride = panel.width as usize * 4;
    let region = |pixels: &[u8], rect: Rect| -> Vec<u8> {
        let y0 = (rect.y + panel.body.y) as usize;
        (y0..y0 + rect.height as usize)
            .flat_map(|y| {
                pixels[y * stride + rect.x as usize * 4
                    ..y * stride + (rect.x + rect.width) as usize * 4]
                    .to_vec()
            })
            .collect()
    };
    let d = entry.dismiss;
    assert_ne!(
        region(&rest, d),
        region(&go, d),
        "the dismiss button shows under the pointer"
    );
    assert_ne!(
        region(&go, d),
        region(&dismiss, d),
        "and lights when it is the target"
    );
    // The meta line: the time at rest and on the dismiss button, "Go to"
    // on the row.
    let meta = Rect {
        x: entry.time.x as u32,
        y: (entry.time.baseline as u32).saturating_sub(10),
        width: 120,
        height: 12,
    };
    let strip = |pixels: &[u8]| region(pixels, meta);
    assert_ne!(strip(&rest), strip(&go), "go says so");
    // Under the dismiss button the row is filled as under any hover, but
    // the meta line reads the time, not "Go to".
    let ink_columns = |pixels: &[u8]| {
        let s = strip(pixels);
        let w = meta.width as usize;
        (0..w)
            .filter(|x| {
                (0..meta.height as usize).any(|y| {
                    let at = (y * w + x) * 4;
                    s[at] > 140
                })
            })
            .count()
    };
    assert!(
        ink_columns(&go) > ink_columns(&dismiss),
        "\"Go to foot →\" is longer than \"now\""
    );
}

/// A block is drawn: the panel's fill lifted inside it, untouched in the
/// gap between two blocks.
#[test]
fn blocks_lift_the_fill_and_the_gap_stays_the_panel() {
    let panel = panel(&sample(), 0);
    let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
    paint_scene(&mut pixels, &mut text(), &panel, &Scene::default());
    let blocks: Vec<Rect> = panel
        .rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Group(group) => Some(group.block),
            _ => None,
        })
        .collect();
    let stride = panel.width as usize * 4;
    // A point on the block's right, past any wash and text; and the same
    // column in the gap under it.
    let x = (blocks[0].x + blocks[0].width - 4) as usize;
    let inside = (blocks[0].y + blocks[0].height - 3 + panel.body.y) as usize;
    let gap =
        (blocks[0].y + blocks[0].height + crate::center::layout::GAP / 2 + panel.body.y) as usize;
    let px = |y: usize| &pixels[y * stride + x * 4..y * stride + x * 4 + 4];
    assert_ne!(px(inside), px(gap), "the block reads apart from the panel");
}

/// A leaving row slides toward the near edge as it fades: mid-flight its
/// ink sits right of where it was on a right-hand panel, left on a
/// left-hand one, and it is gone once the exit lands.
#[test]
fn a_leaving_row_slides_toward_the_near_edge() {
    let (panel, motion, mid, timing) = mid_dismissal();
    let ghost = &motion.ghosts()[0];
    let (dx, alpha) = crate::center::motion::Motion::ghost_pose(ghost, &timing, mid, 1.0);
    assert!(dx > 0 && alpha < 255 && alpha > 0, "{dx} {alpha}");
    let (left, _) = crate::center::motion::Motion::ghost_pose(ghost, &timing, mid, -1.0);
    assert_eq!(left, -dx);
    let (_, gone) = crate::center::motion::Motion::ghost_pose(
        ghost,
        &timing,
        mid + std::time::Duration::from_millis(500),
        1.0,
    );
    assert_eq!(gone, 0);
    let mut glyphs = text();
    let frame = |side: f32, glyphs: &mut scootui::text::Text| {
        let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
        paint_scene(
            &mut pixels,
            glyphs,
            &panel,
            &Scene {
                moving: Some(Moving {
                    motion: &motion,
                    timing,
                    exit: timing,
                    now: mid,
                    side,
                }),
                ..Scene::default()
            },
        );
        pixels
    };
    let right = frame(1.0, &mut glyphs);
    let left = frame(-1.0, &mut glyphs);
    assert_ne!(right, left, "the side decides the way out");
}

/// A fill cut by the window's top keeps a straight edge there (no corner
/// rounded at the cut) and its own rounded corners below.
#[test]
fn a_fill_cut_by_the_window_keeps_a_straight_edge() {
    let (w, h) = (40u32, 20u32);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    // A 30 tall shape starting 10 rows above the window, radius 8.
    let dev = Dev::UNIT.scrolled(-10, 0);
    let rect = Rect {
        x: 5,
        y: 0,
        width: 30,
        height: 30,
    };
    super::fill_clipped(
        &mut canvas,
        dev,
        rect,
        8,
        scootui::color::Color {
            r: 255,
            g: 255,
            b: 255,
        },
        255,
        h,
        Span { x: 0, width: w },
    );
    let alpha = |x: u32, y: u32| pixels[((y * w + x) * 4 + 3) as usize];
    assert_eq!(alpha(5, 0), 255, "the cut row is straight to the corner");
    assert_eq!(alpha(34, 0), 255);
    assert!(alpha(5, 19) < 128, "the bottom corner is rounded");
    assert_eq!(alpha(20, 19), 255);
    assert_eq!(alpha(4, 5), 0, "nothing past the shape");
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

/// A leaving row is cut at the panel's ring: however far it has slid,
/// nothing lands right of the ring's inner edge.
#[test]
fn a_leaving_row_stops_at_the_ring() {
    let (panel, motion, mid, timing) = mid_dismissal();
    // Far into the exit: the row has slid nearly all the way.
    let late = mid + std::time::Duration::from_millis(100);
    let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
    let mut glyphs = text();
    let with =
        |pixels: &mut Vec<u8>, glyphs: &mut scootui::text::Text, moving: Option<Moving<'_>>| {
            pixels.fill(0);
            paint_scene(
                pixels,
                glyphs,
                &panel,
                &Scene {
                    moving,
                    ..Scene::default()
                },
            );
        };
    with(&mut pixels, &mut glyphs, None);
    let still = pixels.clone();
    with(
        &mut pixels,
        &mut glyphs,
        Some(Moving {
            motion: &motion,
            timing,
            exit: timing,
            now: late,
            side: 1.0,
        }),
    );
    let stride = panel.width as usize * 4;
    let ring_end = (panel.frame.x + panel.frame.width - 1) as usize;
    for y in panel.body.y as usize..(panel.body.y + panel.body.height) as usize {
        let row = y * stride;
        assert_eq!(
            pixels[row + ring_end * 4..row + stride],
            still[row + ring_end * 4..row + stride],
            "row {y}: nothing past the ring"
        );
    }
}

/// On an opaque panel a block stores its color row by row instead of
/// blending the foreground over the panel: the same pixels, within the
/// one level the two roundings can differ by.
#[test]
fn an_opaque_block_stores_what_the_blend_would_make() {
    let panel = panel(&sample(), 0);
    let config = crate::config::Config::default();
    let moon = Moon::at(crate::center::layout::MOON_PX);
    let frame = |opacity: f32| {
        let look = Look {
            opacity,
            ..Look::default()
        };
        let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, panel.width, panel.height).unwrap();
        paint(
            &mut canvas,
            &mut text(),
            &panel,
            &config,
            &look,
            None,
            &moon,
            &Scene::default(),
            Dev::UNIT,
            Base::Nothing,
        );
        pixels
    };
    // 0.9999 fills the panel at 255 as 1.0 does, but takes the blend.
    let (stored, blended) = (frame(1.0), frame(0.9999));
    let worst = stored
        .iter()
        .zip(&blended)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(worst <= 1, "{worst}");
    assert_ne!(frame(1.0), frame(0.5), "a translucent panel differs");
}

#[test]
fn an_opaque_blocks_rows_are_the_fill_then_the_wash_byte_for_byte() {
    // Row copies must change nothing: every scale, radius, gradient and
    // scroll, blocks cut by the window's top and bottom included.
    let (w, h) = (900u32, 700u32);
    let chrome: Vec<u8> = (0..w * h * 4).map(|i| (i * 31 % 253) as u8).collect();
    let dark = (
        Color {
            r: 70,
            g: 66,
            b: 80,
        },
        Color {
            r: 30,
            g: 28,
            b: 36,
        },
    );
    let flat = (
        Color {
            r: 240,
            g: 236,
            b: 228,
        },
        Color {
            r: 240,
            g: 236,
            b: 228,
        },
    );
    let wash = Color {
        r: 220,
        g: 90,
        b: 40,
    };
    let clip = Span { x: 0, width: w };
    for scale in [Scale::Integer(1), Scale::Integer(2), Scale::Fractional(150)] {
        for radius in [0u32, 3, 14] {
            for (top, bottom) in [dark, flat] {
                for (dy, rows_from) in [(0i64, 0i64), (-37, -20), (180, 5), (-400, 3)] {
                    for block in [
                        Rect {
                            x: 13,
                            y: 20,
                            width: 374,
                            height: 230,
                        },
                        Rect {
                            x: 13,
                            y: 0,
                            width: 374,
                            height: 9,
                        },
                        Rect {
                            x: 13,
                            y: 290,
                            width: 374,
                            height: 300,
                        },
                    ] {
                        let dev = Dev::new(scale).scrolled(dy, 0);
                        let shade = Shade::Rows {
                            top,
                            bottom,
                            first: rows_from,
                            rows: 650,
                            ink: Color {
                                r: 255,
                                g: 255,
                                b: 255,
                            },
                            alpha: 14,
                        };
                        let washed = whole(dev, block, h)
                            .and_then(|rect| cut(rect, clip))
                            .map(|rect| (wash, rect));
                        let mut want = chrome.clone();
                        {
                            let mut canvas = Canvas::new(&mut want, w, h).unwrap();
                            fill_shaded(&mut canvas, dev, block, radius, (shade, 14), h, clip);
                            if let Some((color, rect)) = washed {
                                canvas.fill_rounded_hfade(
                                    region(rect),
                                    radius,
                                    color,
                                    scootui::surface::WASH_ALPHA,
                                    scootui::surface::wash_reach(rect.width),
                                );
                            }
                        }
                        let mut got = chrome.clone();
                        {
                            let mut canvas = Canvas::new(&mut got, w, h).unwrap();
                            block_rows(&mut canvas, dev, block, (radius, 14, clip), shade, washed);
                        }
                        assert!(
                            got == want,
                            "{scale:?} radius {radius} dy {dy} {block:?}: rows differ"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_repaint_over_the_kept_blocks_is_the_full_paint() {
    // The center's hover repaint (the chrome and the blocks at rest kept,
    // the rows painted over them) must be exactly the full paint, on an
    // opaque panel and a translucent one, scrolled or not.
    let config = crate::config::Config::default();
    let panel = panel(&sample(), 260);
    assert!(panel.max_scroll() > 0, "the sample scrolls at this height");
    let focus = panel
        .rows
        .get(2)
        .and_then(|row| row.targets.first())
        .map(|(target, _)| target.clone());
    let marks = Marks {
        focus: focus.as_ref(),
        hover: Some(&Target::Dnd),
    };
    let translucent = Look {
        opacity: 0.82,
        ..Look::default()
    };
    for look in [Look::default(), translucent] {
        for scale in [Scale::Integer(1), Scale::Integer(2), Scale::Fractional(150)] {
            let dev = Dev::new(scale);
            let (w, h) = scale
                .buffer(scootui::output::Size {
                    width: panel.width,
                    height: panel.height,
                })
                .unwrap();
            let moon = Moon::at(dev.len(crate::center::layout::MOON_PX));
            for scroll in [0, 17, panel.max_scroll()] {
                let scene = Scene {
                    marks,
                    scroll,
                    ..Scene::default()
                };
                let mut full = vec![0u8; (w * h * 4) as usize];
                let mut canvas = Canvas::new(&mut full, w, h).unwrap();
                paint(
                    &mut canvas,
                    &mut text(),
                    &panel,
                    &config,
                    &look,
                    None,
                    &moon,
                    &scene,
                    dev,
                    Base::Nothing,
                );
                let mut kept = vec![0u8; full.len()];
                let mut canvas = Canvas::new(&mut kept, w, h).unwrap();
                paint_chrome(
                    &mut canvas,
                    &panel,
                    &config,
                    &look,
                    None,
                    dev,
                    &mut crate::view::under::Flat::default().under(),
                );
                // The marks are not the layer's: built without them.
                let bare = Scene {
                    scroll,
                    ..Scene::default()
                };
                paint_blocks(&mut canvas, &panel, &config, &look, &bare, dev);
                let mut over = kept.clone();
                let mut canvas = Canvas::new(&mut over, w, h).unwrap();
                paint(
                    &mut canvas,
                    &mut text(),
                    &panel,
                    &config,
                    &look,
                    None,
                    &moon,
                    &scene,
                    dev,
                    Base::Blocks,
                );
                assert!(
                    over == full,
                    "opacity {} {scale:?} scroll {scroll}: the kept repaint differs",
                    look.opacity
                );
            }
        }
    }
}

/// The header's "Notifications" is bold, as the layout measures it to
/// place "N new": `title.weight` and `title.spacing` are the summary's, so
/// neither moves a header pixel.
#[test]
fn the_title_weight_and_spacing_leave_the_header_alone() {
    let panel = panel(&sample(), 0);
    let header = |look: &Look| {
        let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, panel.width, panel.height).unwrap();
        paint(
            &mut canvas,
            &mut text(),
            &panel,
            &crate::config::Config::default(),
            look,
            None,
            &Moon::at(crate::center::layout::MOON_PX),
            &Scene::default(),
            Dev::UNIT,
            Base::Nothing,
        );
        // Every row above the body: the title row and the status line.
        pixels.truncate((panel.body.y * panel.width * 4) as usize);
        pixels
    };
    let plain = header(&Look::default());
    for (weight, spacing) in [(600, 8), (900, 0), (400, 0), (100, -2)] {
        let look = Look {
            title_weight: weight,
            title_spacing: spacing,
            ..Look::default()
        };
        assert!(
            header(&look) == plain,
            "title.weight {weight}, title.spacing {spacing} changed the header"
        );
    }
}

/// A block's solid fill: the rows the painter copies and the rows it paints
/// for the corners are the same pixels the row-by-row fill and wash make.
#[test]
fn a_solid_blocks_rows_are_the_row_by_row_fill_and_wash() {
    let (w, h) = (60u32, 40u32);
    let base: Vec<u8> = (0..w * h * 4).map(|i| (i * 13 % 251) as u8).collect();
    let block = Rect {
        x: 5,
        y: 4,
        width: 50,
        height: 30,
    };
    let (radius, block_alpha) = (8u32, 40u8);
    let clip = Span { x: 0, width: w };
    let ink = Color {
        r: 200,
        g: 210,
        b: 220,
    };
    let shade = Shade::Rows {
        top: Color {
            r: 30,
            g: 40,
            b: 50,
        },
        bottom: Color {
            r: 30,
            g: 40,
            b: 50,
        },
        first: 0,
        rows: h,
        ink,
        alpha: block_alpha,
    };
    let wash = (Color { r: 255, g: 0, b: 0 }, block);
    let mut fast = base.clone();
    {
        let mut canvas = Canvas::new(&mut fast, w, h).unwrap();
        block_rows(
            &mut canvas,
            Dev::UNIT,
            block,
            (radius, block_alpha, clip),
            shade,
            Some(wash),
        );
    }
    let mut reference = base.clone();
    {
        let mut canvas = Canvas::new(&mut reference, w, h).unwrap();
        for y in block.y..block.y + block.height {
            fill_shaded_rows(
                &mut canvas,
                Dev::UNIT,
                block,
                radius,
                (shade, block_alpha),
                (h, clip),
                i64::from(y)..i64::from(y) + 1,
            );
            canvas.fill_rounded_hfade_rows(
                region(block),
                radius,
                wash.0,
                scootui::surface::WASH_ALPHA,
                scootui::surface::wash_reach(block.width),
                y..y + 1,
            );
        }
    }
    assert!(fast == reference, "the copied rows differ from the fill's");
}

/// A look's `[state]` reaches the center the way the notifier page says:
/// the frame's hairline, the Clear all button and the switch use the
/// step's *tint* over the surface, while an entry row under the pointer
/// fills with the step's *alpha over the foreground* (not its role color).
/// A hover role of blue against a white foreground tells the two apart.
#[test]
fn a_state_ladder_tints_the_centers_chrome_but_only_alpha_fills_its_rows() {
    let (look, notes) = crate::look::parse(
        "[colors]\nforeground = \"#ffffff\"\ndim = \"#808080\"\nsurface = \"#101010\"\n\
         background = \"#000000\"\naccent = \"#0000ff\"\n\
         hairline = \"#ff0000ff\"\nstate-hover = \"#0000ff4d\"\n\
         state-selected = \"#0000ff80\"\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    let ladder = look.ladder();
    let history = sample();
    let panel = panel_with_look(&history, &look, Dnd::On);
    let hole = Marks::default();

    // The frame is the hairline tint, opaque over the surface.
    let chrome = paint_with_look(&panel, &look, hole);
    assert_near(
        pixel(
            &chrome,
            panel.width,
            panel.frame.x + panel.frame.width / 2,
            panel.frame.y,
        ),
        look.over_surface(ladder.hairline),
    );

    // Clear all lights with the hover tint over the surface, not its alpha.
    let (clear, _) = panel.header.clear.as_ref().expect("a Clear all button");
    let lit = paint_with_look(
        &panel,
        &look,
        Marks {
            focus: None,
            hover: Some(&Target::ClearAll),
        },
    );
    assert_near(
        pixel(&lit, panel.width, clear.x + 4, clear.y + clear.height / 2),
        look.over_surface(ladder.hover),
    );

    // An entry row under the pointer: foreground at the hover alpha, away
    // from the text column, and emphatically not the hover role color.
    let (row, key) = panel
        .rows
        .iter()
        .find_map(|row| match &row.kind {
            RowKind::Entry(entry) => Some((row, entry.key)),
            _ => None,
        })
        .expect("an entry row");
    let hovering = paint_with_look(
        &panel,
        &look,
        Marks {
            focus: None,
            hover: Some(&Target::Entry(key)),
        },
    );
    let (x, y) = (
        row.rect.x + 4,
        panel.body.y + row.rect.y + row.rect.height / 2,
    );
    let base = pixel(&chrome, panel.width, x, y);
    let got = pixel(&hovering, panel.width, x, y);
    assert_near(got, base.mix(look.theme.foreground, ladder.hover.alpha));
    let role = base.mix(ladder.hover.color, ladder.hover.alpha);
    assert!(
        !near(got, role),
        "the row took the hover role color: {got:?} vs {role:?}"
    );

    // The switch's off track is the selected tint over the surface.
    let off = panel_with_look(&history, &look, Dnd::Off);
    let off_px = paint_with_look(&off, &look, hole);
    let switch = off.header.switch;
    assert_near(
        pixel(
            &off_px,
            off.width,
            switch.x + switch.width - 4,
            switch.y + switch.height / 2,
        ),
        look.over_surface(ladder.selected),
    );
}

fn panel_with_look(history: &crate::model::history::History, look: &Look, dnd: Dnd) -> Panel {
    let groups = group(history);
    let input = Input {
        groups: &groups,
        collapsed: &[],
        fresh: &[],
        dnd: Status {
            dnd,
            source: Source::Default,
            until: None,
        },
        schedule: None,
        width: 400,
        border: 1,
        radius: 12,
        max_height: 0,
        min_height: 0,
        pad: Pad::ZERO,
        now_ms: 2_000,
        time_style: crate::config::TimeStyle::Relative,
    };
    layout(&input, &text(), look, &Wall::utc())
}

fn paint_with_look(panel: &Panel, look: &Look, marks: Marks<'_>) -> Vec<u8> {
    let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
    let mut glyphs = text();
    let mut canvas = Canvas::new(&mut pixels, panel.width, panel.height).unwrap();
    let moon = Moon::at(crate::center::layout::MOON_PX);
    paint(
        &mut canvas,
        &mut glyphs,
        panel,
        &crate::config::Config::default(),
        look,
        None,
        &moon,
        &Scene {
            marks,
            ..Scene::default()
        },
        Dev::UNIT,
        Base::Nothing,
    );
    pixels
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> Color {
    let at = (y as usize * width as usize + x as usize) * 4;
    Color {
        r: pixels[at + 2],
        g: pixels[at + 1],
        b: pixels[at],
    }
}

fn near(got: Color, want: Color) -> bool {
    let close = |a: u8, b: u8| a.abs_diff(b) <= 1;
    close(got.r, want.r) && close(got.g, want.g) && close(got.b, want.b)
}

fn assert_near(got: Color, want: Color) {
    assert!(near(got, want), "{got:?} is not {want:?}");
}

/// A solid-color icon (`rgb`) for every group of `panel`.
fn icon_tiles(panel: &Panel, [r, g, b]: [u8; 3]) -> Vec<Tile> {
    panel
        .rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Group(group) => Some(Tile {
                app: group.app.clone(),
                bits: Some(IconBits {
                    side: 72,
                    pixels: [b, g, r, 255].repeat(72 * 72),
                }),
                asked: None,
            }),
            _ => None,
        })
        .collect()
}

/// The panel's BGRA pixel at the middle of `app`'s tile.
fn tile_middle(panel: &Panel, pixels: &[u8], app: &str) -> [u8; 4] {
    let group = panel
        .rows
        .iter()
        .find_map(|row| match &row.kind {
            RowKind::Group(group) if group.app == app => Some(group),
            _ => None,
        })
        .expect("the group");
    let x = (group.tile.x + group.tile.width / 2) as usize;
    let y = (group.tile.y + panel.body.y + group.tile.height / 2) as usize;
    let at = (y * panel.width as usize + x) * 4;
    pixels[at..at + 4].try_into().unwrap()
}

/// A group with an icon draws it where its letter was; one without keeps
/// the letter tile on its accent.
#[test]
fn a_tile_with_an_icon_draws_it_in_place_of_the_letter() {
    let panel = panel(&sample(), 0);
    let mut tiles = icon_tiles(&panel, [255, 0, 0]);
    tiles.retain(|tile| tile.app != "foot");
    let mut pixels = vec![0u8; (panel.width * panel.height * 4) as usize];
    paint_scene(
        &mut pixels,
        &mut text(),
        &panel,
        &Scene {
            tiles: &tiles,
            ..Scene::default()
        },
    );
    assert_eq!(
        tile_middle(&panel, &pixels, "Signal"),
        [0, 0, 255, 255],
        "the icon's red, whole"
    );
    // No plate under it: the icon's corner pixel (transparent here would
    // show the halo, never the accent fill).
    let mut bare = vec![0u8; pixels.len()];
    paint_scene(&mut bare, &mut text(), &panel, &Scene::default());
    assert_ne!(
        tile_middle(&panel, &bare, "Signal"),
        [0, 0, 255, 255],
        "the letter tile is the accent, not red"
    );
    // The group without a tile is painted as it was.
    let foot = |pixels: &[u8]| tile_middle(&panel, pixels, "foot");
    assert_eq!(foot(&pixels), foot(&bare), "a miss is the letter tile");
}

/// A pixel of an icon on a fading row is as faded as the row.
#[test]
fn a_faded_icon_is_as_faded_as_its_row() {
    let bits = IconBits {
        side: 8,
        pixels: [0, 0, 255, 255].repeat(64),
    };
    let draw = |alpha: u8| {
        let mut pixels = vec![0u8; 8 * 8 * 4];
        let mut canvas = Canvas::new(&mut pixels, 8, 8).unwrap();
        crate::view::render::blit(
            &mut canvas,
            &bits,
            (0, 0, 8),
            alpha,
            Span { x: 0, width: 8 },
        );
        pixels[(4 * 8 + 4) * 4..][..4].to_vec()
    };
    assert_eq!(draw(255), [0, 0, 255, 255]);
    assert_eq!(draw(128), [0, 0, 128, 128]);
    assert_eq!(draw(0), [0, 0, 0, 0]);
}
