//! The repaint's tests: fills, borders, text ink, and the allocation
//! pin. Pixels use the seven-segment test font (stable across font
//! package updates); the integration tests cover the same states with
//! screenshots.

use std::collections::HashMap;

use ab_glyph::{FontArc, FontVec};
use scootui::paint::Canvas;
use scootui::text::Text;

use super::*;
use crate::bus::hints::Urgency;
use crate::config::Config;
use crate::look::Look;
use crate::model::expiry::Clock;
use crate::model::store::{Icon, Notification};
use crate::view::layout;

pub(crate) fn make_text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(scootui::testfont::build()).unwrap(),
    ))
}

pub(crate) fn note(id: u32, summary: &str, body: &str) -> Notification {
    Notification {
        id,
        app_name: "test".to_owned(),
        sender: ":1.1".to_owned(),
        icon: Icon::None,
        image: Icon::None,
        summary: summary.to_owned(),
        body: body.to_owned(),
        plain_body: body.to_owned(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        category: String::new(),
        desktop_entry: String::new(),
        transient: false,
        resident: false,
        keep_history: true,
        output: None,
        value: None,
        seq: u64::from(id),
        timeout_ms: Some(10_000),
        created_ms: 1_000,
        shown_ms: None,
        origin: Vec::new(),
        clock: Clock::waiting(),
    }
}

fn painted(stack: &layout::Stack, look: &Look) -> (Vec<u8>, u32, u32) {
    painted_with(stack, look, &Config::default())
}

fn painted_with(stack: &layout::Stack, look: &Look, config: &Config) -> (Vec<u8>, u32, u32) {
    let mut paint_text = make_text();
    let urgencies = HashMap::from([(1, Urgency::Normal)]);
    // Device pixels at scale 1: the buffer is the logical size.
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    let dims = (stack.width, stack.height);
    {
        let mut canvas = Canvas::new(&mut pixels, dims.0, dims.1).unwrap();
        paint(
            &mut canvas,
            &mut paint_text,
            stack,
            config,
            look,
            &urgencies,
            None,
            &HashMap::new(),
            None,
            Dev::UNIT,
            &mut crate::view::under::Flat::default().under(),
            None,
            false,
        );
    }
    (pixels, dims.0, dims.1)
}

fn at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let at = (y as usize * width as usize + x as usize) * 4;
    [pixels[at + 2], pixels[at + 1], pixels[at]]
}

/// `got` is `want` within one step per channel (blends round).
pub(crate) fn assert_near(got: [u8; 3], want: Color) {
    let close = |a: u8, b: u8| a.abs_diff(b) <= 1;
    assert!(
        close(got[0], want.r) && close(got[1], want.g) && close(got[2], want.b),
        "{got:?} is not {want:?}"
    );
}

#[test]
fn a_card_has_its_ring_fill_and_ink() {
    let font_text = make_text();
    let config = Config::default();
    let look = Look::default();
    let single = note(1, "Hello", "World");
    let stack = layout::layout(&[&single], &config, &font_text, look.font_size_px, 2_000);
    assert_eq!(stack.cards.len(), 1);
    let (pixels, width, height) = painted(&stack, &look);
    assert!(height > 0);
    // The top edge's middle is the ring: the ladder's hairline over the
    // surface.
    let ring = look.over_surface(look.ladder().hairline);
    assert_eq!(at(&pixels, width, width / 2, 0), [ring.r, ring.g, ring.b]);
    // The row under it is the fill's first row under the lit edge (the
    // default look is dark): the ring is one pixel. The fill is the card's
    // own stops, the app's color washed into the top.
    let card = &stack.cards[0];
    let inner = height - 2;
    let row = |y: u32| scootui::paint::row_color(card.fill.0, card.fill.1, y - 1, inner);
    // Sampled past the app-color wash (58% across), where the fill is alone.
    let x = width * 3 / 4;
    let lit = row(1).mix(WHITE, layout::EDGE_LIGHT_ALPHA);
    assert_near(at(&pixels, width, x, 1), lit);
    assert_near(at(&pixels, width, x, 2), row(2));
    assert_near(at(&pixels, width, x, 30), row(30));
    let foreground = look.theme.foreground;
    let row = card.summary[0].baseline as u32;
    let ink = (0..width).any(|x| {
        at(&pixels, width, x, row.saturating_sub(4)) == [foreground.r, foreground.g, foreground.b]
    });
    assert!(ink, "the summary draws foreground ink");
}

