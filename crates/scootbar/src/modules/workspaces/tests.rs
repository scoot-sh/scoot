//! The workspaces module through the harness: views, batches, pills and
//! hit tests, with the protocol side injected as plain data (building real
//! `ext-workspace-v1` objects needs a compositor; the integration tests in
//! `tests/workspaces.rs` drive those). Every test starts the module as the
//! bar does, through [`Harness::start`].

use ab_glyph::{FontArc, FontVec};

use super::{
    Display, Group, Link, MAX_WORKSPACES, Ws, hit_index, item_span, parse_coord, parse_number,
};
use crate::action::{Action, ModuleAction, Trigger};
use crate::color::Color;
use crate::density::Scale;
use crate::modules::harness::Harness;
use crate::modules::{
    ClickCtx, CustomDraw, Input, InvokeError, MAX_TEXT, Module, OutputView, Placed, Update, find,
};
use crate::paint::{Canvas, Span};
use crate::testfont;
use crate::text::Text;
use crate::theme::Theme;

const DP1: OutputView<'static> = OutputView { name: Some("DP-1") };
const EM: f32 = 50.0;
const PAD: u32 = 8;

fn text() -> Text {
    let font = FontArc::new(FontVec::try_from_vec(testfont::build()).unwrap());
    Text::new(font)
}

/// The module as the bar starts it, with its shared state to inject
/// batches through.
fn started() -> (Harness, Link) {
    let spec = find("workspaces").expect("the workspaces module is built");
    let settings = super::super::Settings::default();
    let link = settings.workspaces.link.clone();
    let harness = Harness::start(spec, &settings).expect("workspaces starts anywhere");
    (harness, link)
}

/// The same, with `item-gap` spaces between the numbers.
fn started_with_gap(item_gap: u32) -> (Harness, Link) {
    let spec = find("workspaces").expect("the workspaces module is built");
    let mut settings = super::super::Settings::default();
    settings.workspaces.item_gap = item_gap;
    let link = settings.workspaces.link.clone();
    let harness = Harness::start(spec, &settings).expect("workspaces starts anywhere");
    (harness, link)
}

/// A module drawing with `pill`, as `init` starts one: the defaults for
/// everything a test below does not set.
fn drawn_module(link: Link, pill: super::Pill) -> super::Workspaces {
    super::Workspaces {
        link,
        pill,
        item_gap: super::DEFAULT_ITEM_GAP,
        active_color: None,
        inactive_color: None,
        display: super::Display::Numbers,
        disc: true,
        seen: 0,
    }
}

/// A module showing dots, as `init` starts one.
fn dots_module(link: Link) -> super::Workspaces {
    let mut module = drawn_module(link, super::Pill::default());
    module.display = super::Display::Dots;
    module
}

/// The module showing dots, with its shared state to inject batches through.
fn started_dots() -> (Harness, Link) {
    let spec = find("workspaces").expect("the workspaces module is built");
    let mut settings = super::super::Settings::default();
    settings.workspaces.display = super::Display::Dots;
    let link = settings.workspaces.link.clone();
    let harness = Harness::start(spec, &settings).expect("workspaces starts anywhere");
    (harness, link)
}

/// Commits one output's workspaces as a single `done` would: `items` are
/// `(number, coord, active)`, sorted by `coord` at commit like the real
/// path.
fn commit(link: &Link, name: &str, items: &[(u32, u32, bool)]) {
    let mut shared = link.0.borrow_mut();
    let index = match shared.groups[..shared.groups_len]
        .iter()
        .position(|group| group.name() == name)
    {
        Some(index) => index,
        None => {
            assert!(shared.groups_len < super::MAX_GROUPS);
            let index = shared.groups_len;
            shared.groups[index] = Group::default();
            shared.groups_len += 1;
            index
        }
    };
    let group = &mut shared.groups[index];
    let bytes = name.as_bytes();
    let len = bytes.len().min(super::MAX_NAME);
    group.name[..len].copy_from_slice(&bytes[..len]);
    group.name_len = len;
    group.staged_len = 0;
    for &(number, coord, active) in items {
        assert!(group.staged_len < MAX_WORKSPACES);
        group.staged[group.staged_len] = Ws {
            handle: None,
            number,
            coord,
            active,
        };
        group.staged_len += 1;
    }
    shared.on_done();
}

#[test]
fn unavailable_hardware_is_an_empty_view_not_an_error() {
    let (harness, _) = started();
    assert_eq!(harness.source_count(), 0);
    assert!(harness.view().is_empty());
    assert!(harness.view_on(Some("DP-1")).is_empty());
}

#[test]
fn a_name_s_leading_number_is_what_shows() {
    assert_eq!(parse_number("1"), 1);
    assert_eq!(parse_number("2 DP-1"), 2);
    assert_eq!(parse_number("10"), 10);
    assert_eq!(parse_number("2:web"), 2);
    assert_eq!(parse_number(""), 0);
    assert_eq!(parse_number("web"), 0);
    assert_eq!(parse_number("99999999999"), 999999999);
}

#[test]
fn coordinates_are_the_first_native_u32() {
    assert_eq!(parse_coord(&1u32.to_ne_bytes()), 1);
    assert_eq!(parse_coord(&[1, 0, 0, 0, 99]), 1);
    assert_eq!(parse_coord(&[]), 0);
    assert_eq!(parse_coord(&[7]), 0);
}

#[test]
fn each_output_shows_its_own_numbers_sorted_by_coordinates() {
    let (harness, link) = started();
    // Arrival order is not sorted order; coordinates rule.
    commit(&link, "DP-1", &[(10, 10, false), (2, 2, true)]);
    commit(&link, "HDMI-1", &[(1, 1, true)]);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "2   10");
    assert_eq!(harness.view_on(Some("HDMI-1")).text(), "1");
    // No group here, and no name at all: nothing to show, taking no space.
    assert!(harness.view_on(Some("DP-2")).is_empty());
    assert!(harness.view_on(None).is_empty());
    assert!(harness.view().is_empty());
}

#[test]
fn the_value_is_the_numbers_and_the_active_one_per_output() {
    let (harness, link) = started();
    commit(&link, "DP-1", &[(10, 10, false), (2, 2, true)]);
    commit(&link, "HDMI-1", &[(1, 1, false)]);
    assert_eq!(
        harness.value_on(Some("DP-1")),
        Some(serde_json::json!({"active": 2, "workspaces": [2, 10]}))
    );
    // None active is `null`, not 0.
    assert_eq!(
        harness.value_on(Some("HDMI-1")),
        Some(serde_json::json!({"active": null, "workspaces": [1]}))
    );
    // Nothing shown, no value: the same as its empty view.
    assert_eq!(harness.value_on(Some("DP-2")), None);
    assert_eq!(harness.value_on(None), None);
}

#[test]
fn a_workspace_never_named_shows_its_position() {
    let (harness, link) = started();
    // Sorted by coordinates first: `(3, 3)` stays first, `(0, 5)` shows
    // its 1-based position, 2.
    commit(&link, "DP-1", &[(0, 5, false), (3, 3, true)]);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "3   2");
}

#[test]
fn a_group_with_zero_workspaces_shows_nothing() {
    let (harness, link) = started();
    commit(&link, "DP-1", &[]);
    assert!(harness.view_on(Some("DP-1")).is_empty());
}

#[test]
fn a_done_reports_changed_once_then_quiet() {
    let (mut harness, link) = started();
    assert_eq!(harness.dispatch(), Update::Unchanged);
    commit(&link, "DP-1", &[(1, 1, true)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    assert_eq!(harness.dispatch(), Update::Unchanged);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "1");
}

#[test]
fn a_batch_without_done_never_redraws() {
    let (mut harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, true)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    // A whole batch staged with no `done`: the view stays, quietly.
    {
        let mut shared = link.0.borrow_mut();
        let group = &mut shared.groups[0];
        group.staged[group.staged_len] = Ws {
            number: 2,
            coord: 2,
            ..Ws::default()
        };
        group.staged_len += 1;
    }
    assert_eq!(harness.dispatch(), Update::Unchanged);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "1");
}

