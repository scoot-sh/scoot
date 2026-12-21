//! Restoring a reconnected output's workspaces (`World::evict_output` /
//! `World::restore_output`), and the positional output actions.

use super::*;
use crate::{Action, AdopterView, EvictedOutput, Vertical, Workspaces};

const SECOND: Rect = Rect::new(1000, 0, 800, 600);

fn add_output(world: &mut World, id: u64, area: Rect) {
    world.handle_event(Event::OutputAdded {
        id: OutputId(id),
        area,
    });
}

fn open_on(world: &mut World, id: u64, output: u64, focus: bool) {
    world.handle_event(Event::WindowOpened {
        id: WindowId(id),
        info: WindowInfo::default(),
        output: Some(OutputId(output)),
        focus,
    });
}

fn close(world: &mut World, id: u64) {
    world.handle_event(Event::WindowClosed { id: WindowId(id) });
}

/// Output 2 holding two workspaces -- ws0 `[10][13]`, ws1 `[11][12]` -- with
/// ws1 active and window 11 focused, output 1 holding window 1.
fn two_workspace_world() -> World {
    let mut world = world();
    add_output(&mut world, 2, SECOND);
    open(&mut world, 1);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    open_on(&mut world, 13, 2, true);
    open_on(&mut world, 11, 2, true);
    open_on(&mut world, 12, 2, true);
    // Carry 11 then 12 down into the trailing empty: ws1 `[11][12]`.
    world.handle_action(Action::FocusWindowId(WindowId(11)));
    world.handle_action(Action::MoveWindowToWorkspace(Vertical::Down));
    world.handle_action(Action::FocusWindowId(WindowId(12)));
    world.handle_action(Action::MoveWindowToWorkspace(Vertical::Down));
    world.handle_action(Action::FocusWindowId(WindowId(11)));
    assert_eq!(
        world.workspaces(OutputId(2)),
        Some(Workspaces {
            count: 3,
            active: 1
        }),
        "the setup holds two workspaces with the second active"
    );
    world
}

fn evict_second(world: &mut World) -> EvictedOutput {
    world.evict_output(OutputId(2)).expect("output 2 exists")
}

/// Where on `output` the earlier view `evicted` names is now: the index of
/// the workspace its mark is on. `None` for a record with no marked view.
fn earlier_view(world: &World, output: u64, evicted: &EvictedOutput) -> Option<usize> {
    let Some(AdopterView::Marked(mark)) = evicted.adopter_active else {
        return None;
    };
    let o = world.output_index(OutputId(output))?;
    world.outputs[o]
        .workspaces
        .iter()
        .position(|ws| ws.view_mark == Some(mark))
}

#[test]
fn evicting_with_focus_on_the_removed_output_shows_the_focused_work() {
    let mut world = two_workspace_world();
    assert_eq!(focused(&world), Some(11));
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopted_by, Some(OutputId(1)));
    assert_eq!(evicted.snapshot.workspaces.len(), 2);
    assert_eq!(evicted.snapshot.active, 1);
    // The adopted block starts after the adopter's own workspace, tagged
    // with a fresh origin, and the adopter's earlier view -- that own
    // workspace -- is marked for the restore to return to.
    assert_eq!(evicted.adopted_at, 1);
    let origin = evicted.origin.expect("a non-empty adoption is tagged");
    assert_eq!(earlier_view(&world, 1, &evicted), Some(0));
    for id in [10, 11, 12, 13] {
        assert_eq!(placement(&world, id).output, OutputId(1));
    }
    // The switch: the adopter shows the adopted workspace that held window
    // 11, and focus stays on window 11.
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 4,
            active: 2
        })
    );
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), Some(11));
    assert!(placement(&world, 11).visible);
    assert!(placement(&world, 12).visible);
    assert!(!placement(&world, 10).visible);
    // The adopted workspaces carry the origin; the adopter's own does not.
    assert_eq!(
        world.workspace_origins(OutputId(1)),
        Some(vec![None, Some(origin), Some(origin), None])
    );
}

#[test]
fn evicting_with_focus_elsewhere_changes_nothing_on_the_adopter() {
    let mut world = two_workspace_world();
    // Look at the adopter's own window: the standby shape, where the user
    // works on the panel while the other monitor drops.
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert_eq!(focused(&world), Some(1));
    let before = world.workspaces(OutputId(1));
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopted_by, Some(OutputId(1)));
    assert!(evicted.origin.is_some());
    // No switch: the adopted workspaces join after the adopter's own, and
    // the adopter still shows its own workspace, focus untouched.
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: before.expect("output 1 exists").count + 2,
            active: 0
        })
    );
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), Some(1));
    assert!(placement(&world, 1).visible);
    assert!(!placement(&world, 11).visible);
    // ...and there is no previous view to return to on restore.
    assert_eq!(evicted.adopter_active, None);
}