/// A look's `[state]` reaches the repaint: the ring is its hairline over
/// the surface, a quiet button's hover fill is its hover, and the first
/// button's fill is its selected step over the app accent ([card]
/// `app-accent = false`, so the accent is the look's own).
#[test]
fn a_look_state_ladder_paints_the_cards_ring_hover_and_first_button() {
    let font_text = make_text();
    let (look, notes) = crate::look::parse(
        "[colors]\nforeground = \"#ffffff\"\ndim = \"#808080\"\nsurface = \"#101010\"\n\
         accent = \"#0000ff\"\nhairline = \"#ff0000ff\"\n\
         state-hover = \"#00ff00ff\"\nstate-selected = \"#0000ffff\"\n\
         [card]\napp-accent = false\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    let config = Config::default();
    let single = note(1, "Hello", "World");
    let stack = layout::layout_styled(
        &[&single],
        &config,
        &font_text,
        look.font_size_px,
        2_000,
        &look,
        &crate::view::clock::Wall::utc(),
    );
    let card = &stack.cards[0];
    assert_eq!(card.inks.hover, Color::parse("#00ff00").unwrap());
    assert_eq!(card.primary.0, Color::parse("#0000ff").unwrap());
    let (pixels, width, _) = painted(&stack, &look);
    let ring = Color::parse("#ff0000").unwrap();
    assert_eq!(at(&pixels, width, width / 2, 0), [ring.r, ring.g, ring.b]);
}

/// The corner radius is the look's, unless the config file sets one: the
/// pixel 2 px in and 2 px down from the corner is inside the card at
/// radius 8 (the built-in) and the desktop behind it at radius 40.
#[test]
fn the_cards_radius_is_the_looks_unless_the_file_sets_one() {
    let font_text = make_text();
    let single = note(1, "Hello", "World");
    let corner = |look: &Look, file: Option<u32>| {
        let config = Config {
            radius: file,
            ..Config::default()
        };
        let stack = layout::layout(&[&single], &config, &font_text, look.font_size_px, 2_000);
        let (pixels, width, _) = painted_with(&stack, look, &config);
        pixels[(2 * width as usize + 2) * 4 + 3] > 128
    };
    let built_in = Look::default();
    let round = Look {
        radius: 40,
        ..Look::default()
    };
    assert!(corner(&built_in, None), "radius 8 reaches in by 5 px");
    assert!(
        !corner(&round, None),
        "the look's radius 40 cuts the corner"
    );
    assert!(corner(&round, Some(8)), "the file's key wins over the look");
    assert!(!corner(&built_in, Some(40)), "and over the built-in");
}

#[test]
fn urgency_colors_the_ring() {
    let font_text = make_text();
    let config = Config::default();
    let look = Look::default();
    let hairline = look.over_surface(look.ladder().hairline);
    for (urgency, ring) in [
        (Urgency::Low, hairline),
        (Urgency::Normal, hairline),
        (Urgency::Critical, look.theme.urgent),
    ] {
        let mut single = note(1, "Hello", "World");
        single.urgency = urgency;
        let stack = layout::layout(&[&single], &config, &font_text, look.font_size_px, 2_000);
        let mut urgencies = HashMap::new();
        urgencies.insert(1, urgency);
        let mut paint_text = make_text();
        let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
        {
            let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
            paint(
                &mut canvas,
                &mut paint_text,
                &stack,
                &config,
                &look,
                &urgencies,
                None,
                &HashMap::new(),
                None,
                Dev::UNIT,
                &mut crate::view::under::Flat::default().under(),
                None,
                false,
            );
        }
        assert_eq!(
            at(&pixels, stack.width, stack.width / 2, 0),
            [ring.r, ring.g, ring.b],
            "{urgency:?}"
        );
    }
}

/// The repaint allocates nothing after warm-up: layout once, paint
/// until the glyph cache holds every glyph, then count. Mutation-prove
/// by injecting a `format!` into the repaint path and watching this go
/// red (see the report). Linux-only, like the counting allocator behind
/// it (the crate never runs on a Mac).
#[cfg(target_os = "linux")]
#[test]
fn a_repaint_allocates_nothing_after_warm_up() {
    let font_text = make_text();
    let config = Config::default();
    let look = Look::default();
    let mut actions_note = note(1, "Hello", "World *bold* and more words to wrap around");
    actions_note.actions = vec![
        crate::bus::notify::Action {
            key: "open".to_owned(),
            label: "Open".to_owned(),
        },
        crate::bus::notify::Action {
            key: "dismiss".to_owned(),
            label: "Dismiss".to_owned(),
        },
    ];
    actions_note.value = Some(42);
    let stack = layout::layout(
        &[&actions_note],
        &config,
        &font_text,
        look.font_size_px,
        2_000,
    );
    let urgencies = HashMap::from([(1, Urgency::Normal)]);
    let mut paint_text = make_text();
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    // Warm up: layout-adjacent measures plus every glyph the paint
    // draws, including the pill and the second card state below.
    for _ in 0..3 {
        let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
        paint(
            &mut canvas,
            &mut paint_text,
            &stack,
            &config,
            &look,
            &urgencies,
            None,
            &HashMap::new(),
            None,
            Dev::UNIT,
            &mut crate::view::under::Flat::default().under(),
            None,
            false,
        );
    }
    let (_, allocs) = scootbg_mem::count_allocations(|| {
        let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
        paint(
            &mut canvas,
            &mut paint_text,
            &stack,
            &config,
            &look,
            &urgencies,
            None,
            &HashMap::new(),
            None,
            Dev::UNIT,
            &mut crate::view::under::Flat::default().under(),
            None,
            false,
        );
    });
    assert_eq!(allocs, 0, "a repaint allocates");
}

/// FNV-1a over `bytes`: a stable fingerprint of a painted buffer.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Seven notifications: three urgencies, a body, a progress bar and two
/// buttons on the newest, and more than `max_visible` for the "+N more"
/// pill.
pub(crate) fn busy_notes() -> Vec<Notification> {
    let mut notes: Vec<Notification> = (1..=7)
        .map(|id| {
            note(
                id,
                &format!("Card {id}"),
                "A body that wraps around a few times",
            )
        })
        .collect();
    notes[5].urgency = Urgency::Low;
    notes[6].urgency = Urgency::Critical;
    notes[6].value = Some(60);
    notes[6].actions = vec![
        crate::bus::notify::Action {
            key: "open".to_owned(),
            label: "Open".to_owned(),
        },
        crate::bus::notify::Action {
            key: "later".to_owned(),
            label: "Later".to_owned(),
        },
    ];
    notes
}

/// A busy stack painted under the default look, the newest card's first
/// button hovered.
fn default_look_stack() -> (Vec<u8>, u32, u32) {
    let config = Config::default();
    let look = Look::default();
    let notes = busy_notes();
    let live: Vec<&Notification> = notes.iter().collect();
    let font_text = make_text();
    let stack = layout::layout(&live, &config, &font_text, look.font_size_px, 2_000);
    assert!(stack.hidden > 0 && stack.cards.len() == 3);
    let urgencies = notes.iter().map(|n| (n.id, n.urgency)).collect();
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    {
        let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
        paint(
            &mut canvas,
            &mut make_text(),
            &stack,
            &config,
            &look,
            &urgencies,
            Some(Hit::Card(7, Some(Part::Button(0)))),
            &HashMap::new(),
            None,
            Dev::UNIT,
            &mut crate::view::under::Flat::default().under(),
            None,
            false,
        );
    }
    (pixels, stack.width, stack.height)
}

#[test]
fn the_default_look_paints_the_bytes_it_always_did() {
    let (pixels, width, height) = default_look_stack();
    // Recorded from the thesis card's first paint (the default look, which
    // opts into no depth or motion; the app wash and the lit edge are on): a
    // change here is a change to what every card paints, made on purpose.
    assert_eq!(
        fingerprint(&pixels),
        0x9872_2782_dbf9_d66f,
        "{width}x{height}"
    );
}

/// The pill is drawn at the cards' opacity: its fill and a card's fill
/// have the same alpha on a translucent look. Ringless (`border_px = 0`),
/// since a ring sits opaque under both fills.
#[test]
fn the_pill_takes_the_cards_opacity() {
    let font_text = make_text();
    let config = Config {
        border_px: 0,
        ..Config::default()
    };
    let look = Look {
        opacity: 0.5,
        ..Look::default()
    };
    let (a, b) = (note(1, "One", "x"), note(2, "Two", "y"));
    let stack = layout::layout(&[&a, &b], &config, &font_text, look.font_size_px, 2_000);
    let (pixels, width, _) = painted_with(&stack, &look, &config);
    let alpha = |x: u32, y: u32| pixels[(y as usize * width as usize + x as usize) * 4 + 3];
    let card = stack.cards[0].rect;
    // Past the app-color wash (58% across), where the fill is alone.
    let card_alpha = alpha(card.x + card.width - 30, card.y + card.height - 3);
    let pill = stack.pill.as_ref().expect("two cards have a pill").rect;
    // Just inside the ring at the top middle, above the label.
    let pill_alpha = alpha(pill.x + pill.width / 2, pill.y + 2);
    assert!(card_alpha < 255, "the card is translucent: {card_alpha}");
    assert_eq!(pill_alpha, card_alpha);
}

#[test]
fn the_tether_lights_the_source_cell_in_the_app_color() {
    let font_text = make_text();
    let config = Config::default();
    let look = Look::default();
    let single = note(1, "Hello", "World");
    let stack = layout::layout_with_tether(
        &[&single],
        &config,
        &font_text,
        look.font_size_px,
        2_000,
        &look,
        &crate::view::clock::Wall::utc(),
        Some(layout::Tether {
            card: 1,
            column: 2,
            columns: 3,
        }),
    );
    let (pixels, width, _) = painted(&stack, &look);
    let card = &stack.cards[0];
    let row = card.tether.as_ref().expect("the hovered card's tether");
    assert_eq!(row.lit, 1);
    let centre = |cell: &layout::Rect| {
        at(
            &pixels,
            width,
            cell.x + cell.width / 2,
            cell.y + cell.height / 2,
        )
    };
    assert_near(centre(&row.cells[0]), card.inks.tether);
    assert_near(centre(&row.cells[1]), card.accent.fill);
    assert_near(centre(&row.cells[2]), card.inks.tether);
    // At rest there is no row: the same card is shorter and the tether's
    // top is the meta line's own padding.
    let plain = layout::layout(&[&single], &config, &font_text, look.font_size_px, 2_000);
    assert!(plain.cards[0].tether.is_none());
    assert!(plain.cards[0].rect.height < card.rect.height);
}

/// A value card paints as the capsule: the ring's right is the accent at
/// half progress, its left the track, its hole the card's own fill, and the
/// card is one row high.
#[test]
fn a_capsule_paints_its_progress_ring() {
    let config = Config::default();
    let look = Look::default();
    let text = make_text();
    let mut build = note(1, "cargo build --release", "Compiling 212 of 336");
    build.value = Some(50);
    let stack = layout::layout(&[&build], &config, &text, look.font_size_px, 2_000);
    let card = &stack.cards[0];
    let capsule = card.capsule.expect("a capsule");
    let (pixels, width, height) = painted(&stack, &look);
    assert_eq!(height, card.rect.height, "one row, no body");
    let ring = capsule.ring;
    let y = ring.y + ring.height / 2;
    // Halfway: the arc covers the right side, the track the left.
    assert_near(
        at(&pixels, width, ring.x + ring.width - 1, y),
        look.theme.accent,
    );
    let hole = at(&pixels, width, ring.x + ring.width / 2, y);
    assert_near(at(&pixels, width, ring.x + 1, y), ring_track(&look, hole));
    // The hole is the card's fill, not the ring.
    let middle = at(&pixels, width, ring.x + ring.width / 2, y);
    assert_ne!(
        middle,
        [
            look.theme.accent.r,
            look.theme.accent.g,
            look.theme.accent.b
        ]
    );
    let track = ring_track(&look, middle);
    assert_ne!(middle, [track.r, track.g, track.b]);
}

/// At a full value the ring closes: the whole annulus is the accent, the
/// left included; at zero it is all track.
#[test]
fn a_full_ring_is_all_accent_and_an_empty_one_all_track() {
    let config = Config::default();
    let look = Look::default();
    let text = make_text();
    for value in [100, 0] {
        let mut build = note(1, "cargo build --release", "Compiling");
        build.value = Some(value);
        let stack = layout::layout(&[&build], &config, &text, look.font_size_px, 2_000);
        let ring = stack.cards[0].capsule.expect("a capsule").ring;
        let (pixels, width, _) = painted(&stack, &look);
        let y = ring.y + ring.height / 2;
        let want = if value == 100 {
            look.theme.accent
        } else {
            ring_track(&look, at(&pixels, width, ring.x + ring.width / 2, y))
        };
        assert_near(at(&pixels, width, ring.x + 1, y), want);
        assert_near(at(&pixels, width, ring.x + ring.width - 1, y), want);
    }
}

/// The ring's track over a card pixel of `under`.
fn ring_track(look: &Look, under: [u8; 3]) -> Color {
    let [r, g, b] = under;
    Color { r, g, b }.mix(look.theme.foreground, RING_TRACK_ALPHA)
}
