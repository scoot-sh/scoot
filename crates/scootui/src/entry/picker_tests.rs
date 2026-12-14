//! The user and session pickers' state: who the picker names and who it
//! signs in as, the keys, type-ahead, scrolling, the duplicate-name
//! check, and one popup at a time.

use super::auth_chain::{AuthChain, ChainOutcome, KEY_SPACE, KeyMods, StopKind};
use super::line::{KEY_DOWN, KEY_ESCAPE, KEY_RETURN, KEY_TAB, KEY_UP};
use super::session_picker::{
    MAX_SESSIONS, NO_SESSIONS, PickerKind, Pickers, SessionPicker, UNNAMED_SESSION,
};
use super::user_picker::{OTHER_USER, PickerMode, PickerOutcome, UserPicker};
use scootbg_mem::count_allocations;

const NONE: KeyMods = KeyMods {
    shift: false,
    ctrl: false,
    alt: false,
    logo: false,
};

fn key(p: &mut UserPicker, keysym: u32) -> PickerOutcome {
    p.key(keysym, NONE, "")
}

fn letter(p: &mut UserPicker, c: &str) -> PickerOutcome {
    p.key(u32::from(c.chars().next().unwrap()), NONE, c)
}

fn team() -> UserPicker {
    UserPicker::listed([
        ("alex", "Alex Rivera"),
        ("ada", "Ada Lovelace"),
        ("grace", "Grace Hopper"),
        ("kenji", "Kenji Sato"),
        ("noor", "Noor Haddad"),
        ("sam", "Sam Okafor"),
        ("amy", "Amy Pond"),
    ])
}

// Outcome 4: typed by default; a list is opt-in.

#[test]
fn a_picker_with_no_list_is_typed_and_names_nobody() {
    let mut p = UserPicker::default();
    assert_eq!(p.mode(), PickerMode::Typed);
    assert_eq!(p.identity(), None);
    assert!(p.chosen_user().is_none());
    assert!(!p.open(), "a typed picker has no menu");
    for c in ["a", "d", "a"] {
        assert_eq!(
            p.key(u32::from(c.as_bytes()[0]), NONE, c),
            PickerOutcome::Moved
        );
    }
    assert_eq!(p.identity(), Some("ada"));
    assert_eq!(key(&mut p, KEY_RETURN), PickerOutcome::Chosen);
    assert_eq!(p.stop().kind, StopKind::Entry);
}

#[test]
fn enter_on_an_empty_or_blank_typed_name_chooses_nothing() {
    let mut p = UserPicker::typed();
    assert_eq!(key(&mut p, KEY_RETURN), PickerOutcome::Ignored);
    p.key(KEY_SPACE, NONE, " ");
    assert_eq!(p.identity(), None);
    assert_eq!(key(&mut p, KEY_RETURN), PickerOutcome::Ignored);
}

#[test]
fn a_typed_name_is_trimmed_and_capped() {
    let mut p = UserPicker::typed();
    p.typed_entry_mut().insert_text("  ada  ");
    assert_eq!(p.identity(), Some("ada"));
    p.typed_entry_mut().insert_text(&"x".repeat(10_000));
    assert!(p.typed_entry().text().len() <= super::user_picker::TYPED_NAME_BYTES);
}

#[test]
fn a_list_makes_a_closed_menu_on_the_first_user() {
    let p = team();
    assert_eq!(p.mode(), PickerMode::Menu);
    assert!(!p.is_open());
    assert_eq!(p.identity(), Some("alex"));
    assert_eq!(p.entries(), 8, "seven users and Other…");
    let stop = p.stop();
    assert_eq!((stop.kind, stop.open), (StopKind::UserPicker, false));
}

#[test]
fn down_enter_and_space_open_the_menu_on_the_chosen_row() {
    for open_key in [KEY_DOWN, KEY_RETURN, KEY_SPACE] {
        let mut p = team();
        letter(&mut p, "g");
        assert_eq!(key(&mut p, open_key), PickerOutcome::Opened);
        assert!(p.is_open());
        assert_eq!(p.cursor(), 2, "on grace");
        assert!(p.stop().open);
    }
    // Up on the closed row is not the picker's.
    let mut p = team();
    assert_eq!(key(&mut p, KEY_UP), PickerOutcome::Ignored);
    assert!(!p.is_open());
}

