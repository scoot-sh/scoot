use std::path::PathBuf;

use super::{Command, Launch, Plan, closed_text, plan};
use crate::sessions::{Listing, Offered};
use crate::state::State;
use crate::users::Account;

fn user(login: &str) -> Account {
    Account {
        login: login.into(),
        uid: 1000,
        name: String::new(),
        shell: "/bin/sh".into(),
    }
}

fn offered(id: &str) -> Offered {
    Offered {
        id: id.into(),
        name: id.into(),
        cmd: vec![format!("{id}-session")],
        env: vec![format!("XDG_CURRENT_DESKTOP={id}")],
    }
}

fn listing(ids: &[&str]) -> Listing {
    Listing {
        sessions: ids.iter().map(|id| offered(id)).collect(),
        searched: vec![PathBuf::from("/usr/share/wayland-sessions")],
        notes: Vec::new(),
    }
}

fn state(last: Option<&str>, sessions: &[(&str, &str)]) -> State {
    let mut state = State::default();
    for (login, id) in sessions {
        state.remember(login, Some(id), false);
    }
    if let Some(last) = last {
        state.remember(last, None, true);
    }
    state
}

fn ready(plan: Plan) -> (Launch, Option<usize>) {
    match plan {
        Plan::Ready { launch, picked } => (launch, picked),
        Plan::Closed(why) => panic!("closed: {why}"),
    }
}

fn session_of(launch: &Launch, login: &str) -> Option<String> {
    launch.for_user(login).id.clone()
}

#[test]
fn the_last_user_is_picked_while_they_are_listed() {
    let users = [user("alice"), user("bob"), user("carol")];
    let sessions = listing(&["scoot"]);
    // The full matrix of the two conditions: a remembered last user still
    // listed or not, and one listed user or several.
    let cases: [(&[Account], Option<&str>, Option<usize>); 6] = [
        (&users, Some("bob"), Some(1)),
        (&users, Some("gone"), None),
        (&users, None, None),
        (&users[..1], Some("alice"), Some(0)),
        (&users[..1], Some("gone"), Some(0)),
        (&users[..1], None, Some(0)),
    ];
    for (listed, last, picked) in cases {
        let (_, got) = ready(plan(listed, &sessions, &state(last, &[]), None, None).0);
        assert_eq!(got, picked, "{} listed, last {last:?}", listed.len());
    }
    let (_, got) = ready(plan(&[], &sessions, &state(Some("bob"), &[]), None, None).0);
    assert_eq!(got, None, "nobody listed");
}

#[test]
fn a_user_gets_their_last_session_while_it_is_installed() {
    let sessions = listing(&["scoot", "sway"]);
    let remembered = state(
        None,
        &[("alice", "sway"), ("bob", "removed"), ("carol", "scoot")],
    );
    let (launch, _) = ready(plan(&[], &sessions, &remembered, None, None).0);
    assert_eq!(session_of(&launch, "alice").as_deref(), Some("sway"));
    assert_eq!(launch.for_user("alice").cmd, ["sway-session"]);
    assert_eq!(
        session_of(&launch, "bob").as_deref(),
        Some("scoot"),
        "removed: the default"
    );
    assert_eq!(session_of(&launch, "carol").as_deref(), Some("scoot"));
    assert_eq!(session_of(&launch, "typed").as_deref(), Some("scoot"));
}

#[test]
fn the_default_is_the_setting_then_scoot_then_the_first() {
    let pick = |ids: &[&str], wanted: Option<&str>| {
        let (plan, notes) = plan(&[], &listing(ids), &State::default(), wanted, None);
        (session_of(&ready(plan).0, "anyone"), notes.setting)
    };
    assert_eq!(
        pick(&["scoot", "sway"], Some("sway")),
        (Some("sway".into()), None)
    );
    assert_eq!(pick(&["scoot", "sway"], None), (Some("scoot".into()), None));
    assert_eq!(pick(&["niri", "sway"], None), (Some("niri".into()), None));
    let (id, note) = pick(&["niri", "scoot"], Some("gone"));
    assert_eq!(id.as_deref(), Some("scoot"));
    assert!(note.unwrap().contains("\"gone\" is not installed"));
}

#[test]
fn with_no_session_the_fallback_command_starts_or_nothing_can() {
    let none = listing(&[]);
    let some = listing(&["scoot"]);
    // Both conditions, all four ways.
    let (launch, _) = ready(plan(&[], &some, &State::default(), None, Some("fallback")).0);
    assert_eq!(
        launch.for_user("a").cmd,
        ["scoot-session"],
        "a session beats the fallback"
    );
    let (launch, _) = ready(plan(&[], &some, &State::default(), None, None).0);
    assert_eq!(launch.for_user("a").cmd, ["scoot-session"]);
    let (plan_, notes) = plan(
        &[user("alice")],
        &none,
        &State::default(),
        None,
        Some("scoot-session --x"),
    );
    let (launch, picked) = ready(plan_);
    assert_eq!(
        launch.for_user("alice"),
        &Command {
            id: None,
            cmd: vec!["scoot-session --x".into()],
            env: vec!["XDG_SESSION_TYPE=wayland".into()],
        }
    );
    assert_eq!(picked, Some(0));
    assert!(notes.log[0].contains("fallback-session"));
    let (plan_, notes) = plan(
        &[user("alice")],
        &none,
        &State::default(),
        Some("scoot"),
        None,
    );
    match plan_ {
        Plan::Closed(why) => assert!(why.contains("in /usr/share."), "{why}"),
        Plan::Ready { .. } => panic!("nothing to start, yet ready"),
    }
    assert_eq!(notes.setting, None, "the setting is not what is wrong");
    assert!(notes.log[0].contains("/usr/share/wayland-sessions"));
}

#[test]
fn a_remembered_session_with_only_the_fallback_is_the_fallback() {
    let remembered = state(None, &[("alice", "sway")]);
    let (launch, _) = ready(plan(&[], &listing(&[]), &remembered, None, Some("fb")).0);
    assert_eq!(launch.for_user("alice").cmd, ["fb"]);
}

#[test]
fn the_closed_screen_names_the_first_two_directories_and_counts_the_rest() {
    let with = |dirs: &[&str]| {
        closed_text(&Listing {
            searched: dirs
                .iter()
                .map(|dir| PathBuf::from(dir).join("wayland-sessions"))
                .collect(),
            ..Listing::default()
        })
    };
    assert_eq!(
        with(&["/usr/share"]),
        "No session installed in /usr/share. Press Escape for a text login."
    );
    let usual = with(&["/usr/local/share", "/usr/share"]);
    assert_eq!(
        usual,
        "No session installed in /usr/local/share or /usr/share. Press Escape for a text login."
    );
    // The usual case fits the card's two lines of about 50 characters.
    assert!(usual.len() <= 100, "{}", usual.len());
    assert_eq!(
        with(&["/a", "/b", "/c", "/d"]),
        "No session installed in /a, /b or 2 more. Press Escape for a text login."
    );
}