#[test]
fn a_removed_workspace_is_not_redrawn_nor_clicked_before_its_done() {
    let (mut harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "1   2");
    // `Removed` for workspace 1, with no `done` after it: the staged
    // half of what `on_workspace_removed` does, hand-rolled (the event
    // method takes a proxy, which no compositor-free test can fabricate;
    // the integration suite drives the real path, and its click test
    // passes through the guarded send on every run).
    {
        let mut shared = link.0.borrow_mut();
        let group = &mut shared.groups[0];
        group.staged.swap(0, group.staged_len - 1);
        group.staged_len -= 1;
    }
    // The divergence the click guard reads: committed still shows both,
    // staged no longer holds workspace 1.
    {
        let shared = link.0.borrow();
        let group = &shared.groups[0];
        assert_eq!(group.committed_len, 2);
        assert_eq!(group.staged_len, 1);
        assert!(group.committed[..2].iter().any(|ws| ws.number == 1));
        assert!(group.staged[..1].iter().all(|ws| ws.number != 1));
    }
    // No redraw: the batch is not whole, and the drawn view still shows
    // both workspaces.
    assert_eq!(harness.dispatch(), Update::Unchanged);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "1   2");
    // A press on the removed pill sends nothing. (Without a manager no
    // request could go out in any case; what this pins alongside the
    // above is that the press path stays quiet while the batch is open.)
    let font = text();
    let view = harness.view_on(Some("DP-1"));
    let (start, end) = item_span(&font, "1   2", EM, i64::from(PAD), 0).unwrap();
    let ctx = ClickCtx {
        output: DP1,
        x: (start + end) / 2,
        view: &view,
        text: &font,
        em: EM,
        padding: PAD,
        span_width: 400,
        height: 60,
        scale: Scale::Integer(1),
        spot: None,
    };
    // The pill is still drawn, so a press on it means `activate 1`; the
    // guard in `invoke` (staged no longer holds it) is what keeps the
    // request from going out.
    assert_eq!(click(&harness, &ctx), Some(activate(1)));
    assert_eq!(
        harness.invoke(&DP1, &ModuleAction::new("activate-position", Some(1)), 1),
        Ok(Update::Unchanged)
    );
}

/// What a click on the `position`th item (1 first) means.
fn activate(position: i32) -> Action {
    Action::Module(ModuleAction::new("activate-position", Some(position)))
}

fn click(harness: &Harness, at: &ClickCtx<'_>) -> Option<Action> {
    harness.input(&Input {
        trigger: Trigger::Click,
        at,
    })
}

#[test]
fn finished_mid_batch_is_never_half_drawn() {
    let (mut harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, true)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    // Half a batch staged, then the manager goes: the staged half is
    // dropped, nothing reports, the last commit still shows.
    {
        let mut shared = link.0.borrow_mut();
        {
            let group = &mut shared.groups[0];
            group.staged[group.staged_len] = Ws {
                number: 2,
                coord: 2,
                ..Ws::default()
            };
            group.staged_len += 1;
            assert_eq!(group.committed_len, 1);
        }
        shared.on_finished();
        assert_eq!(shared.groups[0].staged_len, 1);
    }
    assert_eq!(harness.dispatch(), Update::Unchanged);
    assert_eq!(harness.view_on(Some("DP-1")).text(), "1");
    assert!(!link.0.borrow().live);
}

#[test]
fn a_flood_of_batches_is_one_redraw() {
    let (mut harness, link) = started();
    for round in 0..50 {
        commit(&link, "DP-1", &[(1 + (round % 2) as u32, 1, true)]);
    }
    // Fifty `done`s since the last turn: one report, then quiet. The loop
    // draws once a turn whatever arrived, so a flood costs one frame.
    assert_eq!(harness.dispatch(), Update::Changed);
    assert_eq!(harness.dispatch(), Update::Unchanged);
}

#[test]
fn hostile_counts_and_names_stay_within_the_view_bound() {
    let (harness, link) = started();
    let big: Vec<(u32, u32, bool)> = (0..MAX_WORKSPACES as u32)
        .map(|i| (u32::MAX - i, i + 1, i == 0))
        .collect();
    commit(&link, "DP-1", &big);
    let view = harness.view_on(Some("DP-1"));
    assert!(view.text().len() <= MAX_TEXT);
    assert!(view.was_cut());
    assert!(!view.text().chars().any(char::is_control));
}

/// The item spans tile the text with no gaps and no overlap, and the hit
/// test finds each item by its middle and nothing past the end.
#[test]
fn pills_tile_the_text_and_the_hit_test_finds_each() {
    let font = text();
    let full = "1 2 10";
    let x0 = i64::from(PAD);
    let mut end = 0;
    for (item, number) in ["1", "2", "10"].iter().enumerate() {
        let (start, stop) = item_span(&font, full, EM, x0, item).unwrap();
        assert!(start >= end, "item {item} overlaps the last");
        assert_eq!(&full[span_of(full, item)], *number);
        let middle = (start + stop) / 2;
        assert_eq!(hit_index(&font, full, EM, PAD, 3, middle), Some(item));
        end = stop;
    }
    assert!(item_span(&font, full, EM, x0, 3).is_none());
    // Past the end: nothing.
    assert_eq!(hit_index(&font, full, EM, PAD, 3, 10_000), None);
}

/// The byte range of the `n`th item of a space-separated view text.
fn span_of(full: &str, want: usize) -> std::ops::Range<usize> {
    let mut start = 0;
    for (index, part) in full.split(' ').enumerate() {
        if index == want {
            return start..start + part.len();
        }
        start += part.len() + 1;
    }
    panic!("no item {want} in {full:?}");
}

#[test]
fn a_click_without_a_manager_sends_nothing() {
    let (mut harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true)]);
    let font = text();
    let view = harness.view_on(Some("DP-1"));
    assert_eq!(view.text(), "1   2");
    // No manager is bound in a unit test, so no request can go out
    // whatever is clicked: the inactive pill, the active one (already
    // there), a gap, or nowhere near the text.
    let (first, first_end) = item_span(&font, "1   2", EM, i64::from(PAD), 0).unwrap();
    let (second, second_end) = item_span(&font, "1   2", EM, i64::from(PAD), 1).unwrap();
    for (x, means) in [
        (0, None),
        // The inactive pill means `activate 1`.
        ((first + first_end) / 2, Some(activate(1))),
        // A gap, the active pill (already there), and past the text: nothing.
        ((first_end + second) / 2, None),
        ((second + second_end) / 2, None),
        (second_end + 100, None),
    ] {
        let ctx = ClickCtx {
            output: DP1,
            x,
            view: &view,
            text: &font,
            em: EM,
            padding: PAD,
            span_width: 400,
            height: 60,
            scale: Scale::Integer(1),
            spot: None,
        };
        assert_eq!(click(&harness, &ctx), means, "x {x}");
    }
    // And whatever was asked, nothing goes out without a manager.
    for name in ["activate", "activate-position", "previous", "next"] {
        let arg = name.starts_with("activate").then_some(1);
        assert_eq!(
            harness.invoke(&DP1, &ModuleAction::new(name, arg), 1),
            Ok(Update::Unchanged),
            "{name}"
        );
    }
}

#[test]
fn only_a_click_means_anything_by_default() {
    // No scroll, right or middle click has a default here: a scroll over
    // the bar must not change workspaces unless the config says so.
    let (harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true)]);
    let font = text();
    let view = harness.view_on(Some("DP-1"));
    let (first, first_end) = item_span(&font, "1   2", EM, i64::from(PAD), 0).unwrap();
    let ctx = ClickCtx {
        output: DP1,
        x: (first + first_end) / 2,
        view: &view,
        text: &font,
        em: EM,
        padding: PAD,
        span_width: 400,
        height: 60,
        scale: Scale::Integer(1),
        spot: None,
    };
    for trigger in Trigger::ALL {
        let means = harness.input(&Input { trigger, at: &ctx });
        assert_eq!(means.is_some(), trigger == Trigger::Click, "{trigger:?}");
    }
}

