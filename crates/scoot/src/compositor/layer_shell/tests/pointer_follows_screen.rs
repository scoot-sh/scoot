//! Pointer focus follows what is drawn under a pointer that is not moving:
//! a window, popup or layer surface appearing, going away or being moved by
//! the layout. A press goes to whatever the pointer last entered, so without
//! this it reaches a surface the user no longer sees there.
//!
//! Every assertion is on what the client's `wl_pointer` was sent, and no
//! test moves the pointer once the scene starts changing.

use super::*;
use scoot_core::{Action, Horizontal};
use scoot_ipc::PointerButton;
use smithay::reexports::wayland_server::Resource;
use smithay::wayland::compositor::{Barrier, CompositorHandler, add_blocker};

use crate::compositor::State;

/// The fixture with its pointer resting where the first window will be.
fn resting() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.state.pointer_move(ON_WINDOW.0, ON_WINDOW.1);
    fixture.settle();
    fixture
}

/// A window the pointer was *moved* onto, so that the tests of what changes
/// afterwards do not also depend on the first buffer being noticed.
fn on_a_window() -> Fixture {
    let mut fixture = resting();
    fixture.run(Step::MapWindow);
    fixture.state.pointer_move(ON_WINDOW.0, ON_WINDOW.1);
    fixture.settle();
    fixture
}

fn press(fixture: &mut Fixture, pressed: bool) {
    fixture.state.pointer_button(PointerButton::Left, pressed);
    fixture.settle();
}

/// A bar tall enough to cover the resting pointer, over the windows rather
/// than pushing them down.
fn cover() -> LayerSpec {
    LayerSpec {
        exclusive_zone: 0,
        ..LayerSpec::bar(60)
    }
}

fn map_cover(fixture: &mut Fixture) {
    fixture.run(Step::CreateLayer(cover()));
    fixture.run(Step::MapLayer {
        index: 0,
        color: BAR_BGRA,
    });
}

#[test]
fn a_window_appearing_under_a_resting_pointer_gets_it() {
    let mut fixture = resting();
    assert_eq!(fixture.pointer_focus(), None, "nothing is mapped yet");

    fixture.run(Step::MapWindow);

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    press(&mut fixture, true);
    press(&mut fixture, false);
    assert!(
        fixture.serials().button.is_some(),
        "a press with no motion before it did not reach the new window"
    );
}

#[test]
fn closing_the_window_under_the_pointer_enters_the_one_that_moves_there() {
    let mut fixture = on_a_window();
    fixture.run(Step::MapWindow);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    fixture.run(Step::DestroyWindow { index: 0 });

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(1)));
}

#[test]
fn a_window_that_unmaps_under_the_pointer_loses_it() {
    let mut fixture = on_a_window();
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    fixture.run(Step::UnmapWindow { index: 0 });

    assert_eq!(fixture.pointer_focus(), None);
}

#[test]
fn a_layout_change_that_brings_another_window_under_the_pointer_enters_it() {
    let mut fixture = on_a_window();
    fixture.run(Step::MapWindow);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    // The second window is focused: moving its column left swaps the two.
    fixture.state.act(Action::MoveColumn(Horizontal::Left));
    fixture.settle();

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(1)));
}

/// The window at `ON_WINDOW` once a bar with an exclusive zone has pushed it
/// down 10 under a still pointer. Returns where the pointer now is in the
/// window, and the motions the client had before.
fn push_down(mut fixture: Fixture) -> (Fixture, (f64, f64), usize) {
    let before = fixture.window_rect();
    let motions = fixture.pointer_motions().len();

    fixture.run(Step::CreateLayer(LayerSpec::bar(10)));
    fixture.run(Step::MapLayer {
        index: 0,
        color: BAR_BGRA,
    });

    let after = fixture.window_rect();
    assert_eq!(after.y, before.y + 10, "the bar moved the window");
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    let now = (
        ON_WINDOW.0 - f64::from(after.x),
        ON_WINDOW.1 - f64::from(after.y),
    );
    (fixture, now, motions)
}

/// [`push_down`] on a window that came to the pointer: nothing is said yet.
fn pushed_down_under_the_pointer() -> (Fixture, (f64, f64), usize) {
    let mut fixture = resting();
    fixture.run(Step::MapWindow);
    let (mut fixture, now, motions) = push_down(fixture);
    assert_eq!(
        fixture.pointer_motions().len(),
        motions,
        "a motion under a still pointer reads as the user's"
    );
    (fixture, now, motions)
}