#[test]
fn restoring_moves_the_still_open_windows_back_in_order() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);

    assert_eq!(
        world.workspaces(OutputId(3)),
        Some(Workspaces {
            count: 3,
            active: 1
        })
    );
    for id in [10, 11, 12, 13] {
        assert_eq!(placement(&world, id).output, OutputId(3), "window {id}");
    }
    assert!(placement(&world, 11).visible);
    assert!(placement(&world, 12).visible);
    assert!(!placement(&world, 10).visible);
    assert!(!placement(&world, 13).visible);
    assert!(placement(&world, 10).rect.x < placement(&world, 13).rect.x);
    assert!(placement(&world, 11).rect.x < placement(&world, 12).rect.x);
    // The adopter keeps only its own window, and goes back to the view it
    // had before the adoption (workspace 1, window 1).
    assert_eq!(placement(&world, 1).output, OutputId(1));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 0
        })
    );
    // Focus follows the carried window home: window 11 was focused across
    // the eviction, so the returned monitor takes focus with it.
    assert_eq!(world.focused_output(), Some(OutputId(3)));
    assert_eq!(focused(&world), Some(11));
}

#[test]
fn restoring_without_a_carried_focus_leaves_focus_alone() {
    let mut world = two_workspace_world();
    // Focus stays on the adopter's own window across the eviction (the
    // standby shape): nothing switches, so nothing follows home either.
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    let evicted = evict_second(&mut world);
    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);

    for id in [10, 11, 12, 13] {
        assert_eq!(placement(&world, id).output, OutputId(3), "window {id}");
    }
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 0
        })
    );
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), Some(1));
}

/// The review's scratch repro for the switch breaking restore: the adopter
/// sits on an empty, non-trailing workspace, so the switch's normalize drops
/// it and the adopted block shifts down one. `adopted_at` is recorded after
/// that normalize, so the restore still finds every window.
#[test]
fn switching_from_an_empty_active_workspace_still_restores() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open(&mut world, 2);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open(&mut world, 3);
    world.handle_action(Action::FocusWorkspace(Vertical::Up));
    close(&mut world, 2);
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 4,
            active: 1
        }),
        "adopter sits on an empty, non-trailing workspace"
    );
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);

    let evicted = evict_second(&mut world);
    // The switch dropped the empty view workspace: the block moved from 3
    // to 2, and there is no previous view to return to.
    assert_eq!(evicted.adopted_at, 2);
    assert_eq!(evicted.adopter_active, None);
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 4,
            active: 2
        })
    );
    assert_eq!(focused(&world), Some(10));

    add_output(&mut world, 3, SECOND);
    let moved = world.restore_output(OutputId(3), evicted);
    assert_eq!(moved, 1);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(world.focused_output(), Some(OutputId(3)));
}

/// A trailing sitter goes back to the trailing empty workspace: the adopter
/// was looking at nothing, and the restore returns it to nothing.
#[test]
fn restoring_returns_a_trailing_sitter_to_the_trailing_empty() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);

    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopter_active, Some(AdopterView::Trailing));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 1
        })
    );

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 1
        }),
        "the adopter is back on its trailing empty workspace"
    );
}

/// A chained unplug keeps the earliest origin: workspaces adopted twice are
/// still named for where they first came from.
#[test]
fn a_chained_unplug_keeps_the_earliest_origin() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    add_output(&mut world, 3, SECOND);

    world.handle_action(Action::FocusOutput(OutputId(1)));
    let first = world.evict_output(OutputId(2)).expect("output 2 exists");
    let first_origin = first.origin.expect("a non-empty adoption is tagged");
    world.handle_action(Action::FocusOutput(OutputId(1)));
    let second = world.evict_output(OutputId(1)).expect("output 1 exists");
    let second_origin = second.origin.expect("a non-empty adoption is tagged");
    assert_ne!(first_origin, second_origin);

    // Output 3 holds output 1's own workspace (tagged with the second
    // origin) and output 2's workspace (still tagged with the first).
    let origins = world
        .workspace_origins(OutputId(3))
        .expect("output 3 exists");
    assert!(origins.contains(&Some(first_origin)));
    assert!(origins.contains(&Some(second_origin)));
    assert_eq!(
        world.window_workspace(WindowId(10)),
        Some((OutputId(3), 1, Some(first_origin)))
    );
    assert_eq!(
        world.window_workspace(WindowId(1)),
        Some((OutputId(3), 0, Some(second_origin)))
    );
}

