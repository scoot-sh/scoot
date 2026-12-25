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

#[test]
fn a_window_moved_under_the_pointer_is_told_where_the_pointer_now_is() {
    let mut fixture = on_a_window();
    let before = fixture.window_rect();

    // A bar with an exclusive zone pushes the window down 10.
    fixture.run(Step::CreateLayer(LayerSpec::bar(10)));
    fixture.run(Step::MapLayer {
        index: 0,
        color: BAR_BGRA,
    });

    let after = fixture.window_rect();
    assert_eq!(after.y, before.y + 10, "the bar moved the window");
    assert_eq!(fixture.pointer_focus(), Some(Focused::Window(0)));
    assert_eq!(
        fixture.pointer_motions().last(),
        Some(&(
            ON_WINDOW.0 - f64::from(after.x),
            ON_WINDOW.1 - f64::from(after.y)
        ))
    );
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