#[test]
fn a_window_the_user_is_over_is_told_at_once_when_it_moves() {
    let (mut fixture, now, motions) = push_down(on_a_window());

    assert_eq!(fixture.pointer_motions()[motions..], [now]);
}

/// A key or a command moving a floating window under the pointer.
#[test]
fn a_floating_window_moved_under_the_users_pointer_is_told_where() {
    let mut fixture = Fixture::new();
    fixture.run(Step::MapWindow);
    fixture.state.act(Action::ToggleFloating);
    fixture.settle();
    let rect = fixture.window_rect();
    fixture
        .state
        .pointer_move(f64::from(rect.x + 20), f64::from(rect.y + 20));
    fixture.settle();
    let motions = fixture.pointer_motions().len();

    let id = *fixture.state.windows.keys().next().expect("the window");
    fixture.state.act(Action::MoveFloating {
        id,
        x: rect.x - 3,
        y: rect.y - 4,
    });
    fixture.settle();

    assert_eq!(fixture.window_rect().x, rect.x - 3, "the window moved");
    assert_eq!(fixture.pointer_motions()[motions..], [(23.0, 24.0)]);
}

#[test]
fn a_window_moved_under_the_pointer_is_told_where_before_the_next_button() {
    let (mut fixture, now, motions) = pushed_down_under_the_pointer();

    press(&mut fixture, true);
    press(&mut fixture, false);

    assert_eq!(fixture.pointer_motions()[motions..], [now]);
    let Ack::Buttons(buttons) = fixture.run(Step::ReportButtons) else {
        panic!("the button probe should report what the client saw");
    };
    assert_eq!(
        buttons,
        [(Focused::Window(0), motions + 1); 2],
        "the position arrives ahead of the press"
    );
}

/// An output change re-places the pointer, which mostly leaves it where it
/// is: no more a motion than any other re-check.
#[test]
fn re_placing_an_unmoved_pointer_sends_no_motion() {
    let (mut fixture, _, motions) = pushed_down_under_the_pointer();

    fixture.state.rehome_pointer();
    fixture.settle();

    assert_eq!(fixture.pointer_motions().len(), motions);
}

#[test]
fn a_window_moved_under_the_pointer_is_told_where_before_a_scroll() {
    let (mut fixture, now, motions) = pushed_down_under_the_pointer();

    fixture.state.scroll(0.0, 15.0);
    fixture.settle();
    fixture.state.scroll(0.0, 15.0);
    fixture.settle();

    assert_eq!(fixture.pointer_motions()[motions..], [now]);
}

/// `enter` alone says the surface came to the pointer; a `motion` says the
/// user moved. Clients leave hover selection and timers to the second.
#[test]
fn a_surface_that_comes_to_a_still_pointer_is_entered_without_a_motion() {
    let mut fixture = resting();

    fixture.run(Step::MapWindow);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Popup(0)));
    map_cover(&mut fixture);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Layer(0)));

    assert_eq!(fixture.pointer_motions(), []);
}

#[test]
fn a_move_onto_a_surface_is_an_enter_and_a_motion() {
    let mut fixture = Fixture::new();
    fixture.run(Step::MapWindow);
    fixture.state.pointer_move(ON_DESKTOP.0, ON_DESKTOP.1);
    fixture.settle();
    let motions = fixture.pointer_motions().len();

    fixture.state.pointer_move(ON_WINDOW.0, ON_WINDOW.1);
    fixture.settle();

    let rect = fixture.window_rect();
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    assert_eq!(
        fixture.pointer_motions()[motions..],
        [(
            ON_WINDOW.0 - f64::from(rect.x),
            ON_WINDOW.1 - f64::from(rect.y)
        )]
    );
}

/// A tooltip's shape: drawn under the pointer with an empty input region. The
/// pointer stays where it was, so the client has no `leave` to close it on.
#[test]
fn a_popup_that_takes_no_input_does_not_take_the_pointer() {
    let mut fixture = on_a_window();
    let Ack::Crossings(enters, leaves) = fixture.run(Step::ReportCrossings) else {
        panic!("the crossing probe should report what the client saw");
    };

    fixture.run(Step::MapPassthroughPopup { color: BAR_BGRA });
    fixture.tick(std::time::Duration::from_millis(100));

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    let Ack::Crossings(now_enters, now_leaves) = fixture.run(Step::ReportCrossings) else {
        panic!("the crossing probe should report what the client saw");
    };
    assert_eq!((now_enters, now_leaves), (enters, leaves));
}