#[test]
fn in_the_menu_up_and_down_move_and_wrap_and_enter_picks() {
    let mut p = team();
    key(&mut p, KEY_DOWN);
    assert_eq!(key(&mut p, KEY_UP), PickerOutcome::Moved);
    assert_eq!(p.cursor(), 7, "Up from the first wraps to Other…");
    assert_eq!(key(&mut p, KEY_DOWN), PickerOutcome::Moved);
    assert_eq!(p.cursor(), 0);
    key(&mut p, KEY_DOWN);
    key(&mut p, KEY_DOWN);
    assert_eq!(
        p.identity(),
        Some("alex"),
        "moving the cursor chooses nothing"
    );
    assert_eq!(key(&mut p, KEY_RETURN), PickerOutcome::Chosen);
    assert!(!p.is_open());
    assert_eq!(p.identity(), Some("grace"));
}

#[test]
fn space_picks_too_and_escape_closes_without_a_pick() {
    let mut p = team();
    key(&mut p, KEY_DOWN);
    key(&mut p, KEY_DOWN);
    assert_eq!(key(&mut p, KEY_ESCAPE), PickerOutcome::Closed);
    assert!(!p.is_open());
    assert_eq!(p.identity(), Some("alex"));
    key(&mut p, KEY_DOWN);
    key(&mut p, KEY_DOWN);
    assert_eq!(p.key(KEY_SPACE, NONE, " "), PickerOutcome::Chosen);
    assert_eq!(p.identity(), Some("ada"));
}

#[test]
fn a_letter_in_the_menu_jumps_to_the_next_name_starting_with_it() {
    let mut p = team();
    key(&mut p, KEY_DOWN);
    assert_eq!(letter(&mut p, "a"), PickerOutcome::Moved);
    assert_eq!(p.cursor(), 1, "Ada, after Alex");
    letter(&mut p, "A");
    assert_eq!(p.cursor(), 6, "case folded: Amy");
    letter(&mut p, "a");
    assert_eq!(p.cursor(), 0, "wraps to Alex, skipping Other…");
    letter(&mut p, "o");
    assert_eq!(
        p.cursor(),
        0,
        "no name starts with o: Other… is never a type-ahead target"
    );
    assert!(p.is_open());
}

#[test]
fn a_letter_on_the_closed_row_chooses_the_next_match_without_opening() {
    let mut p = team();
    assert_eq!(letter(&mut p, "k"), PickerOutcome::Selected);
    assert_eq!(p.identity(), Some("kenji"));
    assert!(!p.is_open());
    assert_eq!(letter(&mut p, "z"), PickerOutcome::Ignored);
    assert_eq!(p.identity(), Some("kenji"));
}

#[test]
fn a_shortcut_or_a_non_letter_is_not_type_ahead() {
    let mut p = team();
    let ctrl = KeyMods { ctrl: true, ..NONE };
    assert_eq!(p.key(u32::from(b'k'), ctrl, "k"), PickerOutcome::Ignored);
    assert_eq!(letter(&mut p, "7"), PickerOutcome::Ignored);
    assert_eq!(p.key(u32::from(b'k'), NONE, "kk"), PickerOutcome::Ignored);
    assert_eq!(p.identity(), Some("alex"));
}

#[test]
fn a_click_picks_and_the_pointer_moves_the_cursor() {
    let mut p = team();
    assert!(!p.hover(3), "a closed menu has no cursor to move");
    p.open();
    assert!(p.hover(3));
    assert!(!p.hover(3), "the same row again changes nothing");
    assert!(!p.hover(99));
    assert_eq!(p.pick(4), PickerOutcome::Chosen);
    assert_eq!(p.identity(), Some("noor"));
    assert!(!p.is_open());
}

// Outcome 5: the identity is the raw login, or OTHER_USER.

