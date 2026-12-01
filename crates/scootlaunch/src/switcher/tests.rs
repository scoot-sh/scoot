//! The switcher UI: the model folding scoot's events, the strip's geometry
//! and scrolling, the click hit test, the feed's line parsing, and pixels
//! of the paint (the selected card's ring and lift).

use std::path::PathBuf;

use scoot_ipc::{Response, SwitcherState, SwitcherWindow, encode};
use scootui::color::Color;

use super::feed::{Feed, Read, parse};
use super::model::{
    CARD_H, CARD_W, Change, GAP, MAX_BARS, MAX_CARDS, Model, PAD, bars, card_origin, fit,
    panel_size, slot_at,
};
use super::paint::{Ctx, format_number, lifted, paint};
use crate::index::Entry;
use crate::look::Look;

fn window(id: u64, app_id: &str, title: &str) -> SwitcherWindow {
    SwitcherWindow {
        id,
        app_id: app_id.into(),
        title: title.into(),
        output: 1,
        workspace: 0,
        column: Some(id as usize - 1),
        columns: 3,
        floating: false,
        fullscreen: false,
        ring: "#ff0000".into(),
    }
}

fn opened(cycle: u64, ids: &[u64], selected: usize) -> SwitcherState {
    SwitcherState {
        cycle,
        open: true,
        visible: true,
        output: Some(1),
        output_name: Some("DP-1".into()),
        selected: Some(selected),
        selected_id: Some(ids[selected]),
        windows: Some(ids.iter().map(|&id| window(id, "foot", "zsh")).collect()),
        committed: None,
    }
}

fn step(cycle: u64, selected: usize, id: u64) -> SwitcherState {
    SwitcherState {
        cycle,
        open: true,
        visible: true,
        output: Some(1),
        output_name: Some("DP-1".into()),
        selected: Some(selected),
        selected_id: Some(id),
        windows: None,
        committed: None,
    }
}

fn closed(cycle: u64) -> SwitcherState {
    SwitcherState {
        cycle,
        open: false,
        visible: false,
        output: None,
        output_name: None,
        selected: None,
        selected_id: None,
        windows: None,
        committed: Some(2),
    }
}

fn entry(id: &str, name: &str, wm_class: Option<&str>) -> Entry {
    Entry {
        id: format!("{id}.desktop"),
        name: name.to_owned(),
        generic_name: None,
        comment: None,
        keywords: Vec::new(),
        icon: Some(id.to_owned()),
        exec: vec!["x".to_owned()],
        terminal: false,
        dbus_activatable: false,
        actions: Vec::new(),
        path: PathBuf::from("/usr/share/applications/x.desktop"),
        workdir: None,
        startup_wm_class: wm_class.map(str::to_owned),
        hidden: None,
        app: None,
    }
}

#[test]
fn an_open_draws_a_step_keeps_the_cards_and_a_close_hides() {
    let mut model = Model::default();
    assert_eq!(model.apply(opened(1, &[3, 2, 1], 1), &[]), Change::Draw);
    assert_eq!(model.cards.len(), 3);
    assert_eq!(model.selected, 1);
    assert_eq!(model.output_name.as_deref(), Some("DP-1"));
    assert_eq!(model.apply(step(1, 2, 1), &[]), Change::Draw);
    assert_eq!(model.cards.len(), 3, "a step keeps the list");
    assert_eq!(model.selected, 2);
    assert_eq!(model.apply(closed(1), &[]), Change::Hide);
    assert!(model.cards.is_empty());
    assert!(!model.shown());
    // A close while nothing is shown changes nothing.
    assert_eq!(model.apply(closed(1), &[]), Change::None);
}

#[test]
fn a_hidden_cycle_draws_nothing_until_it_is_visible() {
    let mut model = Model::default();
    let mut state = opened(4, &[2, 1], 1);
    state.visible = false;
    assert_eq!(model.apply(state, &[]), Change::None);
    assert_eq!(model.apply(step(4, 1, 1), &[]), Change::Draw);
    assert!(model.shown());
}

/// A step for a cycle this UI never saw the list of (a lost event, a UI
/// started late) shows nothing rather than another cycle's cards.
#[test]
fn a_step_of_an_unseen_cycle_shows_no_stale_cards() {
    let mut model = Model::default();
    model.apply(opened(1, &[3, 2, 1], 1), &[]);
    model.apply(closed(1), &[]);
    assert_eq!(model.apply(step(2, 0, 9), &[]), Change::None);
    assert!(model.cards.is_empty());
}

