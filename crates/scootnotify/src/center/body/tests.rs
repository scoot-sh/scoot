//! The body layer: a frame spliced from it is the full paint, byte for
//! byte, at every scroll (its band moving with it), on an opaque panel
//! and a translucent one, with the tiles' halos; it is refused where it
//! would not be exact; its band always holds the body it is asked for.

use scootui::density::Scale;
use scootui::paint::{Canvas, Pad};

use super::*;
use crate::center::groups::group;
use crate::center::layout::{Input, Panel, layout};
use crate::center::nav::Target;
use crate::center::render::{Base, Glow, Marks, Moon, Scene, paint, paint_body_band, paint_chrome};
use crate::center::test_support::{entry, history, sample, text};
use crate::look::{FillStyle, Look};
use crate::model::dnd::{Dnd, Source, Status};
use crate::view::clock::Wall;
use crate::view::dev::Dev;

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

/// A longer history than [`sample`]: more than three bodies of content at
/// a short panel, so the band has to move.
fn long() -> crate::model::history::History {
    history(
        (0..24)
            .map(|i| {
                entry(
                    ["foot", "Calendar", "Signal", "Mail"][i % 4],
                    &format!("entry {i}"),
                    false,
                    &[],
                    i % 3 == 0,
                )
            })
            .collect(),
    )
}

fn chrome_of(panel: &Panel, look: &Look, dev: Dev, (w, h): (u32, u32)) -> Vec<u8> {
    let mut chrome = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut chrome, w, h).unwrap();
    paint_chrome(
        &mut canvas,
        panel,
        &crate::config::Config::default(),
        look,
        None,
        dev,
        &mut crate::view::under::Flat::default().under(),
    );
    chrome
}

#[test]
fn a_frame_from_the_layer_is_the_full_paint_at_every_scroll() {
    let config = crate::config::Config::default();
    let translucent = Look {
        opacity: 0.82,
        ..Look::default()
    };
    for (history, max_height) in [(sample(), 260), (long(), 300)] {
        let panel = panel(&history, max_height);
        assert!(panel.max_scroll() > 0, "it scrolls");
        let focus = panel
            .rows
            .get(2)
            .and_then(|row| row.targets.first())
            .map(|(target, _)| target.clone());
        let marks = Marks {
            focus: focus.as_ref(),
            hover: Some(&Target::Dnd),
        };
        for look in [Look::default(), translucent.clone()] {
            assert!(flat(&look));
            for scale in [Scale::Integer(1), Scale::Integer(2), Scale::Fractional(240)] {
                let dev = Dev::new(scale);
                let dims = scale
                    .buffer(scootui::output::Size {
                        width: panel.width,
                        height: panel.height,
                    })
                    .unwrap();
                let moon = Moon::at(dev.len(crate::center::layout::MOON_PX));
                let light =
                    look.surface.luminance() >= crate::view::layout::EDGE_LIGHT_MAX_LUMINANCE;
                let glows: Vec<Glow> = panel
                    .rows
                    .iter()
                    .filter_map(|row| match &row.kind {
                        crate::center::layout::RowKind::Group(group) => Some(Glow {
                            color: group.accent.fill,
                            bits: crate::view::render::tile_glow(
                                group.accent.fill,
                                light,
                                panel.radius,
                                dev,
                            ),
                        }),
                        _ => None,
                    })
                    .collect();
                let chrome = chrome_of(&panel, &look, dev, dims);
                let mut body = Body::<u8>::default();
                let mut bands = std::collections::BTreeSet::new();
                let max = panel.max_scroll();
                let scrolls = (0..=max).step_by(11).chain([1, max.saturating_sub(1), max]);
                for scroll in scrolls {
                    let scene = Scene {
                        marks,
                        scroll,
                        glows: &glows,
                        ..Scene::default()
                    };
                    let mut full = vec![0u8; chrome.len()];
                    let mut canvas = Canvas::new(&mut full, dims.0, dims.1).unwrap();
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
                    let ready = body.prepare(
                        0,
                        &chrome,
                        dims,
                        scale,
                        &panel,
                        flat(&look),
                        scroll,
                        |canvas, band| {
                            paint_body_band(canvas, &panel, &config, &look, dev, band);
                        },
                    );
                    assert!(ready, "{scale:?} scroll {scroll}: the layer is ready");
                    bands.insert(body.band);
                    let mut over = vec![0u8; chrome.len()];
                    assert!(body.splice(
                        scroll,
                        &chrome,
                        &mut over,
                        &crate::center::render::cut_rows(&panel, scroll, dev),
                    ));
                    let mut canvas = Canvas::new(&mut over, dims.0, dims.1).unwrap();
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
                        Base::Body,
                    );
                    assert!(
                        over == full,
                        "opacity {} {scale:?} scroll {scroll}: the spliced frame differs",
                        look.opacity
                    );
                }
                let g = body.geometry.unwrap();
                if g.content_h > g.band_h {
                    assert!(bands.len() > 1, "{scale:?}: the band moved with the scroll");
                }
            }
        }
    }
}