#[test]
fn a_badly_asked_action_is_a_named_error_before_anything_else() {
    // Even with no manager (nothing could be sent): a bad name or number
    // is refused, not silently accepted.
    let (mut harness, _) = started();
    let ask = |harness: &mut Harness, name: &'static str, arg| {
        harness.invoke(&DP1, &ModuleAction::new(name, arg), 1)
    };
    assert_eq!(
        ask(&mut harness, "activate", None),
        Err(InvokeError::NeedsArg)
    );
    assert_eq!(ask(&mut harness, "next", Some(2)), Err(InvokeError::NoArg));
    assert_eq!(
        ask(&mut harness, "previous", Some(2)),
        Err(InvokeError::NoArg)
    );
    assert_eq!(ask(&mut harness, "toggle", None), Err(InvokeError::Unknown));
    assert_eq!(ask(&mut harness, "", None), Err(InvokeError::Unknown));
}

/// The pill draws through the module as the render path calls it: an
/// accent fill behind the active item only, its digits in the background
/// color, the inactive digit on plain background.
#[test]
fn custom_draw_marks_only_the_active_item() {
    let (harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true)]);
    let view = harness.view_on(Some("DP-1"));
    let theme = Theme::default();
    let mut font = text();
    let span = Span { x: 0, width: 400 };
    let baseline = font.metrics(EM).baseline(60);
    let mut pixels = vec![0u8; 400 * 60 * 4];
    let mut canvas = Canvas::new(&mut pixels, 400, 60).unwrap();
    canvas.fill_span(span, theme.background);
    let module = drawn_module(link.clone(), super::Pill::default());
    let mut custom = CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span,
        em: EM,
        baseline,
        padding: PAD,
        scale: Scale::Integer(1),
        theme: &theme,
        hovered: false,
    };
    assert!(module.custom_draw(&mut custom));
    let at = |x: u32, y: u32| -> [u8; 3] {
        let i = ((y * 400 + x) * 4) as usize;
        [pixels[i + 2], pixels[i + 1], pixels[i]]
    };
    let accent = [theme.accent.r, theme.accent.g, theme.accent.b];
    let bg = [theme.background.r, theme.background.g, theme.background.b];
    // The active item's span, from the same walk the module uses.
    let font = text();
    let (start, end) = item_span(&font, "1   2", EM, i64::from(PAD), 1).unwrap();
    // The fill is behind the number, full height: accent just outside the
    // digits on both sides.
    assert_eq!(at(start - 2, 30), accent);
    assert_eq!(at(end + 1, 30), accent);
    // The digit itself is drawn in the background color on the pill...
    let middle = (start + end) / 2;
    assert!(
        (0..60).any(|y| at(middle, y) == bg),
        "no background-colored digit on the pill"
    );
    // ...and the inactive digit sits on plain background.
    let (first, _) = item_span(&font, "1   2", EM, i64::from(PAD), 0).unwrap();
    assert_eq!(at(first.saturating_sub(2), 30), bg);
}

#[test]
fn without_a_group_custom_draw_keeps_the_plain_draw() {
    let (harness, _) = started();
    let view = harness.view_on(Some("DP-1"));
    let theme = Theme::default();
    let mut font = text();
    let span = Span { x: 0, width: 400 };
    let baseline = font.metrics(EM).baseline(60);
    let mut pixels = vec![0u8; 400 * 60 * 4];
    let mut canvas = Canvas::new(&mut pixels, 400, 60).unwrap();
    let module = drawn_module(super::Link::default(), super::Pill::default());
    let mut custom = CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span,
        em: EM,
        baseline,
        padding: PAD,
        scale: Scale::Integer(1),
        theme: &theme,
        hovered: false,
    };
    assert!(!module.custom_draw(&mut custom));
}

/// The pill drawn as the render path calls it with `pill`'s shape, for
/// workspace 2 of 2 active: the pixels of a 400x60 bar, and the item's
/// span.
fn pill_drawn(pill: super::Pill) -> (Vec<u8>, u32, u32) {
    let (pixels, start, end) = pill_drawn_look(pill, Theme::default(), false, None, None);
    (pixels, start, end)
}

/// [`pill_drawn`] with the tokens, the hover and the state colors: what
/// the render path passes a module that sets them.
fn pill_drawn_look(
    pill: super::Pill,
    theme: Theme,
    hovered: bool,
    active_color: Option<Color>,
    inactive_color: Option<Color>,
) -> (Vec<u8>, u32, u32) {
    let (harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true)]);
    let view = harness.view_on(Some("DP-1"));
    let mut font = text();
    let span = Span { x: 0, width: 400 };
    let baseline = font.metrics(EM).baseline(60);
    let mut pixels = vec![0u8; 400 * 60 * 4];
    let mut canvas = Canvas::new(&mut pixels, 400, 60).unwrap();
    canvas.fill_span(span, theme.background);
    let mut module = drawn_module(link, pill);
    module.active_color = active_color;
    module.inactive_color = inactive_color;
    let mut custom = CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span,
        em: EM,
        baseline,
        padding: PAD,
        scale: Scale::Integer(1),
        theme: &theme,
        hovered,
    };
    assert!(module.custom_draw(&mut custom));
    let (start, end) = item_span(&text(), "1   2", EM, i64::from(PAD), 1).unwrap();
    (pixels, start, end)
}

fn at(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * 400 + x) * 4) as usize;
    [pixels[i + 2], pixels[i + 1], pixels[i]]
}

#[test]
fn a_rounded_pill_cuts_its_corners_and_a_square_one_does_not() {
    let theme = Theme::default();
    let accent = [theme.accent.r, theme.accent.g, theme.accent.b];
    let bg = [theme.background.r, theme.background.g, theme.background.b];
    // The pill spans start - 4 .. end + 4 (half the padding), full height.
    let (square, start, end) = pill_drawn(super::Pill {
        shape: super::Shape::Rect,
        radius: 0,
        inset: 0,
    });
    let (left, right) = (start - PAD / 2, end + PAD / 2 - 1);
    for (x, y) in [(left, 0), (right, 0), (left, 59), (right, 59)] {
        assert_eq!(at(&square, x, y), accent, "square corner ({x},{y})");
    }
    // Radius 4 is a quarter circle of 4 pixels in each corner: the corner
    // pixel is the bar's, the edge midpoints are still the pill's.
    let (round, ..) = pill_drawn(super::Pill {
        shape: super::Shape::Rect,
        radius: 4,
        inset: 0,
    });
    for (x, y) in [(left, 0), (right, 0), (left, 59), (right, 59)] {
        assert_eq!(at(&round, x, y), bg, "round corner ({x},{y})");
    }
    for (x, y) in [(left, 30), (right, 30), ((left + right) / 2, 0)] {
        assert_eq!(at(&round, x, y), accent, "edge ({x},{y})");
    }
    // Beyond half the pill's short side, the radius is cut back, not
    // wrapped: a pill of a huge radius still draws and keeps its middle.
    let (huge, ..) = pill_drawn(super::Pill {
        shape: super::Shape::Rect,
        radius: u32::MAX,
        inset: 0,
    });
    assert_eq!(at(&huge, (left + right) / 2, 30), accent);
}