/// A partial restore untags what stays: windows the user kept on the adopter
/// no longer claim the monitor that came back.
#[test]
fn a_partial_restore_untags_what_stays() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    let origin = evicted.origin.expect("a non-empty adoption is tagged");
    // A new window on the adopted workspace: not in the snapshot, so it
    // stays where it is.
    open(&mut world, 20);
    assert_eq!(placement(&world, 20).output, OutputId(1));

    add_output(&mut world, 3, SECOND);
    let moved = world.restore_output(OutputId(3), evicted);
    assert_eq!(moved, 4);
    assert_eq!(placement(&world, 20).output, OutputId(1));
    for id in [10, 11, 12, 13] {
        assert_eq!(placement(&world, id).output, OutputId(3), "window {id}");
    }
    assert!(
        world
            .workspace_origins(OutputId(1))
            .expect("output 1 exists")
            .iter()
            .all(|o| o != &Some(origin)),
        "nothing on the adopter still names the returned monitor"
    );
    let adopter = world.output_index(OutputId(1)).expect("output 1 exists");
    assert!(
        world.outputs[adopter]
            .workspaces
            .iter()
            .all(|ws| ws.adoption.is_none()),
        "a workspace left on the adopter still belongs to the consumed record"
    );
}

/// A reload shortened `column_widths` while a monitor was unplugged: its
/// saved record still holds the old presets, and a replug must clamp them
/// into the new list (a window moved home at preset 1 of a one-entry list
/// would index past its end on the next arrangement). The window the user
/// kept on the adopter is a live column, which the reload itself clamps.
#[test]
fn a_replug_after_a_reload_shortened_the_widths_clamps_the_restored_presets() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    for id in [10, 11] {
        open_on(&mut world, id, 2, true);
        // The second of the two widths: the whole 780px view.
        world.handle_action(Action::SetColumnWidth(1));
    }
    let evicted = evict_second(&mut world);
    world.handle_action(Action::FocusWindowId(WindowId(11)));
    world.handle_action(Action::MoveWindowToWorkspaceIndex(0));
    world.set_config(crate::Config {
        column_widths: vec![0.5],
        ..config()
    });
    // While adopted it is a live column, which the reload clamps: half of
    // output 1's 980px view.
    assert_eq!(placement(&world, 10).rect.w, 485);

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    let home = placement(&world, 10);
    assert_eq!(home.output, OutputId(3));
    // Half of output 3's 780px view; window 11 half of output 1's 980px.
    assert_eq!(home.rect.w, 385);
    let kept = placement(&world, 11);
    assert_eq!(kept.output, OutputId(1));
    assert_eq!(kept.rect.w, 485);
}

/// A floating window parked while no output exists keeps the preset its
/// column had; a reload that shortens the widths before an output returns
/// must not leave un-floating it indexing past the new list.
#[test]
fn a_parked_floating_window_unfloats_onto_a_width_the_reload_kept() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_event(Event::FrameObserved {
        id: WindowId(1),
        requested: crate::Size::default(),
        actual: crate::Size::new(980, 580),
    });
    world.handle_action(Action::SetColumnWidth(1));
    world.handle_action(Action::ToggleFloating);
    world.handle_event(Event::OutputRemoved { id: OutputId(1) });
    world.set_config(crate::Config {
        column_widths: vec![0.5],
        ..config()
    });
    add_output(&mut world, 2, SCREEN);
    assert!(world.is_floating(WindowId(1)));
    world.handle_action(Action::SetFloating {
        id: WindowId(1),
        floating: false,
    });
    assert_eq!(placement(&world, 1).rect.w, 485);
}

/// A trailing sitter took in a dropped monitor's work, and the user opened
/// a window there and works in it: the replug carries the other monitor's
/// window home but leaves this view and its focus alone.
#[test]
fn a_replug_leaves_a_trailing_sitter_on_the_window_the_user_works_in() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopter_active, Some(AdopterView::Trailing));
    open(&mut world, 20);
    assert_eq!(focused(&world), Some(20));

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), Some(20), "the replug stole focus");
    assert!(placement(&world, 20).visible);
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 1
        })
    );
}

/// The same with the adopter's own workspace before the adopted block: the
/// replug must not switch back there, which would hand focus to a window
/// the user was not typing in.
#[test]
fn a_replug_does_not_send_focus_back_to_the_adopter_s_own_window() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    let evicted = evict_second(&mut world);
    assert_eq!(earlier_view(&world, 1, &evicted), Some(0));
    open(&mut world, 20);

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(focused(&world), Some(20), "focus moved to another window");
    assert!(placement(&world, 20).visible);
    assert!(!placement(&world, 1).visible);
}

