//! Choosing on the screen: another person from the list, "Other…", and
//! the session, at every step of a login.

use super::tests::{Desk, ENTER, ESCAPE};
use super::*;
use crate::greetd::frame::MessageKind as Pam;

/// `scoot` for everyone but bob, who is remembered with `sway`.
fn launch() -> Launch {
    let mut state = crate::state::State::default();
    state.remember("bob", Some("sway"), true);
    let (plan, _) = crate::screen::choice::plan(&[], &listing(), &state, None, None);
    match plan {
        super::super::choice::Plan::Ready { launch, .. } => launch,
        super::super::choice::Plan::Closed(why) => panic!("{why}"),
    }
}

fn listing() -> crate::sessions::Listing {
    crate::sessions::Listing {
        sessions: ["scoot", "sway", "gnome"]
            .into_iter()
            .map(|id| crate::sessions::Offered {
                id: id.into(),
                name: id.into(),
                cmd: vec![format!("{id}-session")],
                env: Vec::new(),
            })
            .collect(),
        ..Default::default()
    }
}

/// The listed sessions' commands, in the chip's order.
fn commands() -> Vec<Command> {
    listing()
        .sessions
        .iter()
        .map(|offered| Command {
            id: Some(offered.id.clone()),
            cmd: offered.cmd.clone(),
            env: Vec::new(),
        })
        .collect()
}

/// The listed session `id`, as the chip hands it over: its place.
fn session(id: &str) -> usize {
    commands()
        .iter()
        .position(|c| c.id.as_deref() == Some(id))
        .unwrap()
}

fn desk() -> Desk {
    Desk::with(|flow| flow.with_launch(launch()).with_sessions(commands()))
}

/// alice, picked, at her password prompt.
fn alice_at_password() -> Desk {
    let mut desk = Desk::with(|flow| {
        flow.with_launch(launch())
            .with_sessions(commands())
            .with_picked("alice")
    });
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:alice");
    desk.pam(Pam::Secret, "Password: ");
    desk
}

fn choose(desk: &mut Desk, who: Option<&str>) {
    let now = desk.now;
    desk.flow.choose(&mut desk.sent, who, now);
}

/// The password, and greetd starting the session: what it was asked to
/// start, and what is remembered.
fn log_in(desk: &mut Desk) -> (Vec<String>, Option<(String, Option<String>)>) {
    desk.type_text("pw");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[pw]");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "start");
    let cmd = desk.flow.conversation.login_for_tests().cmd.clone();
    desk.say(Response::Success);
    let accepted = desk
        .flow
        .accepted()
        .map(|(login, id)| (login.to_owned(), id.map(str::to_owned)));
    (cmd, accepted)
}

#[test]
fn picking_someone_at_the_username_asks_for_their_password_at_once() {
    let mut desk = desk();
    assert_eq!(desk.flow.chosen_person(), None);
    choose(&mut desk, Some("bob"));
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:bob");
    assert_eq!(desk.flow.picked(), Some("bob"));
    assert_eq!(desk.flow.chosen_person(), Some("bob"));
    assert_eq!(desk.flow.session_id(), Some("sway"), "bob's own session");
    desk.pam(Pam::Secret, "Password: ");
    let (cmd, accepted) = log_in(&mut desk);
    assert_eq!(cmd, ["sway-session"]);
    assert_eq!(accepted, Some(("bob".into(), Some("sway".into()))));
}

#[test]
fn picking_another_person_at_a_password_cancels_and_asks_theirs() {
    let mut desk = alice_at_password();
    desk.type_text("half");
    choose(&mut desk, Some("bob"));
    assert_eq!(desk.sent.take(), "cancel", "alice's login is cancelled");
    assert_eq!(desk.flow.chosen_person(), Some("bob"));
    // The cancel answered, bob's login begins (with greetd's own cancel
    // first, as every login does).
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:bob");
    assert_eq!(desk.flow.picked(), Some("bob"));
    assert_eq!(desk.flow.title(), "bob");
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(
        desk.flow.state(),
        PasswordFieldState::Idle,
        "alice's typing is gone"
    );
    let (_, accepted) = log_in(&mut desk);
    assert_eq!(accepted, Some(("bob".into(), Some("sway".into()))));
}

#[test]
fn picking_whoever_is_picked_changes_nothing() {
    let mut desk = alice_at_password();
    desk.type_text("p");
    choose(&mut desk, Some("alice"));
    assert_eq!(desk.sent.take(), "");
    assert_eq!(
        desk.flow.state(),
        PasswordFieldState::Typing,
        "the typing stays"
    );
    desk.flow.target().0.clear();
    let (_, accepted) = log_in(&mut desk);
    assert_eq!(accepted, Some(("alice".into(), Some("scoot".into()))));
}