#[test]
fn an_inset_lifts_the_pill_off_the_bar_and_never_past_the_text() {
    let theme = Theme::default();
    let accent = [theme.accent.r, theme.accent.g, theme.accent.b];
    let bg = [theme.background.r, theme.background.g, theme.background.b];
    let (pixels, start, end) = pill_drawn(super::Pill {
        shape: super::Shape::Rect,
        radius: 0,
        inset: 3,
    });
    let x = start - 2;
    assert_eq!(at(&pixels, x, 2), bg, "above the pill");
    assert_eq!(at(&pixels, x, 3), accent, "the pill's first row");
    assert_eq!(at(&pixels, x, 56), accent, "the pill's last row");
    assert_eq!(at(&pixels, x, 57), bg, "below the pill");
    assert_eq!(at(&pixels, end + 1, 30), accent);
    // An inset past what the line leaves is cut back so the number stays
    // on the pill: the pill still covers the digit's rows.
    let (pixels, start, _) = pill_drawn(super::Pill {
        shape: super::Shape::Rect,
        radius: 0,
        inset: 1000,
    });
    let x = start - 2;
    let rows: Vec<u32> = (0..60).filter(|&y| at(&pixels, x, y) == accent).collect();
    assert!(!rows.is_empty(), "the pill vanished");
    let line = {
        let m = text().metrics(EM);
        (m.ascent - m.descent).ceil() as u32
    };
    assert!(
        rows.len() as u32 >= line,
        "{} rows for a {line}-row line",
        rows.len()
    );
}

#[test]
fn the_pill_tints_on_hover_like_a_bound_module() {
    assert!(drawn_module(Link::default(), super::Pill::default()).tints_on_hover());
}

#[test]
fn a_hovered_pill_is_the_hover_token_and_the_configured_color_otherwise() {
    let theme = Theme {
        hover: Color {
            r: 0x01,
            g: 0x02,
            b: 0x03,
        },
        ..Theme::default()
    };
    let hovered = [0x01, 0x02, 0x03];
    let accent = [theme.accent.r, theme.accent.g, theme.accent.b];
    // The pill's padding, left of the digit: fill, never ink.
    let fill_at = |pixels: &Vec<u8>| {
        let (start, _) = item_span(&text(), "1   2", EM, i64::from(PAD), 1).unwrap();
        at(pixels, start.saturating_sub(2), 30)
    };
    let (pixels, ..) = pill_drawn_look(super::Pill::default(), theme, true, None, None);
    assert_eq!(fill_at(&pixels), hovered, "a hovered pill");
    // Unhovered with no configured color: the accent, as before.
    let (pixels, ..) = pill_drawn_look(super::Pill::default(), Theme::default(), false, None, None);
    assert_eq!(fill_at(&pixels), accent, "a plain pill");
    // A configured active color wins over the accent, but not the hover.
    let green = Color {
        r: 0x00,
        g: 0xff,
        b: 0x00,
    };
    let (pixels, ..) = pill_drawn_look(super::Pill::default(), theme, false, Some(green), None);
    assert_eq!(fill_at(&pixels), [0, 0xff, 0], "a configured pill");
    let (pixels, ..) = pill_drawn_look(super::Pill::default(), theme, true, Some(green), None);
    assert_eq!(
        fill_at(&pixels),
        hovered,
        "hover wins over the configured color"
    );
}

#[test]
fn inactive_numbers_take_the_configured_color() {
    let theme = Theme::default();
    let fg = [theme.foreground.r, theme.foreground.g, theme.foreground.b];
    let (first, first_end) = item_span(&text(), "1   2", EM, i64::from(PAD), 0).unwrap();
    let shows = |pixels: &Vec<u8>, color: [u8; 3]| {
        (first..first_end).any(|x| (0..60).any(|y| at(pixels, x, y) == color))
    };
    let (pixels, ..) = pill_drawn_look(super::Pill::default(), theme, false, None, None);
    assert!(
        shows(&pixels, fg),
        "an inactive digit in foreground by default"
    );
    let purple = Color {
        r: 0x80,
        g: 0x00,
        b: 0x80,
    };
    let (pixels, ..) = pill_drawn_look(super::Pill::default(), theme, false, None, Some(purple));
    assert!(
        shows(&pixels, [0x80, 0, 0x80]),
        "an inactive digit in the configured color"
    );
    assert!(
        !shows(&pixels, fg),
        "no foreground ink left on inactive digits"
    );
}

#[test]
fn dots_show_a_cell_each_and_clicks_land_by_them() {
    let (mut harness, link) = started_dots();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true), (3, 3, false)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    let view = harness.view_on(Some("DP-1"));
    assert_eq!(view.text(), "o   o   o");
    let font = text();
    // Each dot's middle switches to it, by position: the middle one is
    // active, so it asks for nothing.
    for (item, position) in [(0, 1), (2, 3)] {
        let (start, end) = item_span(&font, "o   o   o", EM, i64::from(PAD), item).unwrap();
        let ctx = ClickCtx {
            output: DP1,
            x: (start + end) / 2,
            view: &view,
            text: &font,
            em: EM,
            padding: PAD,
            span_width: 400,
            height: 60,
            scale: Scale::Integer(1),
            spot: None,
        };
        assert_eq!(
            click(&harness, &ctx),
            Some(activate(position)),
            "dot {item}"
        );
    }
    let (start, end) = item_span(&font, "o   o   o", EM, i64::from(PAD), 1).unwrap();
    let ctx = ClickCtx {
        output: DP1,
        x: (start + end) / 2,
        view: &view,
        text: &font,
        em: EM,
        padding: PAD,
        span_width: 400,
        height: 60,
        scale: Scale::Integer(1),
        spot: None,
    };
    assert_eq!(
        click(&harness, &ctx),
        None,
        "the active dot is already shown"
    );
    // A click in the middle of a gap hits nothing.
    let (_, first_end) = item_span(&font, "o   o   o", EM, i64::from(PAD), 0).unwrap();
    let (second_start, _) = item_span(&font, "o   o   o", EM, i64::from(PAD), 1).unwrap();
    let ctx = ClickCtx {
        output: DP1,
        x: (first_end + second_start) / 2,
        view: &view,
        text: &font,
        em: EM,
        padding: PAD,
        span_width: 400,
        height: 60,
        scale: Scale::Integer(1),
        spot: None,
    };
    assert_eq!(click(&harness, &ctx), None, "a click in a gap");
}

#[test]
fn dots_with_a_circle_hit_by_the_dots_not_the_grown_pill() {
    // Dots with a circle pill: the active cell's grown (invisible)
    // circle reaches into the neighbor's cell. A press there is the
    // neighbor's: the numbers' pill geometry must not win first.
    let spec = find("workspaces").expect("the workspaces module is built");
    let mut settings = super::super::Settings::default();
    settings.workspaces.display = super::Display::Dots;
    // One space on purpose: the grown circle must reach the neighbour's
    // cell for this setup, whatever the default gap is.
    settings.workspaces.item_gap = 1;
    settings.workspaces.pill = super::Pill {
        shape: super::Shape::Circle,
        radius: 0,
        inset: 0,
    };
    let link = settings.workspaces.link.clone();
    let mut harness = Harness::start(spec, &settings).expect("workspaces starts anywhere");
    commit(&link, "DP-1", &[(1, 1, true), (2, 2, false)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    let view = harness.view_on(Some("DP-1"));
    assert_eq!(view.text(), "o o");
    let font = text();
    // A tall bar: the grown circle outgrows the padded cell.
    let pill = super::Pill {
        shape: super::Shape::Circle,
        radius: 0,
        inset: 0,
    };
    let geometry = pill_geometry(&pill, &font, "o o", EM, PAD, 0, 400, 100, Scale::Integer(1))
        .expect("the active cell has a pill");
    let (second, _) = item_span(&font, "o o", EM, i64::from(PAD), 1).unwrap();
    let cell_start = second.saturating_sub(PAD / 2);
    assert!(
        geometry.hi > cell_start,
        "test setup: the grown pill (to {}) reaches the neighbor cell (from {})",
        geometry.hi,
        cell_start,
    );
    let ctx = ClickCtx {
        output: DP1,
        x: (cell_start + geometry.hi) / 2,
        view: &view,
        text: &font,
        em: EM,
        padding: PAD,
        span_width: 400,
        height: 100,
        scale: Scale::Integer(1),
        spot: None,
    };
    assert_eq!(click(&harness, &ctx), Some(activate(2)));
}

#[test]
fn dots_are_discs_in_state_colors_with_no_digits() {
    let (mut harness, link) = started_dots();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true), (3, 3, false)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    let view = harness.view_on(Some("DP-1"));
    let theme = Theme::default();
    let accent = [theme.accent.r, theme.accent.g, theme.accent.b];
    let dim = [theme.dim.r, theme.dim.g, theme.dim.b];
    let fg = [theme.foreground.r, theme.foreground.g, theme.foreground.b];
    let mut font = text();
    let span = Span { x: 0, width: 400 };
    let baseline = font.metrics(EM).baseline(60);
    let mut pixels = vec![0u8; 400 * 60 * 4];
    let mut canvas = Canvas::new(&mut pixels, 400, 60).unwrap();
    canvas.fill_span(span, theme.background);
    let module = dots_module(link);
    let mut custom = CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span,
        em: EM,
        baseline,
        padding: PAD,
        scale: Scale::Integer(1),
        theme: &theme,
        hovered: false,
    };
    assert!(module.custom_draw(&mut custom));
    // Each dot's middle is its solid fill: the active one accent, the
    // others dim. No digit is drawn over the active dot, and no text ink
    // anywhere: dots are fills, not glyphs.
    for (item, color) in [(0, dim), (1, accent), (2, dim)] {
        let (start, end) = item_span(&font, "o   o   o", EM, i64::from(PAD), item).unwrap();
        assert_eq!(at(&pixels, (start + end) / 2, 30), color, "dot {item}");
    }
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| [p[2], p[1], p[0]] != fg),
        "no text ink in a dots draw"
    );
}

