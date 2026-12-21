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

/// Every way the state breaks the covering-dialog rule, per output: the
/// focused window is hidden (where there is room to show it), a dialog of
/// it covers it, or the strip focus shows an unrelated fullscreen or
/// maximized floating window; and a non-empty active workspace with no
/// focus.
fn covering_rule_violations(world: &World) -> Vec<String> {
    let mut bad = Vec::new();
    let arrangement = world.arrange();
    let gap = world.config().gap;
    for (o, output) in world.outputs.iter().enumerate() {
        let ws = output.active_workspace();
        let Some(focused) = ws.focused_window() else {
            if !ws.is_empty() {
                bad.push(format!("output {o}: no focus on a non-empty workspace"));
            }
            continue;
        };
        let Some(placed) = arrangement.get(focused) else {
            bad.push(format!("output {o}: focused {focused:?} is not placed"));
            continue;
        };
        let usable = output.usable.inset(gap);
        if !placed.visible && usable.w > 0 && usable.h > 0 {
            bad.push(format!("output {o}: focused {focused:?} is hidden"));
        }
        let parent_fullscreen = world.is_fullscreen(focused);
        for &id in &ws.floating {
            let big = world.is_fullscreen(id) || (!parent_fullscreen && world.is_maximized(id));
            if id != focused
                && big
                && world.descends_from(id, focused)
                && !world.descends_from(focused, id)
            {
                bad.push(format!(
                    "output {o}: focused {focused:?} is under its dialog {id:?}"
                ));
            }
        }
        if !world.is_floating(focused) && !parent_fullscreen {
            for &id in &ws.floating {
                let big = world.is_fullscreen(id) || world.is_maximized(id);
                if big
                    && !world.descends_from(id, focused)
                    && arrangement.get(id).is_some_and(|p| p.visible)
                {
                    bad.push(format!(
                        "output {o}: the strip focus shows unrelated {id:?}"
                    ));
                }
            }
        }
    }
    bad
}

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

/// Output 2 is switched to its empty workspace, a dialog on the workspace it
/// left goes fullscreen there unseen, then output 2 is unplugged: output 1
/// adopts and shows that workspace, and focus lands on the dialog.
fn unplug_onto_an_unsettled_workspace(unplug: impl FnOnce(&mut World)) -> World {
    let mut world = world();
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 1000, 600),
    });
    open(&mut world, 9);
    draw(&mut world, 9, 485, 580);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open(&mut world, 1);
    draw(&mut world, 1, 485, 580);
    open_floating(&mut world, 8, Some(1), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    assert_eq!(focused(&world), None, "on the empty workspace");
    make(&mut world, 8, Kind::Fullscreen);
    assert!(covering_rule_violations(&world).is_empty());
    unplug(&mut world);
    world
}

#[test]
fn unplugging_an_output_onto_a_workspace_it_was_not_showing_lands_on_the_covering_dialog() {
    let world = unplug_onto_an_unsettled_workspace(|world| {
        world.evict_output(OutputId(2)).expect("output 2 exists");
    });
    assert_eq!(focused(&world), Some(8));
    assert!(placement(&world, 8).visible);
    assert_eq!(covering_rule_violations(&world), Vec::<String>::new());
}

#[test]
fn an_output_removed_onto_a_workspace_it_was_not_showing_lands_on_the_covering_dialog() {
    let world = unplug_onto_an_unsettled_workspace(|world| {
        world.handle_event(Event::OutputRemoved { id: OutputId(2) });
    });
    assert_eq!(focused(&world), Some(8));
    assert_eq!(covering_rule_violations(&world), Vec::<String>::new());
}

/// Column [2 over 1], 1 covered by its fullscreen dialog 8, column 3 beside
/// it: a vertical step from 2 lands on 8, and the opposite step goes back
/// to 2 (not round the floating layer); a step on past the column's end
/// cycles the floating layer as usual.
#[test]
fn a_vertical_step_onto_a_covered_window_is_undone_by_the_opposite_step() {
    let mut world = world();
    for id in [3, 2, 1] {
        open(&mut world, id);
        draw(&mut world, id, 485, 580);
    }
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::ConsumeOrExpel(Horizontal::Left));
    assert_eq!(
        world.window_column(WindowId(1)),
        world.window_column(WindowId(2))
    );
    open_floating(&mut world, 8, Some(1), Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    make(&mut world, 8, Kind::Fullscreen);
    assert_eq!(focused(&world), Some(2));
    let mut trail = Vec::new();
    for dir in [
        Vertical::Down,
        Vertical::Up,
        Vertical::Down,
        Vertical::Down,
        Vertical::Up,
    ] {
        world.handle_action(Action::FocusWindow(dir));
        trail.push(focused(&world));
        assert_eq!(
            covering_rule_violations(&world),
            Vec::<String>::new(),
            "{trail:?}"
        );
    }
    assert_eq!(trail, [Some(8), Some(2), Some(8), Some(8), Some(2)]);
}