#[test]
fn other_asks_for_a_typed_name_in_an_empty_field() {
    let mut desk = alice_at_password();
    choose(&mut desk, None);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.flow.prompt(), "Username");
    assert_eq!(desk.flow.picked(), None);
    assert_eq!(desk.flow.chosen_person(), None);
    assert!(!desk.flow.names_someone());
    match desk.flow.field() {
        Field::Plain(entry) => assert!(entry.is_empty(), "the field is empty"),
        Field::Hidden(_) => panic!("the username is asked for"),
    }
    // "Other…" again while it is chosen: nothing.
    choose(&mut desk, None);
    assert_eq!(desk.sent.take(), "");
    desk.enter_name("carol");
    assert_eq!(desk.flow.picked(), None, "a typed name is not a picked one");
}

#[test]
fn a_name_typed_after_a_pick_is_a_typed_one() {
    let mut desk = desk();
    choose(&mut desk, Some("bob"));
    desk.say(Response::Success);
    desk.sent.take();
    desk.pam(Pam::Secret, "Password: ");
    // Escape: back to an empty username; bob typed now is a typed name.
    desk.key(ESCAPE);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.flow.chosen_person(), None);
    desk.enter_name("bob");
    assert_eq!(desk.flow.picked(), None);
    assert!(desk.flow.names_someone());
}

/// A name picked, then edited before its login begins (the cancel that
/// left the last one not yet answered), is a typed one: its refusal says
/// the name may be wrong too.
#[test]
fn a_name_edited_after_a_pick_is_a_typed_one() {
    let mut desk = alice_at_password();
    desk.key(ESCAPE);
    assert_eq!(desk.sent.take(), "cancel");
    choose(&mut desk, Some("bob"));
    assert_eq!(desk.flow.chosen_person(), Some("bob"));
    desk.type_text("x");
    assert_eq!(desk.flow.chosen_person(), None, "bobx is typed");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "", "an edit holds the pick's Enter back");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:bobx");
    assert_eq!(desk.flow.picked(), None);
}

#[test]
fn a_pick_while_pam_checks_waits_for_its_answer_then_switches() {
    // Refused, or asked again: either way bob's login follows.
    for refused in [true, false] {
        let mut desk = alice_at_password();
        desk.type_text("pw");
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "[pw]");
        choose(&mut desk, Some("bob"));
        assert_eq!(desk.sent.take(), "", "nothing overtakes the check");
        assert_eq!(desk.flow.chosen_person(), Some("bob"), "the row shows bob");
        // An Enter meanwhile sends nothing of alice's.
        desk.type_text("x");
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "");
        if refused {
            desk.refuse();
            assert_eq!(desk.sent.take(), "cancel");
            assert_eq!(desk.flow.chosen_person(), Some("bob"));
            // bob's login waits out the wait after a refusal, as anyone's.
            desk.now += Duration::from_secs(60);
            let now = desk.now;
            desk.flow.tick(&mut desk.sent, now);
            assert_eq!(desk.sent.take(), "cancel");
            desk.say(Response::Success);
            assert_eq!(desk.sent.take(), "create:bob");
        } else {
            desk.pam(Pam::Secret, "Code: ");
            assert_eq!(desk.sent.take(), "cancel");
            desk.say(Response::Success);
            assert_eq!(desk.sent.take(), "cancel");
            desk.say(Response::Success);
            assert_eq!(desk.sent.take(), "create:bob");
        }
        assert_eq!(desk.flow.picked(), Some("bob"), "refused: {refused}");
    }
}

#[test]
fn a_pick_while_pam_checks_gives_way_to_a_success_or_an_escape() {
    let mut desk = alice_at_password();
    desk.type_text("pw");
    desk.key(ENTER);
    desk.sent.take();
    choose(&mut desk, Some("bob"));
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "start", "alice's login goes on");
    desk.say(Response::Success);
    assert_eq!(desk.flow.accepted(), Some(("alice", Some("scoot"))));

    let mut desk = alice_at_password();
    desk.type_text("pw");
    desk.key(ENTER);
    desk.sent.take();
    choose(&mut desk, Some("bob"));
    desk.key(ESCAPE);
    desk.refuse();
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(desk.flow.prompt(), "Username", "Escape wins: a typed name");
    assert_eq!(desk.flow.chosen_person(), None);
}

#[test]
fn a_pick_while_the_login_service_is_away_signs_them_in_once_it_is_back() {
    let mut desk = alice_at_password();
    desk.flow.offline(desk.now);
    choose(&mut desk, Some("bob"));
    assert_eq!(desk.flow.title(), "bob");
    desk.flow.connected(&mut desk.sent, desk.now);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:bob");
    assert_eq!(desk.flow.picked(), Some("bob"));
}

#[test]
fn a_pick_on_a_finished_or_closed_screen_does_nothing() {
    let mut desk = alice_at_password();
    log_in(&mut desk);
    choose(&mut desk, Some("bob"));
    assert_eq!(desk.sent.take(), "");
    assert_eq!(desk.flow.accepted(), Some(("alice", Some("scoot"))));
    let mut desk = Desk::with(|flow| flow.closed("No session"));
    choose(&mut desk, Some("bob"));
    assert_eq!(desk.sent.take(), "");
    assert!(!desk.flow.choose_session(session("sway")));
}