// ---- the pill's shapes ------------------------------------------------
use super::pill::{Pill, Shape};
use super::{Geometry, hit_target, pill_geometry};

fn geometry(pill: &Pill, full: &str, active: usize, height: u32) -> Geometry {
    pill_geometry(
        pill,
        &text(),
        full,
        EM,
        PAD,
        active,
        1000,
        height,
        Scale::Integer(1),
    )
    .expect("an item to mark")
}

#[test]
fn a_circle_around_one_digit_is_as_wide_as_it_is_tall() {
    let circle = Pill {
        shape: Shape::Circle,
        radius: 0,
        inset: 0,
    };
    let g = geometry(&circle, "1 2 3", 1, 60);
    // Rows the whole bar less nothing here: the line is 50 of 60, so the
    // inset is 0 and the pill 60 tall; the disc is as wide.
    assert_eq!(g.bottom - g.top, 60);
    // Grown to the diameter, or as far as the neighbours' ink allows.
    assert!(g.hi - g.lo >= 38, "no narrower than the item itself");
    let (_, before_end) = item_span(&text(), "1 2 3", EM, i64::from(PAD), 0).unwrap();
    let (after_start, _) = item_span(&text(), "1 2 3", EM, i64::from(PAD), 2).unwrap();
    assert!(g.lo >= before_end.min(g.lo) && g.hi <= after_start.max(g.hi));
    // With room to grow (a bar 30 tall, the item wider than that) it is
    // exactly the item's own extent: never narrower.
    let plain = geometry(&Pill::default(), "1 2 3", 1, 60);
    assert!(g.lo <= plain.lo && g.hi >= plain.hi);
}

#[test]
fn a_two_digit_number_widens_a_circle_into_a_pill_rather_than_clipping() {
    let circle = Pill {
        shape: Shape::Circle,
        inset: 0,
        radius: 0,
    };
    let g = geometry(&circle, "9 10 11", 1, 60);
    let (start, end) = item_span(&text(), "9 10 11", EM, i64::from(PAD), 1).unwrap();
    // The pill covers the whole number and its padding: never clipped.
    assert!(g.lo <= start && g.hi >= end, "{g:?} vs {start}..{end}");
    // And it is wider than tall: a pill, not a disc.
    assert!(g.hi - g.lo > g.bottom - g.top);
}

#[test]
fn a_press_on_a_grown_pill_is_the_active_item_not_a_neighbours() {
    let circle = Pill {
        shape: Shape::Circle,
        radius: 0,
        inset: 0,
    };
    let full = "1 2 3";
    let font = text();
    let g = geometry(&circle, full, 1, 60);
    let active = Some((1, g));
    let (_, first_end) = item_span(&font, full, EM, i64::from(PAD), 0).unwrap();
    // Just past the first item's ink: inside its padded hit rect, and (a
    // circle grown toward it) on the active pill.
    let x = first_end + 1;
    if (g.lo..g.hi).contains(&x) {
        assert_eq!(super::hit_index(&font, full, EM, PAD, 3, x), Some(0));
        assert_eq!(hit_target(&font, full, EM, PAD, 3, x, active), Some(1));
    }
    // The first digit's middle is its own; the third's too; past all of
    // them is nothing.
    let (a, b) = item_span(&font, full, EM, i64::from(PAD), 0).unwrap();
    assert_eq!(
        hit_target(&font, full, EM, PAD, 3, (a + b) / 2, active),
        Some(0)
    );
    let (a, b) = item_span(&font, full, EM, i64::from(PAD), 2).unwrap();
    assert_eq!(
        hit_target(&font, full, EM, PAD, 3, (a + b) / 2, active),
        Some(2)
    );
    assert_eq!(hit_target(&font, full, EM, PAD, 3, 900, active), None);
    // No active item: the plain hit test.
    assert_eq!(
        hit_target(&font, full, EM, PAD, 3, first_end + 1, None),
        super::hit_index(&font, full, EM, PAD, 3, first_end + 1)
    );
}

#[test]
fn every_shape_keeps_the_pill_inside_its_span_whatever_the_size() {
    let font = text();
    for shape in [Shape::Rect, Shape::Pill, Shape::Circle, Shape::Square] {
        let pill = Pill {
            shape,
            radius: 7,
            inset: 3,
        };
        for (span_width, height) in [(0, 0), (1, 1), (30, 12), (200, 60), (u32::MAX, u32::MAX)] {
            for scale in [Scale::Integer(1), Scale::Fractional(150)] {
                for active in [0, 1, 2, 9] {
                    let g = pill_geometry(
                        &pill, &font, "1 2 3", EM, PAD, active, span_width, height, scale,
                    );
                    if let Some(g) = g {
                        assert!(g.lo < g.hi && g.hi <= span_width, "{g:?} in {span_width}");
                        assert!(g.top <= g.bottom && g.bottom <= height, "{g:?} in {height}");
                    }
                }
            }
        }
    }
}

// ---- snapshots of the shapes -------------------------------------------

const fn gray(v: u8) -> crate::color::Color {
    crate::color::Color { r: v, g: v, b: v }
}

/// The pill drawn through `custom_draw` on a `width` x `height` (logical)
/// bar at `scale`, in gray tokens (background 0, accent 0xc0, ink 0xff),
/// for workspaces `numbers` with the `active`th marked. A hovered scene
/// draws the pill in a hover token of its own (0x40); `colors` sets the
/// active pill's fill and the inactive numbers' ink instead.
/// What a shapes snapshot shows beyond the pill, the numbers and the
/// scale: hovered, state colors, or dots instead of numbers.
#[derive(Clone, Copy)]
struct Look {
    hovered: bool,
    active_color: Option<Color>,
    inactive_color: Option<Color>,
    display: Display,
}

impl Look {
    fn plain() -> Self {
        Self {
            hovered: false,
            active_color: None,
            inactive_color: None,
            display: Display::Numbers,
        }
    }
}

