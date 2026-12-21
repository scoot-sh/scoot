//! A dead X server takes what it put on the Wayland clipboard and primary
//! selection with it (`State::forget_x11_selections`, from the window
//! manager's `disconnected`). Nothing else would: a dead server sends no
//! `SelectionClear` for its owners, so without the sweep both selections
//! would stay offered to every Wayland client and clipboard manager, for a
//! paste with nothing left to convert from.

use super::clipboard::{X_UTF8, clipboard, control_offered, selection_name};
use super::live::id_of_xid;
use super::peer::Which;
use super::tool_on_path;
use super::x11::eventually;
use super::xsel::{Owner, OwnerManner, patterned};

/// The X clipboard and primary selection both crossed to Wayland; the
/// server dies mid-session (killed by display number, as
/// `a_dead_server_is_loud_and_the_session_survives` does); neither is left
/// on the Wayland side.
#[test]
fn a_dead_server_takes_its_selections_off_the_wayland_side() {
    const TEST: &str = "a_dead_server_takes_its_selections_off_the_wayland_side";
    if !tool_on_path(TEST, "pkill") {
        return;
    }
    let Some((mut live, x, _)) = clipboard(TEST) else {
        return;
    };
    let owners = [Which::Clipboard, Which::Primary].map(|which| {
        Owner::start(
            live.display,
            selection_name(which),
            X_UTF8,
            patterned(64),
            OwnerManner::default(),
        )
    });
    live.drain();
    for which in [Which::Clipboard, Which::Primary] {
        assert!(
            control_offered(&mut live, which).is_some(),
            "the X {which:?} never crossed to Wayland"
        );
    }
    let xid = live
        .fixture
        .state
        .window(x)
        .and_then(|window| window.x11_surface())
        .map(|x11| x11.window_id())
        .expect("the fixture's X window");

    // The bracket keeps `pkill -f` from matching its own command line.
    let killed = std::process::Command::new("pkill")
        .args(["-f", &format!("[X]wayland :{}( |$)", live.display)])
        .status()
        .expect("pkill runs");
    assert!(killed.success(), "pkill should find the test's server");
    // The sweep of the dead server's windows runs in the same callback, just
    // before the selections are forgotten.
    eventually(
        &mut live.fixture,
        "the dead server's window leaving the layout",
        |fixture| id_of_xid(&fixture.state, xid).is_none(),
    );
    for which in [Which::Clipboard, Which::Primary] {
        assert_eq!(
            control_offered(&mut live, which),
            None,
            "the X server is dead but its {which:?} is still on the Wayland side"
        );
    }
    for owner in owners {
        owner.abandon();
    }
}
