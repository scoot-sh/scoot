//! A key that would type, pressed while a power button or its confirm has
//! focus, takes focus back to the field and closes any open confirm, also
//! while the field takes no typing (PAM checking, a finger waited for, the
//! wait after refusals, greetd gone). So repeating "password, Tab, Enter"
//! never walks focus onto a confirm's action. Each test runs
//! `scootgreet greet` on a headless scoot with the fake greetd and a
//! stand-in logind answering `yes` to everything; skips as
//! `tests/power.rs` does.

#[allow(dead_code)] // The other tests use the rest.
mod support {
    pub mod desk;
    pub mod fake_greetd;
    pub mod fake_logind;
    pub mod power;
}

use std::time::Duration;

use support::desk::Desk;
use support::fake_greetd::Pam;
use support::fake_logind::{FakeLogind, Script};
use support::power::{CLOSED, PASSWORD, asked, open_on, password, quiet, start, told, wait_told};

const SUSPEND: &str = "Suspend now?";

/// Where the field stands when the keys come.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// The password asked: the field takes typing.
    Open,
    /// PAM checks a submitted password.
    Checking,
    /// PAM waits for a finger.
    Finger,
    /// The countdown after refusals.
    Lockout,
    /// greetd gone, tried again and again.
    Offline,
}

fn script(state: State) -> Vec<Pam> {
    match state {
        State::Open | State::Lockout => password(),
        State::Checking => vec![Pam::Secret("Password: ", PASSWORD), Pam::Hold],
        State::Finger => vec![
            Pam::Info("Place your finger on the fingerprint reader"),
            Pam::Hold,
        ],
        State::Offline => vec![Pam::HangUp, Pam::Secret("Password: ", PASSWORD)],
    }
}

/// The screen up for alice and brought to `state`.
fn bring(state: State, logind: &FakeLogind) -> Option<Desk> {
    let tag = format!("typing-{state:?}").to_lowercase();
    let desk = start(&tag, &[("alice", script(state))], "", logind)?;
    asked(&desk, logind);
    let last_is = |want: &'static str| {
        move |greetd: &support::fake_greetd::FakeGreetd| {
            greetd.request_types().last().map(String::as_str) == Some(want)
        }
    };
    match state {
        State::Open => {
            desk.sign_in_as("alice");
            desk.settled(1);
        }
        State::Checking => {
            desk.sign_in_as("alice");
            desk.settled(1);
            desk.type_text(PASSWORD);
            desk.key("Return");
            desk.greetd
                .wait_for("PAM's turn", last_is("post_auth_message_response"));
        }
        State::Finger => {
            desk.type_text("alice");
            desk.key("Return");
            desk.greetd
                .wait_for("PAM's turn", last_is("post_auth_message_response"));
        }
        State::Lockout => {
            desk.sign_in_as("alice");
            // Four refusals: the wait after the fourth is 8 s.
            for tries in 1..=4 {
                if tries > 1 {
                    desk.greetd.wait_for("the next prompt", |greetd| {
                        greetd.creates() == tries
                            && greetd.responses().len() == greetd.requests().len()
                    });
                }
                desk.settled(1);
                desk.type_text("wrong");
                desk.key("Return");
                desk.greetd.wait_for("the refusal", |greetd| {
                    greetd.responses().len() == greetd.requests().len()
                        && greetd
                            .request_types()
                            .iter()
                            .filter(|t| *t == "post_auth_message_response")
                            .count()
                            == tries
                });
            }
        }
        State::Offline => {
            // The socket goes; the connection already made stays, until
            // greetd drops it at the login. No new one can be made.
            std::fs::remove_file(desk.greetd.path()).unwrap();
            desk.type_text("alice");
            desk.key("Return");
            desk.greetd
                .wait_for("the hang-up", |greetd| greetd.creates() == 1);
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    desk.settled(1);
    Some(desk)
}

/// The reviewer's sequence: the password, Tab, Enter, a moment, and the
/// same again. The second password closes the confirm the first Tab,
/// Enter opened, so the second Tab, Enter opens it afresh on Cancel.
fn twice(state: State) {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(desk) = bring(state, &logind) else {
        return;
    };
    for round in 0..2 {
        desk.type_text(PASSWORD);
        if round == 1 {
            wait_told(&desk, CLOSED);
        }
        desk.key("Tab");
        desk.key("Return");
        wait_told(&desk, &open_on(SUSPEND, "Cancel"));
        std::thread::sleep(Duration::from_millis(700));
    }
    quiet(&desk);
    assert!(
        logind.actions().is_empty(),
        "{state:?}: {:?}",
        logind.actions()
    );
    assert!(
        !told(&desk)
            .iter()
            .any(|line| line.ends_with("focus on Suspend")),
        "{state:?}: focus never reached the action: {:?}",
        told(&desk)
    );
}

#[test]
fn password_tab_enter_twice_at_a_fingerprint_prompt_never_suspends() {
    twice(State::Finger);
}

#[test]
fn password_tab_enter_twice_while_pam_checks_never_suspends() {
    twice(State::Checking);
}

#[test]
fn password_tab_enter_twice_during_a_lockout_never_suspends() {
    twice(State::Lockout);
}

/// Every cell: in `state`, a letter typed with focus on Suspend, on its
/// confirm's Cancel, and on its confirm's action. Each time the confirm
/// closes (or none opens), focus is back on the field: the Enter after it
/// opens nothing, and nothing is called.
fn cells(state: State) {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(desk) = bring(state, &logind) else {
        return;
    };
    let action = open_on(SUSPEND, "Suspend");
    let cancel = open_on(SUSPEND, "Cancel");
    for cell in ["button", "cancel", "action"] {
        desk.key("Tab");
        if cell != "button" {
            desk.key("Return");
            wait_told(&desk, &cancel);
        }
        if cell == "action" {
            desk.key("Tab");
            wait_told(&desk, &action);
        }
        let before = told(&desk).len();
        desk.type_text("x");
        if cell != "button" {
            wait_told(&desk, CLOSED);
        }
        desk.settled(1);
        // Focus is on the field: Enter is the login's, never a button's.
        // (On an open field it sends "x" and is refused; that is all.)
        desk.key("Return");
        quiet(&desk);
        let said = told(&desk);
        assert!(
            !said[before..].iter().any(|line| line.contains("open")),
            "{state:?}, {cell}: Enter opened a confirm: {said:?}"
        );
        assert!(
            logind.actions().is_empty(),
            "{state:?}, {cell}: {:?}",
            logind.actions()
        );
        if state == State::Open {
            // Wait out the refusal of "x" and its wait.
            desk.greetd.wait_for("the next prompt", |greetd| {
                greetd.responses().len() == greetd.requests().len()
                    && greetd.request_types().last().map(String::as_str) == Some("create_session")
            });
            desk.settled(1);
        }
    }
}

#[test]
fn typing_on_the_row_goes_back_to_an_open_field() {
    cells(State::Open);
}

#[test]
fn typing_on_the_row_goes_back_to_the_field_while_pam_checks() {
    cells(State::Checking);
}

#[test]
fn typing_on_the_row_goes_back_to_the_field_at_a_fingerprint_prompt() {
    cells(State::Finger);
}

#[test]
fn typing_on_the_row_goes_back_to_the_field_during_a_lockout() {
    cells(State::Lockout);
}

#[test]
fn typing_on_the_row_goes_back_to_the_field_with_greetd_gone() {
    cells(State::Offline);
}
