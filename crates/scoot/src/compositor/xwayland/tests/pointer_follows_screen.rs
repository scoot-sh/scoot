//! An X window that appears, or moves, under a pointer that is not moving
//! takes the next press: XWayland only learns where the pointer is from
//! what scoot sends the surface, so without a `wl_pointer.enter` the press
//! goes nowhere, or to what the pointer was on before.
//!
//! No test moves the pointer once the scene starts changing.

use scoot_ipc::PointerButton;
use x11rb::protocol::Event as XEvent;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, EventMask, Window as XWindow,
};

use super::live::{BLUE, CANVAS, Live, RED, live};
use super::x11::{Props, XClient, eventually};
use crate::compositor::pointer_focus::PointerFocus;

/// Where the pointer rests: the middle of the output, bare until something
/// is mapped there.
const MIDDLE: f64 = (CANVAS / 2) as f64;

/// The fixture with its pointer resting at `(x, y)`.
fn resting(test: &str, x: f64, y: f64) -> Option<Live> {
    let mut live = live(test)?;
    live.fixture.state.pointer_move(x, y);
    live.fixture.settle();
    Some(live)
}

fn select_buttons(x: &XClient, window: XWindow) {
    x.conn
        .change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE),
        )
        .expect("an attributes request")
        .check()
        .expect("the X server accepted the event mask");
}

/// Waits until `xid` is what is drawn at `(x, y)`: the hit test, which is
/// not the pointer focus under test.
fn drawn_at(live: &mut Live, xid: XWindow, x: f64, y: f64) {
    eventually(&mut live.fixture, "the X window drawn there", |fixture| {
        matches!(
            fixture.state.surface_under((x, y).into()),
            Some((PointerFocus::X11 { window, .. }, _)) if window.window_id() == xid
        )
    });
}

/// Presses and releases where the pointer rests, and waits for `window`'s
/// client to see both.
fn assert_press_reaches(live: &mut Live, window: XWindow) {
    live.drain();
    live.fixture.state.pointer_button(PointerButton::Left, true);
    live.fixture
        .state
        .pointer_button(PointerButton::Left, false);
    let (mut press, mut release) = (false, false);
    let x = &live.x;
    eventually(&mut live.fixture, "the press and release", |_| {
        for event in x.drain() {
            match event {
                XEvent::ButtonPress(e) if e.event == window => press = true,
                XEvent::ButtonRelease(e) if e.event == window => release = true,
                _ => {}
            }
        }
        press && release
    });
}

#[test]
fn a_press_on_an_x_dialog_that_appeared_under_the_pointer_reaches_it() {
    let test = "a_press_on_an_x_dialog_that_appeared_under_the_pointer_reaches_it";
    let Some(mut live) = resting(test, MIDDLE, MIDDLE) else {
        return;
    };

    let dialog = live.x.map(&Props {
        dialog: true,
        ..Props::new(RED)
    });
    select_buttons(&live.x, dialog);
    let id = live.managed(dialog);
    assert!(live.placement(id).floating, "a dialog floats, centred");
    drawn_at(&mut live, dialog, MIDDLE, MIDDLE);

    assert_press_reaches(&mut live, dialog);
}

#[test]
fn a_press_on_an_x_menu_that_appeared_under_the_pointer_reaches_it() {
    let test = "a_press_on_an_x_menu_that_appeared_under_the_pointer_reaches_it";
    let Some(mut live) = resting(test, MIDDLE, MIDDLE) else {
        return;
    };

    let menu = live.x.map(&Props {
        override_redirect: true,
        rect: (150, 150, 100, 100),
        ..Props::new(BLUE)
    });
    select_buttons(&live.x, menu);
    drawn_at(&mut live, menu, MIDDLE, MIDDLE);

    assert_press_reaches(&mut live, menu);
}

/// A menu that moves itself draws nothing: only the X server says it is now
/// under the pointer.
#[test]
fn a_press_on_an_x_menu_that_moved_under_the_pointer_reaches_it() {
    let test = "a_press_on_an_x_menu_that_moved_under_the_pointer_reaches_it";
    let Some(mut live) = resting(test, MIDDLE, MIDDLE) else {
        return;
    };
    let menu = live.x.map(&Props {
        override_redirect: true,
        rect: (10, 10, 100, 100),
        ..Props::new(BLUE)
    });
    select_buttons(&live.x, menu);
    drawn_at(&mut live, menu, 50.0, 50.0);
    live.drain();

    live.x
        .conn
        .configure_window(menu, &ConfigureWindowAux::new().x(150).y(150))
        .expect("a configure request")
        .check()
        .expect("the X server moved the menu");
    drawn_at(&mut live, menu, MIDDLE, MIDDLE);

    assert_press_reaches(&mut live, menu);
}

#[test]
fn a_press_after_an_x_window_closes_reaches_the_one_that_took_its_place() {
    let test = "a_press_after_an_x_window_closes_reaches_the_one_that_took_its_place";
    let Some(mut live) = live(test) else {
        return;
    };
    let first = live.x.map(&Props::new(RED));
    let first_id = live.managed(first);
    let second = live.x.map(&Props::new(BLUE));
    live.managed(second);
    select_buttons(&live.x, second);
    let rect = live.placement(first_id).rect;
    // Inside the first column, which the second takes over.
    let (x, y) = (f64::from(rect.x + 20), f64::from(rect.y + 20));
    drawn_at(&mut live, first, x, y);
    live.fixture.state.pointer_move(x, y);
    live.fixture.settle();

    live.x.unmap(first);
    drawn_at(&mut live, second, x, y);

    assert_press_reaches(&mut live, second);
}
