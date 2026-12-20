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
    // The field is empty; the name typed there is a typed one.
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

/// What the username field holds.
fn username(desk: &mut Desk) -> String {
    match desk.flow.field() {
        Field::Plain(entry) => entry.text().to_owned(),
        Field::Hidden(_) => panic!("the field asks for a secret"),
    }
}

/// The remembered (or picked) person's name was the screen's, not typed:
/// going back from any later step leaves the username empty, so the name
/// typed next is the whole name and not added to theirs.
#[test]
fn going_back_from_the_remembered_person_leaves_the_username_empty() {
    for back in [ESCAPE, KeyAction::Previous] {
        let mut desk = picked("alice");
        desk.say(Response::Success);
        desk.pam(Pam::Secret, "Password: ");
        desk.sent.take();
        desk.key(back);
        assert_eq!(desk.sent.take(), "cancel", "{back:?}");
        desk.say(Response::Success);
        assert_eq!(desk.flow.prompt(), "Username", "{back:?}");
        assert_eq!(username(&mut desk), "", "{back:?}");
        desk.enter_name("bob");
    }
}

#[test]
fn going_back_during_the_wait_after_a_refusal_leaves_the_username_empty() {
    for back in [ESCAPE, KeyAction::Previous] {
        let mut desk = picked("alice");
        desk.say(Response::Success);
        desk.pam(Pam::Secret, "Password: ");
        desk.type_text("wrong");
        desk.key(ENTER);
        desk.refuse();
        desk.sent.take();
        desk.key(back);
        assert_eq!(desk.flow.prompt(), "Username", "{back:?}");
        assert_eq!(username(&mut desk), "", "{back:?}");
    }
}

#[test]
fn going_back_while_greetd_is_unreachable_leaves_the_username_empty() {
    for back in [ESCAPE, KeyAction::Previous] {
        let mut desk = picked("alice");
        desk.say(Response::Success);
        desk.pam(Pam::Secret, "Password: ");
        desk.flow.offline(desk.now);
        desk.key(back);
        assert_eq!(username(&mut desk), "", "{back:?}");
    }
}

#[test]
fn going_back_while_pam_checks_leaves_the_username_empty_once_greetd_answers() {
    let mut desk = picked("alice");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("wrong");
    desk.key(ENTER);
    desk.key(ESCAPE);
    desk.refuse();
    assert_eq!(desk.flow.prompt(), "Username");
    assert_eq!(username(&mut desk), "");
}

/// A pick after the back was asked for is who signs in: the back does not
/// empty the field under them.
#[test]
fn a_pick_after_going_back_while_pam_checks_is_kept() {
    let mut desk = picked("alice");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("wrong");
    desk.key(ENTER);
    desk.key(ESCAPE);
    desk.flow.choose(&mut desk.sent, Some("bob"), desk.now);
    desk.refuse();
    assert_eq!(desk.flow.chosen_person(), Some("bob"));
}

/// A typed name is the person's own: going back keeps it to correct.
#[test]
fn going_back_from_a_typed_name_keeps_it() {
    for back in [ESCAPE, KeyAction::Previous] {
        let mut desk = Desk::with(|flow| flow.with_launch(launch()));
        desk.enter_name("bob");
        desk.pam(Pam::Secret, "Password: ");
        desk.key(back);
        assert_eq!(desk.sent.take(), "cancel", "{back:?}");
        desk.say(Response::Success);
        assert_eq!(username(&mut desk), "bob", "{back:?}");
    }
}

/// The state file is read again before the login is remembered: a line
/// deleted while the screen showed (from another console, or over SSH)
/// stays deleted, and only the lines of who signed in change.
#[test]
fn an_edit_to_the_state_file_while_the_screen_shows_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state");
    let at_start = "last-user carol\nsession carol sway\nsession dave scoot\n";
    std::fs::write(&path, at_start).unwrap();
    let mut people = super::super::people::People::for_tests(path.clone());
    // Meanwhile carol's session is forgotten, to move her to another.
    std::fs::write(&path, "last-user carol\nsession dave scoot\n").unwrap();
    let mut desk = picked("bob");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("pw");
    desk.key(ENTER);
    desk.say(Response::Success);
    desk.say(Response::Success);
    people.accept(&desk.flow, || {});
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("session carol"), "{saved:?}");
    assert!(saved.contains("session dave scoot\n"), "{saved:?}");
    assert!(saved.contains("session bob sway\n"), "{saved:?}");
    assert!(
        saved.contains("last-user carol\n"),
        "bob is not listed: {saved:?}"
    );
}

/// Logs bob in, the person picked, with `people` remembering.
fn bob_logs_in(people: &mut super::super::people::People) {
    let mut desk = picked("bob");
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("pw");
    desk.key(ENTER);
    desk.say(Response::Success);
    desk.say(Response::Success);
    people.accept(&desk.flow, || {});
}

#[test]
fn a_state_file_that_cannot_be_read_at_the_save_is_left_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state");
    let held = "last-user carol\nsession carol sway\nsession dave scoot\n";
    std::fs::write(&path, held).unwrap();
    let mut people = super::super::people::People::for_tests(path.clone());
    // Meanwhile it can no longer be read.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        // Running as root: no permission stops a read.
        eprintln!("skipped: the file is still readable (root?)");
        return;
    }
    bob_logs_in(&mut people);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), held);
}

#[test]
fn a_state_path_that_is_no_longer_a_file_at_the_save_is_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state");
    std::fs::write(&path, "last-user carol\nsession carol sway\n").unwrap();
    let mut people = super::super::people::People::for_tests(path.clone());
    // Meanwhile something else takes its place: a fifo, never opened for
    // writing, so a read would wait for ever were it not refused.
    std::fs::remove_file(&path).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &path,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    bob_logs_in(&mut people);
    let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
    assert!(
        std::os::unix::fs::FileTypeExt::is_fifo(&kind),
        "the fifo is still there: {kind:?}"
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        1,
        "and nothing beside it"
    );
}
