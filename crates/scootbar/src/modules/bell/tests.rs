//! The bell: what an update sets (scootnotify's `count` and `dnd` keys,
//! and the text an older daemon sends), the badge, the crescent, its
//! default bindings, and a draw that allocates nothing.

use ab_glyph::{FontArc, FontVec};
use scootui::bar::Edge;
use serde_json::json;

use super::*;
use crate::density::Scale;
use crate::modules::harness::Harness;
use crate::modules::{Class, ClickCtx, CustomDraw, Input, Measure, OutputView};
use crate::paint::Canvas;
use crate::text::Text;
use crate::theme::Theme;

fn bell(edge: Edge) -> Harness {
    Harness::new(start(&Settings {
        edge,
        ..Settings::default()
    }))
}

fn text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(crate::testfont::build()).unwrap(),
    ))
}

fn state(harness: &Harness) -> serde_json::Value {
    harness.value_on(None).expect("the bell has a value")
}

#[test]
fn it_reads_scootnotifys_count_and_dnd() {
    let mut harness = bell(Edge::Top);
    assert_eq!(harness.source_count(), 0, "no fd of its own");
    assert_eq!(
        state(&harness),
        json!({"count": 0, "dnd": false, "critical": false})
    );
    let update = json!({"text": "3", "class": "urgent", "tooltip": "3 notifications", "count": 3, "dnd": false});
    assert_eq!(harness.set(&update), Ok(Update::Changed));
    assert_eq!(
        state(&harness),
        json!({"count": 3, "dnd": false, "critical": true})
    );
    let view = harness.view();
    assert_eq!(
        (view.text(), view.tooltip(), view.class()),
        (
            "",
            "3 unread notifications\nClick: open the notification center\nRight-click: turn do not disturb on",
            Class::Normal
        )
    );
    assert!(view.art().is_some(), "the bell is drawn, not typed");
    assert_eq!(harness.set(&update), Ok(Update::Unchanged));
    let held = json!({"text": "DND 2", "class": "muted", "count": 2, "dnd": true});
    assert_eq!(harness.set(&held), Ok(Update::Changed));
    assert_eq!(
        harness.view().class(),
        Class::Muted,
        "the crescent reads dim"
    );
}

#[test]
fn an_older_daemons_text_is_read_the_way_it_writes_it() {
    let mut harness = bell(Edge::Top);
    for (text, count, dnd) in [
        ("7", 7, false),
        ("DND 4", 4, true),
        ("DND", 0, true),
        ("", 0, false),
        ("nonsense", 0, false),
    ] {
        let _ = harness.set(&json!({"text": text})).unwrap();
        assert_eq!(state(&harness)["count"], count, "{text}");
        assert_eq!(state(&harness)["dnd"], dnd, "{text}");
    }
    let _ = harness.set(&json!(null)).unwrap();
    assert_eq!(state(&harness)["count"], 0, "null clears");
}

#[test]
fn a_refused_update_changes_nothing() {
    let mut harness = bell(Edge::Top);
    let _ = harness.set(&json!({"count": 2})).unwrap();
    assert!(harness.set(&json!({"class": "loud", "count": 9})).is_err());
    assert!(harness.set(&json!(42)).is_err());
    assert_eq!(state(&harness)["count"], 2);
}

#[test]
fn the_badge_writes_digits_and_caps_at_99() {
    let mut buf = [0u8; 4];
    assert_eq!(badge_text(0, &mut buf), "0");
    assert_eq!(badge_text(7, &mut buf), "7");
    assert_eq!(badge_text(42, &mut buf), "42");
    assert_eq!(badge_text(99, &mut buf), "99");
    assert_eq!(badge_text(100, &mut buf), "99+");
    assert_eq!(badge_text(u64::MAX, &mut buf), "99+");
}

