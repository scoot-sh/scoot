//! The popup's unit tests: what needs no compositor (anchors, icon
//! refusal, hit-testing, re-theme). The compositor's half is the
//! integration tests' (`tests/popups.rs`).

use super::*;
use crate::bus::hints::Urgency;
use crate::config::Anchor as StackAnchor;
use crate::view::layout::Part;
use crate::view::render::Hit;
use crate::view::render::ICON_SIDE;

#[test]
fn anchors_map_to_their_corners() {
    assert_eq!(anchor_of(StackAnchor::TopLeft), Anchor::Top | Anchor::Left);
    assert_eq!(
        anchor_of(StackAnchor::TopRight),
        Anchor::Top | Anchor::Right
    );
    assert_eq!(
        anchor_of(StackAnchor::BottomLeft),
        Anchor::Bottom | Anchor::Left
    );
    assert_eq!(
        anchor_of(StackAnchor::BottomRight),
        Anchor::Bottom | Anchor::Right
    );
}

#[test]
fn icon_decode_refuses_garbage() {
    let mut note = crate::model::store::Notification {
        id: 1,
        app_name: "a".to_owned(),
        sender: ":1.1".to_owned(),
        icon: crate::model::store::Icon::None,
        image: crate::model::store::Icon::None,
        summary: String::new(),
        body: String::new(),
        plain_body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        transient: false,
        resident: false,
        keep_history: true,
        output: None,
        value: None,
        seq: 1,
        timeout_ms: None,
        created_ms: 0,
        shown_ms: None,
        origin: Vec::new(),
        clock: crate::model::expiry::Clock::waiting(),
    };
    // No icon, and a theme name (`art` looks it up), decode to nothing here.
    assert_eq!(decode_icon(&note.icon, ICON_SIDE), None);
    note.icon = crate::model::store::Icon::Name("firefox".to_owned());
    assert_eq!(decode_icon(&note.icon, ICON_SIDE), None);
    // Truncated pixels are refused, not read past the end.
    note.icon = crate::model::store::Icon::Data(crate::bus::image::Image {
        width: 4,
        height: 4,
        pixels: vec![255u8; 10].into(),
    });
    assert_eq!(decode_icon(&note.icon, ICON_SIDE), None);
    // Absurd dimensions are refused before any allocation.
    note.icon = crate::model::store::Icon::Data(crate::bus::image::Image {
        width: 5000,
        height: 5000,
        pixels: Vec::new().into(),
    });
    assert_eq!(decode_icon(&note.icon, ICON_SIDE), None);
    // A missing path is a tile, not an error.
    note.icon =
        crate::model::store::Icon::Path("/nonexistent/scootnotify-test-icon.png".to_owned());
    assert_eq!(decode_icon(&note.icon, ICON_SIDE), None);
}

#[test]
fn a_2x2_image_decodes_to_the_square() {
    let note = crate::model::store::Notification {
        id: 1,
        app_name: "a".to_owned(),
        sender: ":1.1".to_owned(),
        icon: crate::model::store::Icon::Data(crate::bus::image::Image {
            // Solid opaque red, straight RGBA.
            width: 2,
            height: 2,
            pixels: vec![
                255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255,
            ]
            .into(),
        }),
        image: crate::model::store::Icon::None,
        summary: String::new(),
        body: String::new(),
        plain_body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        transient: false,
        resident: false,
        keep_history: true,
        output: None,
        value: None,
        seq: 1,
        timeout_ms: None,
        created_ms: 0,
        shown_ms: None,
        origin: Vec::new(),
        clock: crate::model::expiry::Clock::waiting(),
    };
    let bits = decode_icon(&note.icon, ICON_SIDE).expect("a tiny image decodes");
    assert_eq!(bits.side, ICON_SIDE);
    assert_eq!(
        bits.pixels.len(),
        ICON_SIDE as usize * ICON_SIDE as usize * 4
    );
    // Premultiplied BGRA red, opaque: every pixel reads back red.
    assert!(
        bits.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [0, 0, 255, 255])
    );
}

#[test]
fn hit_tests_buttons_before_bodies() {
    let app = App::new(Config::default(), Look::default());
    let mut app = app;
    app.stack = Stack {
        width: 360,
        height: 200,
        pad: scootui::paint::Pad::ZERO,
        cards: vec![crate::view::layout::Card {
            id: 7,
            rect: crate::view::layout::Rect {
                x: 0,
                y: 0,
                width: 360,
                height: 100,
            },
            icon: crate::view::layout::Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            app: crate::view::layout::Line {
                runs: Vec::new(),
                x: 0,
                baseline: 0,
            },
            go: crate::view::layout::Line {
                runs: Vec::new(),
                x: 0,
                baseline: 0,
            },
            goes: true,
            time_label: String::new(),
            image: None,
            close: crate::view::layout::Rect {
                x: 330,
                y: 10,
                width: 22,
                height: 22,
            },
            summary: Vec::new(),
            body: Vec::new(),
            buttons: vec![crate::view::layout::Button {
                key: "open".to_owned(),
                rect: crate::view::layout::Rect {
                    x: 12,
                    y: 60,
                    width: 100,
                    height: 28,
                },
                label: "Open".to_owned(),
            }],
            progress: None,
            progress_bar: None,
            capsule: None,
            tile: 'T',
            accent: scootui::app_color::Accent {
                fill: scootui::color::Color { r: 0, g: 0, b: 0 },
                ink: scootui::color::Color { r: 0, g: 0, b: 0 },
            },
            primary: (
                scootui::color::Color { r: 0, g: 0, b: 0 },
                scootui::color::Color { r: 0, g: 0, b: 0 },
            ),
            dot: None,
            badge: None,
            inks: crate::view::layout::Inks::of(
                &Look::default(),
                Urgency::Normal,
                Look::default().fill_stops(),
                Look::default().fill_stops(),
                (None, 0),
            ),
            fill: Look::default().fill_stops(),
            wash: None,
            lifted: Look::default().fill_stops(),
            tether: None,
        }],
        hidden: 0,
        pill: Some(crate::view::layout::Pill {
            rect: crate::view::layout::Rect {
                x: 260,
                y: 110,
                width: 100,
                height: 26,
            },
            more: String::new(),
            x: 272,
            baseline: 128,
            ring: scootui::color::Color { r: 0, g: 0, b: 0 },
            hover: scootui::color::Color { r: 0, g: 0, b: 0 },
        }),
        input: Vec::new(),
        sheets: Vec::new(),
        relabel_ms: None,
    };
    (app.pointer_over, app.pointer_in) = (true, true);
    (app.pointer_x, app.pointer_y) = (20, 70);
    assert_eq!(app.hit(), Some(Hit::Card(7, Some(Part::Button(0)))));
    (app.pointer_x, app.pointer_y) = (340, 20);
    assert_eq!(app.hit(), Some(Hit::Card(7, Some(Part::Close))));
    (app.pointer_x, app.pointer_y) = (200, 30);
    assert_eq!(app.hit(), Some(Hit::Card(7, None)));
    (app.pointer_x, app.pointer_y) = (300, 120);
    assert_eq!(app.hit(), Some(Hit::Pill));
    assert_eq!(hovered_card(app.hit()), None);
    // In the gap below the card: nothing (it clicks through).
    (app.pointer_x, app.pointer_y) = (200, 150);
    assert_eq!(app.hit(), None);
    (app.pointer_over, app.pointer_in) = (false, false);
    (app.pointer_x, app.pointer_y) = (20, 70);
    assert_eq!(app.hit(), None);
}