/// The adopter only goes back while it still shows the adopted block: a
/// user who left the block for the trailing empty workspace stays there,
/// though that view is empty and focus is on nothing.
#[test]
fn a_replug_leaves_an_adopter_the_user_moved_to_its_trailing_empty_there() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    let evicted = evict_second(&mut world);
    assert_eq!(earlier_view(&world, 1, &evicted), Some(0));
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    assert_eq!(focused(&world), None);

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 1
        }),
        "the adopter left the trailing empty"
    );
    assert_eq!(focused(&world), None);
}

/// When the focused window is the one carried home, focus follows it and
/// the adopter goes back to the view it had before the adoption, even
/// though the adopted workspace keeps a window the user opened there.
#[test]
fn a_replug_carrying_the_focused_window_home_returns_the_adopter() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    let evicted = evict_second(&mut world);
    open(&mut world, 20);
    world.handle_action(Action::FocusWindowId(WindowId(10)));

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(world.focused_output(), Some(OutputId(3)));
    assert_eq!(focused(&world), Some(10));
    assert_eq!(placement(&world, 20).output, OutputId(1));
    assert!(
        placement(&world, 1).visible,
        "the adopter stayed on the block"
    );
}

/// Focus on a third monitor while the adopter shows the adopted work: the
/// replug empties that workspace, so the adopter goes back to its earlier
/// view rather than keep an empty one in the middle of its list.
#[test]
fn a_replug_that_empties_the_adopter_s_view_returns_it() {
    // Output 2 first in the list, so output 1 (next) adopts its work.
    let mut world = World::new(config());
    add_output(&mut world, 2, SCREEN);
    add_output(&mut world, 1, SECOND);
    add_output(&mut world, 4, Rect::new(1800, 0, 800, 600));
    open_on(&mut world, 1, 1, false);
    open_on(&mut world, 40, 4, false);
    open_on(&mut world, 10, 2, true);
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopted_by, Some(OutputId(1)));
    assert_eq!(earlier_view(&world, 1, &evicted), Some(0));
    world.handle_action(Action::FocusOutput(OutputId(4)));
    assert_eq!(focused(&world), Some(40));

    add_output(&mut world, 3, SCREEN);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(focused(&world), Some(40));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 0
        }),
        "the adopter is back on its own workspace, with no empty one left"
    );
}

#[test]
fn restoring_keeps_column_presets_and_focused_windows() {
    let mut world = two_workspace_world();
    world.handle_action(Action::FocusWindowId(WindowId(10)));
    world.handle_action(Action::CycleColumnWidth);
    let evicted = evict_second(&mut world);
    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);

    let preset = world
        .outputs
        .iter()
        .flat_map(|output| &output.workspaces)
        .flat_map(|ws| &ws.columns)
        .find(|column| column.windows.contains(&WindowId(10)))
        .map(|column| column.preset)
        .expect("window 10 is in the tree");
    assert_eq!(preset, 1, "the column preset crossed the eviction");
    // Window 10 was focused on output 2; its restored workspace focuses it
    // again (without moving session focus off output 1).
    world.handle_action(Action::FocusOutput(OutputId(3)));
    assert_eq!(focused(&world), Some(10));
}

#[test]
fn a_window_moved_by_hand_to_another_workspace_stays() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    // Carry 11 onto the adopter's own first workspace by hand.
    world.handle_action(Action::FocusWindowId(WindowId(11)));
    world.handle_action(Action::MoveWindowToWorkspaceIndex(0));
    assert_eq!(placement(&world, 11).output, OutputId(1));

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);

    assert_eq!(
        placement(&world, 11).output,
        OutputId(1),
        "the hand-moved window stays where it was put"
    );
    // Its old neighbours still go back, in order, around the gap.
    assert_eq!(placement(&world, 12).output, OutputId(3));
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(placement(&world, 13).output, OutputId(3));
}

#[test]
fn a_window_moved_by_hand_to_another_output_stays() {
    let mut world = two_workspace_world();
    add_output(&mut world, 3, SECOND);
    // Adopt onto output 1 (not the just-added output 3): focus it first, so
    // the eviction's adopter is output 1.
    world.handle_action(Action::FocusOutput(OutputId(1)));
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopted_by, Some(OutputId(1)));
    // Carry 11 onto the third output by hand.
    world.handle_action(Action::FocusWindowId(WindowId(11)));
    world.handle_action(Action::MoveFocusedWindowToOutput(OutputId(3)));
    assert_eq!(placement(&world, 11).output, OutputId(3));

    add_output(&mut world, 4, SECOND);
    world.restore_output(OutputId(4), evicted);

    assert_eq!(
        placement(&world, 11).output,
        OutputId(3),
        "the hand-moved window stays on the third output"
    );
    assert_eq!(placement(&world, 12).output, OutputId(4));
}