#[test]
fn a_click_opens_the_center_from_this_bars_edge_and_a_right_click_flips_dnd() {
    let text = text();
    for (edge, word) in [(Edge::Top, "top"), (Edge::Bottom, "bottom")] {
        let harness = bell(edge);
        let view = harness.view();
        let ctx = |output| ClickCtx {
            output,
            x: 4,
            view: &view,
            text: &text,
            em: 16.0,
            padding: 8,
            span_width: 40,
            height: 30,
            scale: Scale::Integer(1),
            spot: None,
        };
        let named = ctx(OutputView { name: Some("DP-1") });
        let click = harness.input(&Input {
            trigger: Trigger::Click,
            at: &named,
        });
        assert_eq!(
            click,
            Some(Action::Exec(
                [
                    "scootnotify",
                    "msg",
                    "center",
                    "toggle",
                    "--edge",
                    word,
                    "--output",
                    "DP-1"
                ]
                .map(String::from)
                .to_vec()
            ))
        );
        // Where the bell was clicked goes along in the child's environment
        // (an older scootnotify ignores it there; it would refuse a flag),
        // so the panel opens under it on the bar's own word.
        let placed = ClickCtx {
            spot: Some(crate::modules::Spot {
                center: 1594,
                output_width: 1920,
            }),
            ..ctx(OutputView { name: Some("DP-1") })
        };
        let click = harness.input(&Input {
            trigger: Trigger::Click,
            at: &placed,
        });
        assert_eq!(
            click,
            Some(Action::ExecEnv {
                argv: [
                    "scootnotify",
                    "msg",
                    "center",
                    "toggle",
                    "--edge",
                    word,
                    "--output",
                    "DP-1"
                ]
                .map(String::from)
                .to_vec(),
                env: vec![("SCOOTNOTIFY_BELL", "1594,1920".to_owned())],
            })
        );
        let nameless = ctx(OutputView { name: None });
        let click = harness.input(&Input {
            trigger: Trigger::Click,
            at: &nameless,
        });
        assert!(matches!(click, Some(Action::Exec(argv)) if !argv.iter().any(|a| a == "--output")));
        let right = harness.input(&Input {
            trigger: Trigger::RightClick,
            at: &named,
        });
        assert_eq!(
            right,
            Some(Action::Exec(
                ["scootnotify", "msg", "dnd", "toggle"]
                    .map(String::from)
                    .to_vec()
            ))
        );
        assert_eq!(
            harness.input(&Input {
                trigger: Trigger::ScrollUp,
                at: &named
            }),
            None
        );
    }
}

#[test]
fn the_badge_takes_room_only_when_it_shows_and_draws_without_allocating() {
    let mut harness = bell(Edge::Top);
    let mut font = text();
    let em = 16.0;
    let measure = |harness: &Harness, font: &Text| {
        let view = harness.view();
        harness.span_extra(&Measure {
            output: OutputView { name: None },
            view: &view,
            text: font,
            em,
            scale: Scale::Integer(1),
            height: 30,
        })
    };
    assert_eq!(measure(&harness, &font), 0);
    let _ = harness.set(&json!({"count": 12})).unwrap();
    assert!(measure(&harness, &font) > 0);
    let view = harness.view();
    let theme = Theme::default();
    let mut pixels = vec![0u8; 30 * 200 * 4];
    let draw = |pixels: &mut [u8], font: &mut Text, hovered: bool| {
        let mut canvas = Canvas::new(pixels, 200, 30).unwrap();
        harness.custom_draw(&mut CustomDraw {
            output: OutputView { name: None },
            view: &view,
            canvas: &mut canvas,
            text: font,
            span: Span { x: 20, width: 60 },
            em,
            baseline: 22,
            padding: 8,
            hovered,
            scale: Scale::Integer(1),
            theme: &theme,
        })
    };
    assert!(draw(&mut pixels, &mut font, false), "the bell draws itself");
    assert!(pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0));
    let (_, allocs) = scootbg_mem::count_allocations(|| draw(&mut pixels, &mut font, true));
    assert_eq!(allocs, 0, "a repaint allocates");
}

/// The tooltip is the bell's own (the feed's is worded for the push
/// module's click), says the state, and names a click only while it is
/// the default.
#[test]
fn the_tooltip_says_what_the_clicks_do() {
    let mut out = String::new();
    let state = |count, dnd| State {
        count,
        dnd,
        critical: false,
    };
    let defaults = Settings::default();
    write_tooltip(&mut out, state(1, false), &defaults).unwrap();
    assert_eq!(
        out,
        "1 unread notification\nClick: open the notification center\nRight-click: turn do not disturb on"
    );
    out.clear();
    write_tooltip(&mut out, state(2, true), &defaults).unwrap();
    assert_eq!(
        out,
        "Do not disturb is on: 2 notifications held\nClick: open the notification center\nRight-click: turn do not disturb off"
    );
    out.clear();
    let bound = Settings {
        click_opens: false,
        right_click_dnd: false,
        ..Settings::default()
    };
    write_tooltip(&mut out, state(0, false), &bound).unwrap();
    assert_eq!(
        out, "No unread notifications",
        "a bound click is not described"
    );
    out.clear();
    write_tooltip(&mut out, state(0, true), &bound).unwrap();
    assert_eq!(out, "Do not disturb is on");
}