#[test]
fn retheme_swaps_the_look_and_marks_dirty() {
    // `retheme` needs no compositor: it swaps the look and forces the
    // next refresh to rebuild (the stack comparison would call equal
    // sizes equal and skip the draw).
    let mut app = App::new(Config::default(), Look::default());
    app.dirty = false;
    app.content_size = Some(scootui::output::Size {
        width: 360,
        height: 100,
    });
    let new = Look {
        font_size_px: 20.0,
        ..Look::default()
    };
    app.retheme(new);
    assert_eq!(app.look.font_size_px, 20.0);
    assert!(app.dirty);
    assert_eq!(app.content_size, None);
}

#[test]
fn a_new_family_leaves_a_given_font_file_alone() {
    // `--font` wins over the look's family, so a reload that changes the
    // family must not replace the text; without a text yet (no surface)
    // there is nothing to rebuild either.
    let text = || {
        scootui::text::Text::new(ab_glyph::FontArc::new(
            ab_glyph::FontVec::try_from_vec(scootui::testfont::build()).unwrap(),
        ))
    };
    let named = Look {
        font_family: "Brand".to_owned(),
        ..Look::default()
    };
    let mut app = App::new(Config::default(), Look::default());
    app.text = Some(text());
    app.font_path = Some(PathBuf::from("/fonts/given.ttf"));
    app.retheme(named.clone());
    assert_eq!(app.look.font_family, "Brand");
    // The test font is 30 pixels a digit at a 50-pixel em; any other text
    // (the default font) would measure otherwise.
    assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 30);
    let mut bare = App::new(Config::default(), Look::default());
    bare.retheme(named);
    assert!(bare.text.is_none());
}

#[test]
fn a_new_file_rebuilds_the_text() {
    // Without `--font` the look's `font-file` is what draws, so a reload
    // that changes only the file (same family) must rebuild the text.
    let dir = tempfile::tempdir().expect("scratch");
    let first = dir.path().join("first.ttf");
    let second = dir.path().join("second.ttf");
    std::fs::write(&first, scootui::testfont::build()).unwrap();
    std::fs::write(
        &second,
        scootui::testfont::build_symbols_advance(['3'], 1200),
    )
    .unwrap();
    let old = Look {
        font_family: String::from("Same"),
        font_file: Some(first),
        ..Look::default()
    };
    let new = Look {
        font_family: String::from("Same"),
        font_file: Some(second),
        ..Look::default()
    };
    let mut app = App::new(Config::default(), old);
    let text = build_text(None, &app.look).expect("the first file loads");
    app.text = Some(text);
    assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 30);
    app.retheme(new);
    assert_eq!(
        app.text.as_ref().unwrap().measure(None, "3", 50.0),
        60,
        "a file-only change rebuilds the text"
    );
}

#[test]
fn the_default_look_has_no_shadow_and_the_configured_margins() {
    let app = App::new(Config::default(), Look::default());
    assert!(app.shadow.is_none());
    assert!(app.stack.pad.is_zero());
    let margin = app.config.margin();
    assert_eq!(
        margin,
        scootui::surface::GAP,
        "an unset margin_px follows the gap"
    );
    assert_eq!(app.margins(), [margin; 4]);
}

#[test]
fn a_shadows_room_comes_out_of_the_margin_and_never_goes_negative() {
    let soft = Look {
        shadow: crate::look::ShadowStyle::Soft,
        ..Look::default()
    };
    let mut app = App::new(Config::default(), soft);
    let shadow = app.shadow.as_ref().expect("soft builds a shadow");
    app.stack.pad = shadow.pad();
    // The default 12 px margin against soft's room (top 8, right 12,
    // bottom 16, left 12): the cards stay 12 px from the edge where the
    // room fits inside the margin, and sit further in where it does not.
    assert_eq!(app.stack.pad.top, 8);
    assert_eq!(app.margins(), [4, 0, 0, 0]);
    app.config.margin_px = Some(0);
    assert_eq!(app.margins(), [0; 4]);
    app.config.margin_px = Some(128);
    let pad = app.stack.pad;
    assert_eq!(
        app.margins(),
        [
            128 - pad.top,
            128 - pad.right,
            128 - pad.bottom,
            128 - pad.left
        ]
    );
}

#[test]
fn retheme_builds_a_new_style_and_keeps_an_unchanged_one() {
    use crate::look::ShadowStyle;
    let mut app = App::new(Config::default(), Look::default());
    app.shadow_stale = false;
    app.retheme(Look {
        shadow: ShadowStyle::Deep,
        ..Look::default()
    });
    assert!(app.shadow.is_some() && app.shadow_stale);
    // The corner tables are sized at the next refresh, from the stack.
    app.prepare_shadow();
    assert!(!app.shadow_stale);
    let tables = app.shadow.clone();
    app.retheme(Look {
        shadow: ShadowStyle::Deep,
        font_size_px: 20.0,
        ..Look::default()
    });
    assert_eq!(app.shadow, tables, "the same style keeps its tables");
    assert!(app.shadow_stale, "but is re-sized for the new look");
    app.retheme(Look::default());
    assert!(app.shadow.is_none(), "none drops the shadow");
}

#[test]
fn a_config_reload_resizes_the_shadow_for_the_new_radius() {
    let mut app = App::new(
        Config::default(),
        Look {
            shadow: crate::look::ShadowStyle::Soft,
            ..Look::default()
        },
    );
    app.shadow_stale = false;
    app.apply_config(Config {
        radius: Some(20),
        ..Config::default()
    });
    assert!(app.shadow_stale);
}

use crate::look::{CardMotion, MotionTokens};
use crate::view::render::tests::{make_text, note};
use scootui::motion::Curve;

fn moving_look(curve: Curve) -> Look {
    Look {
        motion: MotionTokens {
            curve,
            duration_ms: 200,
            enter: CardMotion::Slide,
            ..MotionTokens::default()
        },
        ..Look::default()
    }
}