#[test]
fn other_is_last_and_signs_in_as_the_sentinel_no_login_can_be() {
    let mut p = team();
    key(&mut p, KEY_DOWN);
    key(&mut p, KEY_UP);
    key(&mut p, KEY_RETURN);
    assert_eq!(p.identity(), Some(OTHER_USER));
    assert!(p.chosen_user().is_none());
    assert!(OTHER_USER.contains('\0'));
    // Even a user whose login is "other" or named "Other…" stays themselves.
    let mut q = UserPicker::listed([("other", "Other…"), ("x", "")]);
    assert_eq!(q.identity(), Some("other"));
    q.pick(2);
    assert_eq!(q.identity(), Some(OTHER_USER));
}

#[test]
fn the_identity_is_the_raw_login_never_the_bounded_name() {
    // A hostile login, and a name that impersonates another account.
    let raw = "eve\u{202e}x";
    let p = UserPicker::listed([(raw, "root")]);
    assert_eq!(p.identity(), Some(raw));
    assert_eq!(p.users()[0].title(), "root");
    // The shown login is bounded (the override became a space).
    let q = UserPicker::listed([(raw, ""), ("b", "")]);
    assert_eq!(q.users()[0].title(), "eve x");
    assert_eq!(q.identity(), Some(raw));
}

#[test]
fn a_new_list_keeps_the_chosen_login_when_it_is_still_there() {
    let mut p = team();
    p.pick(3);
    p.set_users([("zed", "Zed"), ("kenji", "Kenji Sato")]);
    assert_eq!(p.identity(), Some("kenji"));
    p.set_users([("zed", "Zed")]);
    assert_eq!(p.identity(), Some("zed"), "gone: the first");
    p.set_users(std::iter::empty());
    assert_eq!(p.mode(), PickerMode::Typed);
}

// Outcome 6: look-alike names show their logins.

#[test]
fn two_names_that_look_alike_both_show_their_logins() {
    let p = UserPicker::listed([
        ("sam", "Sam Okafor"),
        ("sam2", "SAM\u{200d} OKAFOR"),
        ("sam3", "Sam\u{3164}Okafor"),
        ("ada", "Ada Lovelace"),
    ]);
    for i in 0..3 {
        assert_eq!(p.users()[i].sub(), p.users()[i].login(), "row {i}");
    }
    assert_eq!(p.users()[3].sub(), "", "a unique name shows no login");
}

#[test]
fn a_name_that_looks_like_another_users_login_shows_both_logins() {
    // A user with no name shows their login as the title; another user
    // naming themselves that login (as is, or with an invisible inside, or
    // in another case) must not pass for them.
    for spoof in ["admin", "Ad\u{200b}min", "ADMIN"] {
        let p = UserPicker::listed([("admin", ""), ("mallory", spoof)]);
        let rows: Vec<(&str, &str)> = p.users().iter().map(|u| (u.title(), u.sub())).collect();
        assert_eq!(rows[0].1, "admin", "{spoof:?}: {rows:?}");
        assert_eq!(rows[1].1, "mallory", "{spoof:?}: {rows:?}");
    }
}

#[test]
fn a_name_that_looks_like_other_shows_its_login() {
    let p = UserPicker::listed([("eve", "OTHER\u{2026}"), ("ada", "Ada")]);
    assert_eq!(p.users()[0].sub(), "eve");
    assert_eq!(p.users()[1].sub(), "");
    assert_eq!(
        crate::bound_text::name_key(super::user_picker::OTHER_TITLE),
        "other\u{2026}"
    );
}

#[test]
fn a_long_list_with_no_look_alikes_shows_no_logins() {
    let logins: Vec<String> = (0..5_000).map(|i| format!("user{i}")).collect();
    let p = UserPicker::listed(logins.iter().map(|l| (l.as_str(), l.as_str())));
    assert!(p.users().iter().all(|u| u.sub().is_empty()));
}

#[test]
fn a_name_that_draws_nothing_shows_the_login_once_as_its_title() {
    let p = UserPicker::listed([("ada", ""), ("bob", "\u{3164}\u{200b}"), ("cy", "   ")]);
    for (user, login) in p.users().iter().zip(["ada", "bob", "cy"]) {
        assert_eq!((user.title(), user.sub()), (login, ""), "{login}");
    }
}