/// The badge's pixels for `harness` as it stands.
fn badge_pixels(harness: &Harness) -> Vec<u8> {
    let mut font = text();
    let view = harness.view();
    let theme = Theme::default();
    let mut pixels = vec![0u8; 30 * 200 * 4];
    let mut canvas = Canvas::new(&mut pixels, 200, 30).unwrap();
    harness.custom_draw(&mut CustomDraw {
        output: OutputView { name: None },
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span: Span { x: 20, width: 60 },
        em: 16.0,
        baseline: 22,
        padding: 8,
        hovered: false,
        scale: Scale::Integer(1),
        theme: &theme,
    });
    pixels
}

#[test]
fn an_arrival_flashes_the_badge_in_its_apps_color_then_settles() {
    let mut plain = bell(Edge::Top);
    let _ = plain.set(&json!({"count": 1})).unwrap();
    let settled = badge_pixels(&plain);

    let mut harness = bell(Edge::Top);
    let hue = scoot_look::app_color::app_hue("firefox");
    let _ = harness
        .set(&json!({"count": 1, "latest-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 1, "the flash timer is polled");
    let flashed = badge_pixels(&harness);
    assert_ne!(flashed, settled, "the badge takes the app's color");
    // The same app's color the launcher and the cards use.
    let theme = Theme::default();
    let fill = Palette::new(theme.background, theme.foreground)
        .of_hue(hue)
        .fill;
    assert_ne!(fill, theme.accent);

    assert_eq!(harness.deliver(0, PollFlags::IN), Update::Changed);
    assert_eq!(harness.source_count(), 0, "no fd once settled");
    assert_eq!(badge_pixels(&harness), settled, "back to the accent");
}

#[test]
fn only_a_rising_count_out_of_dnd_flashes() {
    let hue = 200;
    let mut harness = bell(Edge::Top);
    let _ = harness
        .set(&json!({"count": 2, "dnd": true, "latest-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 0, "do-not-disturb holds it quiet");
    let _ = harness
        .set(&json!({"count": 2, "latest-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 0, "a count that did not rise");
    let _ = harness
        .set(&json!({"count": 3, "latest-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 1);
    let _ = harness.set(&json!({"count": 0})).unwrap();
    assert_eq!(harness.source_count(), 0, "read to zero ends the flash");
    let _ = harness.set(&json!({"count": 1})).unwrap();
    assert_eq!(harness.source_count(), 0, "no hue, no flash");
}

#[test]
fn a_landed_card_flashes_the_badge_even_when_the_count_did_not_rise() {
    let hue = scoot_look::app_color::app_hue("firefox");
    let mut plain = bell(Edge::Top);
    let _ = plain.set(&json!({"count": 1})).unwrap();
    let settled = badge_pixels(&plain);

    let mut harness = bell(Edge::Top);
    let _ = harness.set(&json!({"count": 1})).unwrap();
    // The card lands: the count was already 1 (held across the flight), so
    // only `received` says the bell got it.
    let _ = harness
        .set(&json!({"count": 1, "received": 1, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 1, "the flash timer is polled");
    assert_ne!(badge_pixels(&harness), settled, "the app's color");
    assert_eq!(harness.deliver(0, PollFlags::IN), Update::Changed);
    assert_eq!(badge_pixels(&harness), settled, "back to the accent");
    // A retry of the same sequence does not flash again.
    let _ = harness
        .set(&json!({"count": 1, "received": 1, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 0, "the same receipt once");
    // The next landing does.
    let _ = harness
        .set(&json!({"count": 1, "received": 2, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 1);
}

#[test]
fn a_late_bars_first_update_seeds_the_receipt_without_flashing() {
    let hue = 200;
    let mut plain = bell(Edge::Top);
    let _ = plain.set(&json!({"count": 1})).unwrap();
    let settled = badge_pixels(&plain);
    let mut harness = bell(Edge::Top);
    // The bar started after the card landed: its first update already
    // carries the receipt, and a stale flash would be a lie.
    let _ = harness
        .set(&json!({"count": 1, "received": 7, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 0);
    assert_eq!(badge_pixels(&harness), settled);
    // A later receipt is new to it and flashes.
    let _ = harness
        .set(&json!({"count": 1, "received": 8, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 1);
}

#[test]
fn a_receipt_does_not_flash_under_dnd_or_at_zero() {
    let hue = 200;
    let mut harness = bell(Edge::Top);
    let _ = harness.set(&json!({"count": 1})).unwrap();
    let _ = harness
        .set(&json!({"count": 1, "dnd": true, "received": 1, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 0, "do-not-disturb holds it quiet");
    let _ = harness
        .set(&json!({"count": 0, "received": 2, "received-hue": hue}))
        .unwrap();
    assert_eq!(harness.source_count(), 0, "nothing counted, nothing lands");
    // The skipped sequences are not replayed when the count returns.
    let _ = harness.set(&json!({"count": 1})).unwrap();
    assert_eq!(harness.source_count(), 0);
}

/// A stale landing sequence cannot paint the next arrival: an update
/// without a receipt keeps the last one remembered, and an arrival outranks
/// a receipt that happens to still be named.
#[test]
fn a_new_arrival_outranks_a_landing_and_a_cleared_badge() {
    let foot = scoot_look::app_color::app_hue("foot");
    let firefox = scoot_look::app_color::app_hue("firefox");
    let mut foot_arrival = bell(Edge::Top);
    let _ = foot_arrival.set(&json!({"count": 1, "latest-hue": foot}));
    let foot_pixels = badge_pixels(&foot_arrival);
    let mut firefox_arrival = bell(Edge::Top);
    let _ = firefox_arrival.set(&json!({"count": 1, "latest-hue": firefox}));
    let firefox_pixels = badge_pixels(&firefox_arrival);
    assert_ne!(foot_pixels, firefox_pixels, "the two hues read apart");

    let mut harness = bell(Edge::Top);
    let _ = harness
        .set(&json!({"count": 1, "received": 1, "received-hue": foot}))
        .unwrap();
    // The center emptied the badge: the payload carries no receipt, and the
    // last sequence must stay remembered.
    let _ = harness.set(&json!({"count": 0})).unwrap();
    // The next arrival still names the old sequence; the arrival wins.
    let _ = harness
        .set(&json!({"count": 1, "received": 1, "received-hue": foot, "latest-hue": firefox}))
        .unwrap();
    assert_eq!(badge_pixels(&harness), firefox_pixels);
    assert_ne!(badge_pixels(&harness), foot_pixels);
}

#[test]
fn a_receipt_names_both_its_sequence_and_hue() {
    let receipt = |value: serde_json::Value| read_receipt(&value);
    assert_eq!(
        receipt(json!({"received": 3, "received-hue": 200})),
        Some((3, 200))
    );
    assert_eq!(receipt(json!({"received": 3})), None, "no hue, no flash");
    assert_eq!(receipt(json!({"received-hue": 3})), None, "no sequence");
    assert_eq!(
        receipt(json!({"received": 3, "received-hue": 560})),
        Some((3, 200)),
        "a hue past the wheel wraps, as latest-hue does"
    );
    assert_eq!(
        receipt(json!({"received": -1, "received-hue": 20})),
        None,
        "a negative sequence is not one"
    );
}

/// The badge's cutout puts back what was under the module (a chip over a
/// translucent bar, here one premultiplied pixel), never an opaque ring
/// of the bar's background color; and it still draws allocation-free.
#[test]
fn the_badge_cutout_is_cut_in_what_lies_under_it() {
    let mut harness = bell(Edge::Top);
    let _ = harness.set(&json!({"count": 3})).unwrap();
    let mut font = text();
    let view = harness.view();
    let theme = Theme::default();
    // A chip's pixel over a bar at 0.86: premultiplied, not opaque.
    let ground = [40u8, 36, 34, 230];
    let (w, h) = (200u32, 30u32);
    let mut pixels: Vec<u8> = std::iter::repeat_n(ground, (w * h) as usize)
        .flatten()
        .collect();
    let em = 16.0;
    let span = Span { x: 20, width: 60 };
    let padding = 8;
    let mut draw = |pixels: &mut [u8]| {
        let mut canvas = Canvas::new(pixels, w, h).unwrap();
        harness.custom_draw(&mut CustomDraw {
            output: OutputView { name: None },
            view: &view,
            canvas: &mut canvas,
            text: &mut font,
            span,
            em,
            baseline: 22,
            padding,
            hovered: false,
            scale: Scale::Integer(1),
            theme: &theme,
        })
    };
    assert!(draw(&mut pixels));
    let side = crate::text::Text::art_side(em);
    let height = badge_height(side);
    let left = span.x + padding + badge_left(side);
    let top = (h - side) / 2 - height / 3;
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    // The ring just left of the badge, on its middle row: over the bell's
    // shoulder, cut back to the ground.
    assert_eq!(at(left - 1, top + height / 2), ground);
    let opaque_bar = theme.background.argb8888(u8::MAX).to_le_bytes();
    assert!(
        pixels.as_chunks::<4>().0.iter().all(|px| *px != opaque_bar),
        "no ring of the bar's own color"
    );
    let (_, allocs) = scootbg_mem::count_allocations(|| draw(&mut pixels));
    assert_eq!(allocs, 0, "a repaint allocates");
}
