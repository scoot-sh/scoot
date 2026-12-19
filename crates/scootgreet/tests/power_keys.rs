//! Where focus goes on the login screen with power buttons, and that no
//! ordinary way of typing a login powers anything off. Focus follows the
//! visual order (WCAG 2.4.3): Tab from the field to Suspend, Restart, Shut
//! down and back; Shift+Tab the other way. Tab never submits an answer, and
//! moves the same whether the field is open or closed (PAM checking, a
//! finger waited for, a lockout), so a habit of Tab then Enter lands on a
//! button; every button confirms first, with Cancel focused, so the Enter
//! only opens the confirm and a second Enter closes it.
//!
//! Each test runs `scootgreet greet` on a headless scoot with the fake
//! greetd and a stand-in logind answering `yes` to everything. Skips as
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
use support::power::{PASSWORD, PAST_GUARD, answers, asked, now, password, quiet, start};

/// The corner with each confirm open, Cancel focused: taken from an empty
/// username (Tab, Enter; Escape; Tab, Enter; Escape, Escape), which leaves
/// focus on the field again.
struct Confirms {
    suspend: Vec<u8>,
    restart: Vec<u8>,
}

fn confirms(desk: &Desk) -> Confirms {
    desk.key("Tab");
    desk.key("Return");
    let suspend = now(desk);
    desk.key("Escape");
    desk.key("Tab");
    desk.key("Return");
    let restart = now(desk);
    desk.key("Escape");
    desk.key("Escape");
    desk.settled(1);
    assert_ne!(suspend, restart);
    Confirms { suspend, restart }
}

/// The screen shows `confirm` (a confirm open with Cancel focused), and
/// nothing has been asked of logind; Enter past the guard presses Cancel:
/// the confirm closes, and still nothing is asked.
#[track_caller]
fn on_cancel(desk: &Desk, logind: &FakeLogind, confirm: &[u8], case: &str) {
    assert!(now(desk) == confirm, "{case}: not on the confirm's Cancel");
    quiet(desk);
    assert!(
        logind.actions().is_empty(),
        "{case}: {:?}",
        logind.actions()
    );
    std::thread::sleep(PAST_GUARD);
    desk.key("Return");
    assert!(now(desk) != confirm, "{case}: Enter on Cancel closes it");
    quiet(desk);
    assert!(
        logind.actions().is_empty(),
        "{case}: {:?}",
        logind.actions()
    );
}

fn yes() -> Option<FakeLogind> {
    FakeLogind::start(Script::all("yes"))
}

