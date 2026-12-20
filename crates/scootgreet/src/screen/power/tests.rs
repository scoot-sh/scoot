//! The row end to end below the screen: keys in, logind's calls out, on a
//! private bus with a stand-in logind (`fake_logind.rs`) that
//! answers `Can*` as each test says and writes down what it is asked. Nothing
//! here can reach the machine's own logind: every bus is the test's.

use std::path::Path;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use scoot_dbus::link::Addr;
use scootui::auth_screen::input::KeyAction::{self, Cancel, Next, Previous, Submit};
use scootui::entry::{PowerAction, PowerCan};
use scootui::surface::auth::CONFIRM_GUARD_MS;

use super::command::COMMAND_TTL;
use super::control::Route;
use super::logind::FLIGHT_TTL;
use super::settings::Commands;
use super::{Power, Source};

use super::fake_logind::{Call, FakeLogind, Reply, Script};

fn power_on(bus: &Path, commands: Commands) -> Power {
    let mut power = Power::new(commands, Addr::Path(bus.to_owned()));
    power.begin();
    power
}

/// Works the row's sources for `for_`, or until `done`.
fn pump_for(power: &mut Power, for_: Duration, done: impl Fn(&Power) -> bool) -> bool {
    let until = Instant::now() + for_;
    loop {
        if done(power) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        let ready: Vec<(Source, PollFlags)> = {
            let mut watched = Vec::new();
            power.watch(&mut |fd, flags, source| watched.push((fd, flags, source)));
            let mut fds: Vec<PollFd<'_>> = watched
                .iter()
                .map(|(fd, flags, _)| PollFd::new(fd, *flags))
                .collect();
            let timeout = Timespec {
                tv_sec: 0,
                tv_nsec: 20_000_000,
            };
            let _ = poll(&mut fds, Some(&timeout));
            fds.iter()
                .zip(&watched)
                .filter(|(fd, _)| !fd.revents().is_empty())
                .map(|(fd, (_, _, source))| (*source, fd.revents()))
                .collect()
        };
        for (source, flags) in ready {
            power.on_ready(source, flags);
        }
        power.tick(Instant::now(), 0);
    }
}

/// Works the row until the stand-in has seen what `done` asks for.
#[track_caller]
fn seen(power: &mut Power, logind: &FakeLogind, what: &str, done: impl Fn(&[Call]) -> bool) {
    assert!(
        pump_for(power, Duration::from_secs(10), |_| done(&logind.calls())),
        "the stand-in logind never saw {what}; it saw {:?}",
        logind.calls()
    );
}

#[track_caller]
fn pump(power: &mut Power, what: &str, done: impl Fn(&Power) -> bool) {
    assert!(
        pump_for(power, Duration::from_secs(10), done),
        "the row never {what}"
    );
}

/// Works the bus a little, for what must not happen.
fn settle(power: &mut Power) {
    pump_for(power, Duration::from_millis(250), |_| false);
}

fn keys(power: &mut Power, keys: &[KeyAction], now_ms: u32) {
    for &key in keys {
        assert_ne!(
            power.key(key, Instant::now(), now_ms, false, false, false),
            Route::Field,
            "{key:?}"
        );
    }
}

const ALL: PowerCan = PowerCan {
    suspend: true,
    restart: true,
    shut_down: true,
};
const NONE: PowerCan = PowerCan {
    suspend: false,
    restart: false,
    shut_down: false,
};

fn acted(member: &str) -> Call {
    Call {
        member: member.to_owned(),
        signature: "b".to_owned(),
        interactive: Some(false),
    }
}

#[test]
fn the_buttons_offered_follow_each_can_answer() {
    for (reply, offered) in [
        (Reply::Word("yes"), true),
        (Reply::Word("challenge"), true),
        (Reply::Word("no"), false),
        (Reply::Word("na"), false),
        (Reply::Word("inhibited"), false),
        (Reply::Word(""), false),
        (
            Reply::Error("org.freedesktop.DBus.Error.UnknownMethod"),
            false,
        ),
        (Reply::Silent, false),
    ] {
        let script = Script {
            can_suspend: reply,
            can_reboot: Reply::Word("yes"),
            can_power_off: Reply::Word("no"),
            act: Reply::Done,
        };
        let Some(logind) = FakeLogind::start(script) else {
            return;
        };
        let mut power = power_on(&logind.path(), Commands::default());
        let want = PowerCan {
            suspend: offered,
            restart: true,
            shut_down: false,
        };
        pump(&mut power, "took the answers", |p| p.can() == want);
        seen(&mut power, &logind, "the three asks", |calls| {
            ["CanSuspend", "CanReboot", "CanPowerOff"]
                .iter()
                .all(|member| {
                    calls
                        .iter()
                        .any(|call| call.member == *member && call.signature.is_empty())
                })
        });
        settle(&mut power);
        assert_eq!(power.can(), want, "{reply:?}");
        assert!(logind.actions().is_empty(), "asking acts on nothing");
    }
}