#[test]
fn a_closed_window_drops_out() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    close(&mut world, 11);
    close(&mut world, 12);

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);

    // ws1 emptied out entirely, so it is gone; ws0 is back, and the active
    // index clamps onto the trailing empty -- the workspace the user was on
    // no longer exists, so they land on a fresh empty one, not on ws0's
    // windows unasked.
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(placement(&world, 13).output, OutputId(3));
    assert_eq!(
        world.workspaces(OutputId(3)),
        Some(Workspaces {
            count: 2,
            active: 1
        })
    );
}

/// The removed output was on its trailing empty workspace, and one of its
/// workspaces emptied before the replug: the restored active index clamps
/// onto the shorter list's trailing empty, not past its end (which
/// `normalize` would turn into the first workspace).
#[test]
fn restoring_clamps_a_trailing_active_index_onto_the_shorter_list() {
    let mut world = world();
    add_output(&mut world, 2, SECOND);
    open(&mut world, 1);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open_on(&mut world, 11, 2, true);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    world.handle_action(Action::FocusOutput(OutputId(1)));
    let evicted = evict_second(&mut world);
    assert_eq!(
        evicted.snapshot.active, 2,
        "output 2 sat on its trailing empty"
    );
    close(&mut world, 11);

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(
        world.workspaces(OutputId(3)),
        Some(Workspaces {
            count: 2,
            active: 1
        })
    );
}

/// A trailing sitter goes back to its trailing empty workspace when the
/// focused window goes home, even though another adopted workspace keeps a
/// window: one floated by hand after the unplug, which the restore leaves
/// where it is.
#[test]
fn restoring_returns_a_trailing_sitter_home_past_a_workspace_that_stays() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open_on(&mut world, 11, 2, true);
    world.handle_action(Action::FocusWorkspace(Vertical::Up));
    assert_eq!(focused(&world), Some(10));
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopter_active, Some(AdopterView::Trailing));
    world.handle_event(Event::FloatingRequested {
        id: WindowId(11),
        floating: true,
        size: None,
    });
    assert_eq!(focused(&world), Some(10));

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(placement(&world, 11).output, OutputId(1));
    assert_eq!(world.focused_output(), Some(OutputId(3)));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 2
        }),
        "the adopter is back on its trailing empty workspace"
    );
}

/// What a shell republishing workspace names compares: the revision moves
/// when an unplug tags workspaces, and again when the replug clears the tags.
#[test]
fn the_origin_revision_moves_on_every_tag_and_every_clear() {
    let mut world = two_workspace_world();
    let start = world.origin_revision();
    let evicted = evict_second(&mut world);
    let tagged = world.origin_revision();
    assert_ne!(tagged, start);
    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_ne!(world.origin_revision(), tagged);
}

#[test]
fn restoring_an_empty_snapshot_or_onto_an_unknown_output_changes_nothing() {
    let mut world = two_workspace_world();
    // Output 1 holds window 1, so evict output 3 (added empty) for the empty
    // case.
    add_output(&mut world, 3, SECOND);
    let empty = world.evict_output(OutputId(3)).expect("output 3 exists");
    assert!(empty.snapshot.workspaces.is_empty());
    let before = world.arrange();
    world.restore_output(OutputId(1), empty);
    assert_eq!(world.arrange(), before);

    // Unknown new output: the evicted record is dropped, nothing moves.
    let evicted = evict_second(&mut world);
    world.restore_output(OutputId(99), evicted);
    for id in [10, 11, 12, 13] {
        assert_eq!(placement(&world, id).output, OutputId(1));
    }
}

#[test]
fn restoring_onto_the_adopter_changes_nothing() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    let before = world.arrange();
    world.restore_output(OutputId(1), evicted);
    assert_eq!(world.arrange(), before);
}

#[test]
fn a_floating_window_is_restored_floating() {
    let mut world = two_workspace_world();
    world.handle_action(Action::FocusWindowId(WindowId(10)));
    world.handle_action(Action::SetFloating {
        id: WindowId(10),
        floating: true,
    });
    assert!(placement(&world, 10).floating);
    let evicted = evict_second(&mut world);

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);

    let placed = placement(&world, 10);
    assert_eq!(placed.output, OutputId(3));
    assert!(placed.floating, "window 10 floats on the restored output");
}

#[test]
fn evicting_an_unknown_output_answers_none() {
    let mut world = world();
    assert_eq!(world.evict_output(OutputId(99)), None);
}