/// Name, Tab, password, Tab, Enter: Tab enters the name (the next field),
/// but never the password: the second Tab lands on Suspend and Enter opens
/// its confirm. The password is kept, and Escape, Enter logs in with it.
#[test]
fn name_tab_password_tab_enter_lands_on_suspends_cancel() {
    let Some(logind) = yes() else { return };
    let Some(mut desk) = start("keys-tab-tab", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(
        &desk,
        &logind,
        &confirms.suspend,
        "name, Tab, password, Tab, Enter",
    );
    assert!(answers(&desk).is_empty(), "Tab sent the password");
    desk.key("Escape");
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert_eq!(answers(&desk), [PASSWORD]);
}

/// Name, Enter, password, Tab, Enter: the same, with Enter on the name.
#[test]
fn name_enter_password_tab_enter_lands_on_suspends_cancel() {
    let Some(logind) = yes() else { return };
    let Some(desk) = start("keys-enter-tab", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.sign_in_as("alice");
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(
        &desk,
        &logind,
        &confirms.suspend,
        "name, Enter, password, Tab, Enter",
    );
    assert!(answers(&desk).is_empty(), "Tab sent the password");
}

/// The password typed at a fingerprint prompt (the field is closed, so the
/// keys go nowhere), then Tab, Enter: Suspend's confirm, Cancel focused.
#[test]
fn password_tab_enter_at_a_fingerprint_prompt_lands_on_suspends_cancel() {
    let Some(logind) = yes() else { return };
    let finger = vec![
        Pam::Info("Place your finger on the fingerprint reader"),
        Pam::Hold,
    ];
    let Some(desk) = start("keys-finger", &[("alice", finger)], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, &confirms.suspend, "fingerprint prompt");
    // Only the message's acknowledgement went: no password.
    assert_eq!(answers(&desk), [""]);
}

/// Three wrong passwords, then during the countdown that follows: the
/// password, Tab, Enter. Suspend's confirm, Cancel focused.
#[test]
fn password_tab_enter_during_a_lockout_lands_on_suspends_cancel() {
    let Some(logind) = yes() else { return };
    let Some(desk) = start("keys-lockout", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.sign_in_as("alice");
    for tries in 1..=3 {
        if tries > 1 {
            desk.greetd.wait_for("the next prompt", |greetd| {
                greetd.creates() == tries && greetd.responses().len() == greetd.requests().len()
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
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, &confirms.suspend, "lockout countdown");
    assert_eq!(answers(&desk), ["wrong", "wrong", "wrong"]);
}

/// While PAM checks the password (the field closed): Tab, Tab, Enter lands
/// on Restart's confirm, Cancel focused.
#[test]
fn tab_tab_enter_while_pam_checks_lands_on_restarts_cancel() {
    let Some(logind) = yes() else { return };
    let checking = vec![Pam::Secret("Password: ", PASSWORD), Pam::Hold];
    let Some(desk) = start("keys-checking", &[("alice", checking)], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.sign_in_as("alice");
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.greetd.wait_for("the answer", |greetd| {
        greetd
            .request_types()
            .iter()
            .any(|t| t == "post_auth_message_response")
    });
    desk.key("Tab");
    desk.key("Tab");
    desk.key("Return");
    on_cancel(
        &desk,
        &logind,
        &confirms.restart,
        "Tab, Tab, Enter while PAM checks",
    );
}

/// A password typed, then Tab, Tab, Enter (past a "show password" box, the
/// web-form habit): Restart's confirm, Cancel focused, nothing sent.
#[test]
fn password_tab_tab_enter_lands_on_restarts_cancel_and_sends_nothing() {
    let Some(logind) = yes() else { return };
    let Some(desk) = start("keys-tab-tab-enter", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.sign_in_as("alice");
    desk.settled(1);
    desk.type_text("wrong");
    desk.key("Tab");
    std::thread::sleep(Duration::from_millis(150));
    desk.key("Tab");
    desk.key("Return");
    on_cancel(
        &desk,
        &logind,
        &confirms.restart,
        "password, Tab, Tab, Enter",
    );
    assert!(answers(&desk).is_empty(), "Tab sent the password");
}

/// An empty field, Tab, Enter; and "abc", three Backspaces, Tab, Enter:
/// Suspend's confirm, Cancel focused, each time.
#[test]
fn tab_enter_from_an_emptied_field_lands_on_suspends_cancel() {
    let Some(logind) = yes() else { return };
    let Some(desk) = start("keys-empty", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let confirms = confirms(&desk);
    desk.sign_in_as("alice");
    desk.settled(1);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, &confirms.suspend, "empty, Tab, Enter");
    desk.key("Escape");
    desk.settled(1);
    desk.type_text("abc");
    for _ in 0..3 {
        desk.key("BackSpace");
    }
    desk.key("Tab");
    desk.key("Return");
    on_cancel(
        &desk,
        &logind,
        &confirms.suspend,
        "abc, 3 Backspace, Tab, Enter",
    );
    assert!(answers(&desk).is_empty());
}

/// With nothing after the field (no action offered), Tab keeps focus in
/// it and submits nothing: what is typed around it is one password.
#[test]
fn tab_with_no_buttons_after_the_field_keeps_focus_there() {
    let Some(logind) = FakeLogind::start(Script::all("no")) else {
        return;
    };
    let Some(mut desk) = start("keys-no-row", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.sign_in_as("alice");
    desk.settled(1);
    desk.type_text("correct-");
    desk.key("Tab");
    desk.type_text("horse");
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert_eq!(answers(&desk), [PASSWORD]);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// Tab walks Suspend, Restart, Shut down and wraps to the field; Shift+Tab
/// walks them the other way, from Shut down.
#[test]
fn tab_wraps_from_the_last_button_and_shift_tab_walks_back_from_shut_down() {
    let Some(logind) = yes() else { return };
    let Some(desk) = start("keys-order", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.sign_in_as("alice");
    let field = now(&desk);
    let mut forward = Vec::new();
    for _ in 0..3 {
        desk.key("Tab");
        forward.push(now(&desk));
    }
    desk.key("Tab");
    assert!(now(&desk) == field, "Tab from Shut down wraps to the field");
    for (i, a) in forward.iter().enumerate() {
        assert!(*a != field, "{i}");
        for b in &forward[i + 1..] {
            assert!(a != b, "each Tab moves the ring");
        }
    }
    for want in forward.iter().rev() {
        desk.key("shift+Tab");
        assert!(now(&desk) == *want, "Shift+Tab walks back");
    }
    desk.key("shift+Tab");
    assert!(now(&desk) == field, "Shift+Tab from Suspend is the field");
    quiet(&desk);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    assert!(answers(&desk).is_empty());
}

/// Where the sweep starts: an empty field at each step greetd can ask.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Username,
    Password,
    /// A second, visible prompt (a one-time code).
    Code,
}

const CODE: &str = "424242";

fn two_prompts() -> Vec<Pam> {
    vec![
        Pam::Secret("Password: ", PASSWORD),
        Pam::Visible("Code: ", CODE),
    ]
}

/// Every key a login is typed with, from the field with text in it or
/// empty, then Enter, at `step`: none calls logind. A Tab lands on
/// Suspend and Shift+Tab on Shut down, whose Enter only opens a confirm.
fn sweep(step: Step, text: bool) {
    let typed = match step {
        Step::Username => "alice",
        Step::Password => PASSWORD,
        Step::Code => CODE,
    };
    for key in ["Tab", "shift+Tab", "space", "Return", "Escape"] {
        let case = format!(
            "{step:?}, {}, {key}, Return",
            if text { "typed" } else { "empty" }
        );
        let Some(logind) = yes() else { return };
        let tag = format!("keys-sweep-{step:?}-{text}-{key}").to_lowercase();
        let Some(desk) = start(&tag, &[("alice", two_prompts())], "", &logind) else {
            return;
        };
        asked(&desk, &logind);
        if step != Step::Username {
            desk.sign_in_as("alice");
            desk.settled(1);
        }
        if step == Step::Code {
            desk.type_text(PASSWORD);
            desk.key("Return");
            desk.greetd.wait_for("the code prompt", |greetd| {
                greetd.responses().len() == greetd.requests().len()
                    && greetd
                        .request_types()
                        .iter()
                        .any(|t| t == "post_auth_message_response")
            });
            desk.settled(1);
        }
        if text {
            desk.type_text(typed);
        }
        desk.key(key);
        desk.settled(1);
        desk.key("Return");
        quiet(&desk);
        assert!(
            logind.actions().is_empty(),
            "{case}: {:?}",
            logind.actions()
        );
    }
}

#[test]
fn each_key_from_a_typed_username_then_enter_calls_nothing() {
    sweep(Step::Username, true);
}

#[test]
fn each_key_from_an_empty_username_then_enter_calls_nothing() {
    sweep(Step::Username, false);
}

#[test]
fn each_key_from_a_typed_password_then_enter_calls_nothing() {
    sweep(Step::Password, true);
}

#[test]
fn each_key_from_an_empty_password_then_enter_calls_nothing() {
    sweep(Step::Password, false);
}

#[test]
fn each_key_from_a_typed_code_then_enter_calls_nothing() {
    sweep(Step::Code, true);
}

#[test]
fn each_key_from_an_empty_code_then_enter_calls_nothing() {
    sweep(Step::Code, false);
}
