use scootui::entry::{KEY_DOWN, KEY_RETURN, KeyMods, PickerKind, PickerMode, StopKind};

use super::Choice;
use crate::screen::choice::{Plan, plan};
use crate::screen::flow::Flow;
use crate::sessions::{Listing, Offered};
use crate::state::State;
use crate::users::Account;

fn account(login: &str, name: &str) -> Account {
    Account {
        login: login.into(),
        name: name.into(),
        uid: 1000,
        shell: "/bin/sh".into(),
    }
}

fn listing(ids: &[&str]) -> Listing {
    Listing {
        sessions: ids
            .iter()
            .map(|id| Offered {
                id: (*id).into(),
                name: format!("{id} name"),
                cmd: vec![format!("{id}-session")],
                env: Vec::new(),
            })
            .collect(),
        ..Default::default()
    }
}

fn blank() -> Flow {
    Flow::new(Vec::new(), Vec::new(), scootui::entry::SecretBuf::new(256))
}

fn people() -> Vec<Account> {
    vec![account("alice", "Alice A"), account("bob", "Bob B")]
}

/// A flow for `accounts` and `sessions`, with bob remembered on sway.
fn flow(accounts: &[Account], sessions: &Listing) -> Flow {
    let mut state = State::default();
    state.remember("bob", Some("sway"), true);
    let (plan, _) = plan(accounts, sessions, &state, None, None);
    let Plan::Ready { launch, picked } = plan else {
        panic!("closed");
    };
    let flow = blank().with_launch(launch);
    match picked {
        Some(at) => flow.with_picked(&accounts[at].login),
        None => flow,
    }
}

#[test]
fn the_row_lists_two_or_more_people_and_the_chip_two_or_more_sessions() {
    // (people, sessions, row shown, chip live)
    let cases = [
        (0, 1, false, false),
        (1, 1, false, false),
        (2, 1, true, false),
        (1, 2, false, true),
        (2, 3, true, true),
    ];
    for (n, s, row, chip) in cases {
        let accounts: Vec<Account> = people().into_iter().take(n).collect();
        let ids = ["scoot", "sway", "gnome"];
        let choice = Choice::new(&accounts, &listing(&ids[..s]), None, &mut Vec::new());
        assert_eq!(choice.users_shown(), row, "{n} people");
        assert_eq!(choice.sessions_live(), chip, "{s} sessions");
        assert_eq!(choice.user_stop(true).enabled, row);
        assert!(
            !choice.user_stop(false).enabled,
            "nothing once the screen is done"
        );
        assert_eq!(choice.session_stop(true).enabled, chip);
        assert!(!choice.session_stop(false).enabled);
        assert_eq!(choice.user_stop(true).kind, StopKind::UserPicker);
    }
}

#[test]
fn the_row_shows_whoever_the_login_names_and_other_for_a_typed_name() {
    let accounts = people();
    let sessions = listing(&["scoot", "sway"]);
    let mut choice = Choice::new(&accounts, &sessions, None, &mut Vec::new());
    assert_eq!(choice.pickers.users.mode(), PickerMode::Menu);
    // bob is remembered, so picked.
    let flow = flow(&accounts, &sessions);
    choice.follow(&flow);
    assert_eq!(
        choice.pickers.users.chosen_user().map(|u| u.login()),
        Some("bob")
    );
    assert_eq!(choice.pickers.sessions.current(), 1, "bob's sway");
    assert!(!choice.follow(&flow), "nothing changes twice");
    // Nobody named: Other…, and the default session.
    let flow = blank().with_launch(
        match plan(&accounts, &sessions, &State::default(), None, None).0 {
            Plan::Ready { launch, .. } => launch,
            Plan::Closed(why) => panic!("{why}"),
        },
    );
    choice.follow(&flow);
    assert_eq!(choice.pickers.users.chosen(), accounts.len(), "Other…");
    assert_eq!(choice.pickers.sessions.current(), 0);
}

#[test]
fn each_entry_is_a_person_or_other_and_each_session_its_command() {
    let accounts = people();
    let choice = Choice::new(
        &accounts,
        &listing(&["scoot", "sway"]),
        None,
        &mut Vec::new(),
    );
    assert_eq!(choice.person(0), Some(Some("alice")));
    assert_eq!(choice.person(1), Some(Some("bob")));
    assert_eq!(choice.person(2), Some(None), "Other…");
    assert_eq!(choice.person(3), None);
    let sway = choice.session(1).unwrap();
    assert_eq!(sway.id.as_deref(), Some("sway"));
    assert_eq!(sway.cmd, ["sway-session"]);
    assert!(choice.session(2).is_none());
}

#[test]
fn an_open_menu_stays_open_as_the_choice_follows_the_login() {
    let accounts = people();
    let sessions = listing(&["scoot", "sway"]);
    let mut choice = Choice::new(&accounts, &sessions, None, &mut Vec::new());
    choice.pickers.toggle(PickerKind::Users);
    assert!(choice.user_stop(true).open);
    let flow = flow(&accounts, &sessions);
    assert!(choice.follow(&flow));
    assert!(choice.pickers.users.is_open());
    // Down and Enter in the menu pick the next one, as the kit has it.
    choice
        .pickers
        .key(PickerKind::Users, KEY_DOWN, KeyMods::default(), "");
    choice
        .pickers
        .key(PickerKind::Users, KEY_RETURN, KeyMods::default(), "");
    assert_eq!(choice.pickers.users.chosen(), 2, "Other…");
}
