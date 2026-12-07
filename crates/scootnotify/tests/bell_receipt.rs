//! The landing receipt against a real bar: an expired card's flight ends
//! with a receipt the daemon pushes in the same turn (no other wake), and a
//! receipt cleared by the center cannot paint the next arrival.
//!
//! Needs a private `dbus-daemon`, a `scoot` binary and a `scootbar` binary
//! beside the test binary; without any of them the tests skip, saying so,
//! unless `SCOOTNOTIFY_REQUIRE_SCOOT` / `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON`
//! is set.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use scoot_dbus::conn;
use serde_json::Value;

#[path = "bell_rig/mod.rs"]
mod bell_rig;
use bell_rig::*;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn wait_until_ms(ms: u64) {
    let left = ms.saturating_sub(now_ms());
    std::thread::sleep(Duration::from_millis(left));
}

/// A card's first presentation and expiry, in CLOCK_REALTIME ms, once both
/// are known. Polling this asks the daemon (a control connection), so the
/// callers use it before the expiry: the landing wake must not be theirs.
fn card_times(
    session: &scootui::test_support::Session,
    bus: &scoot_dbus::testdaemon::Daemon,
) -> (u64, u64) {
    let start = std::time::Instant::now();
    loop {
        if let Some(out) = notify_msg(session, bus, &["list", "--json"])
            && let Ok(view) = serde_json::from_str::<Value>(&out)
            && let Some(card) = view["notifications"]
                .as_array()
                .and_then(|cards| cards.first())
            && let (Some(shown), Some(expires)) = (card["shown"].as_u64(), card["expires"].as_u64())
        {
            return (shown, expires);
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the card never presented: {}",
            logs(session)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The bell on `output`, its rectangle grown a little for the badge and the
/// icon's shadow: the bar has only the bell, so nothing else is in it.
fn bell_crop(
    session: &scootui::test_support::Session,
    bus: &scoot_dbus::testdaemon::Daemon,
    bar: &std::path::Path,
    output: &str,
    ox: i64,
) -> [i64; 4] {
    let layout = wait_layout(session, bus, bar);
    let (bell, _) = bell_on(&layout, output).expect("the bell on the stack's output");
    // The screenshot is output-local and the layout is global.
    [bell[0] - ox - 8, bell[1] - 6, bell[2] + 56, bell[3] + 12]
}

fn wait_layout(
    session: &scootui::test_support::Session,
    bus: &scoot_dbus::testdaemon::Daemon,
    bar: &std::path::Path,
) -> Value {
    let start = std::time::Instant::now();
    loop {
        if let Some(layout) = bar_layout(session, bus, bar) {
            return layout;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the bar never showed a bell on both outputs: {}",
            logs(session)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// An expired card's flight ends with a receipt the same turn: the badge
/// takes its app's color with no `scootnotify msg` (or any other wake) in
/// between. The count holds it as unseen.
#[test]
fn an_expiring_card_flashes_the_bell_without_another_wake() {
    let Some((bus, session, bar)) = setup("bell-receipt") else {
        return;
    };
    let (output, ox, _) = second_output(&session);
    write_look_motion(&session, 200);
    let mut bar_child = spawn_bar(&session, &bus, &bar);
    wait_layout(&session, &bus, &bar);
    let mut daemon = spawn_notify_with(
        &session,
        &bus,
        &format!("output = {output:?}\ntimeout_normal_ms = 4000\n"),
    );
    wait_served(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");

    notify_as(&mut client, 901, "foot", 4000);
    let (shown, expires) = card_times(&session, &bus);
    // The arrival flash (2 s) has ended and the card is still up.
    wait_until_ms(shown + 2300);
    let bell = bell_crop(&session, &bus, &bar, &output, ox);
    let before = scoot_shot(&session, &bus, "receipt-before", Some(2));
    // Past the expiry and the 200 ms flight, inside the 2 s receipt.
    wait_until_ms(expires + 700);
    let after = scoot_shot(&session, &bus, "receipt-after", Some(2));
    assert_ne!(
        crop_rgba(&before, bell),
        crop_rgba(&after, bell),
        "the bell takes the landing's colour without another wake: {}",
        logs(&session)
    );

    // The card was put away, not read: it is still counted and unseen.
    let history: Value = serde_json::from_str(
        &notify_msg(&session, &bus, &["history", "--json"]).expect("history answers"),
    )
    .expect("history JSON");
    assert_eq!(history["history"][0]["seen"], false);
    let list: Value = serde_json::from_str(
        &notify_msg(&session, &bus, &["list", "--json"]).expect("list answers"),
    )
    .expect("list JSON");
    assert_eq!(list["notifications"].as_array().map(Vec::len), Some(0));

    kill(&mut daemon);
    kill(&mut bar_child);
}

/// A receipt does not outlive the count: after the center empties the badge,
/// the next arrival flashes *its* app's color, not the old landing's.
#[test]
fn a_receipt_cleared_by_the_center_does_not_paint_the_next_arrival() {
    let Some((bus, session, bar)) = setup("bell-stale") else {
        return;
    };
    let (output, ox, _) = second_output(&session);
    write_look_motion(&session, 200);
    let mut bar_child = spawn_bar(&session, &bus, &bar);
    wait_layout(&session, &bus, &bar);
    let mut daemon = spawn_notify_with(
        &session,
        &bus,
        &format!("output = {output:?}\ntimeout_normal_ms = 4000\n"),
    );
    wait_served(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");

    // A foot card times out and lands: the badge carries foot's hue.
    notify_as(&mut client, 902, "foot", 4000);
    let (_, expires) = card_times(&session, &bus);
    wait_until_ms(expires + 700);
    let bell = bell_crop(&session, &bus, &bar, &output, ox);
    let foot = scoot_shot(&session, &bus, "stale-foot", Some(2));

    // Read it: the center opens, marks it seen and empties the badge.
    assert!(notify_msg(&session, &bus, &["center", "open"]).is_some());
    std::thread::sleep(Duration::from_millis(1200));
    let accent = scoot_shot(&session, &bus, "stale-accent", Some(2));
    assert_ne!(
        crop_rgba(&foot, bell),
        crop_rgba(&accent, bell),
        "the badge emptied"
    );

    // A firefox card arrives: its arrival flash must be its own hue, not
    // the foot landing's.
    notify_as(&mut client, 903, "firefox", 0);
    std::thread::sleep(Duration::from_millis(400));
    let next = scoot_shot(&session, &bus, "stale-next", Some(2));
    assert_ne!(
        crop_rgba(&next, bell),
        crop_rgba(&accent, bell),
        "the new arrival flashes"
    );
    assert_ne!(
        crop_rgba(&next, bell),
        crop_rgba(&foot, bell),
        "the new arrival flashes its own hue, not the cleared landing's: {}",
        logs(&session)
    );

    kill(&mut daemon);
    kill(&mut bar_child);
}