#[test]
fn a_huge_hostile_name_is_bounded_on_arrival() {
    let huge = format!("{}\u{202e}{}", "A".repeat(10_000), "\u{0}".repeat(100));
    let p = UserPicker::listed([("a", huge.as_str()), ("b", "Bo")]);
    assert!(p.users()[0].title().len() <= 128);
    assert!(p.users()[0].title().ends_with('…'));
    assert!(!p.users()[0].title().contains('\u{202e}'));
}

// Look-alikes across titles and logins, and the revealed login line.

#[test]
fn the_shared_user_rows_fixture_holds() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/user-rows.json");
    let text = std::fs::read_to_string(&path).expect("the shared fixture");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(cases.len() >= 12);
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let pair = |v: &serde_json::Value| {
            (
                v[0].as_str().expect("first").to_owned(),
                v[1].as_str().expect("second").to_owned(),
            )
        };
        let users: Vec<(String, String)> = case["users"]
            .as_array()
            .expect("users")
            .iter()
            .map(pair)
            .collect();
        let p = UserPicker::listed(users.iter().map(|(l, n)| (l.as_str(), n.as_str())));
        // `null`: two rows would draw alike, so the picker is typed.
        if case["expected"].is_null() {
            assert_eq!(p.mode(), PickerMode::Typed, "{name}");
            assert!(p.lines_alike(), "{name}");
            continue;
        }
        // [title, login line, cut line]; a row of two cuts to its line.
        let expected: Vec<(String, String, String)> = case["expected"]
            .as_array()
            .expect("expected")
            .iter()
            .map(|v| {
                let (title, sub) = pair(v);
                let cut = v
                    .get(2)
                    .map_or(sub.clone(), |c| c.as_str().expect("cut").to_owned());
                (title, sub, cut)
            })
            .collect();
        let rows: Vec<(String, String, String)> = p
            .users()
            .iter()
            .map(|u| {
                (
                    u.title().to_owned(),
                    u.sub().to_owned(),
                    u.sub_cut().to_owned(),
                )
            })
            .collect();
        assert_eq!(rows, expected, "{name}");
    }
}

#[test]
fn a_name_equal_to_another_users_login_is_flagged_when_that_user_has_a_name() {
    let p = UserPicker::listed([("admin", "Administrator"), ("mallory", "admin")]);
    assert_eq!(p.users()[0].sub(), "admin");
    assert_eq!(p.users()[1].sub(), "mallory");
}

#[test]
fn two_logins_that_differ_by_an_invisible_both_show_the_revealed_login() {
    let p = UserPicker::listed([("admin", "Admin"), ("ad\u{200b}min", "Admin")]);
    assert_eq!(p.users()[0].sub(), "admin");
    assert_eq!(p.users()[1].sub(), "ad\u{2039}U+200B\u{203a}min");
    // The identity stays the raw login.
    assert_eq!(p.users()[1].login(), "ad\u{200b}min");
}

#[test]
fn a_hostile_ten_kilobyte_login_shows_a_bounded_cut_login_line() {
    let invisible = "\u{200b}".repeat(3_400);
    let plain = "a".repeat(10_000);
    let p = UserPicker::listed([(invisible.as_str(), ""), ("x", ""), (plain.as_str(), "x")]);
    // The invisible one has no visible title of its own: its escapes are.
    assert!(p.users()[0].title().starts_with("\u{2039}U+200B\u{203a}"));
    assert!(p.users()[0].title().ends_with('\u{2026}'));
    assert!(p.users()[0].title().len() <= 128);
    // "x" names the third user and is the second's login: both flagged.
    let sub = p.users()[2].sub();
    assert!(sub.len() <= 128 && sub.ends_with('\u{2026}'), "{sub}");
    assert_eq!(p.users()[1].sub(), "x");
}

#[test]
fn an_all_invisible_login_alone_is_titled_by_its_escapes() {
    let p = UserPicker::listed([("\u{200b}\u{2060}", ""), ("ada", "Ada")]);
    assert_eq!(
        p.users()[0].title(),
        "\u{2039}U+200B\u{203a}\u{2039}U+2060\u{203a}"
    );
    assert_eq!(p.users()[0].sub(), "");
}

