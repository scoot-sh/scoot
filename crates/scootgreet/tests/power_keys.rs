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
use support::power::{
    CLOSED, PASSWORD, PAST_GUARD, answers, asked, end_and_hear_all, now, open_on, password, start,
    wait_told,
};

/// The screen has drawn `question`'s confirm with Cancel focused (what it
/// says on stderr, not a picture), and nothing has been asked of logind;
/// Enter past the guard presses Cancel: the confirm closes, and still
/// nothing is asked.
#[track_caller]
fn on_cancel(desk: &Desk, logind: &FakeLogind, question: &str, case: &str) {
    wait_told(desk, &open_on(question, "Cancel"));
    desk.quiet();
    assert!(
        logind.actions().is_empty(),
        "{case}: {:?}",
        logind.actions()
    );
    std::thread::sleep(PAST_GUARD);
    desk.key("Return");
    wait_told(desk, CLOSED);
    desk.quiet();
    assert!(
        logind.actions().is_empty(),
        "{case}: {:?}",
        logind.actions()
    );
}

/// Suspend's confirm, the first a Tab from the field reaches.
const SUSPEND: &str = "Suspend now?";
const RESTART: &str = "Restart now?";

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
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, SUSPEND, "name, Tab, password, Tab, Enter");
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
    desk.sign_in_as("alice");
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, SUSPEND, "name, Enter, password, Tab, Enter");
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
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, SUSPEND, "fingerprint prompt");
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
    desk.sign_in_as("alice");
    for tries in 1..=3 {
        if tries > 1 {
            desk.greetd.wait_for("the next prompt", |greetd| {
                greetd.creates() == tries && greetd.responses().len() == greetd.requests().len()
            });
        }
        desk.idle();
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
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, SUSPEND, "lockout countdown");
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
    desk.sign_in_as("alice");
    desk.idle();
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
    on_cancel(&desk, &logind, RESTART, "Tab, Tab, Enter while PAM checks");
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
    desk.sign_in_as("alice");
    desk.idle();
    desk.type_text("wrong");
    desk.key("Tab");
    std::thread::sleep(Duration::from_millis(150));
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, RESTART, "password, Tab, Tab, Enter");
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
    desk.sign_in_as("alice");
    desk.idle();
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, SUSPEND, "empty, Tab, Enter");
    desk.key("Escape");
    desk.idle();
    desk.type_text("abc");
    for _ in 0..3 {
        desk.key("BackSpace");
    }
    desk.key("Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, SUSPEND, "abc, 3 Backspace, Tab, Enter");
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
    let peers = logind.peers_of(desk.greeter.pid());
    desk.sign_in_as("alice");
    desk.idle();
    desk.type_text("correct-");
    desk.key("Tab");
    desk.type_text("horse");
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert_eq!(answers(&desk), [PASSWORD]);
    logind.heard_all_of(&peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// Tab walks Suspend, Restart, Shut down and wraps to the field; Shift+Tab
/// from the username walks them the other way, from Shut down.
#[test]
fn tab_wraps_from_the_last_button_and_shift_tab_walks_back_from_shut_down() {
    let Some(logind) = yes() else { return };
    let Some(mut desk) = start("keys-order", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let peers = logind.peers_of(desk.greeter.pid());
    // On the username (on the password Shift+Tab goes back to it instead).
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
    end_and_hear_all(&mut desk, &logind, &peers);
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
        let Some(mut desk) = start(&tag, &[("alice", two_prompts())], "", &logind) else {
            return;
        };
        asked(&desk, &logind);
        let peers = logind.peers_of(desk.greeter.pid());
        if step != Step::Username {
            desk.sign_in_as("alice");
            desk.idle();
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
            desk.idle();
        }
        if text {
            desk.type_text(typed);
        }
        desk.key(key);
        desk.idle();
        desk.key("Return");
        end_and_hear_all(&mut desk, &logind, &peers);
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

/// What greetd was last asked.
fn last_request(desk: &Desk) -> String {
    desk.greetd
        .request_types()
        .last()
        .cloned()
        .unwrap_or_default()
}

/// Waits until greetd has answered everything it was asked and `what`
/// holds.
fn greetd_idle(desk: &Desk, what: &str, done: impl Fn(&support::fake_greetd::FakeGreetd) -> bool) {
    desk.greetd.wait_for(what, |greetd| {
        greetd.responses().len() == greetd.requests().len() && done(greetd)
    });
}

/// Shift+Tab from the password goes back to the username: the login is
/// cancelled, the name stays in the field, and Enter starts a fresh login
/// (the wrong password before is not carried over). Nothing is powered off.
#[test]
fn shift_tab_from_the_password_goes_back_to_a_fresh_login_with_the_name_kept() {
    let Some(logind) = yes() else { return };
    let Some(mut desk) = start("keys-back-password", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let peers = logind.peers_of(desk.greeter.pid());
    desk.sign_in_as("alice");
    desk.idle();
    desk.type_text("wrong");
    desk.key("Return");
    // The refusal, then (after its 1 s wait) the password asked again.
    greetd_idle(&desk, "the next prompt", |greetd| greetd.creates() == 2);
    desk.idle();
    desk.type_text("half");
    desk.key("shift+Tab");
    greetd_idle(&desk, "the cancel", |greetd| {
        greetd.request_types().last().map(String::as_str) == Some("cancel_session")
            && !greetd.configuring()
    });
    desk.idle();
    // Enter on the kept name: a fresh login for alice.
    desk.key("Return");
    greetd_idle(&desk, "a fresh login", |greetd| greetd.creates() == 3);
    let create = desk
        .greetd
        .requests()
        .into_iter()
        .rfind(|r| r["type"] == "create_session")
        .unwrap();
    assert_eq!(create["username"], "alice", "the name was kept");
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert_eq!(
        answers(&desk),
        ["wrong", PASSWORD],
        "\"half\" was never sent"
    );
    logind.heard_all_of(&peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// Shift+Tab on the username goes to Shut down and on through the row
/// backwards; from the password it goes back to the username first, and
/// from there on to Shut down.
#[test]
fn shift_tab_walks_back_from_each_step_to_the_username_then_the_row() {
    let Some(logind) = yes() else { return };
    let Some(mut desk) = start("keys-back-order", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let peers = logind.peers_of(desk.greeter.pid());
    let field = now(&desk);
    let mut row = Vec::new();
    for _ in 0..3 {
        desk.key("Tab");
        row.push(now(&desk));
    }
    desk.key("Escape");
    assert!(now(&desk) == field, "Escape returns to the field");
    // On the username: Shut down, Restart, Suspend, the field.
    for want in row.iter().rev() {
        desk.key("shift+Tab");
        assert!(now(&desk) == *want, "Shift+Tab walks the row backwards");
    }
    desk.key("shift+Tab");
    assert!(now(&desk) == field);
    // On the password: back to the username, the row untouched.
    desk.sign_in_as("alice");
    desk.idle();
    desk.key("shift+Tab");
    greetd_idle(&desk, "the cancel", |greetd| !greetd.configuring());
    assert_eq!(last_request(&desk), "cancel_session");
    assert!(now(&desk) == field, "no button is focused");
    desk.key("shift+Tab");
    assert!(now(&desk) == row[2], "and from the username, Shut down");
    end_and_hear_all(&mut desk, &logind, &peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// Shift+Tab while PAM checks an answer, or waits for a finger, waits for
/// greetd: greetd reads nothing on a connection until PAM has answered, so
/// a cancel could not go sooner. Once PAM asks again the login is
/// cancelled and the username is back, and the next Enter starts afresh.
#[test]
fn shift_tab_while_greetd_has_the_turn_goes_back_once_it_answers() {
    for (tag, script) in [
        (
            "keys-back-checking",
            vec![
                Pam::Secret("Password: ", PASSWORD),
                Pam::Pause(Duration::from_secs(4)),
                Pam::Visible("Code: ", "424242"),
            ],
        ),
        (
            "keys-back-finger",
            vec![
                Pam::Info("Place your finger on the fingerprint reader"),
                Pam::Pause(Duration::from_secs(4)),
                Pam::Secret("Password: ", PASSWORD),
            ],
        ),
    ] {
        let Some(logind) = yes() else { return };
        let Some(mut desk) = start(tag, &[("alice", script)], "", &logind) else {
            return;
        };
        asked(&desk, &logind);
        let peers = logind.peers_of(desk.greeter.pid());
        if tag == "keys-back-checking" {
            desk.sign_in_as("alice");
            desk.idle();
            desk.type_text(PASSWORD);
            desk.key("Return");
        } else {
            // Not `sign_in_as`: it would wait out the finger.
            desk.type_text("alice");
            desk.key("Return");
        }
        // greetd has the turn: the answer, or the finger message's
        // acknowledgement, is with PAM.
        desk.greetd.wait_for("PAM's turn", |greetd| {
            greetd.request_types().last().map(String::as_str) == Some("post_auth_message_response")
        });
        desk.key("shift+Tab");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            last_request(&desk),
            "post_auth_message_response",
            "{tag}: {:?} {:?}",
            desk.greetd.request_types(),
            desk.greetd.responses()
        );
        let (asked_n, heard) = (desk.greetd.requests().len(), desk.greetd.responses().len());
        assert!(
            heard < asked_n,
            "{tag}: PAM still had the turn at Shift+Tab"
        );
        greetd_idle(&desk, "the cancel", |greetd| {
            greetd.request_types().last().map(String::as_str) == Some("cancel_session")
        });
        assert_eq!(desk.greetd.creates(), 1, "{tag}");
        desk.idle();
        desk.key("Return");
        greetd_idle(&desk, "a fresh login", |greetd| greetd.creates() == 2);
        end_and_hear_all(&mut desk, &logind, &peers);
        assert!(logind.actions().is_empty(), "{tag}: {:?}", logind.actions());
    }
}

/// During the countdown after refusals Shift+Tab goes back to the
/// username at once, so someone else can sign in; the countdown still
/// holds their first try.
#[test]
fn shift_tab_during_a_lockout_lets_someone_else_sign_in() {
    let Some(logind) = yes() else { return };
    let Some(mut desk) = start(
        "keys-back-lockout",
        &[
            ("alice", password()),
            ("bob", vec![Pam::Secret("Password: ", "bobs-secret")]),
        ],
        "",
        &logind,
    ) else {
        return;
    };
    asked(&desk, &logind);
    let peers = logind.peers_of(desk.greeter.pid());
    desk.sign_in_as("alice");
    for tries in 1..=3 {
        if tries > 1 {
            greetd_idle(&desk, "the next prompt", |greetd| greetd.creates() == tries);
        }
        desk.idle();
        desk.type_text("wrong");
        desk.key("Return");
        greetd_idle(&desk, "the refusal", |greetd| {
            greetd
                .request_types()
                .iter()
                .filter(|t| *t == "post_auth_message_response")
                .count()
                == tries
        });
    }
    desk.idle();
    desk.key("shift+Tab");
    desk.idle();
    desk.key("ctrl+u");
    desk.type_text("bob");
    desk.key("Return");
    greetd_idle(&desk, "bob's login", |greetd| {
        greetd
            .requests()
            .iter()
            .any(|r| r["type"] == "create_session" && r["username"] == "bob")
    });
    desk.idle();
    desk.type_text("bobs-secret");
    desk.key("Return");
    desk.assert_logged_in("bob");
    logind.heard_all_of(&peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// With greetd gone, Shift+Tab from the password goes back to the username
/// with the name kept, and nothing is sent (there is no connection); from
/// there Shift+Tab reaches Shut down. Once greetd is back nothing resumes,
/// and Enter on the kept name starts a fresh login.
#[test]
fn shift_tab_with_greetd_gone_goes_back_to_the_name_then_to_shut_down() {
    let Some(logind) = yes() else { return };
    let script = vec![Pam::HangUp, Pam::Secret("Password: ", PASSWORD)];
    let Some(mut desk) = start("keys-back-offline", &[("alice", script)], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let peers = logind.peers_of(desk.greeter.pid());
    // The socket moves away, so the screen cannot reconnect until it is back.
    let away = desk.greetd.path().with_extension("away");
    std::fs::rename(desk.greetd.path(), &away).unwrap();
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the hang-up", |greetd| greetd.creates() == 1);
    std::thread::sleep(Duration::from_millis(300));
    desk.idle();
    let sent = desk.greetd.requests().len();
    // On the step the hang-up interrupted: back to the username.
    desk.key("shift+Tab");
    desk.idle();
    // From the username: Shut down.
    desk.key("shift+Tab");
    desk.key("Return");
    on_cancel(&desk, &logind, "Shut down now?", "greetd gone");
    desk.key("Escape");
    desk.quiet();
    assert_eq!(desk.greetd.requests().len(), sent, "nothing was sent");
    // greetd is back: the screen reconnects and asks who, resuming nothing.
    std::fs::rename(&away, desk.greetd.path()).unwrap();
    desk.greetd
        .wait_for("the reconnect", |greetd| greetd.connections() >= 2);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        desk.greetd.creates(),
        1,
        "{:?}",
        desk.greetd.request_types()
    );
    desk.idle();
    desk.key("Return");
    // Not `greetd_idle`: the hung-up create never had an answer.
    desk.greetd
        .wait_for("a fresh login", |greetd| greetd.creates() == 2);
    let create = desk
        .greetd
        .requests()
        .into_iter()
        .rfind(|r| r["type"] == "create_session")
        .unwrap();
    assert_eq!(create["username"], "alice", "the name was kept");
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    logind.heard_all_of(&peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}
