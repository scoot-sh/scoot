use super::{CardCandidate, card_output};

fn out(global: u32, name: &'static str, configured: bool) -> CardCandidate<'static> {
    CardCandidate {
        global,
        name: Some(name),
        configured,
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
fn the_keyboards_output_wins_over_the_named_one() {
    let outputs = [out(1, "DP-1", true), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(Some(1), Some("HDMI-A-1"), &outputs), Some(1));
}

#[test]
fn without_the_keyboard_the_named_output_takes_the_field() {
    let outputs = [out(1, "DP-1", true), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(None, Some("HDMI-A-1"), &outputs), Some(2));
    // A keyboard on an output that went away counts as none.
    assert_eq!(pick(Some(9), Some("HDMI-A-1"), &outputs), Some(2));
}

#[test]
fn an_unknown_or_unconfigured_name_falls_back_to_the_first_output() {
    let outputs = [out(1, "DP-1", true), out(2, "HDMI-A-1", true)];
    assert_eq!(pick(None, Some("eDP-1"), &outputs), Some(1));
    assert_eq!(pick(None, None, &outputs), Some(1));
    // Named but not configured yet: the first that can draw, until it is.
    let waiting = [out(1, "DP-1", true), out(2, "HDMI-A-1", false)];
    assert_eq!(pick(None, Some("HDMI-A-1"), &waiting), Some(1));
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
        },
    ];
    assert_eq!(pick(None, Some(""), &unnamed), Some(1));
}

#[test]
fn no_configured_output_shows_no_card() {
    assert_eq!(pick(None, Some("DP-1"), &[out(1, "DP-1", false)]), None);
    assert_eq!(pick(None, None, &[]), None);
}