#[test]
fn a_login_equal_to_others_visible_text_is_flagged_and_never_the_sentinel() {
    let mut p = UserPicker::listed([("Other\u{2026}", ""), ("ada", "Ada")]);
    // Its own ellipsis revealed: a `…` on the line is always a cut.
    assert_eq!(p.users()[0].sub(), "Other\u{2039}U+2026\u{203a}");
    assert_eq!(p.users()[1].sub(), "");
    p.pick(0);
    assert_eq!(p.identity(), Some("Other\u{2026}"));
    assert_ne!(p.identity(), Some(OTHER_USER));
}

// Outcome 7 (state): five rows, then a scroll that follows the cursor.

#[test]
fn the_menu_shows_five_rows_then_scrolls_with_the_cursor() {
    let mut p = team();
    key(&mut p, KEY_DOWN);
    assert_eq!(p.window(), (0, 5));
    for _ in 0..6 {
        key(&mut p, KEY_DOWN);
    }
    assert_eq!(p.cursor(), 6);
    assert_eq!(p.window(), (2, 5), "the cursor's row at the bottom");
    key(&mut p, KEY_DOWN);
    key(&mut p, KEY_DOWN);
    assert_eq!(p.cursor(), 0);
    assert_eq!(p.window(), (0, 5), "wrapping scrolls back up");
    let short = UserPicker::listed([("a", "A"), ("b", "B")]);
    assert_eq!(
        short.window(),
        (0, 3),
        "fewer rows than five: all, no scroll"
    );
}

// Outcome 8: the session picker.

fn sessions(n: usize) -> SessionPicker {
    let names = ["scoot", "GNOME", "Plasma", "Sway"];
    SessionPicker::new(names.iter().copied().take(n))
}

#[test]
fn one_session_draws_nothing_and_takes_no_keys() {
    let mut s = sessions(1);
    assert!(!s.is_shown());
    assert!(!s.stop().enabled);
    for k in [KEY_DOWN, KEY_UP, KEY_RETURN, KEY_SPACE] {
        assert_eq!(s.key(k, NONE), PickerOutcome::Ignored);
    }
    assert!(!s.open());
}

#[test]
fn no_sessions_is_a_disabled_chip_saying_so() {
    let mut s = sessions(0);
    assert!(s.is_shown());
    assert!(!s.is_live());
    assert!(!s.stop().enabled);
    assert_eq!(s.current_name(), None);
    assert_eq!(s.key(KEY_RETURN, NONE), PickerOutcome::Ignored);
    assert_eq!(NO_SESSIONS, "No sessions installed");
}

#[test]
fn up_and_down_cycle_the_closed_chip_and_enter_opens_it() {
    let mut s = sessions(3);
    assert_eq!(s.key(KEY_DOWN, NONE), PickerOutcome::Selected);
    assert_eq!(s.current_name(), Some("GNOME"));
    s.key(KEY_UP, NONE);
    s.key(KEY_UP, NONE);
    assert_eq!(s.current_name(), Some("Plasma"), "wraps");
    assert!(!s.is_open());
    assert_eq!(s.key(KEY_RETURN, NONE), PickerOutcome::Opened);
    assert!(s.is_open() && s.stop().open);
    assert_eq!(s.cursor(), 2);
}

#[test]
fn in_the_session_popup_up_and_down_move_enter_picks_escape_closes() {
    let mut s = sessions(4);
    s.key(KEY_SPACE, NONE);
    assert_eq!(s.key(KEY_DOWN, NONE), PickerOutcome::Moved);
    assert_eq!(s.current(), 0, "the cursor moves, not the session");
    assert_eq!(s.key(KEY_RETURN, NONE), PickerOutcome::Chosen);
    assert_eq!(s.current_name(), Some("GNOME"));
    assert!(!s.is_open());
    s.key(KEY_SPACE, NONE);
    s.key(KEY_UP, NONE);
    assert_eq!(s.key(KEY_ESCAPE, NONE), PickerOutcome::Closed);
    assert_eq!(s.current_name(), Some("GNOME"));
}