#[test]
fn a_session_picked_is_the_one_started_and_remembered() {
    let mut desk = alice_at_password();
    assert_eq!(desk.flow.session_id(), Some("scoot"));
    assert!(desk.flow.choose_session(session("gnome")));
    assert_eq!(desk.flow.session_id(), Some("gnome"));
    let (cmd, accepted) = log_in(&mut desk);
    assert_eq!(cmd, ["gnome-session"]);
    assert_eq!(accepted, Some(("alice".into(), Some("gnome".into()))));
}

#[test]
fn a_session_picked_holds_through_a_wrong_password() {
    let mut desk = alice_at_password();
    desk.flow.choose_session(session("sway"));
    desk.type_text("wrong");
    desk.key(ENTER);
    desk.refuse();
    assert_eq!(desk.flow.session_id(), Some("sway"));
    desk.now += Duration::from_secs(60);
    let now = desk.now;
    desk.flow.tick(&mut desk.sent, now);
    desk.say(Response::Success);
    desk.pam(Pam::Secret, "Password: ");
    desk.sent.take();
    let (cmd, accepted) = log_in(&mut desk);
    assert_eq!(cmd, ["sway-session"]);
    assert_eq!(accepted, Some(("alice".into(), Some("sway".into()))));
}

/// Chosen before anyone is named, a session is whoever's is named, until
/// another is chosen: after a refused name, the next name gets it too.
#[test]
fn a_session_picked_before_anyone_is_named_holds_for_each_name_tried() {
    let mut desk = desk();
    assert!(desk.flow.choose_session(session("gnome")));
    desk.enter_name("alice");
    desk.pam(Pam::Secret, "Password: ");
    // Not alice after all: back, and another name.
    desk.key(ESCAPE);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    desk.flow.target().0.clear();
    desk.enter_name("bob");
    assert_eq!(desk.flow.session_id(), Some("gnome"), "not bob's sway");
    desk.pam(Pam::Secret, "Password: ");
    let (cmd, accepted) = log_in(&mut desk);
    assert_eq!(cmd, ["gnome-session"]);
    assert_eq!(accepted, Some(("bob".into(), Some("gnome".into()))));
}

#[test]
fn a_session_past_the_last_is_not_chosen() {
    let mut desk = alice_at_password();
    assert!(!desk.flow.choose_session(commands().len()));
    assert_eq!(desk.flow.session_id(), Some("scoot"));
}

#[test]
fn a_session_picked_before_anyone_is_named_goes_to_who_signs_in() {
    let mut desk = desk();
    assert_eq!(desk.flow.session_id(), Some("scoot"), "the default");
    desk.flow.choose_session(session("gnome"));
    desk.enter_name("bob");
    assert_eq!(
        desk.flow.session_id(),
        Some("gnome"),
        "not bob's remembered sway"
    );
    desk.pam(Pam::Secret, "Password: ");
    let (cmd, accepted) = log_in(&mut desk);
    assert_eq!(cmd, ["gnome-session"]);
    assert_eq!(accepted, Some(("bob".into(), Some("gnome".into()))));
}

/// Whose a session picked is, both ways: picked for nobody yet or for
/// someone, then signing in as that person or another.
#[test]
fn a_session_picked_for_one_person_is_not_anothers() {
    // (picked for, signs in, started)
    let cases = [
        (None, "alice", "gnome"),
        (None, "bob", "gnome"),
        (Some("alice"), "alice", "gnome"),
        (Some("alice"), "bob", "sway"),
        (Some("bob"), "alice", "scoot"),
        (Some("bob"), "bob", "gnome"),
    ];
    for (picked_for, signs_in, started) in cases {
        let mut desk = desk();
        if let Some(first) = picked_for {
            choose(&mut desk, Some(first));
            desk.say(Response::Success);
            desk.pam(Pam::Secret, "Password: ");
        }
        assert!(desk.flow.choose_session(session("gnome")));
        if picked_for != Some(signs_in) {
            choose(&mut desk, Some(signs_in));
            desk.say(Response::Success);
            if picked_for.is_some() {
                // The cancel answered; then theirs.
                desk.say(Response::Success);
            }
            desk.pam(Pam::Secret, "Password: ");
        }
        desk.sent.take();
        assert_eq!(desk.flow.picked(), Some(signs_in));
        assert_eq!(
            desk.flow.session_id(),
            Some(started),
            "{picked_for:?} then {signs_in}"
        );
        let (cmd, _) = log_in(&mut desk);
        assert_eq!(
            cmd,
            [format!("{started}-session")],
            "{picked_for:?} then {signs_in}"
        );
    }
}

#[test]
fn the_session_cannot_change_once_greetd_is_starting_it() {
    let mut desk = alice_at_password();
    desk.type_text("pw");
    desk.key(ENTER);
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "[pw] start");
    assert!(!desk.flow.choose_session(session("sway")));
    assert_eq!(desk.flow.session_id(), Some("scoot"));
    desk.say(Response::Success);
    assert_eq!(desk.flow.accepted(), Some(("alice", Some("scoot"))));
}