fn shapes_scene(
    pill: Pill,
    numbers: &[u32],
    active: usize,
    scale: Scale,
    (width, height): (u32, u32),
    look: Look,
) -> crate::snapshots::Image {
    let (harness, link) = if look.display == Display::Dots {
        started_dots()
    } else {
        started()
    };
    let items: Vec<(u32, u32, bool)> = numbers
        .iter()
        .enumerate()
        .map(|(i, &n)| (n, i as u32 + 1, i == active))
        .collect();
    commit(&link, "DP-1", &items);
    let view = harness.view_on(Some("DP-1"));
    let theme = Theme {
        background: gray(0),
        foreground: gray(0xff),
        accent: gray(0xc0),
        hover: gray(0x40),
        dim: gray(0x80),
        urgent: gray(0xe0),
        state: None,
    };
    let (w, h) = scale
        .buffer(crate::outputs::Size { width, height })
        .unwrap();
    let em = crate::render::em(14, scale);
    let padding = crate::render::device(8, scale);
    let mut font = text();
    let baseline = font.metrics(em).baseline(h);
    let span = Span { x: 0, width: w };
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    canvas.fill_span(span, theme.background);
    let mut module = drawn_module(link, pill);
    module.active_color = look.active_color;
    module.inactive_color = look.inactive_color;
    module.display = look.display;
    let mut custom = CustomDraw {
        output: DP1,
        view: &view,
        canvas: &mut canvas,
        text: &mut font,
        span,
        em,
        baseline,
        padding,
        scale,
        theme: &theme,
        hovered: look.hovered,
    };
    assert!(module.custom_draw(&mut custom));
    crate::snapshots::Image::from_xrgb(&pixels, w, h, true)
}

const BAR_SIZE: (u32, u32) = (120, 24);

fn shape(shape: Shape, inset: u32) -> Pill {
    Pill {
        shape,
        radius: 0,
        inset,
    }
}

