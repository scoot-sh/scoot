use scoot_dbus::proto::Writer;
use scootui::entry::PowerAction;

use super::{MAX_ERROR, can_member, cut, do_member, offers, read_can};

fn said(word: &str) -> Vec<u8> {
    let mut body = Writer::new();
    body.str(word);
    body.take_body().unwrap()
}

#[test]
fn only_yes_and_challenge_offer() {
    for (word, offered) in [
        ("yes", true),
        ("challenge", true),
        ("no", false),
        ("na", false),
        ("inhibited", false),
        ("Yes", false),
        ("", false),
    ] {
        assert_eq!(offers(word), offered, "{word}");
    }
}

#[test]
fn a_can_answer_is_one_string_and_nothing_else() {
    assert_eq!(read_can("s", &said("yes")), Some("yes"));
    assert_eq!(read_can("b", &said("yes")), None, "another type");
    assert_eq!(read_can("", &[]), None, "nothing");
    let mut two = said("yes");
    two.extend(said("no"));
    assert_eq!(read_can("s", &two), None, "more after it");
    assert_eq!(read_can("s", &[3, 0]), None, "cut short");
}

#[test]
fn each_action_has_its_ask_and_its_call() {
    assert_eq!(
        PowerAction::ALL.map(|a| (can_member(a), do_member(a))),
        [
            ("CanSuspend", "Suspend"),
            ("CanReboot", "Reboot"),
            ("CanPowerOff", "PowerOff"),
        ]
    );
}

#[test]
fn an_error_name_is_bounded_and_printable() {
    let long = "a.".repeat(MAX_ERROR);
    assert_eq!(cut(&long).len(), MAX_ERROR);
    assert_eq!(cut("org.x\u{1b}[2J.Name"), "org.x[2J.Name");
}