#[test]
fn with_no_logind_or_no_bus_nothing_is_offered() {
    let Some(empty) = FakeLogind::absent() else {
        return;
    };
    let mut power = power_on(&empty.path(), Commands::default());
    settle(&mut power);
    assert_eq!(power.can(), NONE);
    assert_eq!(
        power.key(Next, Instant::now(), 0, false, false, false),
        Route::Field,
        "Tab stays the field's"
    );

    let dir = tempfile::tempdir().unwrap();
    let mut power = power_on(&dir.path().join("no-bus"), Commands::default());
    settle(&mut power);
    assert_eq!(power.can(), NONE);
}

#[test]
fn a_command_offers_its_action_whatever_logind_says() {
    for word in ["yes", "challenge", "no", "na"] {
        for with_command in [false, true] {
            let Some(logind) = FakeLogind::start(Script::all(word)) else {
                return;
            };
            let commands = if with_command {
                Commands::default().with(PowerAction::Restart, &["/bin/true"])
            } else {
                Commands::default()
            };
            let mut power = power_on(&logind.path(), commands);
            seen(&mut power, &logind, "the asks", |calls| calls.len() >= 3);
            settle(&mut power);
            let logind_offers = matches!(word, "yes" | "challenge");
            assert_eq!(
                power.can(),
                PowerCan {
                    suspend: logind_offers,
                    restart: logind_offers || with_command,
                    shut_down: logind_offers,
                },
                "{word}, command {with_command}"
            );
        }
    }
    // And with no bus at all.
    let dir = tempfile::tempdir().unwrap();
    let commands = Commands::default().with(PowerAction::ShutDown, &["/bin/true"]);
    let power = power_on(&dir.path().join("no-bus"), commands);
    assert_eq!(
        power.can(),
        PowerCan {
            shut_down: true,
            ..NONE
        }
    );
}

#[test]
fn suspend_is_called_only_from_its_confirm_without_interaction() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let mut power = power_on(&logind.path(), Commands::default());
    pump(&mut power, "offered everything", |p| p.can() == ALL);
    // Tab, Enter opens the confirm on Cancel; Enter there closes it.
    keys(&mut power, &[Next, Submit, Submit], 0);
    settle(&mut power);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    // Enter, Tab to the action, Enter past the guard.
    keys(&mut power, &[Submit, Next], 1000);
    keys(&mut power, &[Submit], 1000 + CONFIRM_GUARD_MS);
    seen(&mut power, &logind, "Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    settle(&mut power);
    assert_eq!(logind.actions(), [acted("Suspend")]);
    assert_eq!(power.refused(), None);
}

#[test]
fn restart_and_shut_down_are_called_only_from_their_confirm() {
    for (action, member, to) in [
        (PowerAction::Restart, "Reboot", [Next, Next].as_slice()),
        (PowerAction::ShutDown, "PowerOff", [Previous].as_slice()),
    ] {
        let Some(logind) = FakeLogind::start(Script::all("yes")) else {
            return;
        };
        let mut power = power_on(&logind.path(), Commands::default());
        pump(&mut power, "offered everything", |p| p.can() == ALL);
        keys(&mut power, to, 0);
        keys(&mut power, &[Submit], 0);
        assert_eq!(power.control().widget().armed(), Some(action));
        // Tab to the action and Enter inside the guard: still nothing.
        keys(&mut power, &[Next, Submit], 10);
        settle(&mut power);
        assert!(logind.actions().is_empty(), "{member} before its confirm");
        keys(&mut power, &[Submit], CONFIRM_GUARD_MS);
        seen(&mut power, &logind, member, |calls| {
            calls.iter().any(|c| c.member == member)
        });
        settle(&mut power);
        assert_eq!(logind.actions(), [acted(member)]);
    }
}