/// The selection follows the window id when a list arrives that moved
/// under it, and clamps when it is gone.
#[test]
fn the_selection_follows_its_window_and_clamps() {
    let mut model = Model::default();
    model.apply(opened(1, &[3, 2, 1], 2), &[]);
    let mut shrunk = opened(1, &[3, 1], 1);
    shrunk.selected_id = Some(1);
    model.apply(shrunk, &[]);
    assert_eq!(model.selected, 1);
    model.apply(step(1, 7, 99), &[]);
    assert_eq!(model.selected, 1, "clamped into range");
}

/// A card keys its color on the desktop id the app id names (the
/// launcher's rule), letters its tile from the app's name, and labels
/// itself with the title, else the app id, else "Untitled".
#[test]
fn a_card_reads_its_app_from_the_desktop_index() {
    let apps = [
        entry("org.mozilla.firefox", "Firefox", Some("firefox")),
        entry("foot", "Foot", None),
    ];
    let mut model = Model::default();
    let mut state = opened(1, &[1, 2, 3], 0);
    state.windows = Some(vec![
        window(1, "firefox", "News"),
        window(2, "foot", ""),
        window(3, "", "  "),
    ]);
    model.apply(state, &apps);
    let [firefox, foot, unknown] = &model.cards[..] else {
        panic!("three cards");
    };
    assert_eq!(firefox.app, "org.mozilla.firefox");
    assert_eq!(firefox.name, "Firefox");
    assert_eq!(firefox.label, "News");
    assert_eq!(firefox.icon.as_deref(), Some("org.mozilla.firefox"));
    assert_eq!(foot.label, "foot");
    assert_eq!(foot.name, "Foot");
    assert_eq!(unknown.label, "Untitled");
    assert_eq!(unknown.app, "");
    assert_eq!(firefox.ring, Some(Color { r: 255, g: 0, b: 0 }));
}

#[test]
fn many_windows_scroll_around_the_selection() {
    let ids: Vec<u64> = (1..=20).collect();
    let mut model = Model::default();
    model.apply(opened(1, &ids, 0), &[]);
    assert_eq!(model.window(99), 0..MAX_CARDS, "capped");
    model.apply(step(1, 10, 11), &[]);
    let range = model.window(99);
    assert_eq!(range.len(), MAX_CARDS);
    assert!(range.contains(&10));
    assert_eq!(range.start, 10 - MAX_CARDS / 2, "centered");
    model.apply(step(1, 19, 20), &[]);
    assert_eq!(model.window(99), 20 - MAX_CARDS..20, "held at the end");
    // A narrow output shows fewer, at least one.
    assert_eq!(model.window(1), 19..20);
    let few: Vec<u64> = (1..=3).collect();
    model.apply(opened(2, &few, 1), &[]);
    assert_eq!(model.window(99), 0..3);
}

#[test]
fn the_geometry_fits_the_output_and_hit_tests_the_cards() {
    assert_eq!(fit(0), 1);
    assert_eq!(panel_size(1), (2 * PAD + CARD_W, 2 * PAD + CARD_H));
    assert_eq!(panel_size(3).0, 2 * PAD + 3 * CARD_W + 2 * GAP);
    assert!(fit(1920) >= MAX_CARDS, "a 1080p output fits the cap");
    assert!(panel_size(fit(800)).0 <= 800, "never wider than its output");
    assert_eq!(card_origin(1), (PAD + CARD_W + GAP, PAD));
    assert_eq!(slot_at(PAD + 1, PAD + 1, 3), Some(0));
    assert_eq!(slot_at(PAD + CARD_W + 1, PAD + 5, 3), None, "the gap");
    assert_eq!(slot_at(PAD + CARD_W + GAP, PAD + 5, 3), Some(1));
    assert_eq!(slot_at(PAD + 2 * (CARD_W + GAP), PAD + CARD_H - 1, 2), None);
    assert_eq!(slot_at(PAD + 1, 0, 3), None, "above the cards");
    assert_eq!(slot_at(0, PAD + 1, 3), None, "the pad");
}

#[test]
fn the_position_strip_maps_wide_strips_onto_its_bars() {
    assert_eq!(bars(Some(0), 3), (3, Some(0)));
    assert_eq!(bars(Some(2), 3), (3, Some(2)));
    assert_eq!(bars(None, 4), (4, None), "floating");
    assert_eq!(
        bars(None, 0),
        (1, None),
        "an empty strip still draws one bar"
    );
    assert_eq!(bars(Some(0), 40), (MAX_BARS, Some(0)));
    assert_eq!(bars(Some(39), 40), (MAX_BARS, Some(MAX_BARS - 1)));
    assert_eq!(bars(Some(20), 40), (MAX_BARS, Some(4)));
    // A column past the strip (a race) clamps rather than panics.
    assert_eq!(bars(Some(9), 3), (3, Some(2)));
}