fn stack_of(app: &App, ids: &[u32]) -> Stack {
    let notes: Vec<Notification> = ids
        .iter()
        .map(|&id| note(id, &format!("Card {id}"), "A body that wraps"))
        .collect();
    let live: Vec<&Notification> = notes.iter().collect();
    layout::layout(&live, &app.config, &make_text(), 13.0, 2_000)
}

#[test]
fn a_look_without_motion_never_builds_motion_state() {
    let mut app = App::new(Config::default(), Look::default());
    assert!(!app.motion.enabled() && !app.motion.active());
    let stack = stack_of(&app, &[1, 2]);
    app.motion.retarget(&Stack::empty(), &stack, Instant::now());
    assert!(!app.motion.active());
    assert_eq!(app.wanted_size().map(|size| size.height), None);
}

#[test]
fn a_surface_that_goes_away_forgets_its_motion_and_its_pending_frame() {
    let mut app = App::new(Config::default(), moving_look(Curve::Spring));
    app.stack = stack_of(&app, &[1, 2]);
    app.motion
        .retarget(&Stack::empty(), &app.stack, Instant::now());
    app.frame_pending = true;
    assert!(app.motion.active());
    app.destroy_live();
    assert!(!app.motion.active());
    assert_eq!(app.motion.hold(), 0);
    assert!(!app.frame_pending);
    // `hide` goes through the same reset.
    app.motion
        .retarget(&Stack::empty(), &app.stack, Instant::now());
    app.frame_pending = true;
    app.hide();
    assert!(!app.motion.active() && !app.frame_pending);
}

#[test]
fn a_new_look_snaps_whatever_was_moving() {
    let mut app = App::new(Config::default(), moving_look(Curve::Spring));
    app.stack = stack_of(&app, &[1]);
    app.motion
        .retarget(&Stack::empty(), &app.stack, Instant::now());
    assert!(app.motion.active());
    // Re-themed to `motion = none`: nothing in flight, nothing built.
    app.retheme(Look::default());
    assert!(!app.motion.enabled() && !app.motion.active());
    app.retheme(moving_look(Curve::EaseOut));
    assert!(app.motion.enabled() && !app.motion.active());
    assert!(app.refresh_due);
}

#[test]
fn a_new_anchor_restarts_the_motion_on_the_new_edge() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    app.stack = stack_of(&app, &[1]);
    app.motion
        .retarget(&Stack::empty(), &app.stack, Instant::now());
    app.apply_config(Config {
        anchor: StackAnchor::BottomLeft,
        ..Config::default()
    });
    assert!(!app.motion.active());
    assert!(app.motion.bottom());
}

#[test]
fn the_surface_holds_the_height_a_motion_needs_and_returns_it() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    let before = stack_of(&app, &[1, 2, 3]);
    let after = stack_of(&app, &[1, 3]);
    let t0 = Instant::now();
    app.stack = before.clone();
    app.motion.retarget(&Stack::empty(), &before, t0);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    app.motion.retarget(&before, &after, t0);
    app.stack = after.clone();
    let wanted = app.wanted_size().expect("a card is on screen");
    assert_eq!(wanted.width, after.width);
    assert!(wanted.height >= before.height, "the old height is held");
    app.advance(t0 + std::time::Duration::from_secs(5));
    assert_eq!(app.content_size.map(|s| s.height), Some(after.height));
    assert!(app.dirty);
}

#[test]
fn an_emptied_stack_keeps_its_surface_until_the_last_card_has_left() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    let one = stack_of(&app, &[1]);
    let t0 = Instant::now();
    app.stack = one.clone();
    app.motion.retarget(&Stack::empty(), &one, t0);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    app.motion.retarget(&one, &Stack::empty(), t0);
    let mut gone = Stack::empty();
    gone.width = one.width;
    app.stack = gone;
    let wanted = app.wanted_size().expect("the leaving card needs a surface");
    assert!(wanted.height >= one.height);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    assert_eq!(app.wanted_size(), None);
}

/// A stow cut short by a scale change has no picture left, but it did land:
/// the receipt must still reach the daemon, even on a draw where nothing is
/// moving any more.
#[test]
fn a_stow_cut_by_a_scale_change_still_receipts() {
    use crate::view::motion::Exit;
    let mut app = App::new(Config::default(), moving_look(Curve::Spring));
    let one = stack_of(&app, &[1]);
    let t0 = Instant::now();
    app.stack = one.clone();
    app.motion.retarget(&Stack::empty(), &one, t0);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    app.motion.set_bell(Some((20.0, -10.0)));
    app.motion.retarget_exits(
        &one,
        &Stack::empty(),
        t0 + std::time::Duration::from_secs(5),
        &[(1, Exit::Stow)],
        None,
    );
    assert!(app.motion.active());
    app.motion.set_scale(scootui::density::Scale::Integer(2));
    assert!(!app.motion.active());
    assert_eq!(app.motion.landed(), [1], "the cut flight still lands");
    app.drain_landed();
    assert!(
        matches!(app.pending.last(), Some(Event::Landed(1))),
        "the daemon is told: {:?}",
        app.pending
    );
    assert!(app.motion.landed().is_empty(), "drained once");
}

/// A restack hands the motion the bell on the new stack's surface: a new
/// card grows out of it, not by its look style.
#[test]
fn a_restack_enters_a_new_card_from_the_bars_bell() {
    use crate::feed::BellSpot;
    use crate::view::motion::{Pose, STOW_TO, stow_target};
    use crate::view::stow::{Placement, bell_point};
    let mut app = App::new(
        Config {
            output: Some("DP-1".to_owned()),
            ..Config::default()
        },
        moving_look(Curve::EaseOut),
    );
    app.bells = vec![BellSpot {
        output: Some("DP-1".to_owned()),
        origin: (0, 0),
        size: Some((1600, 900)),
        bar: (8, 6, 1584, 28),
        bell: (1500, 6, 36, 28),
    }];
    let mut stack = stack_of(&app, &[1]);
    let t0 = Instant::now();
    app.restack(&mut stack, t0);
    let pose = app.motion.pose(1, t0).expect("entering");
    // The look's enter is `slide`; with a bell known the bell wins.
    assert_ne!(
        pose,
        Pose {
            dx: 40,
            dy: 0,
            alpha: 0,
            ..Pose::REST
        },
        "not the look's slide"
    );
    let card = stack.cards[0].rect;
    let bell = bell_point(
        &app.bells,
        &Placement {
            output: app.config.output.as_deref(),
            one_output: false,
            anchor: app.config.anchor,
            margin: [app.config.margin(); 4],
            surface: (stack.width, stack.height),
        },
    )
    .expect("the bell on the stack's output");
    let (tx, ty) = stow_target(
        bell,
        (card.width as f32, card.height as f32),
        (stack.width as f32, stack.height as f32),
    );
    let dx = tx - (card.x as f32 + card.width as f32 / 2.0);
    let dy = ty - (card.y as f32 + card.height as f32 / 2.0);
    assert_eq!(
        (pose.dx, pose.dy),
        (dx.round() as i32, dy.round() as i32),
        "at the bell's point"
    );
    assert!((pose.scale - STOW_TO).abs() < 1e-6);
    assert_eq!(pose.alpha, 0);
}

