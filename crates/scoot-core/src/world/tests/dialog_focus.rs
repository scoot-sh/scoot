//! A fullscreen or maximized dialog that covers its parent takes the
//! parent's focus: keys, the close bind and IPC go to the window on screen,
//! never to an app hidden under its own modal dialog. Wherever focus lands
//! -- a focus request, a cycle, a close handing focus back, a workspace or
//! output switch, a dialog going fullscreen or maximized -- it moves on to
//! the covering dialog, so the focused window is always the one shown.
//!
//! The screen is the shared 1000x600 with a 10px gap.

use super::floating::{draw, float_on_map, floating_stack, strip_of, with_parent};
use super::*;
use crate::{Action, Horizontal, Vertical};

/// What a parent is in these tests: tiled (window 1) or floating (window
/// 7), and plain, fullscreen or maximized.
#[derive(Clone, Copy, Debug)]
enum Parent {
    Tiled(Kind),
    Floating(Kind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Plain,
    Fullscreen,
    Maximized,
}

fn make(world: &mut World, id: u64, kind: Kind) {
    match kind {
        Kind::Plain => {}
        Kind::Fullscreen => {
            world.handle_event(Event::FullscreenRequested {
                id: WindowId(id),
                fullscreen: true,
            });
        }
        Kind::Maximized => {
            world.handle_event(Event::MaximizeRequested {
                id: WindowId(id),
                maximized: true,
            });
        }
    }
}

/// A floating window `id` that has drawn, as `kind`, with `parent`.
fn open_floating(world: &mut World, id: u64, parent: Option<u64>, kind: Kind) {
    match parent {
        Some(parent) => open_with(world, id, with_parent(parent)),
        None => open(world, id),
    }
    float_on_map(world, id);
    draw(world, id, 200, 100);
    make(world, id, kind);
}

/// Column 1, the parent (1 tiled, or 7 floating), and its dialog 8 as
/// `dialog`; then the parent asked for focus. Returns the parent's id.
fn parent_with_dialog(parent: Parent, dialog: Kind) -> (World, u64) {
    let mut world = strip_of(1, 1);
    let id = match parent {
        Parent::Tiled(kind) => {
            make(&mut world, 1, kind);
            1
        }
        Parent::Floating(kind) => {
            open_floating(&mut world, 7, None, kind);
            7
        }
    };
    open_floating(&mut world, 8, Some(id), dialog);
    world.handle_action(Action::FocusWindowId(WindowId(id)));
    (world, id)
}

/// Every parent a fullscreen or maximized dialog covers: a fullscreen one
/// covers any parent, a maximized one any parent but a fullscreen one.
fn covering_cases() -> Vec<(Parent, Kind)> {
    let mut cases = Vec::new();
    for kind in [Kind::Plain, Kind::Fullscreen, Kind::Maximized] {
        for parent in [Parent::Tiled(kind), Parent::Floating(kind)] {
            cases.push((parent, Kind::Fullscreen));
            if kind != Kind::Fullscreen {
                cases.push((parent, Kind::Maximized));
            }
        }
    }
    cases
}

#[test]
fn focusing_a_window_under_its_covering_dialog_focuses_the_dialog() {
    let mut failures = Vec::new();
    for (parent, dialog) in covering_cases() {
        let (world, id) = parent_with_dialog(parent, dialog);
        let shown = placement(&world, 8).visible;
        let parent_shown = placement(&world, id).visible;
        let strip_shown = placement(&world, 1).visible;
        if focused(&world) != Some(8) || !shown || parent_shown || strip_shown {
            failures.push(format!(
                "{parent:?} under a {dialog:?} dialog: focused {:?}, dialog visible {shown}, parent visible {parent_shown}, strip visible {strip_shown}",
                focused(&world)
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A covering fullscreen dialog is what covers the output, so the bar and
/// the scanout follow it, not the parent hidden behind it.
#[test]
fn a_covering_fullscreen_dialog_is_what_covers_the_output() {
    for (parent, dialog) in covering_cases() {
        let (world, _) = parent_with_dialog(parent, dialog);
        let expected = (dialog == Kind::Fullscreen).then_some(WindowId(8));
        assert_eq!(world.fullscreen_on(OutputId(1)), expected, "{parent:?}");
    }
}

/// A maximized dialog does not cover a fullscreen parent (it fills only the
/// usable area): the parent keeps its focus and the dialog shows above it.
#[test]
fn a_maximized_dialog_leaves_a_fullscreen_parent_its_focus() {
    for parent in [
        Parent::Tiled(Kind::Fullscreen),
        Parent::Floating(Kind::Fullscreen),
    ] {
        let (world, id) = parent_with_dialog(parent, Kind::Maximized);
        assert_eq!(focused(&world), Some(id), "{parent:?}");
        assert!(placement(&world, id).visible, "{parent:?}");
        assert!(placement(&world, 8).visible, "{parent:?}");
    }
}

/// A plain dialog covers nothing: its parent keeps the focus it asked for.
#[test]
fn a_plain_dialog_leaves_its_parent_its_focus() {
    for kind in [Kind::Plain, Kind::Fullscreen, Kind::Maximized] {
        for parent in [Parent::Tiled(kind), Parent::Floating(kind)] {
            let (world, id) = parent_with_dialog(parent, Kind::Plain);
            assert_eq!(focused(&world), Some(id), "{parent:?}");
        }
    }
}

/// The parent's covering dialog stacked below an unrelated fullscreen or
/// maximized window: focusing the parent focuses its dialog, and the
/// unrelated window stays hidden like any other unfocused one.
#[test]
fn an_unrelated_fullscreen_or_maximized_window_stays_hidden_under_a_covering_dialog() {
    let mut failures = Vec::new();
    for dialog in [Kind::Fullscreen, Kind::Maximized] {
        for other in [Kind::Fullscreen, Kind::Maximized] {
            let mut world = strip_of(1, 1);
            open_floating(&mut world, 8, Some(1), dialog);
            open_floating(&mut world, 9, None, other);
            world.handle_action(Action::FocusWindowId(WindowId(9)));
            world.handle_action(Action::FocusWindowId(WindowId(1)));
            let seen = (
                focused(&world),
                placement(&world, 1).visible,
                placement(&world, 8).visible,
                placement(&world, 9).visible,
            );
            if seen != (Some(8), false, true, false) {
                failures.push(format!(
                    "{dialog:?} dialog under an unrelated {other:?} window: (focused, 1, 8, 9 visible) = {seen:?}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Two covering dialogs of one parent: the one drawn on top takes the focus.
#[test]
fn the_topmost_of_two_covering_dialogs_takes_the_focus() {
    for (lower, upper) in [(8, 9), (9, 8)] {
        let mut world = strip_of(1, 1);
        open_floating(&mut world, 8, Some(1), Kind::Fullscreen);
        open_floating(&mut world, 9, Some(1), Kind::Maximized);
        world.handle_action(Action::FocusWindowId(WindowId(lower)));
        world.handle_action(Action::FocusWindowId(WindowId(upper)));
        world.handle_action(Action::FocusWindowId(WindowId(1)));
        assert_eq!(focused(&world), Some(upper), "{upper} stacked on top");
        assert!(placement(&world, upper).visible);
    }
}

/// A dialog of a covering dialog that covers it in turn: focus goes to the
/// one on top, in one step.
#[test]
fn a_covering_dialog_of_a_covering_dialog_takes_the_focus() {
    let mut world = strip_of(1, 1);
    open_floating(&mut world, 8, Some(1), Kind::Fullscreen);
    open_floating(&mut world, 9, Some(8), Kind::Fullscreen);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert_eq!(focused(&world), Some(9));
    world.handle_action(Action::FocusWindowId(WindowId(8)));
    assert_eq!(focused(&world), Some(9));
    assert!(placement(&world, 9).visible);
}

#[test]
fn a_dialog_going_fullscreen_or_maximized_takes_its_focused_parents_focus() {
    for dialog in [Kind::Fullscreen, Kind::Maximized] {
        let mut world = strip_of(1, 1);
        open_floating(&mut world, 8, Some(1), Kind::Plain);
        world.handle_action(Action::FocusWindowId(WindowId(1)));
        assert_eq!(focused(&world), Some(1));
        make(&mut world, 8, dialog);
        assert_eq!(focused(&world), Some(8), "{dialog:?}");
        assert!(placement(&world, 8).visible, "{dialog:?}");
    }
}

/// A window re-parented under the focused window while fullscreen covers it
/// from then on.
#[test]
fn a_fullscreen_window_becoming_a_dialog_of_the_focused_one_takes_its_focus() {
    let mut world = strip_of(1, 1);
    open_floating(&mut world, 8, None, Kind::Fullscreen);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert_eq!(focused(&world), Some(1));
    world.handle_event(Event::WindowChanged {
        id: WindowId(8),
        info: with_parent(1),
    });
    assert_eq!(focused(&world), Some(8));
}

/// Closing a plain dialog hands focus back to its parent, which a second,
/// fullscreen dialog covers: focus lands on that one.
#[test]
fn focus_handed_back_after_a_close_lands_on_a_covering_dialog() {
    let mut world = strip_of(2, 1);
    open_floating(&mut world, 8, Some(1), Kind::Fullscreen);
    open_floating(&mut world, 9, Some(1), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(9)));
    assert_eq!(focused(&world), Some(9));
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(8));
    world.handle_event(Event::WindowClosed { id: WindowId(8) });
    assert_eq!(focused(&world), Some(1), "focus never ends on nothing");
}

/// A covering dialog made while its workspace was not shown takes focus as
/// the workspace comes back.
#[test]
fn switching_back_to_a_workspace_lands_on_the_covering_dialog() {
    let mut world = strip_of(1, 1);
    open_floating(&mut world, 8, Some(1), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open(&mut world, 2);
    make(&mut world, 8, Kind::Fullscreen);
    world.handle_action(Action::FocusWorkspace(Vertical::Up));
    assert_eq!(focused(&world), Some(8));
    assert!(placement(&world, 8).visible);
}

/// Another output's own focus moves to a covering dialog there too, so that
/// output shows the dialog, not the app it blocks -- and focusing the output
/// lands on it.
#[test]
fn another_outputs_covered_window_hands_its_focus_to_the_dialog() {
    let mut world = strip_of(1, 1);
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 1000, 600),
    });
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open(&mut world, 5);
    draw(&mut world, 5, 485, 580);
    open_floating(&mut world, 8, Some(5), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(5)));
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    make(&mut world, 8, Kind::Fullscreen);
    assert_eq!(
        focused(&world),
        Some(1),
        "the focused output keeps its focus"
    );
    assert!(
        placement(&world, 8).visible,
        "the dialog is hidden on its output"
    );
    assert!(!placement(&world, 5).visible, "its parent shows over it");
    world.handle_action(Action::FocusOutput(OutputId(2)));
    assert_eq!(focused(&world), Some(8));
}

/// Cycling the floating layer passes over a window its own dialog covers
/// (focusing it would only land back on the dialog), both ways, and still
/// reaches every other window.
#[test]
fn cycling_the_floating_layer_skips_a_window_its_dialog_covers() {
    for dir in [Vertical::Up, Vertical::Down] {
        let mut world = strip_of(1, 1);
        open_floating(&mut world, 6, None, Kind::Plain);
        open_floating(&mut world, 7, None, Kind::Plain);
        open_floating(&mut world, 8, Some(7), Kind::Fullscreen);
        world.handle_action(Action::FocusWindowId(WindowId(8)));
        let mut seen = vec![focused(&world)];
        for _ in 0..4 {
            world.handle_action(Action::FocusWindow(dir));
            seen.push(focused(&world));
        }
        assert!(
            seen.contains(&Some(6)),
            "{dir:?}: 6 never reached: {seen:?}"
        );
        assert!(
            !seen.contains(&Some(7)),
            "{dir:?}: the covered 7 focused: {seen:?}"
        );
        assert_eq!(floating_stack(&world).len(), 3);
    }
}

/// Leaving a covering dialog toward the strip steps past the column it
/// covers (landing there would only come back to the dialog); the column it
/// covers, reached from its neighbour, lands on the dialog again.
#[test]
fn a_column_step_leaves_a_covering_dialog_for_the_neighbouring_column() {
    let mut world = strip_of(3, 2);
    open_floating(&mut world, 8, Some(2), Kind::Fullscreen);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    assert_eq!(focused(&world), Some(8));
    world.handle_action(Action::FocusColumn(Horizontal::Right));
    assert_eq!(focused(&world), Some(3));
    world.handle_action(Action::FocusColumn(Horizontal::Left));
    assert_eq!(focused(&world), Some(8));
    world.handle_action(Action::FocusColumn(Horizontal::Left));
    assert_eq!(focused(&world), Some(1));
}

/// An unrelated floating window left for the strip whose focused window a
/// dialog covers lands on that dialog: it is what the strip shows.
#[test]
fn leaving_an_unrelated_floating_window_for_a_covered_column_lands_on_its_dialog() {
    let mut world = strip_of(2, 1);
    open_floating(&mut world, 8, Some(1), Kind::Fullscreen);
    open_floating(&mut world, 9, None, Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(9)));
    assert_eq!(focused(&world), Some(9));
    world.handle_action(Action::FocusColumn(Horizontal::Right));
    assert_eq!(focused(&world), Some(8));
}

/// Parent links that loop (each window the other's dialog, both fullscreen)
/// settle on one of them: no hang, and focus never ends on nothing.
#[test]
fn covering_dialogs_on_a_parent_loop_settle_on_one() {
    let mut world = strip_of(1, 1);
    open_floating(&mut world, 8, None, Kind::Fullscreen);
    open_floating(&mut world, 9, Some(8), Kind::Fullscreen);
    world.handle_event(Event::WindowChanged {
        id: WindowId(8),
        info: with_parent(9),
    });
    for id in [8, 9, 1] {
        world.handle_action(Action::FocusWindowId(WindowId(id)));
        let now = focused(&world);
        assert!(
            now == Some(8) || now == Some(9) || now == Some(1),
            "{now:?}"
        );
        let shown = world.arrange().get(WindowId(now.unwrap())).unwrap().visible;
        assert!(shown, "focused {now:?} is hidden");
    }
}

/// A covering dialog of the covering dialog, linked through a tiled window
/// (a tiled window whose parent is the first dialog): it is not drawn above
/// the first one, so with the first stacked higher, focus takes a second step
/// to reach it.
#[test]
fn a_covering_dialog_linked_through_a_tiled_window_takes_the_focus() {
    let mut world = strip_of(2, 1);
    world.handle_event(Event::WindowChanged {
        id: WindowId(2),
        info: with_parent(8),
    });
    open_floating(&mut world, 8, Some(1), Kind::Plain);
    open_floating(&mut world, 9, Some(2), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(8)));
    open_floating(&mut world, 6, None, Kind::Plain);
    make(&mut world, 8, Kind::Fullscreen);
    make(&mut world, 9, Kind::Fullscreen);
    assert_eq!(floating_stack(&world), vec![9, 8, 6]);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert_eq!(focused(&world), Some(9));
    assert!(placement(&world, 9).visible);
}

/// A monitor coming back shows the workspace it was showing, unseen while
/// away: a dialog there that went fullscreen meanwhile takes that output's
/// focus as it returns.
#[test]
fn a_returning_output_shows_the_dialog_that_covered_its_window_meanwhile() {
    let mut world = strip_of(1, 1);
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 1000, 600),
    });
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open(&mut world, 5);
    draw(&mut world, 5, 485, 580);
    open_floating(&mut world, 8, Some(5), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(5)));
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    let evicted = world.evict_output(OutputId(2)).expect("output 2 exists");
    assert!(
        !placement(&world, 5).visible,
        "the adopted workspace is not shown"
    );
    make(&mut world, 8, Kind::Fullscreen);
    world.handle_event(Event::OutputAdded {
        id: OutputId(3),
        area: Rect::new(1000, 0, 1000, 600),
    });
    world.restore_output(OutputId(3), evicted);
    assert_eq!(
        focused(&world),
        Some(1),
        "the focused output keeps its focus"
    );
    assert!(
        placement(&world, 8).visible,
        "the dialog is hidden on its output"
    );
    assert!(!placement(&world, 5).visible, "its parent shows over it");
}