#[test]
fn session_names_are_bounded_and_an_empty_one_is_unnamed() {
    let huge = "S".repeat(5_000);
    let s = SessionPicker::new(["", "\u{202e}evil", huge.as_str()]);
    assert_eq!(s.names()[0], UNNAMED_SESSION);
    assert_eq!(s.names()[1], "evil");
    assert!(s.names()[2].len() <= 128);
    let many: Vec<String> = (0..500).map(|i| format!("s{i}")).collect();
    let s = SessionPicker::new(many.iter().map(String::as_str));
    assert_eq!(s.names().len(), MAX_SESSIONS);
}

// Outcome 9: one popup at a time.

#[test]
fn opening_either_picker_closes_the_others_popup() {
    let mut both = Pickers::new(team(), sessions(3));
    assert_eq!(
        both.key(PickerKind::Users, KEY_DOWN, NONE, ""),
        PickerOutcome::Opened
    );
    assert!(both.users.is_open());
    assert_eq!(
        both.key(PickerKind::Sessions, KEY_RETURN, NONE, ""),
        PickerOutcome::Opened
    );
    assert!(both.sessions.is_open() && !both.users.is_open());
    assert_eq!(both.toggle(PickerKind::Users), PickerOutcome::Opened);
    assert!(both.users.is_open() && !both.sessions.is_open());
    assert_eq!(both.toggle(PickerKind::Users), PickerOutcome::Closed);
    assert!(!both.users.is_open());
    both.toggle(PickerKind::Sessions);
    assert!(both.close_all());
    assert!(!both.users.is_open() && !both.sessions.is_open());
    assert!(!both.close_all());
}

#[test]
fn a_tab_out_of_an_open_menu_is_the_chains_and_the_caller_closes_it() {
    let mut both = Pickers::new(team(), sessions(2));
    let mut chain = AuthChain::new(&[both.users.stop(), both.sessions.stop()]);
    both.key(PickerKind::Users, KEY_DOWN, NONE, "");
    chain.set_stop(0, both.users.stop());
    assert_eq!(both.users.key(KEY_TAB, NONE, ""), PickerOutcome::Ignored);
    match chain.key(KEY_TAB, NONE, "") {
        ChainOutcome::LeftOpen { closed: 0, to: 1 } => assert!(both.users.close()),
        other => panic!("{other:?}"),
    }
    assert!(!both.users.is_open());
}

#[test]
fn a_click_away_from_an_open_menu_is_the_chains_and_the_caller_closes_it() {
    for (opened, to) in [(PickerKind::Users, 1), (PickerKind::Sessions, 0)] {
        let mut both = Pickers::new(team(), sessions(2));
        let mut chain = AuthChain::new(&[both.users.stop(), both.sessions.stop()]);
        let at = 1 - to;
        assert_eq!(chain.pointer_focus(at), ChainOutcome::Moved(at));
        assert_eq!(both.toggle(opened), PickerOutcome::Opened);
        chain.set_stop(0, both.users.stop());
        chain.set_stop(1, both.sessions.stop());
        match chain.pointer_focus(to) {
            ChainOutcome::LeftOpen { closed, to: moved } if closed == at && moved == to => {
                assert!(both.close_all());
            }
            other => panic!("{opened:?}: {other:?}"),
        }
        assert!(!both.users.is_open() && !both.sessions.is_open());
    }
}

// Keys allocate nothing.

#[test]
fn keys_allocate_nothing() {
    let mut both = Pickers::new(team(), sessions(4));
    let keys = [
        KEY_DOWN,
        KEY_DOWN,
        KEY_UP,
        u32::from(b'a'),
        KEY_ESCAPE,
        u32::from(b'k'),
        KEY_RETURN,
        KEY_RETURN,
    ];
    let (_, allocs) = count_allocations(|| {
        for _ in 0..20 {
            for k in keys {
                let text = if k < 0x80 { "a" } else { "" };
                both.key(PickerKind::Users, k, NONE, text);
                both.key(PickerKind::Sessions, k, NONE, "");
            }
        }
    });
    assert_eq!(allocs, 0);
}
