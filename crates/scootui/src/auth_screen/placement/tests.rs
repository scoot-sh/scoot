use super::{CardCandidate, card_output};

fn out(global: u32, name: &'static str, configured: bool) -> CardCandidate<'static> {
    CardCandidate {
        global,
        name: Some(name),
        configured,
        lit: true,
    }
}

/// A configured output whose panel is off.
fn dark(global: u32, name: &'static str) -> CardCandidate<'static> {
    CardCandidate {
        lit: false,
        ..out(global, name, true)
    }
}

fn pick(
    focus: Option<u32>,
    start: Option<&str>,
    outputs: &[CardCandidate<'static>],
) -> Option<u32> {
    card_output(focus, start, outputs.iter().copied())
}

#[test]
fn the_named_output_wins_over_the_keyboards_one() {
    let outputs = [
        out(1, "DP-1", true),
        out(2, "HDMI-A-1", true),
        out(3, "eDP-1", true),
    ];
    assert_eq!(pick(Some(2), Some("eDP-1"), &outputs), Some(3));
    assert_eq!(pick(Some(1), Some("HDMI-A-1"), &outputs), Some(2));
    // Without the keyboard anywhere, the name still decides.
    assert_eq!(pick(None, Some("HDMI-A-1"), &outputs), Some(2));
}

#[test]
fn a_missing_name_falls_back_to_the_keyboards_output_then_the_first() {
    let outputs = [
        out(1, "DP-1", true),
        out(2, "HDMI-A-1", true),
        out(3, "eDP-1", true),
    ];
    assert_eq!(pick(Some(2), Some("no-such-output"), &outputs), Some(2));
    assert_eq!(pick(None, Some("no-such-output"), &outputs), Some(1));
    // A keyboard on an output that went away counts as none.
    assert_eq!(pick(Some(9), Some("no-such-output"), &outputs), Some(1));
}

#[test]
fn an_unplugged_named_output_hands_the_card_to_the_keyboards_output() {
    // Before: the name holds the card.
    let before = [
        out(1, "DP-1", true),
        out(2, "HDMI-A-1", true),
        out(3, "eDP-1", true),
    ];
    assert_eq!(pick(Some(2), Some("eDP-1"), &before), Some(3));
    // eDP-1 is gone: the keyboard's output, then the first.
    let after = [out(1, "DP-1", true), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(Some(2), Some("eDP-1"), &after), Some(2));
    assert_eq!(pick(None, Some("eDP-1"), &after), Some(1));
}

#[test]
fn a_named_output_that_cannot_draw_yet_waits_behind_the_keyboard() {
    let waiting = [
        out(1, "DP-1", true),
        out(2, "HDMI-A-1", true),
        out(3, "eDP-1", false),
    ];
    assert_eq!(pick(Some(2), Some("eDP-1"), &waiting), Some(2));
    assert_eq!(pick(None, Some("eDP-1"), &waiting), Some(1));
    // Once it is configured it takes the card.
    let ready = [
        out(1, "DP-1", true),
        out(2, "HDMI-A-1", true),
        out(3, "eDP-1", true),
    ];
    assert_eq!(pick(Some(2), Some("eDP-1"), &ready), Some(3));
}

#[test]
fn without_a_name_the_keyboards_output_then_the_first_shows_the_card() {
    let outputs = [out(1, "DP-1", true), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(Some(2), None, &outputs), Some(2));
    assert_eq!(pick(None, None, &outputs), Some(1));
    assert_eq!(pick(Some(9), None, &outputs), Some(1));
}

#[test]
fn names_match_exactly() {
    let outputs = [out(1, "DP-1", true), out(2, "DP-10", true)];
    assert_eq!(pick(None, Some("DP-10"), &outputs), Some(2));
    assert_eq!(pick(None, Some("dp-10"), &outputs), Some(1));
    // An output whose name has not arrived matches nothing.
    let unnamed = [
        out(1, "DP-1", true),
        CardCandidate {
            global: 2,
            name: None,
            configured: true,
            lit: true,
        },
    ];
    assert_eq!(pick(None, Some(""), &unnamed), Some(1));
}

#[test]
fn no_configured_output_shows_no_card() {
    assert_eq!(pick(None, Some("DP-1"), &[out(1, "DP-1", false)]), None);
    assert_eq!(pick(None, None, &[]), None);
}

#[test]
fn a_named_output_whose_panel_is_off_hands_the_card_to_a_lit_one() {
    // The keyboard on a lit output: the card goes there.
    let outputs = [
        dark(1, "DP-1"),
        out(2, "HDMI-A-1", true),
        out(3, "eDP-1", true),
    ];
    assert_eq!(pick(Some(3), Some("DP-1"), &outputs), Some(3));
    // The keyboard on the dark one, or nowhere: the first lit output.
    assert_eq!(pick(Some(1), Some("DP-1"), &outputs), Some(2));
    assert_eq!(pick(None, Some("DP-1"), &outputs), Some(2));
}

#[test]
fn the_named_output_takes_the_card_back_when_its_panel_comes_on() {
    let off = [out(1, "DP-1", true), dark(2, "HDMI-A-1")];
    assert_eq!(pick(Some(1), Some("HDMI-A-1"), &off), Some(1));
    let on = [out(1, "DP-1", true), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(Some(1), Some("HDMI-A-1"), &on), Some(2));
}

#[test]
fn with_every_panel_off_the_rule_runs_over_all_of_them() {
    // Nothing is lit: the card stays where the rule puts it, ready for
    // whichever panel comes on.
    let outputs = [dark(1, "DP-1"), dark(2, "HDMI-A-1"), dark(3, "eDP-1")];
    assert_eq!(pick(Some(1), Some("eDP-1"), &outputs), Some(3));
    assert_eq!(pick(Some(2), None, &outputs), Some(2));
    assert_eq!(pick(None, None, &outputs), Some(1));
}

#[test]
fn without_a_name_a_keyboard_on_a_dark_panel_gives_way_to_a_lit_one() {
    let outputs = [out(1, "DP-1", true), dark(2, "HDMI-A-1")];
    assert_eq!(pick(Some(2), None, &outputs), Some(1));
    let outputs = [dark(1, "DP-1"), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(None, None, &outputs), Some(2));
}