/// The step that lands the last ghost queues its receipt itself: the next
/// draw that would drain it may never come (the surface is hidden).
#[test]
fn a_landing_is_queued_by_the_frame_that_lands_it() {
    use crate::view::motion::Exit;
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    let one = stack_of(&app, &[1]);
    let t0 = Instant::now();
    app.stack = one.clone();
    app.motion.retarget(&Stack::empty(), &one, t0);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    app.motion.set_bell(Some((20.0, -10.0)));
    app.motion.retarget_exits(
        &one,
        &Stack::empty(),
        t0 + std::time::Duration::from_secs(5),
        &[(1, Exit::Stow)],
        None,
    );
    app.stack = Stack::empty();
    app.pending.clear();
    app.step(t0 + std::time::Duration::from_secs(10));
    assert!(
        matches!(app.pending.last(), Some(Event::Landed(1))),
        "queued by the landing step, not a later draw: {:?}",
        app.pending
    );
    assert!(!app.motion.active());
}

#[test]
fn a_card_in_motion_is_hit_where_it_is_seen() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    let before = stack_of(&app, &[1, 2]);
    let after = stack_of(&app, &[1]);
    let t0 = Instant::now();
    app.stack = before.clone();
    app.motion.retarget(&Stack::empty(), &before, t0);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    app.motion.retarget(&before, &after, Instant::now());
    app.stack = after.clone();
    (app.pointer_over, app.pointer_in) = (true, true);
    // Card 1 is still drawn where it was (below its target); the point
    // the layout has it at is empty gap or the closing ghost, not it.
    let seen_y = i64::from(before.cards[1].rect.y);
    (app.pointer_x, app.pointer_y) = (180, seen_y + 4);
    assert_eq!(hovered_card(app.hit()), Some(1), "hit where it is drawn");
    // The ghost of card 2 is nowhere in the stack: a pointer on it hits
    // nothing.
    (app.pointer_x, app.pointer_y) = (180, i64::from(before.cards[0].rect.y) + 4);
    assert_ne!(hovered_card(app.hit()), Some(2));
    app.motion
        .settle(Instant::now() + std::time::Duration::from_secs(5));
    (app.pointer_x, app.pointer_y) = (180, i64::from(after.cards[0].rect.y) + 4);
    assert_eq!(hovered_card(app.hit()), Some(1));
}

#[test]
fn compositor_changes_make_the_next_turn_lay_out() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    app.refresh_due = false;
    // A closed surface, a gone output and a reload all say so.
    app.retheme(Look::default());
    assert!(app.refresh_due);
    app.refresh_due = false;
    app.apply_config(Config::default());
    assert!(app.refresh_due);
}

#[test]
fn a_retheme_mid_motion_returns_the_surface_to_the_layouts_height() {
    // `refresh` ends in `sync_content_size`, so a re-theme (which replaces
    // the motion and clears the size) over an unchanged stack still shrinks
    // a surface that was held tall for a card in flight.
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    let before = stack_of(&app, &[1, 2, 3]);
    let after = stack_of(&app, &[1, 3]);
    let t0 = Instant::now();
    app.motion.retarget(&Stack::empty(), &before, t0);
    app.motion.settle(t0 + std::time::Duration::from_secs(5));
    app.motion.retarget(&before, &after, t0);
    app.stack = after.clone();
    app.sync_content_size();
    assert!(app.content_size.is_some_and(|s| s.height >= before.height));
    app.retheme(Look::default());
    assert_eq!(app.content_size, None, "retheme forces a rebuild");
    app.sync_content_size();
    assert_eq!(
        app.content_size.map(|size| size.height),
        Some(after.height),
        "the held height is gone"
    );
    assert!(app.dirty);
}

use scootui::region::Rect as Row;

fn covers(rows: &[Row], x: u32, y: u32) -> bool {
    rows.iter()
        .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
}

#[test]
fn a_card_at_rest_takes_clicks_in_its_shape_not_its_cut_corners() {
    let app = App::new(Config::default(), Look::default());
    let stack = stack_of(&app, &[1]);
    let card = &stack.cards[0];
    let own = card.rect;
    let (right, bottom) = (own.x + own.width - 1, own.y + own.height - 1);
    let mut rows = Vec::new();
    // Square: the whole rectangle, one row.
    region::push_at_rest(card, 0, &mut rows);
    assert_eq!(rows.len(), 1);
    assert!(covers(&rows, own.x, own.y) && covers(&rows, right, bottom));
    // A pill: the corner pixels are the desktop's, the middle is the card's,
    // and nothing lies outside the card's own rectangle.
    rows.clear();
    region::push_at_rest(card, crate::look::style::PILL_RADIUS, &mut rows);
    for (x, y) in [
        (own.x, own.y),
        (right, own.y),
        (own.x, bottom),
        (right, bottom),
    ] {
        assert!(!covers(&rows, x, y), "corner ({x},{y}) takes the click");
    }
    assert!(covers(&rows, own.x + own.width / 2, own.y + own.height / 2));
    assert!(covers(&rows, own.x + own.width / 2, own.y));
    for r in &rows {
        assert!(r.width > 0 && r.height > 0, "{r:?}");
        assert!(r.x >= own.x && r.x + r.width <= own.x + own.width, "{r:?}");
        assert!(
            r.y >= own.y && r.y + r.height <= own.y + own.height,
            "{r:?}"
        );
    }
    let two = stack_of(&app, &[1, 2]);
    rows.clear();
    for card in &two.cards {
        region::push_at_rest(card, 8, &mut rows);
    }
    for card in &two.cards {
        let r = card.rect;
        assert!(covers(&rows, r.x + r.width / 2, r.y + r.height / 2));
    }
}

#[test]
fn the_region_is_resent_only_when_it_changes_and_again_on_a_new_surface() {
    let mut region = region::InputRegion::default();
    let a = Row {
        x: 1,
        y: 2,
        width: 3,
        height: 4,
    };
    // The first list is sent even when empty: a surface with no region at
    // all takes input everywhere.
    region.begin();
    assert!(region.stale());
    region.sent();
    region.begin();
    assert!(!region.stale(), "an empty list the surface already has");
    region.begin().push(a);
    assert!(region.stale());
    region.sent();
    region.begin().push(a);
    assert!(!region.stale(), "the same rectangles");
    region.begin().push(Row { x: 2, ..a });
    assert!(region.stale());
    region.sent();
    region.begin().push(Row { x: 2, ..a });
    region.forget();
    assert!(region.stale(), "a new surface has no region");
}