#[test]
fn evicting_the_last_output_parks_windows_for_the_next_one() {
    let mut world = world();
    open(&mut world, 1);
    let evicted = world.evict_output(OutputId(1)).expect("output 1 exists");
    assert_eq!(evicted.adopted_by, None);
    assert!(world.arrange().placements.is_empty());

    add_output(&mut world, 2, SECOND);
    world.restore_output(OutputId(2), evicted);
    assert_eq!(placement(&world, 1).output, OutputId(2));
}

#[test]
fn focus_output_index_reaches_outputs_by_position() {
    let mut world = two_workspace_world();
    world.handle_action(Action::FocusOutputIndex(1));
    assert_eq!(world.focused_output(), Some(OutputId(2)));
    assert_eq!(focused(&world), Some(11));
    world.handle_action(Action::FocusOutputIndex(0));
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), Some(1));
    // Out of range does nothing, like an unknown id.
    world.handle_action(Action::FocusOutputIndex(7));
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), Some(1));
}

#[test]
fn move_focused_window_to_output_index_carries_and_follows() {
    let mut world = two_workspace_world();
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::MoveFocusedWindowToOutputIndex(1));
    assert_eq!(placement(&world, 1).output, OutputId(2));
    assert_eq!(focused(&world), Some(1));
    assert_eq!(world.focused_output(), Some(OutputId(2)));
    // Out of range leaves the window where it is.
    world.handle_action(Action::MoveFocusedWindowToOutputIndex(7));
    assert_eq!(placement(&world, 1).output, OutputId(2));
}

#[test]
fn output_at_reports_creation_order() {
    let world = two_workspace_world();
    assert_eq!(world.output_at(0), Some(OutputId(1)));
    assert_eq!(world.output_at(1), Some(OutputId(2)));
    assert_eq!(world.output_at(2), None);
}

/// Returning to the pre-adopt view drops the emptied adopted workspace left
/// behind: the restore's first normalize can only keep it while it is
/// active, and the return moves the active workspace elsewhere. Without the
/// second normalize it strands a stray empty workspace (found by the
/// randomized invariant test).
#[test]
fn returning_leaves_no_emptied_adopted_workspace_behind() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    // A new window, carried onto the adopter's first adopted workspace by
    // hand, then back to the second: the active adopted workspace will
    // empty out entirely at restore while its neighbour keeps a window.
    open(&mut world, 20);
    world.handle_action(Action::MoveWindowToWorkspaceIndex(1));
    world.handle_action(Action::FocusWorkspaceIndex(2));
    // Carrying window 20 out left focus on window 12, which the restore
    // then carries home.
    assert_eq!(focused(&world), Some(12));

    add_output(&mut world, 3, SECOND);
    let moved = world.restore_output(OutputId(3), evicted);
    assert_eq!(moved, 4);
    assert_eq!(placement(&world, 20).output, OutputId(1));
    for id in [10, 11, 12, 13] {
        assert_eq!(placement(&world, id).output, OutputId(3), "window {id}");
    }
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 0
        }),
        "the adopter is back on its own workspace with no strays"
    );
    assert_eq!(world.focused_output(), Some(OutputId(3)));
    assert_eq!(focused(&world), Some(12));
}

/// The adopter focused on its own trailing empty workspace while another
/// monitor drops: the adopted workspaces join in front of it, and the
/// adopter keeps showing that empty workspace -- no view jump, and no
/// adopted window takes focus.
#[test]
fn evicting_while_the_adopter_sits_on_its_trailing_empty_keeps_it_there() {
    let mut world = two_workspace_world();
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 1
        })
    );
    assert_eq!(focused(&world), None);
    evict_second(&mut world);
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 4,
            active: 3
        })
    );
    assert_eq!(world.focused_output(), Some(OutputId(1)));
    assert_eq!(focused(&world), None);
    for id in [1, 10, 11, 12, 13] {
        assert!(!placement(&world, id).visible, "window {id}");
    }
}

/// The adopter was on its second workspace when the focused monitor
/// dropped: the restore returns it there, not to its first or its trailing
/// empty one.
#[test]
fn restoring_returns_the_adopter_to_a_view_past_its_first_workspace() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open(&mut world, 2);
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 1
        })
    );
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);

    let evicted = evict_second(&mut world);
    assert_eq!(evicted.adopted_at, 2);
    assert_eq!(earlier_view(&world, 1, &evicted), Some(1));
    assert_eq!(focused(&world), Some(10));

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(placement(&world, 10).output, OutputId(3));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 1
        }),
        "the adopter is back on its second workspace"
    );
    assert!(placement(&world, 2).visible);
}