/// Nothing is sent that a client did not cause: a popup over the still
/// pointer is one `leave` and one `enter`, and then silence until a client
/// changes something. A client that opened on `enter` and closed on `leave`
/// would be going round by its own requests; one that waits for `motion`
/// gets none, so it cannot go round at all.
#[test]
fn a_popup_over_a_still_pointer_is_entered_once_and_left_once() {
    let mut fixture = on_a_window();
    let crossings = |fixture: &mut Fixture| {
        let Ack::Crossings(enters, leaves) = fixture.run(Step::ReportCrossings) else {
            panic!("the crossing probe should report what the client saw");
        };
        (enters, leaves)
    };
    let (enters, leaves) = crossings(&mut fixture);
    let motions = fixture.pointer_motions().len();

    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    fixture.tick(std::time::Duration::from_millis(100));
    assert_eq!(crossings(&mut fixture), (enters + 1, leaves + 1));

    fixture.run(Step::DestroyPopup);
    fixture.tick(std::time::Duration::from_millis(100));
    // The popup's surface is gone, so there is no `leave` for it.
    assert_eq!(crossings(&mut fixture).0, enters + 2);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    assert_eq!(fixture.pointer_motions().len(), motions);
}

#[test]
fn a_repaint_that_moves_nothing_sends_no_pointer_events() {
    let mut fixture = on_a_window();
    let motions = fixture.pointer_motions().len();
    let enter = fixture.serials().pointer_enter;

    for _ in 0..3 {
        fixture.run(Step::RepaintWindow { index: 0 });
    }

    assert_eq!(fixture.pointer_motions().len(), motions);
    assert_eq!(fixture.serials().pointer_enter, enter);
}

#[test]
fn a_layer_surface_takes_the_pointer_while_it_covers_it() {
    let mut fixture = on_a_window();

    map_cover(&mut fixture);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Layer(0)));

    fixture.run(Step::UnmapLayer { index: 0 });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    fixture.run(Step::RemapLayer {
        index: 0,
        color: BAR_BGRA,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Layer(0)));

    // The role alone: no commit and no surface destroy says it is gone.
    fixture.run(Step::DestroyLayerRole { index: 0 });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

#[test]
fn a_popup_takes_the_pointer_while_it_is_under_it() {
    let mut fixture = on_a_window();

    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Popup(0)));

    // The role alone: no commit and no surface destroy says it is gone.
    fixture.run(Step::DestroyPopupRole);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

/// Clicking a column that is partly off screen focuses it, which scrolls the
/// view: the press is still for the window pressed, at the point pressed, and
/// the client is not told the pointer moved while its button is down.
#[test]
fn a_press_that_scrolls_the_view_still_reaches_the_window_pressed() {
    let mut fixture = Fixture::new();
    fixture.run(Step::MapWindow);
    fixture.run(Step::MapWindow);
    // The second column widened to two thirds, then the view back on the
    // first: the second starts on screen and runs off it.
    fixture.state.act(Action::SetColumnWidth(2));
    fixture.state.act(Action::FocusColumn(Horizontal::Left));
    fixture.settle();
    let arrangement = fixture.state.world.arrange();
    let (index, cut) = arrangement
        .placements
        .iter()
        .enumerate()
        .find(|(_, p)| p.visible && p.rect.x > 0 && p.rect.x + p.rect.w > CANVAS)
        .map(|(index, p)| (index, p.rect))
        .unwrap_or_else(|| panic!("a column cut off by the right edge: {arrangement:?}"));
    // Near the far edge of what the window drew, so that scrolling it into
    // view takes it out from under the pointer.
    let at = (f64::from(cut.x + 35), f64::from(cut.y + 5));
    fixture.state.pointer_move(at.0, at.1);
    fixture.settle();
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(index)));

    press(&mut fixture, true);
    assert!(
        fixture.window_at(index).x < cut.x,
        "focusing the column did not scroll it into view"
    );
    // A client redraws once focused, with the button still down.
    fixture.run(Step::RepaintWindow { index });
    press(&mut fixture, false);

    let Ack::Buttons(buttons) = fixture.run(Step::ReportButtons) else {
        panic!("the button probe should report what the client saw");
    };
    let [(pressed, at_press), (released, at_release)] = buttons[..] else {
        panic!("one press and one release, not {buttons:?}");
    };
    assert_eq!(pressed, Focused::Window(index));
    assert_eq!(released, Focused::Window(index));
    assert_eq!(
        at_press, at_release,
        "the pointer moved under a held button"
    );
    // With the button up, the pointer is on what the scroll left under it.
    assert_ne!(fixture.pointer_focus(), Some(Focused::Window(index)));
}