#[test]
fn a_surface_that_goes_away_forgets_the_region_it_was_given() {
    let mut app = App::new(Config::default(), Look::default());
    app.region.begin();
    app.region.sent();
    assert!(!app.region.stale());
    app.destroy_live();
    app.region.begin();
    assert!(app.region.stale());
}

fn press(id: u32, serial: u32) -> Click {
    Click {
        id,
        key: None,
        serial,
    }
}

#[test]
fn presses_queue_in_order_instead_of_overwriting() {
    let mut app = App::new(Config::default(), Look::default());
    app.push_click(press(1, 10));
    app.push_click(press(2, 11));
    let serials: Vec<u32> = app.clicks.iter().map(|click| click.serial).collect();
    assert_eq!(serials, [10, 11]);
}

#[test]
fn a_flood_of_presses_is_bounded() {
    let mut app = App::new(Config::default(), Look::default());
    for serial in 0..100 {
        app.push_click(press(1, serial));
    }
    assert_eq!(app.clicks.len(), MAX_CLICKS);
    // The oldest survive: the first press is never the one lost.
    assert_eq!(app.clicks.front().map(|click| click.serial), Some(0));
}

/// A press that lands while an earlier one waits for its token is served in
/// the same turn, in order (mutation: `while let` to `if let` leaves it
/// queued).
#[test]
fn a_press_during_a_token_wait_is_served_in_the_same_turn() {
    struct Rig {
        queue: VecDeque<Click>,
        minted: Vec<u32>,
        out: Vec<Event>,
    }
    let mut rig = Rig {
        queue: VecDeque::from([press(1, 10)]),
        minted: Vec::new(),
        out: Vec::new(),
    };
    drain_clicks(
        &mut rig,
        |rig| rig.queue.pop_front(),
        |rig, serial| {
            // The second press arrives during the first one's wait.
            if rig.minted.is_empty() {
                rig.queue.push_back(press(2, 11));
            }
            rig.minted.push(serial);
            Some(format!("token{serial}"))
        },
        |rig, event| rig.out.push(event),
    );
    assert_eq!(rig.minted, [10, 11]);
    assert!(rig.queue.is_empty());
    let ids: Vec<(u32, Option<String>)> = rig
        .out
        .iter()
        .map(|event| match event {
            Event::ClickBody { id, token } => (*id, token.clone()),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        ids,
        [
            (1, Some(String::from("token10"))),
            (2, Some(String::from("token11")))
        ]
    );
}

/// A `title.weight` change builds the text again (its face is loaded with
/// it), with or without `--font`; a family change does only without one.
#[test]
fn a_title_weight_change_rebuilds_the_text() {
    use super::rebuilds_text;
    let old = Look::default();
    let mut lighter = old.clone();
    lighter.title_weight = 500;
    let mut heavier = old.clone();
    heavier.title_weight = 800;
    let mut family = old.clone();
    family.font_family = "Inter".to_owned();
    for font_given in [false, true] {
        assert!(rebuilds_text(&old, &lighter, font_given));
        assert!(rebuilds_text(&old, &heavier, font_given));
        assert!(!rebuilds_text(&old, &old, font_given));
    }
    assert!(rebuilds_text(&old, &family, false));
    assert!(
        !rebuilds_text(&old, &family, true),
        "--font wins over the look"
    );
}

/// An app with one laid-out card `id` 1 carrying `actions`, the pointer
/// inside it, no compositor.
fn app_with(actions: &[(&str, &str)]) -> App {
    let mut app = App::new(Config::default(), Look::default());
    let mut note = note(1, "Card", "A body that wraps");
    note.actions = actions
        .iter()
        .map(|(key, label)| crate::bus::notify::Action {
            key: (*key).to_owned(),
            label: (*label).to_owned(),
        })
        .collect();
    let notes = [note];
    let live: Vec<&Notification> = notes.iter().collect();
    app.stack = layout::layout(&live, &app.config, &make_text(), 13.0, 2_000);
    (app.pointer_over, app.pointer_in) = (true, true);
    app
}

#[test]
fn a_tether_dirties_the_layout_only_when_it_changes() {
    let mut app = App::new(Config::default(), Look::default());
    app.text = Some(make_text());
    let notes = [note(1, "Card", "A body that wraps")];
    let live: Vec<&Notification> = notes.iter().collect();
    let tether = layout::Tether {
        card: 1,
        column: 2,
        columns: 3,
    };
    let laid_out = |app: &App| {
        layout::layout_with_tether(
            &live,
            &app.config,
            app.text.as_ref().unwrap(),
            13.0,
            2_000,
            &app.look,
            &app.wall,
            app.tether,
        )
    };
    app.set_tether(Some(tether));
    assert!(app.refresh_due, "a new map asks for a layout");
    assert!(laid_out(&app).cards[0].tether.is_some());
    app.refresh_due = false; // what the layout pass does
    app.set_tether(Some(tether));
    assert!(!app.refresh_due, "the same map costs no layout");
    app.set_tether(None);
    assert!(app.refresh_due);
    assert!(laid_out(&app).cards[0].tether.is_none());
}

#[test]
fn a_click_on_the_tether_is_the_body_go() {
    let mut app = app_with(&[]);
    let notes = [note(1, "Card", "A body that wraps")];
    let live: Vec<&Notification> = notes.iter().collect();
    app.stack = layout::layout_with_tether(
        &live,
        &app.config,
        &make_text(),
        13.0,
        2_000,
        &app.look,
        &app.wall,
        Some(layout::Tether {
            card: 1,
            column: 2,
            columns: 3,
        }),
    );
    let cell = app.stack.cards[0]
        .tether
        .as_ref()
        .expect("the tether row")
        .cells[0];
    (app.pointer_x, app.pointer_y) = (
        i64::from(cell.x + cell.width / 2),
        i64::from(cell.y + cell.height / 2),
    );
    assert_eq!(app.hit(), Some(Hit::Card(1, None)));
    app.press(app.hit(), 21, 0, false);
    app.release(0);
    let click = app.clicks.back().expect("a tether click queues the go");
    assert_eq!((click.id, click.key.as_deref()), (1, None));
}

fn body_point(app: &App) -> (i64, i64) {
    let card = &app.stack.cards[0];
    (
        i64::from(card.rect.x + card.rect.width / 2),
        i64::from(card.rect.y + card.rect.height / 2),
    )
}

#[test]
fn a_touch_tap_on_the_close_dismisses_that_card() {
    let mut app = app_with(&[]);
    app.touch_capable = true;
    app.set_touch_down(true);
    let close = app.stack.cards[0].close;
    (app.pointer_x, app.pointer_y) = (i64::from(close.x + 2), i64::from(close.y + 2));
    assert_eq!(app.hit(), Some(Hit::Card(1, Some(Part::Close))));
    app.press(app.hit(), 9, 0, true);
    assert!(
        app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(1))),
        "a tap on the close dismisses card 1"
    );
    app.set_touch_down(false);
}

