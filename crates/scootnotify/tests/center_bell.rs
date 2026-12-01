//! The notification center against a real bar on a headless scoot with
//! two outputs: with no bar it opens in its configured corner; with the
//! bar's bell in the bar's center section it opens centered under that
//! output's bell (from the bar's own `layout` reply), one gap under the
//! bar; a reload that moves the margin moves the open panel; and once it
//! has settled the daemon sleeps (its timer disarmed, no frame loop).
//!
//! Needs a private `dbus-daemon`, a `scoot` binary and a `scootbar`
//! binary beside the test binary (CI builds `-p scoot -p scootnotify
//! -p scootbar`): without any of them the tests skip, saying so, unless
//! `SCOOTNOTIFY_REQUIRE_SCOOT` / `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON` is set.

use std::time::{Duration, Instant};

use scoot_dbus::conn;

#[path = "bell_rig/mod.rs"]
mod bell_rig;
use bell_rig::*;

#[test]
fn the_center_opens_under_its_outputs_bell_and_sleeps_once_settled() {
    let Some((bus, session, bar)) = setup("center-bell") else {
        return;
    };
    let mut daemon = spawn_notify(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    let start = Instant::now();
    while notify_msg(&session, &bus, &["version"]).is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the daemon never served: {}",
            logs(&session)
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    // No bar, no bell: the configured corner (top right), a gap in.
    let outputs = session.scoot_ipc(r#"{"type":"outputs"}"#);
    let second = &outputs["outputs"][1];
    let name = second["name"].as_str().expect("an output name").to_owned();
    let ox = second["rect"]["x"].as_i64().expect("an origin");
    let ow = second["rect"]["width"].as_i64().expect("a width");
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "in its corner",
        |[x, y, w, _]| w == WIDTH && x + w == ox + ow - GAP && y == GAP,
    );
    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());

    // The bar, and one change so the feed pushes and reads its layout.
    let mut bar_child = spawn_bar(&session, &bus, &bar);
    let start = Instant::now();
    let layout = loop {
        if let Some(layout) = bar_layout(&session, &bus, &bar) {
            break layout;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the bar never showed a bell on both outputs: {}",
            logs(&session)
        );
        std::thread::sleep(Duration::from_millis(200));
    };
    notify(&mut client, 701);
    let spot = layout["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|output| output["output"] == name.as_str())
        .expect("the bar on the second output")
        .clone();
    let bell = spot["modules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "notifications")
        .unwrap()
        .clone();
    let bell_mid = bell["x"].as_i64().unwrap() + bell["width"].as_i64().unwrap() / 2;
    let bar_bottom = spot["bar"]["y"].as_i64().unwrap() + spot["bar"]["height"].as_i64().unwrap();
    assert!(
        bell_mid > ox + WIDTH && bell_mid < ox + ow - WIDTH,
        "the bell has room to center under: {spot}"
    );

    // Opened on the second output: centered under its bell (in global
    // pixels, past the first output), one gap under the bar.
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    let frame = until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the bell",
        |[x, y, w, _]| (x + w / 2 - bell_mid).abs() <= 1 && y == bar_bottom + GAP,
    );
    assert!(frame[0] >= ox, "on its own output: {frame:?}");

    // Settled: the timer disarmed, no frame loop, no relabel owed.
    std::thread::sleep(Duration::from_secs(2));
    let pid = daemon.id();
    assert!(timers_disarmed(pid), "no timer armed once settled");
    let before = switches(pid);
    std::thread::sleep(Duration::from_secs(3));
    let woken = switches(pid).saturating_sub(before);
    // Bounded, not exact zero: a loaded runner delivers unrelated turns
    // (see barfeed_tests' idle test). A frame loop would be hundreds.
    assert!(woken <= 10, "asleep with the panel open: {woken} switches");

    // A reload that sets the margin moves the open panel off the bar,
    // still under the bell.
    write_notify_config(&session, "margin_px = 40\n");
    assert!(notify_msg(&session, &bus, &["reload"]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "40 under the bar after the reload",
        |[x, y, w, _]| (x + w / 2 - bell_mid).abs() <= 1 && y == bar_bottom + 40,
    );

    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());
    kill(&mut daemon);
    kill(&mut bar_child);
}