#[test]
fn the_layer_is_refused_where_it_would_not_be_exact() {
    let panel = panel(&sample(), 260);
    let gradient = Look {
        fill: FillStyle::Gradient,
        ..Look::default()
    };
    assert!(!flat(&gradient), "an opaque gradient's rows differ");
    let dims = |scale: Scale| {
        scale
            .buffer(scootui::output::Size {
                width: panel.width,
                height: panel.height,
            })
            .unwrap()
    };
    let look = Look::default();
    for (scale, ok) in [
        (Scale::Integer(1), true),
        (Scale::Integer(3), true),
        (Scale::Fractional(120), true),
        (Scale::Fractional(150), false),
        (Scale::Fractional(180), false),
    ] {
        let chrome = chrome_of(&panel, &look, Dev::new(scale), dims(scale));
        assert_eq!(
            geometry(&chrome, dims(scale), scale, &panel, true).is_some(),
            ok,
            "{scale:?}"
        );
        assert!(geometry(&chrome, dims(scale), scale, &panel, false).is_none());
    }
    // A chrome that differs from row to row under the blocks' columns (a
    // gradient, translucent so `flat` alone would let it through).
    let scale = Scale::Integer(1);
    let translucent_gradient = Look {
        fill: FillStyle::Gradient,
        opacity: 0.9,
        ..Look::default()
    };
    let chrome = chrome_of(&panel, &translucent_gradient, Dev::UNIT, dims(scale));
    assert!(geometry(&chrome, dims(scale), scale, &panel, true).is_none());
    let chrome = chrome_of(&panel, &look, Dev::UNIT, dims(scale));
    assert!(geometry(&chrome[4..], dims(scale), scale, &panel, true).is_none());
    let empty = self::panel(&history(Vec::new()), 260);
    let chrome = chrome_of(&empty, &look, Dev::UNIT, dims(scale));
    let empty_dims = Scale::Integer(1)
        .buffer(scootui::output::Size {
            width: empty.width,
            height: empty.height,
        })
        .unwrap();
    let chrome = if chrome.len() == (empty_dims.0 * empty_dims.1 * 4) as usize {
        chrome
    } else {
        chrome_of(&empty, &look, Dev::UNIT, empty_dims)
    };
    assert!(geometry(&chrome, empty_dims, scale, &empty, true).is_none());
    let body = Body::<u8>::default();
    let mut to = vec![7u8; chrome.len()];
    assert!(!body.splice(0, &chrome, &mut to, &[None, None]));
    assert!(to.iter().all(|byte| *byte == 7));
}

#[test]
fn a_band_always_holds_the_body_it_is_painted_for() {
    for (body_h, content_h, band_h) in [
        (100, 100, 100),
        (100, 101, 101),
        (100, 1000, 300),
        (100, 1000, 100),
        (7, 50_000, 21),
        (1, u32::MAX / 2, 3),
    ] {
        let g = Geometry {
            k: 1,
            width: 1,
            top: 0,
            rows: body_h,
            x0: 0,
            x1: 1,
            body_h,
            content_h,
            band_h,
        };
        let last = content_h - body_h;
        let scrolls = (0..=last.min(2_000)).chain([last / 2, last.saturating_sub(1), last]);
        for scroll in scrolls {
            let band = band_for(&g, scroll);
            assert!(
                covers(&g, band, scroll),
                "{g:?} scroll {scroll} band {band}"
            );
            assert!(band + band_h <= content_h, "inside the content");
        }
        assert!(
            !covers(&g, band_for(&g, last), last + 1),
            "past the end is not held"
        );
    }
}

/// The layer says which scroll it already holds, so a frame can splice it
/// without painting the band again.
#[test]
fn the_layer_reports_the_scrolls_it_holds() {
    let panel = panel(&long(), 300);
    assert!(panel.max_scroll() > 0);
    let scale = Scale::Integer(1);
    let dims = scale
        .buffer(scootui::output::Size {
            width: panel.width,
            height: panel.height,
        })
        .unwrap();
    let look = Look::default();
    let chrome = chrome_of(&panel, &look, Dev::UNIT, dims);
    let mut body = Body::<u64>::default();
    assert!(!body.ready(1, 0), "nothing built yet");
    let ready = body.prepare(
        1,
        &chrome,
        dims,
        scale,
        &panel,
        flat(&look),
        0,
        |canvas, band| {
            paint_body_band(
                canvas,
                &panel,
                &crate::config::Config::default(),
                &look,
                Dev::UNIT,
                band,
            );
        },
    );
    assert!(ready);
    let band = body.band.unwrap();
    let g = body.geometry.unwrap();
    let held = (0..panel.max_scroll())
        .filter(|scroll| body.ready(1, *scroll))
        .collect::<Vec<_>>();
    assert!(!held.is_empty());
    assert_eq!(held.first(), Some(&band));
    assert_eq!(held.len() as u32, g.band_h - g.body_h + 1);
    assert!(!body.ready(2, 0), "another layout's key is not held");
    assert!(
        !body.ready(1, panel.max_scroll()),
        "past the last scroll the band holds"
    );
}