#[test]
fn a_cancelled_or_abandoned_confirm_calls_nothing() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let mut power = power_on(&logind.path(), Commands::default());
    pump(&mut power, "offered everything", |p| p.can() == ALL);
    // Escape.
    keys(&mut power, &[Previous, Submit, Cancel], 0);
    // Enter on Cancel, where focus lands.
    keys(&mut power, &[Submit, Submit], 1000);
    // A Tab out of it.
    keys(&mut power, &[Submit, Next, Next], 2000);
    // Its wait running out, then an Enter.
    keys(&mut power, &[Previous, Submit, Next], 3000);
    power.tick(Instant::now(), 3000 + 10_000);
    keys(&mut power, &[Submit], 3000 + 10_001);
    assert_eq!(
        power.control().widget().armed(),
        Some(PowerAction::ShutDown),
        "armed again"
    );
    keys(&mut power, &[Cancel], 3000 + 10_002);
    settle(&mut power);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

#[test]
fn a_refusal_is_said_in_plain_words() {
    for (error, said) in [
        (
            "org.freedesktop.DBus.Error.InteractiveAuthorizationRequired",
            "Can't suspend from the login screen on this system.",
        ),
        (
            "org.freedesktop.login1.BlockedByInhibitorLock",
            "Can't suspend right now. Another session is blocking it.",
        ),
        (
            "org.freedesktop.DBus.Error.Failed",
            "Can't suspend right now. Try again.",
        ),
    ] {
        let script = Script {
            act: Reply::Error(error),
            ..Script::all("challenge")
        };
        let Some(logind) = FakeLogind::start(script) else {
            return;
        };
        let mut power = power_on(&logind.path(), Commands::default());
        pump(&mut power, "offered everything", |p| p.can() == ALL);
        keys(&mut power, &[Next, Submit, Next], 0);
        keys(&mut power, &[Submit], CONFIRM_GUARD_MS);
        pump(&mut power, "said the refusal", |p| p.refused().is_some());
        assert_eq!(power.refused(), Some(said));
        assert_eq!(logind.actions(), [acted("Suspend")]);
        // The next confirmed press takes it away.
        keys(&mut power, &[Submit, Next], 1000);
        keys(&mut power, &[Submit], 1000 + CONFIRM_GUARD_MS);
        assert_eq!(power.refused(), None);
    }
}

#[test]
fn a_call_never_answered_frees_its_button_after_a_while() {
    let script = Script {
        act: Reply::Silent,
        ..Script::all("yes")
    };
    let Some(logind) = FakeLogind::start(script) else {
        return;
    };
    let mut power = power_on(&logind.path(), Commands::default());
    pump(&mut power, "offered everything", |p| p.can() == ALL);
    keys(&mut power, &[Next, Submit, Next], 0);
    keys(&mut power, &[Submit], CONFIRM_GUARD_MS);
    seen(&mut power, &logind, "Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    // Pressed again while the call is out: the button is busy.
    keys(&mut power, &[Submit, Submit], 1000);
    assert_eq!(
        power.control().widget().armed(),
        None,
        "busy takes no press"
    );
    settle(&mut power);
    assert_eq!(logind.actions().len(), 1, "busy while it is out");
    assert_eq!(
        power.refused(),
        None,
        "a press while it is out says nothing"
    );
    std::thread::sleep(FLIGHT_TTL);
    keys(&mut power, &[Submit, Next], 3000);
    keys(&mut power, &[Submit], 3000 + CONFIRM_GUARD_MS);
    seen(&mut power, &logind, "Suspend again", |calls| {
        calls.iter().filter(|c| c.member == "Suspend").count() == 2
    });
}

#[test]
fn a_command_runs_instead_of_logind_and_its_failure_is_said() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let ran = dir.path().join("ran");
    let ran_arg = ran.to_str().unwrap();
    let commands = Commands::default()
        .with(
            PowerAction::Suspend,
            &["/bin/sh", "-c", "echo ran > \"$0\"", ran_arg],
        )
        .with(PowerAction::Restart, &["/bin/sh", "-c", "exit 3"])
        .with(PowerAction::ShutDown, &["/nonexistent/poweroff"]);
    let mut power = power_on(&logind.path(), commands);
    pump(&mut power, "offered everything", |p| p.can() == ALL);
    keys(&mut power, &[Next, Submit, Next], 0);
    keys(&mut power, &[Submit], CONFIRM_GUARD_MS);
    pump(&mut power, "ran the suspend command", |_| ran.exists());
    pump(&mut power, "reaped it", |p| {
        !p.control().busy(PowerAction::Suspend)
    });
    assert_eq!(power.refused(), None);

    keys(&mut power, &[Next, Submit, Next], 1000);
    keys(&mut power, &[Submit], 1000 + CONFIRM_GUARD_MS);
    pump(&mut power, "said the failure", |p| p.refused().is_some());
    assert_eq!(power.refused(), Some("Can't restart: its command failed."));

    keys(&mut power, &[Next, Submit, Next], 2000);
    keys(&mut power, &[Submit], 2000 + CONFIRM_GUARD_MS);
    assert_eq!(
        power.refused(),
        Some("Can't shut down: its command failed.")
    );
    settle(&mut power);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

#[test]
fn a_command_that_never_ends_is_killed_and_its_button_freed() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("pid");
    let pid_arg = pid_file.to_str().unwrap();
    let commands = Commands::default().with(
        PowerAction::Suspend,
        &["/bin/sh", "-c", "echo $$ > \"$0\"; exec sleep 600", pid_arg],
    );
    let mut power = power_on(&dir.path().join("no-bus"), commands);
    keys(&mut power, &[Next, Submit, Next], 0);
    keys(&mut power, &[Submit], CONFIRM_GUARD_MS);
    assert!(power.control().busy(PowerAction::Suspend));
    let wake = power
        .next_wake(Instant::now(), 0)
        .expect("a wake for the command");
    assert!(u128::from(wake) <= COMMAND_TTL.as_millis(), "{wake}");
    pump(&mut power, "killed it", |p| {
        !p.control().busy(PowerAction::Suspend)
    });
    assert_eq!(
        power.refused(),
        Some("Can't suspend: its command did not finish.")
    );
    // Gone, not left running.
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    assert!(
        !std::path::Path::new(&format!("/proc/{}", pid.trim())).exists(),
        "the command is still running"
    );
}