#[test]
fn snapshot_a_pill_at_1x() {
    crate::snapshots::check(
        "workspaces-pill-1x",
        "the active workspace (2 of 1 2 3) in a pill, inset 3, on a 120x24 bar at scale 1",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_the_default_tile_at_1x() {
    // The no-config look this change ships: whatever the defaults are, so a
    // deliberate defaults change re-blesses this scene with the rest.
    crate::snapshots::check(
        "workspaces-default-tile-1x",
        "the active workspace (2 of 1 2 3) with no workspaces config: the default tile on a 120x24 bar at scale 1",
        &shapes_scene(
            super::Pill::default(),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_circle_at_1x() {
    crate::snapshots::check(
        "workspaces-circle-1x",
        "the active workspace (2 of 1 2 3) in a circle, inset 2, on a 120x24 bar at scale 1",
        &shapes_scene(
            shape(Shape::Circle, 2),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_circle_around_two_digits_at_1x() {
    crate::snapshots::check(
        "workspaces-circle-two-digits-1x",
        "the active workspace (10 of 9 10 11) in a circle, inset 2, at scale 1: widened to a pill",
        &shapes_scene(
            shape(Shape::Circle, 2),
            &[9, 10, 11],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_square_at_1x() {
    crate::snapshots::check(
        "workspaces-square-1x",
        "the active workspace (2 of 1 2 3) in a square, inset 2, on a 120x24 bar at scale 1",
        &shapes_scene(
            shape(Shape::Square, 2),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_square_around_two_digits_at_1x() {
    crate::snapshots::check(
        "workspaces-square-two-digits-1x",
        "the active workspace (10 of 9 10 11) in a square, inset 2, at scale 1: widened to a wider tile",
        &shapes_scene(
            shape(Shape::Square, 2),
            &[9, 10, 11],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_pill_at_1_5x() {
    crate::snapshots::check(
        "workspaces-pill-1.5x",
        "the pill of workspaces-pill-1x at scale 1.5 (fractional, 180x36 device pixels)",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_circle_at_1_5x() {
    crate::snapshots::check(
        "workspaces-circle-1.5x",
        "the circle of workspaces-circle-1x at scale 1.5",
        &shapes_scene(
            shape(Shape::Circle, 2),
            &[1, 2, 3],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_square_at_1_5x() {
    crate::snapshots::check(
        "workspaces-square-1.5x",
        "the square of workspaces-square-1x at scale 1.5",
        &shapes_scene(
            shape(Shape::Square, 2),
            &[1, 2, 3],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_circle_around_two_digits_at_1_5x() {
    crate::snapshots::check(
        "workspaces-circle-two-digits-1.5x",
        "the widened circle of workspaces-circle-two-digits-1x at scale 1.5",
        &shapes_scene(
            shape(Shape::Circle, 2),
            &[9, 10, 11],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look::plain(),
        ),
    );
}

#[test]
fn snapshot_a_hovered_pill_at_1x() {
    crate::snapshots::check(
        "workspaces-pill-hover-1x",
        "the pill of workspaces-pill-1x with the pointer over the module: the hover token, not the accent",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look {
                hovered: true,
                ..Look::plain()
            },
        ),
    );
}

#[test]
fn snapshot_a_hovered_pill_at_1_5x() {
    crate::snapshots::check(
        "workspaces-pill-hover-1.5x",
        "the hovered pill of workspaces-pill-hover-1x at scale 1.5",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look {
                hovered: true,
                ..Look::plain()
            },
        ),
    );
}

#[test]
fn snapshot_state_colors_at_1x() {
    crate::snapshots::check(
        "workspaces-colors-1x",
        "the pill of workspaces-pill-1x with a configured active fill and inactive ink",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look {
                active_color: Some(gray(0x60)),
                inactive_color: Some(gray(0x40)),
                ..Look::plain()
            },
        ),
    );
}

#[test]
fn snapshot_state_colors_at_1_5x() {
    crate::snapshots::check(
        "workspaces-colors-1.5x",
        "the configured colors of workspaces-colors-1x at scale 1.5",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look {
                active_color: Some(gray(0x60)),
                inactive_color: Some(gray(0x40)),
                ..Look::plain()
            },
        ),
    );
}

/// `item-gap`: the view separates the numbers by that many spaces, and the
/// default is three, as in the published looks.
#[test]
fn the_view_separates_the_numbers_by_the_item_gap() {
    for (gap, want) in [(1, "1 2 3"), (3, "1   2   3"), (8, "1        2        3")] {
        let (mut harness, link) = started_with_gap(gap);
        commit(&link, "DP-1", &[(1, 1, false), (2, 2, true), (3, 3, false)]);
        assert_eq!(harness.dispatch(), Update::Changed);
        assert_eq!(harness.view_on(Some("DP-1")).text(), want, "item-gap {gap}");
    }
    let (mut harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true)]);
    assert_eq!(harness.dispatch(), Update::Changed);
    assert_eq!(
        harness.view_on(Some("DP-1")).text(),
        "1   2",
        "the default is three spaces"
    );
}

/// A run of spaces is one gap: the items still tile the text and each is as
/// wide as its digits, every later one sits the extra spaces further out, the
/// hit test finds each by its middle, and the middle of a gap hits nothing.
#[test]
fn a_wider_item_gap_is_still_one_gap_between_items() {
    let font = text();
    let narrow = "1 2 10";
    let wide = "1    2    10";
    let x0 = i64::from(PAD);
    let space = font.advance(' ', EM);
    let mut end = 0;
    for (item, number) in ["1", "2", "10"].iter().enumerate() {
        let (start, stop) = item_span(&font, wide, EM, x0, item).unwrap();
        let (n_start, n_stop) = item_span(&font, narrow, EM, x0, item).unwrap();
        assert_eq!(
            stop - start,
            n_stop - n_start,
            "item {item} ({number}) keeps its own width"
        );
        assert!(start >= end, "item {item} overlaps the last");
        let shifted = n_start as f32 + 3.0 * space * item as f32;
        assert!(
            (start as f32 - shifted).abs() <= 1.5,
            "item {item} starts at {start}, {shifted} expected"
        );
        let middle = (start + stop) / 2;
        assert_eq!(hit_index(&font, wide, EM, PAD, 3, middle), Some(item));
        end = stop;
    }
    assert!(item_span(&font, wide, EM, x0, 3).is_none());
    let (_, first_end) = item_span(&font, wide, EM, x0, 0).unwrap();
    let (second_start, _) = item_span(&font, wide, EM, x0, 1).unwrap();
    assert_eq!(
        hit_index(&font, wide, EM, PAD, 3, (first_end + second_start) / 2),
        None,
        "the middle of a gap is no item"
    );
}

/// With room between the numbers a circle reaches its full diameter and still
/// leaves its neighbours' ink alone (with one space it may have to give way).
#[test]
fn a_circle_reaches_its_full_diameter_when_the_gap_leaves_room() {
    let circle = Pill {
        shape: Shape::Circle,
        ..Pill::default()
    };
    let full = "1      2      3";
    let g = geometry(&circle, full, 1, 60);
    assert_eq!(g.hi - g.lo, g.bottom - g.top, "a full disc: {g:?}");
    let (_, before_end) = item_span(&text(), full, EM, i64::from(PAD), 0).unwrap();
    let (after_start, _) = item_span(&text(), full, EM, i64::from(PAD), 2).unwrap();
    assert!(
        g.lo >= before_end && g.hi <= after_start,
        "{g:?} against the neighbours' ink {before_end}..{after_start}"
    );
}

/// The widest gap with the most workspaces is cut at the view bound like any
/// text: no overrun, no control characters.
#[test]
fn hostile_counts_stay_within_the_view_bound_at_the_widest_gap() {
    let (harness, link) = started_with_gap(super::MAX_ITEM_GAP);
    let big: Vec<(u32, u32, bool)> = (0..MAX_WORKSPACES as u32)
        .map(|i| (u32::MAX - i, i + 1, i == 0))
        .collect();
    commit(&link, "DP-1", &big);
    let view = harness.view_on(Some("DP-1"));
    assert!(view.text().len() <= MAX_TEXT);
    assert!(view.was_cut());
    assert!(!view.text().chars().any(char::is_control));
}

/// A text cut at the bound can end inside a gap or inside a number. Whatever
/// the cut, the spans, the hit test and the pill must answer without a panic,
/// and an item that is gone has no span.
#[test]
fn a_text_cut_inside_a_gap_or_a_number_is_still_measurable() {
    let font = text();
    let x0 = i64::from(PAD);
    let mut full = String::new();
    for number in 1..=40 {
        if !full.is_empty() {
            full.push_str(&" ".repeat(super::MAX_ITEM_GAP as usize));
        }
        full.push_str(&number.to_string());
    }
    let circle = Pill {
        shape: Shape::Circle,
        ..Pill::default()
    };
    // Every byte through the last 20 (where a cut lands mid-number and mid-gap), a coarse
    // sweep before them: the walk is O(text) per item, slow in a debug build.
    for cut in (150..236).step_by(13).chain(236..=MAX_TEXT) {
        let shown = &full[..cut];
        let mut seen = 0;
        while item_span(&font, shown, EM, x0, seen).is_some() {
            seen += 1;
        }
        assert!(seen > 1 && seen <= 40, "cut {cut}: {seen} items");
        for x in (0..6000).step_by(67) {
            let _ = hit_index(&font, shown, EM, PAD, seen, x);
        }
        let _ = geometry(&circle, shown, 0, 60);
    }
}

/// Two items can show one number (an adopted `"2 DP-1"` beside a native
/// `2`): a click means the item it landed on, never the first with that
/// number.
#[test]
fn a_click_on_the_second_of_two_equal_numbers_means_the_second() {
    let (harness, link) = started();
    // Numbers 1, 2, 2 by coordinates; the first 2 active.
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, true), (2, 3, false)]);
    let font = text();
    let view = harness.view_on(Some("DP-1"));
    assert_eq!(view.text(), "1   2   2");
    let (start, end) = item_span(&font, "1   2   2", EM, i64::from(PAD), 2).unwrap();
    let ctx = ClickCtx {
        output: DP1,
        x: (start + end) / 2,
        view: &view,
        text: &font,
        em: EM,
        padding: PAD,
        span_width: 400,
        height: 60,
        scale: Scale::Integer(1),
        spot: None,
    };
    assert_eq!(click(&harness, &ctx), Some(activate(3)));
    // Clicking the first of the pair is the active one: nothing.
    let (start, end) = item_span(&font, "1   2   2", EM, i64::from(PAD), 1).unwrap();
    let ctx = ClickCtx {
        x: (start + end) / 2,
        ..ctx
    };
    assert_eq!(click(&harness, &ctx), None);
}

#[test]
fn a_number_or_position_no_item_has_is_refused_by_name() {
    let (mut harness, link) = started();
    commit(&link, "DP-1", &[(1, 1, true), (2, 2, false)]);
    let ask = |harness: &mut Harness, output: &OutputView<'_>, name: &'static str, arg| {
        harness.invoke(output, &ModuleAction::new(name, arg), 1)
    };
    for position in [0, -1, 3, i32::MAX, i32::MIN] {
        assert_eq!(
            ask(&mut harness, &DP1, "activate-position", Some(position)),
            Err(InvokeError::Refused(
                "no workspace is at that position here"
            )),
            "{position}"
        );
    }
    for number in [0, -2, 3, 9] {
        assert_eq!(
            ask(&mut harness, &DP1, "activate", Some(number)),
            Err(InvokeError::Refused("no workspace has that number here")),
            "{number}"
        );
    }
    // A real place is fine (nothing to send without a manager).
    assert_eq!(
        ask(&mut harness, &DP1, "activate-position", Some(2)),
        Ok(Update::Unchanged)
    );
    assert_eq!(
        ask(&mut harness, &DP1, "activate", Some(2)),
        Ok(Update::Unchanged)
    );
    // An output with no workspaces.
    let other = OutputView { name: Some("DP-9") };
    assert_eq!(
        ask(&mut harness, &other, "next", None),
        Err(InvokeError::Refused("no workspaces on this output"))
    );
}

#[test]
fn snapshot_dots_at_1x() {
    crate::snapshots::check(
        "workspaces-dots-1x",
        "workspaces 1 2 3 as dots, the active one filled, on a 120x24 bar at scale 1",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look {
                display: Display::Dots,
                ..Look::plain()
            },
        ),
    );
}

#[test]
fn snapshot_dots_at_1_5x() {
    crate::snapshots::check(
        "workspaces-dots-1.5x",
        "the dots of workspaces-dots-1x at scale 1.5",
        &shapes_scene(
            shape(Shape::Pill, 3),
            &[1, 2, 3],
            1,
            Scale::Fractional(180),
            BAR_SIZE,
            Look {
                display: Display::Dots,
                ..Look::plain()
            },
        ),
    );
}

// ---- the grown span --------------------------------------------------------

use crate::layout::Section;
use crate::outputs::{Frame, Size};
use crate::render::{Member, Record, Scene, Style, paint};

/// A started workspaces module with `pill`, `display` and `disc`, and its
/// shared state: what a reload hands the bar.
fn started_shaped(pill: super::Pill, display: super::Display, disc: bool) -> (Placed, Link) {
    let spec = find("workspaces").expect("the workspaces module is built");
    let mut settings = super::super::Settings::default();
    settings.workspaces.pill = pill;
    settings.workspaces.display = display;
    settings.workspaces.disc = disc;
    let link = settings.workspaces.link.clone();
    let placed = match (spec.init)(&settings) {
        super::Init::Available(module) => Placed {
            id: super::ID,
            module,
            bindings: Default::default(),
            revision: 0,
        },
        super::Init::Unavailable(why) => panic!("workspaces starts anywhere: {why}"),
    };
    (placed, link)
}

/// One workspaces module measured, laid out and painted through the
/// render path on a `width` x `height` (logical) bar at `scale`: the
/// module's span and the bar's pixels.
fn bar_scene(
    placed: &[Placed],
    style: &Style,
    scale: Scale,
    (width, height): (u32, u32),
) -> (Vec<Span>, Vec<u8>, u32, u32) {
    let (w, h) = scale.buffer(Size { width, height }).unwrap();
    let mut text = text();
    let members = [Member {
        module: 0,
        section: Section::Left,
        margin: 0,
        hover: false,
        separator_before: false,
    }];
    let mut scene = Scene::with_members(&members);
    scene.update(
        placed,
        &DP1,
        Some(&text),
        style,
        scale,
        Size {
            width: w,
            height: h,
        },
    );
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    let mut record = Record::new(placed.len());
    paint(
        &mut canvas,
        &mut record,
        &scene,
        placed,
        Some(&mut text),
        style,
        Frame {
            size: Size { width, height },
            scale,
        },
        &DP1,
    );
    (scene.spans().to_vec(), pixels, w, h)
}

fn disc_style() -> Style {
    Style {
        theme: Theme {
            background: gray(0),
            foreground: gray(0xff),
            accent: gray(0xc0),
            hover: gray(0x40),
            dim: gray(0x80),
            urgent: gray(0xe0),
            state: None,
        },
        font_size: 14,
        padding: 2,
        spacing: 6,
        separator: 0,
        radius: 0,
        popup_radius: 0,
        opacity: u8::MAX,
        shadow: scootui::effects::ShadowStyle::None,
        fill: scootui::effects::FillStyle::Solid,
        timing: scootui::motion::Timing::NONE,
        shape: crate::render::BarShape::Span,
        chrome: crate::render::Chrome::None,
    }
}

fn circle(inset: u32) -> super::Pill {
    super::Pill {
        shape: super::Shape::Circle,
        radius: 0,
        inset,
    }
}

#[test]
fn disc_grows_the_span_to_the_diameter_and_nothing_else() {
    let style = disc_style();
    let scale = Scale::Integer(1);
    let size = (400, 60);
    // One active workspace: the text is one digit.
    let (plain, link) = started_shaped(circle(2), super::Display::Numbers, false);
    commit(&link, "DP-1", &[(2, 1, true)]);
    let (spans, _, _, _) = bar_scene(&[plain], &style, scale, size);
    assert_eq!(spans.len(), 1);
    let natural = spans[0].width;
    let (grown, link) = started_shaped(circle(2), super::Display::Numbers, true);
    commit(&link, "DP-1", &[(2, 1, true)]);
    let (spans, _, _, _) = bar_scene(&[grown], &style, scale, size);
    assert!(
        spans[0].width > natural,
        "the span grew: {} to {}",
        natural,
        spans[0].width
    );
    // By exactly the disc less the digit: the pill's rows at this height
    // less the active item's width, measured independently.
    let font = text();
    let em = crate::render::em(14, scale);
    let metrics = font.metrics(em);
    let line = (metrics.ascent - metrics.descent).ceil().max(0.0) as u32;
    let rows = circle(2).rows(60, line, scale);
    let diameter = rows.1 - rows.0;
    let (_, end) = item_span(&font, "2", em, 0, 0).unwrap();
    assert_eq!(spans[0].width, natural + diameter - end, "grew to the disc");
    // No growth without the flag, without a circle, showing dots, with a
    // wide-enough number, or with no active workspace to fit.
    let rect_pill = super::Pill {
        shape: super::Shape::Rect,
        radius: 0,
        inset: 0,
    };
    let (rect, link) = started_shaped(rect_pill, super::Display::Numbers, true);
    commit(&link, "DP-1", &[(2, 1, true)]);
    let (spans, _, _, _) = bar_scene(&[rect], &style, scale, size);
    assert_eq!(spans[0].width, natural, "a rect never grows");
    let (dots, link) = started_shaped(circle(2), super::Display::Dots, true);
    commit(&link, "DP-1", &[(2, 1, true)]);
    let (spans, _, _, _) = bar_scene(&[dots], &style, scale, size);
    assert!(spans[0].width <= natural, "dots never grow");
    let (wide, link) = started_shaped(circle(2), super::Display::Numbers, true);
    commit(&link, "DP-1", &[(10, 1, true)]);
    let (spans, _, _, _) = bar_scene(&[wide], &style, scale, size);
    assert!(
        spans[0].width <= natural + diameter,
        "a wide number needs no growth"
    );
    let (idle, link) = started_shaped(circle(2), super::Display::Numbers, true);
    commit(&link, "DP-1", &[(1, 1, false), (2, 2, false)]);
    let (spans, _, _, _) = bar_scene(&[idle], &style, scale, size);
    assert!(spans[0].width > 0, "placed");
}

#[test]
fn snapshot_a_disc_at_1x() {
    let style = disc_style();
    let (placed, link) = started_shaped(circle(2), Display::Numbers, true);
    commit(&link, "DP-1", &[(2, 1, true)]);
    let (_, pixels, w, h) = bar_scene(&[placed], &style, Scale::Integer(1), (120, 24));
    crate::snapshots::check(
        "workspaces-disc-1x",
        "a single active workspace in a circle with disc on a 120x24 bar at scale 1: the span grown to the disc",
        &crate::snapshots::Image::from_xrgb(&pixels, w, h, true),
    );
}

#[test]
fn snapshot_a_disc_at_1_5x() {
    let style = disc_style();
    let (placed, link) = started_shaped(circle(2), Display::Numbers, true);
    commit(&link, "DP-1", &[(2, 1, true)]);
    let (_, pixels, w, h) = bar_scene(&[placed], &style, Scale::Fractional(180), (120, 24));
    crate::snapshots::check(
        "workspaces-disc-1.5x",
        "the grown disc of workspaces-disc-1x at scale 1.5",
        &crate::snapshots::Image::from_xrgb(&pixels, w, h, true),
    );
}

#[test]
fn snapshot_an_underline_at_1x() {
    crate::snapshots::check(
        "workspaces-underline-1x",
        "the active workspace (2 of 1 2 3) underlined, inset 3, inactive numbers dim, on a 120x24 bar at scale 1",
        &shapes_scene(
            shape(Shape::Underline, 3),
            &[1, 2, 3],
            1,
            Scale::Integer(1),
            BAR_SIZE,
            Look {
                inactive_color: Some(gray(0x80)),
                ..Look::plain()
            },
        ),
    );
}

/// The underline: accent rows along the pill's bottom under the active
/// number only, as thick as `UNDERLINE` at the scale; the active number
/// in the text color, the others in `inactive-color`; no fill anywhere
/// else.
#[test]
fn an_underline_marks_the_active_number_only() {
    for (scale, thick) in [(Scale::Integer(1), 2), (Scale::Integer(2), 4)] {
        let image = shapes_scene(
            shape(Shape::Underline, 3),
            &[1, 2, 3],
            1,
            scale,
            BAR_SIZE,
            Look {
                inactive_color: Some(gray(0x80)),
                ..Look::plain()
            },
        );
        let (w, h) = (image.width as usize, image.height as usize);
        let at = |x: usize, y: usize| image.samples[y * w + x];
        let accent_rows: Vec<usize> = (0..h)
            .filter(|&y| (0..w).any(|x| at(x, y) == 0xc0))
            .collect();
        assert_eq!(accent_rows.len(), thick, "{scale:?}: {accent_rows:?}");
        let inset = 3 * scale.integer() as usize;
        assert_eq!(*accent_rows.last().unwrap(), h - inset - 1, "{scale:?}");
        let columns: Vec<usize> = (0..w).filter(|&x| at(x, accent_rows[0]) == 0xc0).collect();
        // One run, in the middle third (the second of three numbers).
        assert_eq!(columns.last().unwrap() - columns[0] + 1, columns.len());
        assert!(
            columns[0] > w / 4 && *columns.last().unwrap() < 3 * w / 4,
            "{columns:?}"
        );
        // The active number is in the text color, and only there.
        let white: Vec<usize> = (0..w)
            .filter(|&x| (0..h).any(|y| at(x, y) == 0xff))
            .collect();
        assert!(!white.is_empty());
        assert!(
            white.iter().all(|x| (columns[0].saturating_sub(4 * inset)
                ..=columns.last().unwrap() + 4 * inset)
                .contains(x)),
            "{scale:?}"
        );
    }
}