/// The press holds the pointer on the surface it landed on, however the
/// scene changes, and the release hands it to what is there by then.
#[test]
fn a_held_button_keeps_the_pointer_until_it_is_released() {
    let mut fixture = on_a_window();
    press(&mut fixture, true);

    map_cover(&mut fixture);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    press(&mut fixture, false);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Layer(0)));
}

#[test]
fn a_popup_grab_survives_the_windows_changing_under_the_pointer() {
    let mut fixture = on_a_window();
    press(&mut fixture, true);
    press(&mut fixture, false);
    let serial = fixture.serials().button.expect("the window saw the press");
    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: Some(GrabSource::Serial(serial)),
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Popup(0)));

    fixture.run(Step::RepaintWindow { index: 0 });
    fixture.run(Step::MapWindow);

    assert_eq!(fixture.popup_dones(), 0, "the menu was dismissed");
    assert_eq!(fixture.pointer_focus(), Some(Focused::Popup(0)));
}

#[test]
fn nothing_appearing_behind_the_lock_gets_the_pointer() {
    let mut fixture = resting();
    fixture.run(Step::LockSession);

    fixture.run(Step::MapWindow);
    map_cover(&mut fixture);

    assert_eq!(fixture.pointer_focus(), None);
}

/// The compositor re-running its own hit test is not someone at the machine.
#[test]
fn following_the_screen_does_not_end_an_idle_period() {
    let mut fixture = resting();
    fixture.run(Step::WatchIdle { timeout_ms: 50 });
    fixture.tick(std::time::Duration::from_millis(200));
    let Ack::Idle(1, 0) = fixture.run(Step::ReportIdle) else {
        panic!("the seat should have gone idle once");
    };

    fixture.run(Step::MapWindow);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    let Ack::Idle(idled, resumed) = fixture.run(Step::ReportIdle) else {
        panic!("the idle probe should report what the client saw");
    };
    assert_eq!((idled, resumed), (1, 0));
}

/// The hit test runs for a commit that changes a tree's shape, not for a
/// repaint: with a popup open each run allocates.
#[test]
fn a_repaint_does_not_run_the_hit_test_again() {
    let mut fixture = on_a_window();
    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    let rechecks = fixture.state.pointer_rechecks;

    for _ in 0..3 {
        fixture.run(Step::RepaintWindow { index: 0 });
        fixture.run(Step::RepaintPopup);
    }

    assert_eq!(fixture.state.pointer_rechecks, rechecks);
}