/// After the unplug the user moved the adopter off the adopted block, onto
/// its trailing empty workspace: the restore leaves it there instead of
/// switching it back to the view it had before the adoption.
#[test]
fn restoring_leaves_an_adopter_the_user_moved_off_the_block_where_it_is() {
    let mut world = two_workspace_world();
    let evicted = evict_second(&mut world);
    assert_eq!(earlier_view(&world, 1, &evicted), Some(0));
    world.handle_action(Action::FocusWorkspaceIndex(3));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 4,
            active: 3
        })
    );

    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 1
        }),
        "the adopter stays on its trailing empty workspace"
    );
    assert!(!placement(&world, 1).visible);
}

/// A restored workspace whose floating window had focus gets it back when
/// the user goes to that monitor, though the session's focus was elsewhere
/// across the unplug.
#[test]
fn a_restored_workspace_keeps_focus_on_its_floating_window() {
    let mut world = world();
    add_output(&mut world, 2, SECOND);
    open(&mut world, 1);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 10, 2, true);
    open_on(&mut world, 11, 2, true);
    world.handle_event(Event::FloatingRequested {
        id: WindowId(11),
        floating: true,
        size: None,
    });
    assert_eq!(focused(&world), Some(11));
    world.handle_action(Action::FocusOutput(OutputId(1)));
    assert_eq!(focused(&world), Some(1));

    let evicted = evict_second(&mut world);
    add_output(&mut world, 3, SECOND);
    world.restore_output(OutputId(3), evicted);
    assert_eq!(focused(&world), Some(1), "the replug steals no focus");
    world.handle_action(Action::FocusOutput(OutputId(3)));
    assert_eq!(focused(&world), Some(11));
}

/// The third monitor of a row: right of output 2's `SECOND`.
const THIRD: Rect = Rect::new(1800, 0, 800, 600);

/// Output 1 takes in output 2's workspaces, then output 3's; output 2 comes
/// back first, which takes its block out from in front of output 3's. Output
/// 3's replug must still find its windows on the adopter, wherever that
/// earlier restore left them.
#[test]
fn a_replug_after_an_earlier_block_went_home_still_restores() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    add_output(&mut world, 3, THIRD);
    open_on(&mut world, 20, 2, false);
    open_on(&mut world, 30, 3, false);
    // Focus on output 1 across both unplugs: it adopts both blocks.
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    let second = world.evict_output(OutputId(2)).expect("output 2 exists");
    let third = world.evict_output(OutputId(3)).expect("output 3 exists");
    assert_eq!(second.adopted_by, Some(OutputId(1)));
    assert_eq!(third.adopted_by, Some(OutputId(1)));
    assert_eq!(placement(&world, 30).output, OutputId(1));

    add_output(&mut world, 4, SECOND);
    assert_eq!(world.restore_output(OutputId(4), second), 1);
    assert_eq!(placement(&world, 20).output, OutputId(4));

    add_output(&mut world, 5, THIRD);
    assert_eq!(
        world.restore_output(OutputId(5), third),
        1,
        "the second replug carried nothing home"
    );
    assert_eq!(placement(&world, 30).output, OutputId(5));
    assert_eq!(placement(&world, 1).output, OutputId(1));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 0
        }),
        "the adopter is left with only its own workspace"
    );
    assert_eq!(focused(&world), Some(1), "the replugs stole focus");
}

/// Output 1 sat on its second workspace when output 3, holding the focus,
/// went; output 2's block sat between that view and output 3's block, and
/// went home first. Output 3's replug carries the focus home, so the
/// adopter goes back to its view -- the workspace it showed, not whatever
/// now sits the same distance in front of the block.
#[test]
fn a_replug_returns_the_adopter_to_its_view_past_a_block_that_went_home_first() {
    let mut world = world();
    open(&mut world, 1);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open(&mut world, 2);
    add_output(&mut world, 2, SECOND);
    add_output(&mut world, 3, THIRD);
    open_on(&mut world, 20, 2, false);
    open_on(&mut world, 30, 3, false);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    let second = world.evict_output(OutputId(2)).expect("output 2 exists");
    world.handle_action(Action::FocusWindowId(WindowId(30)));
    let third = world.evict_output(OutputId(3)).expect("output 3 exists");
    assert_eq!(third.adopted_by, Some(OutputId(1)));
    assert_eq!(focused(&world), Some(30));

    add_output(&mut world, 4, SECOND);
    world.restore_output(OutputId(4), second);
    assert_eq!(placement(&world, 20).output, OutputId(4));
    assert_eq!(focused(&world), Some(30));

    add_output(&mut world, 5, THIRD);
    world.restore_output(OutputId(5), third);
    assert_eq!(placement(&world, 30).output, OutputId(5));
    assert_eq!(world.focused_output(), Some(OutputId(5)));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 3,
            active: 1
        }),
        "the adopter is back on its second workspace"
    );
    assert!(placement(&world, 2).visible);
    assert!(!placement(&world, 1).visible);
}

