//! The open center follows the bell as it is now, never a remembered
//! layout: a click on a bell the bar's reload moved opens under it (the
//! click says where it is), a keyboard open asks the bar first (also in a
//! fresh session whose bar mapped after the first push), and a bar
//! killed under the open panel sends it back to its corner.
//!
//! Needs what `center_bell.rs` needs (a private `dbus-daemon`, `scoot`
//! and `scootbar` beside the test binary), and skips the same way.

use std::time::{Duration, Instant};

use scoot_dbus::conn;

#[path = "bell_rig/mod.rs"]
mod bell_rig;
use bell_rig::*;

/// Opened by `args` with the bell on the left of the second output's bar:
/// clamped a margin in from the output's left, never the configured
/// corner (top right).
fn at_left(ox: i64, bar_bottom: i64) -> impl Fn([i64; 4]) -> bool {
    move |[x, y, w, _]| w == WIDTH && x == ox + GAP && y == bar_bottom + GAP
}

#[test]
fn a_bell_the_bars_reload_moved_is_where_the_panel_opens() {
    let Some((bus, session, bar)) = setup("bell-moved") else {
        return;
    };
    let mut daemon = spawn_notify(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_served(&session, &bus);
    let (name, ox, ow) = second_output(&session);

    // The bell in the middle, and one push, so the daemon knows it there.
    let mut bar_child = spawn_bar(&session, &bus, &bar);
    let (bell, _) = until_bell(&session, &bus, &bar, &name, "in the middle", |_| true);
    let middle = bell[0] + bell[2] / 2;
    assert!(middle > ox + WIDTH && middle < ox + ow - WIDTH, "{bell:?}");
    notify(&mut client, 801);
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the middle bell",
        |[x, _, w, _]| (x + w / 2 - middle).abs() <= 1,
    );
    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());

    // A reload moves the bell to the bar's left; nothing is pushed since.
    write_bar_config(&session, "left");
    let mut reload = std::process::Command::new(&bar);
    reload.args(["msg", "reload"]);
    env(&mut reload, &session, &bus);
    assert!(run(reload).is_some(), "the bar reloads: {}", logs(&session));
    let (bell, bar_bottom) = until_bell(&session, &bus, &bar, &name, "on the left", |bell| {
        bell[0] + bell[2] / 2 < ox + WIDTH / 2
    });

    // A keyboard open asks the bar, and opens under where the bell is now.
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the moved bell (asked)",
        at_left(ox, bar_bottom),
    );
    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());
    until_closed(&session, &bus);

    // The variable the bell sets wins over asking: here it names the
    // output's middle, where no bell is, and the panel opens there.
    let mut open = std::process::Command::new(notify_bin());
    open.args(["msg", "center", "open", "--output", &name]);
    env(&mut open, &session, &bus);
    open.env("SCOOTNOTIFY_BELL", format!("{},{}", ow / 2, ow));
    assert!(run(open).is_some(), "opened: {}", logs(&session));
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the variable's bell",
        |[x, _, w, _]| (x + w / 2 - (ox + ow / 2)).abs() <= 1,
    );
    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());
    until_closed(&session, &bus);

    // A real click on the bell: the bar passes where the bell is.
    std::thread::sleep(Duration::from_millis(400));
    let click = format!(
        r#"{{"type":"click","x":{},"y":{},"button":"left"}}"#,
        bell[0] + bell[2] / 2,
        bell[1] + bell[3] / 2
    );
    assert_eq!(session.scoot_ipc(&click)["type"], "ok");
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the clicked bell",
        at_left(ox, bar_bottom),
    );

    kill(&mut daemon);
    kill(&mut bar_child);
}

#[test]
fn a_bar_that_maps_after_the_first_push_is_asked_on_open() {
    let Some((bus, session, bar)) = setup("bell-late") else {
        return;
    };
    let mut daemon = spawn_notify(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_served(&session, &bus);
    let (name, ox, _) = second_output(&session);
    // The first push finds no bar.
    notify(&mut client, 901);
    std::thread::sleep(Duration::from_millis(300));

    // The bar maps afterwards, its bell on the left.
    write_bar_config(&session, "left");
    let mut bar_child = spawn_bar_as_configured(&session, &bus, &bar);
    let (_, bar_bottom) = until_bell(&session, &bus, &bar, &name, "on the left", |_| true);

    // No further notification: opening from the keyboard asks the bar.
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the late bar's bell",
        at_left(ox, bar_bottom),
    );

    kill(&mut daemon);
    kill(&mut bar_child);
}

#[test]
fn a_bar_killed_under_the_open_panel_sends_it_to_its_corner() {
    let Some((bus, session, bar)) = setup("bell-killed") else {
        return;
    };
    let mut daemon = spawn_notify(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_served(&session, &bus);
    let (name, ox, ow) = second_output(&session);
    write_bar_config(&session, "left");
    let mut bar_child = spawn_bar_as_configured(&session, &bus, &bar);
    let (_, bar_bottom) = until_bell(&session, &bus, &bar, &name, "on the left", |_| true);
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the bell",
        at_left(ox, bar_bottom),
    );

    // The bar dies (its socket left behind); the next push finds no bar.
    kill(&mut bar_child);
    notify(&mut client, 1001);
    let corner = |[x, y, w, _]: [i64; 4]| w == WIDTH && x + w == ox + ow - GAP && y == GAP;
    until_panel(&session, &bus, &mut daemon, "back in its corner", corner);

    // Reopened with no bar to ask: still the corner.
    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());
    until_closed(&session, &bus);
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "reopened in its corner",
        corner,
    );

    kill(&mut daemon);
}

/// Spins until the panel reports closed.
fn until_closed(session: &scootui::test_support::Session, bus: &scoot_dbus::testdaemon::Daemon) {
    let start = Instant::now();
    loop {
        let closed = notify_msg(session, bus, &["center"])
            .and_then(|out| serde_json::from_str::<serde_json::Value>(&out).ok())
            .is_some_and(|status| status["open"] == false);
        if closed {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "never closed");
        std::thread::sleep(Duration::from_millis(100));
    }
}