#[test]
fn a_tap_on_a_body_or_button_is_the_click_it_was() {
    let mut app = app_with(&[("open", "Open")]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.set_touch_down(true);
    app.press(app.hit(), 11, 0, true);
    app.release(0);
    let click = app.clicks.back().expect("a body tap queues its click");
    assert_eq!(
        (click.id, click.key.as_deref(), click.serial),
        (1, None, 11)
    );

    let button = app.stack.cards[0].buttons[0].rect;
    (app.pointer_x, app.pointer_y) = (
        i64::from(button.x + button.width / 2),
        i64::from(button.y + button.height / 2),
    );
    app.press(app.hit(), 12, 0, true);
    app.release(0);
    let click = app.clicks.back().expect("a button tap queues its click");
    assert_eq!(
        (click.id, click.key.as_deref(), click.serial),
        (1, Some("open"), 12)
    );
    app.set_touch_down(false);
}

#[test]
fn a_short_press_or_a_vertical_move_is_still_a_tap() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    app.press_moved((x + 5) as f64, 0);
    app.release(0);
    assert!(app.press.is_none());
    assert!(
        app.clicks
            .back()
            .is_some_and(|click| click.id == 1 && click.key.is_none())
    );
    assert!(
        !app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(_)))
    );

    app.clicks.clear();
    app.press(Some(Hit::Card(1, None)), 4, 0, false);
    app.press_moved(x as f64, 0);
    app.press_moved(x as f64, 0);
    app.release(0);
    assert!(
        app.clicks
            .back()
            .is_some_and(|click| click.id == 1 && click.key.is_none()),
        "only horizontal travel drags a card"
    );
}

#[test]
fn a_body_drag_past_the_threshold_dismisses_on_release() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    let width = i64::from(app.stack.cards[0].rect.width);
    let t0 = 0u32;
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, t0, false);
    app.press_moved((x + width * 40 / 100) as f64, 200);
    assert!(app.press.as_ref().is_some_and(|press| press.dragging));
    app.release(200);
    assert!(app.press.is_none());
    assert!(
        app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(1))),
        "40% of the card's width dismisses it"
    );
    assert!(app.clicks.is_empty(), "a drag is not a click");
}

#[test]
fn a_body_drag_below_the_threshold_springs_back() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    let width = i64::from(app.stack.cards[0].rect.width);
    let t0 = 0u32;
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, t0, false);
    app.press_moved((x + width * 20 / 100) as f64, 300);
    app.dirty = false;
    app.release(300);
    assert!(
        !app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(_)))
    );
    assert!(app.clicks.is_empty(), "a drag is not a click");
    assert!(app.dirty, "the card is drawn back at its place");
}

#[test]
fn a_flick_dismisses_even_under_the_distance() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    let t0 = 0u32;
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, t0, false);
    app.press_moved(x.saturating_sub(20) as f64, 2);
    app.release(2);
    assert!(
        app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(1))),
        "20 px in 2 ms is a flick"
    );
}

#[test]
fn a_button_never_drags() {
    let mut app = app_with(&[("open", "Open")]);
    let button = app.stack.cards[0].buttons[0].rect;
    let (x, y) = (
        i64::from(button.x + button.width / 2),
        i64::from(button.y + button.height / 2),
    );
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, Some(Part::Button(0)))), 7, 0, false);
    app.press_moved((x + 300) as f64, 0);
    assert!(!app.press.as_ref().is_some_and(|press| press.dragging));
    app.release(0);
    assert!(
        !app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(_)))
    );
    assert!(
        app.clicks
            .back()
            .is_some_and(|click| click.key.as_deref() == Some("open"))
    );
}

#[test]
fn a_dragged_card_is_hit_where_it_is_drawn() {
    let mut app = app_with(&[]);
    let card = app.stack.cards[0].clone();
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    app.press_moved((x + 50) as f64, 0);
    // The pointer is past the card's rest right edge; the card has moved
    // 50 px with it, so it is still on the body.
    (app.pointer_x, app.pointer_y) = (i64::from(card.rect.x + card.rect.width + 20), y);
    assert_eq!(app.hit(), Some(Hit::Card(1, None)));
    // The close box moved with it too.
    (app.pointer_x, app.pointer_y) = (i64::from(card.close.x + 50), i64::from(card.close.y + 1));
    assert_eq!(app.hit(), Some(Hit::Card(1, Some(Part::Close))));
}

#[test]
fn a_cancelled_drag_leaves_no_click_and_returns_to_rest() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    app.press_moved((x + 40) as f64, 0);
    app.cancel_press();
    assert!(app.press.is_none());
    assert!(app.clicks.is_empty());
    assert!(
        app.pending
            .iter()
            .all(|event| !matches!(event, Event::Dismiss(_)))
    );
}

#[test]
fn the_stack_view_names_its_corner_and_every_rectangle() {
    let mut app = app_with(&[("open", "Open")]);
    app.margin_sent = [4, 0, 0, 0];
    app.configured_size = Some(Size {
        width: app.stack.width,
        height: app.stack.height,
    });
    app.config.output = Some(String::from("DP-1"));
    let view = super::view::view(&app);
    assert!(!view.open, "no surface in the unit test");
    assert_eq!((view.edge, view.side), ("top", "right"));
    assert_eq!(view.output.as_deref(), Some("DP-1"));
    assert_eq!(view.margin, [4, 0, 0, 0]);
    assert_eq!(view.size, Some([app.stack.width, app.stack.height]));
    assert_eq!(view.cards.len(), 1);
    let card = &view.cards[0];
    assert_eq!(card.id, 1);
    assert_eq!(
        card.rect,
        [
            i64::from(app.stack.cards[0].rect.x),
            i64::from(app.stack.cards[0].rect.y),
            i64::from(app.stack.cards[0].rect.width),
            i64::from(app.stack.cards[0].rect.height),
        ]
    );
    assert_eq!(card.buttons.len(), 1);
    assert_eq!(card.buttons[0].key, "open");
    assert!(view.pill.is_none());
}

#[test]
fn the_stack_view_counts_the_pill_and_an_empty_stack() {
    let mut app = App::new(Config::default(), Look::default());
    app.stack = stack_of(&app, &[1, 2]);
    let view = super::view::view(&app);
    assert_eq!(view.cards.len(), 2);
    assert!(view.pill.is_some(), "two cards show the pill");
    let empty = App::new(Config::default(), Look::default());
    let view = super::view::view(&empty);
    assert!(view.cards.is_empty());
    assert!(view.pill.is_none());
}