#[test]
fn the_feed_reads_switcher_lines_and_skips_the_rest() {
    let line = encode(&Response::Switcher(opened(1, &[2, 1], 1))).unwrap();
    match parse(&line) {
        Read::State(state) => assert_eq!(state.cycle, 1),
        other => panic!("a switcher state, got {other:?}"),
    }
    let other = encode(&Response::Locked { locked: false }).unwrap();
    assert_eq!(parse(&other), Read::Other);
    assert_eq!(parse("not json"), Read::Other);
}

/// A line longer than the reader's buffer, split by the socket inside a
/// multi-byte character, arrives whole: the half read before the split
/// waits as bytes for the rest instead of being dropped.
#[test]
fn a_line_split_inside_a_character_arrives_whole() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    let title = "é—".repeat(2000);
    let mut state = opened(7, &[2, 1], 1);
    state
        .windows
        .as_mut()
        .expect("an opened state lists windows")[0]
        .title = title.clone();
    // `encode` ends the line.
    let line = encode(&Response::Switcher(state)).unwrap().into_bytes();
    assert!(line.len() > 8 * 1024, "past the reader's buffer");
    // Inside a character, past the buffer: one byte into a two-byte `é`.
    let split = (8 * 1024..line.len())
        .find(|&at| std::str::from_utf8(&line[..at]).is_err())
        .expect("a split point inside a character");
    let (mut scoot, ours) = UnixStream::pair().expect("a socket pair");
    let mut feed = Feed::over(ours).expect("a feed");
    assert_eq!(feed.next().unwrap(), Read::Pending, "nothing sent yet");
    scoot.write_all(&line[..split]).unwrap();
    // Drained to `WouldBlock`, however many reads the half takes.
    for _ in 0..4 {
        assert_eq!(feed.next().unwrap(), Read::Pending);
    }
    scoot.write_all(&line[split..]).unwrap();
    match feed.next().unwrap() {
        Read::State(state) => {
            assert_eq!(state.cycle, 7);
            let windows = state.windows.expect("the list");
            assert_eq!(windows[0].title, title, "no byte of the title is lost");
        }
        other => panic!("a switcher state, got {other:?}"),
    }
    // The next line starts clean, and a line that is not UTF-8 is skipped.
    scoot.write_all(b"\xff\xfe\n").unwrap();
    assert_eq!(feed.next().unwrap(), Read::Other);
    drop(scoot);
    assert_eq!(feed.next().unwrap(), Read::Closed);
}

#[test]
fn numbers_format_without_allocating() {
    let mut buf = [0u8; 20];
    assert_eq!(format_number(0, &mut buf), "0");
    assert_eq!(format_number(12, &mut buf), "12");
    assert_eq!(format_number(usize::MAX, &mut buf), usize::MAX.to_string());
}

fn test_text(dir: &std::path::Path) -> scootui::text::Text {
    let path = dir.join("test.ttf");
    std::fs::write(&path, scootui::testfont::build()).expect("font");
    scootui::font::text(Some(&path), &[]).expect("text")
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> Color {
    let at = ((y * width + x) * 4) as usize;
    Color {
        r: pixels[at + 2],
        g: pixels[at + 1],
        b: pixels[at],
    }
}

/// The selected card is lifted off the panel and ringed in the color scoot
/// sent for its window; an unselected card is the panel.
#[test]
fn the_selected_card_is_lifted_and_ringed_in_its_windows_ring_color() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut text = test_text(dir.path());
    let mut icons = crate::icons::Cache::default();
    let mut look = Look::default();
    look.settle();
    let mut model = Model::default();
    let mut state = opened(1, &[1, 2], 1);
    state.windows = Some(vec![window(1, "foot", "one"), window(2, "foot", "two")]);
    model.apply(state, &[]);
    let (width, height) = panel_size(2);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let mut ctx = Ctx {
        look: &look,
        text: &mut text,
        icons: &mut icons,
        theme: "none",
        bases: &[],
    };
    paint(&mut pixels, (width, height), 1.0, &model, 0..2, &mut ctx);
    let (x1, y1) = card_origin(1);
    // The ring: the card's top edge, mid-way along, in the sent color.
    assert_eq!(
        pixel(&pixels, width, x1 + CARD_W / 2, y1),
        Color { r: 255, g: 0, b: 0 }
    );
    // Inside the selected card, past the wash's reach: the lifted fill.
    assert_eq!(
        pixel(&pixels, width, x1 + CARD_W - 6, y1 + CARD_H - 4),
        lifted(&look)
    );
    // The unselected card's same spot: the panel itself.
    let (x0, y0) = card_origin(0);
    assert_eq!(
        pixel(&pixels, width, x0 + CARD_W - 6, y0 + CARD_H - 4),
        look.surface
    );
}