/// A fullscreen tiled parent keeps its focus under its maximized dialog;
/// floated, it leaves fullscreen, and the dialog then covers it.
#[test]
fn floating_a_fullscreen_parent_under_its_maximized_dialog_hands_the_dialog_its_focus() {
    let mut world = strip_of(1, 1);
    make(&mut world, 1, Kind::Fullscreen);
    open_floating(&mut world, 8, Some(1), Kind::Maximized);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert_eq!(focused(&world), Some(1));
    world.handle_event(Event::FloatingRequested {
        id: WindowId(1),
        floating: true,
        size: None,
    });
    assert!(!world.is_fullscreen(WindowId(1)));
    assert_eq!(focused(&world), Some(8));
    assert_eq!(covering_rule_violations(&world), Vec::<String>::new());
}

/// Full-width columns, the second covered by its fullscreen dialog, which
/// has focus: a column step off the dialog scrolls the third into view.
#[test]
fn a_column_step_off_a_covering_dialog_scrolls_the_new_column_into_view() {
    let mut world = world();
    for id in 1..=4 {
        open(&mut world, id);
        draw(&mut world, id, 980, 580);
        world.handle_action(Action::SetColumnWidth(1));
    }
    open_floating(&mut world, 8, Some(2), Kind::Fullscreen);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    assert_eq!(focused(&world), Some(8));
    world.handle_action(Action::FocusColumn(Horizontal::Right));
    assert_eq!(focused(&world), Some(3));
    assert!(placement(&world, 3).visible, "the new column is off screen");
    assert_eq!(covering_rule_violations(&world), Vec::<String>::new());
}

/// `set-fullscreen ID` and `set-maximized ID` move no focus -- except that a
/// dialog made to cover its focused parent takes the parent's focus.
#[test]
fn setting_a_dialog_fullscreen_or_maximized_by_id_hands_it_its_parents_focus() {
    for fullscreen in [true, false] {
        let mut world = strip_of(2, 1);
        open_floating(&mut world, 8, Some(1), Kind::Plain);
        open_floating(&mut world, 9, Some(2), Kind::Plain);
        world.handle_action(Action::FocusWindowId(WindowId(1)));
        let set = |world: &mut World, id: u64| {
            if fullscreen {
                world.handle_action(Action::SetFullscreen {
                    id: WindowId(id),
                    fullscreen: true,
                });
            } else {
                world.handle_action(Action::SetMaximized {
                    id: WindowId(id),
                    maximized: true,
                });
            }
        };
        set(&mut world, 9);
        assert_eq!(
            focused(&world),
            Some(1),
            "a dialog of another window moves nothing"
        );
        set(&mut world, 8);
        assert_eq!(focused(&world), Some(8), "fullscreen {fullscreen}");
    }
}

/// Past the column's end, a vertical step from the dialog covering the
/// strip's focused window cycles the floating layer as usual, and a step
/// from an unrelated floating window always does.
#[test]
fn a_vertical_step_past_the_column_end_from_a_covering_dialog_cycles_the_floating_layer() {
    let mut world = world();
    for id in [3, 2, 1] {
        open(&mut world, id);
        draw(&mut world, id, 485, 580);
    }
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::ConsumeOrExpel(Horizontal::Left));
    open_floating(&mut world, 8, Some(1), Kind::Plain);
    open_floating(&mut world, 6, None, Kind::Plain);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    make(&mut world, 8, Kind::Fullscreen);
    let mut trail = Vec::new();
    for dir in [Vertical::Down, Vertical::Down, Vertical::Up] {
        world.handle_action(Action::FocusWindow(dir));
        trail.push(focused(&world));
    }
    assert_eq!(trail, [Some(8), Some(6), Some(8)]);
}

/// A fullscreen tiled parent keeps its focus under its maximized dialog
/// until an action ends its fullscreen -- unfullscreening it by id or by the
/// toggle, or floating it -- and the dialog then covers it and takes it.
#[test]
fn ending_a_focused_parents_fullscreen_under_its_maximized_dialog_hands_the_dialog_its_focus() {
    let actions = [
        Action::SetFullscreen {
            id: WindowId(1),
            fullscreen: false,
        },
        Action::ToggleFullscreen,
        Action::SetFloating {
            id: WindowId(1),
            floating: true,
        },
        Action::ToggleFloating,
    ];
    for action in actions {
        let mut world = strip_of(1, 1);
        make(&mut world, 1, Kind::Fullscreen);
        open_floating(&mut world, 8, Some(1), Kind::Maximized);
        world.handle_action(Action::FocusWindowId(WindowId(1)));
        assert_eq!(focused(&world), Some(1));
        let what = format!("{action:?}");
        world.handle_action(action);
        assert!(!world.is_fullscreen(WindowId(1)), "{what}");
        assert_eq!(focused(&world), Some(8), "{what}");
        assert_eq!(
            covering_rule_violations(&world),
            Vec::<String>::new(),
            "{what}"
        );
    }
}