#[test]
fn with_no_room_for_the_row_its_buttons_and_the_chip_leave_the_focus_chain() {
    use scootui::entry::{PickerKind, Stop, StopKind};
    let dir = tempfile::tempdir().unwrap();
    let commands = Commands::default()
        .with(PowerAction::Suspend, &["/bin/true"])
        .with(PowerAction::Restart, &["/bin/true"])
        .with(PowerAction::ShutDown, &["/bin/true"]);
    let mut power = power_on(&dir.path().join("no-bus"), commands);
    power.set_choices(
        Stop {
            enabled: false,
            ..Stop::new(StopKind::UserPicker)
        },
        Stop::new(StopKind::SessionChip),
    );
    assert_eq!(power.control.widget().can(), ALL);
    // No room for the row: nothing offered, and Tab stays in the field.
    power.roomed((false, false));
    assert_eq!(power.control.widget().can(), NONE);
    assert_eq!(power.can(), ALL, "what the machine offers is kept");
    let route = power.key(Next, Instant::now(), 0, false, false, false);
    assert_eq!(route, Route::Field);
    assert!(!power.has_focus());
    // Room for the row but not the chip: Tab skips it to Suspend.
    power.roomed((true, false));
    assert_eq!(power.control.widget().can(), ALL);
    keys(&mut power, &[Next], 0);
    assert_eq!(power.control.picker_focus(), None);
    assert_eq!(power.control.ring(), Some(PowerAction::Suspend));
    power.focus_field();
    // Room again: the chip is a stop again.
    power.roomed((true, true));
    keys(&mut power, &[Next], 0);
    assert_eq!(power.control.picker_focus(), Some(PickerKind::Sessions));
}

#[test]
fn losing_the_rows_room_with_a_confirm_open_closes_it_runs_nothing_and_focuses_the_field() {
    let dir = tempfile::tempdir().unwrap();
    let ran = dir.path().join("ran");
    let ran_arg = ran.to_str().unwrap();
    let run = ["/bin/sh", "-c", "echo ran > \"$0\"", ran_arg];
    let commands = Commands::default()
        .with(PowerAction::Suspend, &run)
        .with(PowerAction::Restart, &run)
        .with(PowerAction::ShutDown, &run);
    let mut power = power_on(&dir.path().join("no-bus"), commands);
    for (lost, at) in [((false, false), 0), ((false, true), 10_000)] {
        // Suspend's confirm open, focus on its action, past the guard.
        power.roomed((true, true));
        keys(&mut power, &[Next, Submit, Next], at);
        assert!(power.armed(), "{lost:?}: the confirm is open");
        assert!(power.has_focus());
        // The output shrinks (a scale change, a hotplug) under it.
        power.roomed(lost);
        assert!(!power.armed(), "{lost:?}: the confirm closed");
        assert!(!power.has_focus(), "{lost:?}: focus back on the field");
        // Return now goes to the field; nothing runs.
        let route = power.key(
            Submit,
            Instant::now(),
            at + CONFIRM_GUARD_MS,
            false,
            false,
            false,
        );
        assert_eq!(route, Route::Field, "{lost:?}");
        settle(&mut power);
        assert!(!ran.exists(), "{lost:?}: nothing ran");
    }
}