/// Two monitors went from under the same view: each removal switched the
/// adopter off its own workspace, so both records name that one workspace
/// as the view to return to. The first replug's return must leave it
/// findable by the second.
#[test]
fn two_records_naming_the_same_earlier_view_both_return_to_it() {
    // Output 2 first in the list, so output 1 (next) adopts its work.
    let mut world = World::new(config());
    add_output(&mut world, 2, SECOND);
    add_output(&mut world, 1, SCREEN);
    add_output(&mut world, 3, THIRD);
    open_on(&mut world, 1, 1, false);
    open_on(&mut world, 20, 2, false);
    open_on(&mut world, 30, 3, false);
    world.handle_action(Action::FocusWindowId(WindowId(20)));
    let second = world.evict_output(OutputId(2)).expect("output 2 exists");
    assert_eq!(second.adopted_by, Some(OutputId(1)));
    assert_eq!(earlier_view(&world, 1, &second), Some(0));
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_action(Action::FocusWindowId(WindowId(30)));
    let third = world.evict_output(OutputId(3)).expect("output 3 exists");
    assert_eq!(third.adopted_by, Some(OutputId(1)));
    assert_eq!(earlier_view(&world, 1, &third), Some(0));

    add_output(&mut world, 5, THIRD);
    world.restore_output(OutputId(5), third);
    assert_eq!(world.focused_output(), Some(OutputId(5)));
    assert!(placement(&world, 1).visible, "the first return missed");

    world.handle_action(Action::FocusWindowId(WindowId(20)));
    add_output(&mut world, 4, SECOND);
    world.restore_output(OutputId(4), second);
    assert_eq!(placement(&world, 20).output, OutputId(4));
    assert_eq!(world.focused_output(), Some(OutputId(4)));
    assert_eq!(
        world.workspaces(OutputId(1)),
        Some(Workspaces {
            count: 2,
            active: 0
        }),
        "the second return missed the shared view"
    );
    assert!(placement(&world, 1).visible);
}

/// A chained unplug: output 3 took in output 2's work, then went itself, and
/// output 1 took in both. Output 3's record holds output 2's workspace too
/// (it had it when it went), and output 2's record names an adopter that is
/// gone -- so output 3's replug carries both home, as it did by position.
#[test]
fn a_chained_unplug_s_middle_monitor_carries_the_first_one_s_work_home() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    add_output(&mut world, 3, THIRD);
    open_on(&mut world, 20, 2, false);
    open_on(&mut world, 30, 3, false);
    world.handle_action(Action::FocusWindowId(WindowId(20)));
    let second = world.evict_output(OutputId(2)).expect("output 2 exists");
    assert_eq!(second.adopted_by, Some(OutputId(3)));
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    let third = world.evict_output(OutputId(3)).expect("output 3 exists");
    assert_eq!(third.adopted_by, Some(OutputId(1)));
    assert_eq!(third.snapshot.workspaces.len(), 2);

    add_output(&mut world, 5, THIRD);
    assert_eq!(world.restore_output(OutputId(5), third), 2);
    assert_eq!(placement(&world, 30).output, OutputId(5));
    assert_eq!(placement(&world, 20).output, OutputId(5));
    assert_eq!(placement(&world, 1).output, OutputId(1));
}

/// The removed output sat on an empty workspace in front of its only
/// non-empty one: the adoption drops the empty one, so the window's
/// workspace is the snapshot's first, and the restore must find it under
/// that index -- not under its place in the unfiltered list.
#[test]
fn a_block_behind_an_empty_active_workspace_still_restores() {
    let mut world = world();
    open(&mut world, 1);
    add_output(&mut world, 2, SECOND);
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open_on(&mut world, 9, 2, true);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open_on(&mut world, 10, 2, true);
    world.handle_action(Action::FocusWorkspace(Vertical::Up));
    // Closing the active workspace's only window leaves it there, empty.
    close(&mut world, 9);
    assert_eq!(
        world.workspaces(OutputId(2)),
        Some(Workspaces {
            count: 3,
            active: 0
        }),
        "output 2 sits on an empty workspace in front of window 10's"
    );
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    let evicted = evict_second(&mut world);
    assert_eq!(evicted.snapshot.workspaces.len(), 1);

    add_output(&mut world, 3, SECOND);
    assert_eq!(world.restore_output(OutputId(3), evicted), 1);
    assert_eq!(placement(&world, 10).output, OutputId(3));
}