#[test]
fn a_window_that_shrinks_from_under_the_pointer_loses_it() {
    let mut fixture = on_a_window();

    fixture.run(Step::ResizeWindow { index: 0, size: 10 });
    assert_eq!(fixture.pointer_focus(), None);

    fixture.run(Step::ResizeWindow {
        index: 0,
        size: WINDOW_BUFFER,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

#[test]
fn an_input_region_change_under_the_pointer_is_followed() {
    let mut fixture = on_a_window();

    fixture.run(Step::WindowInput {
        index: 0,
        takes_input: false,
    });
    assert_eq!(fixture.pointer_focus(), None);

    fixture.run(Step::WindowInput {
        index: 0,
        takes_input: true,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

/// A subsurface is applied with its parent's commit: what is under the
/// pointer changes without the window's own size changing.
#[test]
fn a_subsurface_that_comes_and_goes_under_the_pointer_is_followed() {
    let mut fixture = on_a_window();

    fixture.run(Step::AddSubsurface);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Other));

    // Moved off the pointer, by the parent's commit alone.
    fixture.run(Step::MoveSubsurface { x: 30, y: 0 });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

/// Two subsurfaces of one size in one place differ only in which is on top.
#[test]
fn a_subsurface_raised_over_another_takes_the_pointer() {
    let mut fixture = on_a_window();
    fixture.run(Step::AddSubsurface);
    fixture.run(Step::SwapSubsurfaces);
    let Ack::Crossings(enters, _) = fixture.run(Step::ReportCrossings) else {
        panic!("the crossing probe should report what the client saw");
    };

    fixture.run(Step::SwapSubsurfaces);

    let Ack::Crossings(now, _) = fixture.run(Step::ReportCrossings) else {
        panic!("the crossing probe should report what the client saw");
    };
    assert_eq!(now, enters + 1);
}

/// New window geometry shifts where the surface is drawn.
#[test]
fn a_window_geometry_change_that_moves_the_surface_is_followed() {
    let mut fixture = on_a_window();

    fixture.run(Step::WindowGeometry { x: 20, y: 20 });

    assert_eq!(fixture.pointer_focus(), None);
}

#[test]
fn a_popup_repositioned_from_under_the_pointer_loses_it() {
    let mut fixture = on_a_window();
    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Popup(0)));

    fixture.run(Step::RepositionPopup { x: 100 });

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

/// A margin moves a layer surface without changing its size or any zone.
#[test]
fn a_layer_surface_moved_by_its_margin_is_followed() {
    let mut fixture = on_a_window();
    map_cover(&mut fixture);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Layer(0)));

    fixture.run(Step::SetLayerMargin { index: 0, top: 100 });

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
}

/// Explicit sync holds a commit until its acquire point signals, which is
/// seen by another source than the client's: no dispatch of client requests
/// follows to ask again.
#[test]
fn a_commit_released_outside_a_client_dispatch_is_followed() {
    let mut fixture = resting();
    fixture.run(Step::MapWindow);
    // Past the 40 square the window drew.
    fixture.state.pointer_move(70.0, ON_WINDOW.1);
    fixture.settle();
    let window = fixture
        .state
        .windows
        .values()
        .next()
        .and_then(|window| window.toplevel().map(|t| t.wl_surface().clone()))
        .expect("the window");
    let barrier = Barrier::new(false);
    add_blocker(&window, barrier.clone());
    fixture.run(Step::ResizeWindow { index: 0, size: 80 });
    let pointer = fixture.state.seat.get_pointer().expect("a pointer");
    assert!(pointer.current_focus().is_none(), "the commit is held");

    barrier.signal();
    let client = window.client().expect("the client");
    let display = fixture.state.display_handle.clone();
    fixture
        .state
        .client_compositor_state(&client)
        .blocker_cleared(&mut fixture.state, &display);
    crate::compositor::post_dispatch(&mut fixture.state);

    assert_eq!(
        pointer.current_focus().map(|focus| focus.surface().clone()),
        Some(window)
    );
}

/// A layer surface drawn over a confined window leaves the confinement, and
/// the pointer, where they were; the next motion answers it as any other.
#[test]
fn a_confinement_outlives_a_cover_drawn_over_its_window() {
    let mut fixture = on_a_window();
    fixture.run(Step::ConfineWindow { index: 0 });

    map_cover(&mut fixture);
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    fixture.state.pointer_move(ON_WINDOW.0 + 1.0, ON_WINDOW.1);
    fixture.settle();
    assert_eq!(fixture.pointer_focus(), Some(Focused::Layer(0)));
}

/// The same for the window's own menu, which is part of the window the hit
/// test finds but not of the surface the pointer is confined to.
#[test]
fn a_confinement_outlives_its_own_windows_menu() {
    let mut fixture = on_a_window();
    fixture.run(Step::ConfineWindow { index: 0 });

    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));

    fixture.state.pointer_move(ON_WINDOW.0 + 1.0, ON_WINDOW.1);
    fixture.settle();
    assert_eq!(fixture.pointer_focus(), Some(Focused::Popup(0)));
}

#[test]
fn a_confined_window_that_closes_gives_the_pointer_up() {
    let mut fixture = on_a_window();
    fixture.run(Step::MapWindow);
    fixture.run(Step::ConfineWindow { index: 0 });

    fixture.run(Step::DestroyWindow { index: 0 });

    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(1)));
}

/// The same, measured: a repaint under an open popup adds no heap allocation
/// to the commit path, though the hit test it skips would.
#[cfg(target_os = "linux")]
#[test]
fn a_repaint_under_a_popup_allocates_nothing_to_follow_the_screen() {
    let mut fixture = on_a_window();
    fixture.run(Step::MapPopup {
        parent: PopupParent::Window,
        color: BAR_BGRA,
        grab: None,
    });
    let window = fixture
        .state
        .windows
        .values()
        .next()
        .and_then(|window| window.toplevel().map(|t| t.wl_surface().clone()))
        .expect("the window");
    // One commit and the dispatch's own passes after it, `check` last.
    let mut allocations = |check: fn(&mut State)| {
        let state = &mut fixture.state;
        let mut run = || {
            CompositorHandler::commit(state, &window);
            state.flush_window_commits();
            check(state);
        };
        // Past what allocates once: the list's capacity, a surface's entry.
        run();
        run();
        scootbg_mem::count_allocations(|| (0..100).for_each(|_| run())).1
    };

    let without = allocations(|state| state.pointer_committed.clear());
    let with = allocations(State::flush_stale_pointer_focus);
    let hit_testing = allocations(|state| {
        state.pointer_stale = true;
        state.flush_stale_pointer_focus();
    });

    assert!(hit_testing > without, "premise: the hit test allocates");
    assert_eq!(with, without);
}