#[test]
fn touch_and_pointer_share_one_inside_state() {
    let mut app = App::new(Config::default(), Look::default());
    app.set_touch_down(true);
    assert!(
        app.pending
            .iter()
            .any(|event| matches!(event, Event::Hover(true)))
    );
    app.pending.clear();
    app.set_pointer_in(true);
    assert!(app.pending.is_empty(), "already inside: no second event");
    app.set_pointer_in(false);
    assert!(
        app.pending.is_empty(),
        "the finger still holds the stack inside"
    );
    app.set_touch_down(false);
    assert!(
        app.pending
            .iter()
            .any(|event| matches!(event, Event::Hover(false)))
    );
}

#[test]
fn a_card_in_flight_never_starts_a_drag() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    app.stack = stack_of(&app, &[1]);
    app.motion
        .retarget(&Stack::empty(), &app.stack, Instant::now());
    assert!(app.motion.active());
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    app.press_moved((x + 100) as f64, 0);
    assert!(
        !app.press.as_ref().is_some_and(|press| press.dragging),
        "the static paint the offset steers is not what draws a moving card"
    );
    app.release(0);
    assert!(
        app.clicks
            .back()
            .is_some_and(|click| click.id == 1 && click.key.is_none()),
        "the press is still the tap it would have been"
    );
}

#[test]
fn a_tap_press_survives_a_restack_and_a_drag_does_not() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, true);
    app.layout_changed();
    assert!(
        app.press.is_some(),
        "a deck fanning out under a tap must not swallow the tap"
    );
    app.release(0);
    assert!(
        app.clicks
            .back()
            .is_some_and(|click| click.id == 1 && click.key.is_none())
    );

    let t0 = 0u32;
    app.clicks.clear();
    app.press(Some(Hit::Card(1, None)), 4, t0, true);
    app.press_moved((x + 100) as f64, t0);
    assert!(app.press.as_ref().is_some_and(|press| press.dragging));
    app.layout_changed();
    assert!(
        app.press.is_none(),
        "a drag is tied to the layout it started on"
    );
    assert!(app.clicks.is_empty());
}

#[test]
fn a_pointer_leaving_does_not_lift_a_finger() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.set_touch_down(true);
    app.press(Some(Hit::Card(1, None)), 3, 0, true);
    app.pointer_left();
    assert!(
        app.press.is_some(),
        "the mouse wandered off; the finger did not"
    );
    app.set_touch_down(false);
    app.release(0);

    let mut app = app_with(&[]);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.set_pointer_in(true);
    app.press(Some(Hit::Card(1, None)), 4, 0, false);
    app.pointer_left();
    assert!(app.press.is_none(), "a pointer press dies with its pointer");
}

#[test]
fn a_slow_high_rate_drag_is_not_a_flick() {
    // 1000 Hz reporting, 0.1 logical px per event: 100 px in 1 s, a slow
    // drag. The old per-event integer delta read 1 px/ms here.
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    let width = i64::from(app.stack.cards[0].rect.width);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    for step in 1..=1000u32 {
        app.press_moved(x as f64 + f64::from(step) * 0.1, step);
    }
    let offset = app.press.as_ref().expect("still pressed").offset;
    assert_eq!(offset, 100);
    assert!(offset.unsigned_abs() < (width as u64) * 35 / 100);
    app.release(1000);
    assert!(
        !app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(_))),
        "100 px/s is not a flick"
    );
    assert!(app.dirty, "the card springs back");
}

#[test]
fn a_flick_then_a_pause_is_not_a_flick() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    app.press_moved(x.saturating_sub(20) as f64, 2);
    // 198 ms of stillness after the flick: its speed has aged out.
    app.release(200);
    assert!(
        !app.pending
            .iter()
            .any(|event| matches!(event, Event::Dismiss(_))),
        "a stopped gesture is not still a flick"
    );
}

#[test]
fn the_drag_slop_is_eight_pixels() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.press(Some(Hit::Card(1, None)), 3, 0, false);
    app.press_moved((x + 8) as f64, 0);
    assert!(
        !app.press.as_ref().is_some_and(|press| press.dragging),
        "exactly eight pixels is still a tap"
    );
    app.press_moved((x + 9) as f64, 0);
    assert!(
        app.press.as_ref().is_some_and(|press| press.dragging),
        "nine is a drag"
    );
}

#[test]
fn a_pointer_never_drives_a_touch_drag() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.touch_down(true, 1, 9, x as f64, y as f64, 0);
    app.pointer_motion((x + 100) as f64, y as f64, 0);
    assert_eq!(
        app.press.as_ref().map(|press| press.offset),
        Some(0),
        "the mouse moving does not move the finger's card"
    );
    app.pointer_released(BTN_LEFT, 0);
    assert!(app.press.is_some(), "nor does it lift the finger");

    // A pointer press is the pointer's own.
    app.touch_cancel();
    app.pointer_pressed(BTN_LEFT, 3, 0);
    app.pointer_motion((x + 200) as f64, y as f64, 0);
    assert!(
        app.press
            .as_ref()
            .is_some_and(|press| !press.touch && press.dragging),
        "a pointer drag follows the pointer"
    );
}

#[test]
fn a_touch_down_during_a_pointer_press_is_ignored() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.pointer_pressed(BTN_LEFT, 3, 0);
    app.touch_down(true, 1, 9, x as f64, y as f64, 0);
    assert_eq!(app.touch_id, None);
    assert!(
        app.press.as_ref().is_some_and(|press| !press.touch),
        "the mouse keeps the stack"
    );
}

#[test]
fn a_lost_touch_up_recovers_on_the_next_down() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.touch_down(true, 1, 9, x as f64, y as f64, 0);
    assert!(app.touch_down && app.touch_id == Some(1));
    // No Up or Cancel arrives; the next finger starts over instead of
    // wedging every later tap.
    app.touch_down(true, 2, 10, (x + 1) as f64, y as f64, 10);
    assert_eq!(app.touch_id, Some(2));
    assert!(app.touch_down);
    app.touch_up(2, 20);
    assert!(!app.touch_down && app.touch_id.is_none());
}

#[test]
fn removing_touch_capability_clears_its_gesture() {
    let mut app = app_with(&[]);
    let (x, y) = body_point(&app);
    (app.pointer_x, app.pointer_y) = (x, y);
    app.touch_down(true, 1, 9, x as f64, y as f64, 0);
    app.set_touch_capable(false);
    assert!(!app.touch_capable && !app.touch_down && app.touch_id.is_none());
    assert!(app.press.is_none(), "the gesture went with the capability");
    app.set_touch_capable(true);
    assert!(app.touch_capable);
}

#[test]
fn the_stack_view_drops_cards_the_output_clipped() {
    let mut app = App::new(Config::default(), Look::default());
    app.stack = stack_of(&app, &[1, 2]);
    let first = app.stack.cards[0].rect;
    let height = first.y + first.height;
    app.configured_size = Some(Size {
        width: app.stack.width,
        height,
    });
    let view = super::view::view(&app);
    assert_eq!(view.cards.len(), 1, "only the card the output shows");
    assert_eq!(view.cards[0].id, 2, "newest first");
    assert!(view.pill.is_none(), "the pill below it is clipped too");

    // The whole stack fits: both are targets.
    app.configured_size = Some(Size {
        width: app.stack.width,
        height: app.stack.height,
    });
    let view = super::view::view(&app);
    assert_eq!(view.cards.len(), 2);
    assert!(view.pill.is_some());
}

