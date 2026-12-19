//! The flow with a person picked from the list, a session per person, and
//! no session to start.

use super::tests::{Desk, ENTER, ESCAPE};
use super::*;
use crate::greetd::frame::MessageKind as Pam;

fn launch() -> Launch {
    let mut state = crate::state::State::default();
    state.remember("bob", Some("sway"), true);
    let listing = crate::sessions::Listing {
        sessions: ["scoot", "sway"]
            .into_iter()
            .map(|id| crate::sessions::Offered {
                id: id.into(),
                name: id.into(),
                cmd: vec![format!("{id}-session")],
                env: Vec::new(),
            })
            .collect(),
        ..Default::default()
    };
    match crate::screen::choice::plan(&[], &listing, &state, None, None).0 {
        super::super::choice::Plan::Ready { launch, .. } => launch,
        super::super::choice::Plan::Closed(why) => panic!("{why}"),
    }
}

fn picked(login: &str) -> Desk {
    Desk::with(|flow| flow.with_launch(launch()).with_picked(login))
}

#[test]
fn a_picked_user_is_asked_for_their_password_at_once() {
    let mut desk = picked("alice");
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:alice");
    assert_eq!(desk.flow.picked(), Some("alice"));
    assert!(desk.flow.names_someone());
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("hunter2");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[hunter2]");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "start");
    desk.say(Response::Success);
    assert_eq!(desk.flow.accepted(), Some(("alice", Some("scoot"))));
}

#[test]
fn each_person_starts_their_own_session() {
    let mut desk = picked("bob");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("pw");
    desk.key(ENTER);
    desk.say(Response::Success);
    assert_eq!(desk.flow.accepted(), None, "not before greetd has it");
    desk.say(Response::Success);
    assert_eq!(desk.flow.accepted(), Some(("bob", Some("sway"))));
    assert_eq!(
        desk.flow.conversation.login_for_tests().cmd,
        ["sway-session"]
    );
}

#[test]
fn who_logged_in_is_saved_before_the_supervisor_hears_of_it() {
    let mut desk = picked("bob");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("pw");
    desk.key(ENTER);
    desk.say(Response::Success);
    desk.say(Response::Success);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state");
    let mut people = super::super::people::People::for_tests(path.clone());
    let mut heard = None;
    people.accept(&desk.flow, || {
        heard = Some(std::fs::read_to_string(&path).unwrap_or_default());
    });
    let heard = heard.expect("the supervisor was told");
    assert!(heard.contains("session bob sway\n"), "{heard:?}");
}

#[test]
fn a_refusal_of_a_picked_user_says_the_password_was_wrong() {
    let mut desk = picked("alice");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("wrong");
    desk.key(ENTER);
    desk.refuse();
    assert_eq!(
        desk.flow.row(desk.now),
        Row::Line(MessageKind::Error, FAILED)
    );
}

#[test]
fn escape_from_a_picked_user_asks_for_a_typed_name() {
    let mut desk = picked("alice");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.sent.take();
    desk.key(ESCAPE);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.flow.picked(), None);
    assert!(!desk.flow.names_someone());
    assert_eq!(desk.flow.prompt(), "Username");
    // The picked name is in the field; a name typed instead is a typed one.
    desk.flow.target().0.clear();
    desk.key(KeyAction::Edited);
    desk.enter_name("bob");
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("wrong");
    desk.key(ENTER);
    desk.refuse();
    assert_eq!(
        desk.flow.row(desk.now),
        Row::Line(MessageKind::Error, FAILED_TYPED_NAME)
    );
    assert_eq!(
        desk.flow.conversation.login_for_tests().cmd,
        ["sway-session"]
    );
}

#[test]
fn a_closed_screen_takes_no_login_and_escape_leaves() {
    let mut desk = Desk::with(|flow| flow.closed("No sessions installed."));
    assert!(desk.flow.is_closed());
    assert_eq!(desk.sent.take(), "", "connecting asks greetd nothing");
    // The lockout's quiet field (no ring, no caret, a padlock), saying why.
    assert_eq!(desk.flow.state(), PasswordFieldState::Lockout);
    assert_eq!(desk.flow.prompt(), CLOSED_PROMPT);
    assert_eq!(
        desk.flow.row(desk.now),
        Row::Line(MessageKind::Warning, "No sessions installed.")
    );
    assert!(!desk.flow.target().1, "the field is closed");
    desk.key(ENTER);
    desk.flow.offline(desk.now);
    assert!(desk.flow.is_closed(), "a lost connection changes nothing");
    assert_eq!(desk.flow.deadline(desk.now), None);
    desk.key(ESCAPE);
    assert_eq!(
        desk.flow.ending(),
        Some(Ending::GaveUp("no session is installed"))
    );
    assert_eq!(desk.sent.take(), "");
}