#[test]
fn a_new_bell_spot_asks_for_a_layout_and_the_same_one_does_not() {
    let mut app = App::new(Config::default(), Look::default());
    app.refresh_due = false;
    let spot = crate::feed::BellSpot {
        output: None,
        origin: (0, 0),
        size: None,
        bar: (0, 0, 800, 30),
        bell: (700, 0, 30, 30),
    };
    app.set_bells(std::slice::from_ref(&spot), 1);
    assert!(
        app.refresh_due,
        "cards fly to the bell, so a moved bell lays the stack out again"
    );
    app.refresh_due = false;
    app.set_bells(std::slice::from_ref(&spot), 1);
    assert!(!app.refresh_due, "the same generation changes nothing");
}

/// 2026-11-29 02:06:00 UTC, in ms: 21:06 in New York, 07:36 in Kolkata.
const ZONE_T: u64 = 1_795_917_960_000;

/// An app whose zone is the file at `path` (New York to start), not the
/// process's `TZ`: tests never set the environment.
fn app_zoned_at(path: &std::path::Path) -> App {
    std::fs::write(path, NEW_YORK_TZIF).expect("zone file");
    let mut app = App::new(Config::default(), Look::default());
    let spec = scoot_rt::tz::zone::Spec::resolve(Some(path.as_os_str()), None);
    let (zone, tz, problem) = Zone::from_spec(spec);
    assert_eq!(problem, None);
    app.zone = zone;
    app.wall = Wall::new(tz, crate::config::TimeFormat::H24);
    assert_eq!(app.wall.label(ZONE_T, ZONE_T), "21:06");
    app
}

const NEW_YORK_TZIF: &[u8] =
    include_bytes!("../../../scoot-rt/src/tz/fixtures/America_New_York.slim.tzif");
const KOLKATA_TZIF: &[u8] =
    include_bytes!("../../../scoot-rt/src/tz/fixtures/Asia_Kolkata.slim.tzif");

#[test]
fn a_layout_with_no_cards_leaves_the_zone_file_unread() {
    // An idle transition or the last card leaving lays out an empty
    // stack: nothing on it writes a time, so the zone file is not
    // touched (on a slow filesystem each `statx` sleeps, a wakeup at
    // idle). The change waits for the next card.
    let dir = tempfile::tempdir().expect("scratch");
    let path = dir.path().join("localtime");
    let mut app = app_zoned_at(&path);
    std::fs::write(&path, KOLKATA_TZIF).expect("new zone");
    sync_zone(&mut app.zone, &mut app.wall, false);
    assert_eq!(app.wall.label(ZONE_T, ZONE_T), "21:06");
}

#[test]
fn a_zone_changed_while_no_card_was_up_reaches_the_next_card() {
    let dir = tempfile::tempdir().expect("scratch");
    let path = dir.path().join("localtime");
    let mut app = app_zoned_at(&path);
    std::fs::write(&path, KOLKATA_TZIF).expect("new zone");
    sync_zone(&mut app.zone, &mut app.wall, false);
    sync_zone(&mut app.zone, &mut app.wall, true);
    assert_eq!(app.wall.label(ZONE_T, ZONE_T), "07:36");
}

/// The layout gate reads the popup's own state: whether a surface is up,
/// whether cards move, whether a refresh is owed, and the minute the
/// stack's next label turns.
#[test]
fn the_layout_gate_reads_the_stacks_label_minute_and_the_popups_state() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    app.refresh_due = false;
    app.stack.relabel_ms = Some(60_000);
    assert_eq!(
        app.stack_state(),
        StackState {
            live: false,
            animating: false,
            refresh_due: false,
            relabel_ms: Some(60_000),
        }
    );
    let stack = stack_of(&app, &[1]);
    app.motion.retarget(&Stack::empty(), &stack, Instant::now());
    app.refresh_due = true;
    app.stack.relabel_ms = None;
    assert_eq!(
        app.stack_state(),
        StackState {
            live: false,
            animating: true,
            refresh_due: true,
            relabel_ms: None,
        }
    );
}

/// A stack shown on a surface rewrites its labels on time: once the
/// minute its next label turns at has come, the turn asks for a layout,
/// and not a moment before. Without a surface the same minute asks for
/// nothing, so a hidden stack never wakes to relabel.
#[test]
fn a_shown_stack_asks_for_a_relabel_once_its_label_minute_comes() {
    let mut app = App::new(Config::default(), moving_look(Curve::EaseOut));
    app.refresh_due = false;
    app.stack.relabel_ms = Some(60_000);
    app.live = Some(LayerLive::inert());
    let shown = app.stack_state();
    assert!(
        !shown.asks(true, 59_999).relabel_due,
        "a shown stack relabelled before its minute"
    );
    assert!(
        shown.asks(true, 60_000).relabel_due,
        "a shown stack kept its old label at the minute"
    );
    assert!(
        shown.asks(false, 90_000).relabel_due,
        "a shown stack kept its old label past the minute"
    );
    app.destroy_live();
    assert!(
        !app.stack_state().asks(true, 90_000).relabel_due,
        "a stack with no surface asked to relabel"
    );
}

/// A card that appears under a resting pointer is entered, not pointed at:
/// nothing pauses and nothing lights until the pointer moves. A press there
/// still lands on what is under it.
#[test]
fn an_entered_stack_is_not_hovered_until_the_pointer_moves() {
    let mut app = app_with(&[]);
    (app.pointer_over, app.pointer_in) = (false, false);
    let (x, y) = body_point(&app);
    let hovered = |app: &App| {
        app.pending
            .iter()
            .any(|event| matches!(event, Event::Hover(true)))
    };

    app.pointer_enter(true, x as f64, y as f64);
    assert!(!hovered(&app), "the clocks keep running");
    assert_eq!(app.hover, None, "nothing lights");

    app.pointer_pressed(BTN_LEFT, 3, 0);
    assert_eq!(
        app.press.as_ref().map(|press| press.id),
        Some(1),
        "the press lands on the card"
    );
    app.pointer_released(BTN_LEFT, 0);
    assert!(!hovered(&app), "a press is not a move either");

    app.pointer_motion(x as f64, y as f64, 0);
    assert!(hovered(&app), "a move is");
    assert_eq!(app.hover, Some(Hit::Card(1, None)));

    app.pointer_left();
    app.pointer_enter(true, x as f64, y as f64);
    assert_eq!(app.hover, None, "leaving ends it until the next move");
}
