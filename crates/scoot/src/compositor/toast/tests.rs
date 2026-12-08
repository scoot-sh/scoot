use super::*;

#[test]
fn the_default_table_turns_every_known_source_on() {
    let settings = ToastSettings::default();
    for source in [
        "screenshot",
        "clipboard",
        "reload",
        "look",
        "volume",
        "brightness",
        "microphone",
        "a-clients-own",
    ] {
        assert!(settings.allows(source), "{source}");
    }
    assert_eq!(settings.duration_ms, TOAST_DURATION_DEFAULT_MS);
    assert_eq!(settings.position, ToastPosition::TopRight);
}

#[test]
fn the_master_switch_and_each_sources_key_gate_it() {
    let mut settings = ToastSettings::default();
    // The full two-switch matrix for one source: off in either place.
    for (enabled, own, shows) in [
        (true, true, true),
        (true, false, false),
        (false, true, false),
        (false, false, false),
    ] {
        settings.enable = enabled;
        settings.screenshot = own;
        assert_eq!(settings.allows("screenshot"), shows, "{enabled}/{own}");
        // Another source's own key is untouched.
        assert_eq!(settings.allows("clipboard"), enabled, "{enabled}/{own}");
        // A client's own name has no key: only the master switch.
        assert_eq!(settings.allows("agent"), enabled, "{enabled}/{own}");
    }
}

#[test]
fn each_known_source_has_its_own_key() {
    for (source, off) in [
        ("screenshot", 0),
        ("clipboard", 1),
        ("reload", 2),
        ("look", 3),
        ("volume", 4),
        ("brightness", 5),
        ("microphone", 6),
    ] {
        let mut settings = ToastSettings::default();
        match off {
            0 => settings.screenshot = false,
            1 => settings.clipboard = false,
            2 => settings.reload = false,
            3 => settings.look = false,
            4 => settings.volume = false,
            5 => settings.brightness = false,
            _ => settings.microphone = false,
        }
        assert!(!settings.allows(source), "{source} off");
        for other in [
            "screenshot",
            "clipboard",
            "reload",
            "look",
            "volume",
            "brightness",
            "microphone",
        ] {
            if other != source {
                assert!(settings.allows(other), "{source} off turned {other} off");
            }
        }
    }
}

#[test]
fn the_hold_clamps_both_ways() {
    let low = ToastSettings {
        duration_ms: 0,
        ..ToastSettings::default()
    };
    assert_eq!(low.hold(), TOAST_DURATION_MIN_MS);
    let high = ToastSettings {
        duration_ms: u32::MAX,
        ..ToastSettings::default()
    };
    assert_eq!(high.hold(), TOAST_DURATION_MAX_MS);
    let middle = ToastSettings {
        duration_ms: 1500,
        ..ToastSettings::default()
    };
    assert_eq!(middle.hold(), 1500);
}

#[test]
fn value_labels_round_and_say_muted_in_the_line() {
    assert_eq!(
        label("volume", Some(49), Some(100), false).unwrap(),
        "Volume 49%"
    );
    assert_eq!(
        label("volume", Some(49), Some(100), true).unwrap(),
        "Volume 49% (muted)"
    );
    // A level past its scale says so rather than wrapping.
    assert_eq!(
        label("volume", Some(105), Some(100), false).unwrap(),
        "Volume 105%"
    );
    // A zero scale has no percent to show.
    assert_eq!(label("volume", Some(1), Some(0), false).unwrap(), "Volume");
    assert_eq!(
        label("microphone", None, None, true).unwrap(),
        "Microphone muted"
    );
    assert_eq!(
        label("clipboard", None, None, false).unwrap(),
        "Copied to clipboard"
    );
    assert_eq!(label("unknown", None, None, false), None);
}

#[test]
fn a_message_is_always_one_bounded_line() {
    assert_eq!(one_line("Screenshot copied").unwrap(), "Screenshot copied");
    // Newlines, tabs and runs of spaces collapse to one space.
    assert_eq!(
        one_line("reload failed:\n  unknown key\t`gapx`\n\n").unwrap(),
        "reload failed: unknown key `gapx`"
    );
    assert_eq!(one_line(" \n\t "), None);
    // The cut is on characters, so a multibyte line is never split.
    let long = "é".repeat(MESSAGE_MAX_CHARS + 40);
    let cut = one_line(&long).unwrap();
    assert_eq!(
        cut.chars().filter(|ch| *ch == 'é').count(),
        MESSAGE_MAX_CHARS
    );
    assert!(cut.ends_with("..."));
    // Exactly at the limit keeps its last character and adds no ellipsis.
    let exact = "x".repeat(MESSAGE_MAX_CHARS);
    assert_eq!(one_line(&exact).unwrap(), exact);
}

#[test]
fn an_unknown_source_needs_its_own_message() {
    let settings = ToastSettings::default();
    assert!(event(&settings, "agent", None, None, None, false).is_none());
    let toast = event(&settings, "agent", Some("Task done"), None, None, false)
        .expect("a custom source with a line");
    assert_eq!(toast.source, "agent");
    assert_eq!(toast.message, "Task done");
    assert_eq!(toast.position, ToastPosition::TopRight);
    assert_eq!(toast.duration_ms, TOAST_DURATION_DEFAULT_MS);
    // An unusable source name is refused, never put on the wire.
    assert!(event(&settings, "", Some("x"), None, None, false).is_none());
    assert!(event(&settings, "has space", Some("x"), None, None, false).is_none());
    assert!(
        event(
            &settings,
            &"a".repeat(SOURCE_MAX_CHARS + 1),
            Some("x"),
            None,
            None,
            false
        )
        .is_none()
    );
}

#[test]
fn a_value_without_a_scale_is_a_plain_line() {
    let settings = ToastSettings::default();
    let toast = event(&settings, "volume", None, Some(49), None, false).unwrap();
    assert_eq!(toast.value, None);
    assert_eq!(toast.max, None);
    assert_eq!(toast.message, "Volume");
    let toast = event(&settings, "volume", None, Some(49), Some(100), false).unwrap();
    assert_eq!(toast.value, Some(49));
    assert_eq!(toast.max, Some(100));
    assert_eq!(toast.message, "Volume 49%");
}

#[test]
fn the_settings_carry_position_and_duration_into_the_event() {
    let settings = ToastSettings {
        position: ToastPosition::BottomLeft,
        duration_ms: 900,
        ..ToastSettings::default()
    };
    let toast = event(&settings, "look", None, None, None, false).unwrap();
    assert_eq!(toast.position, ToastPosition::BottomLeft);
    assert_eq!(toast.duration_ms, 900);
    assert_eq!(toast.message, "Look changed");
}

#[test]
fn config_names_parse_both_spellings_and_reject_the_rest() {
    for (name, position) in [
        ("top-right", ToastPosition::TopRight),
        ("top_right", ToastPosition::TopRight),
        ("top-left", ToastPosition::TopLeft),
        ("bottom-right", ToastPosition::BottomRight),
        ("bottom_left", ToastPosition::BottomLeft),
    ] {
        assert_eq!(ToastPosition::parse(name), Some(position), "{name}");
    }
    assert_eq!(ToastPosition::parse("middle"), None);
    for position in [
        ToastPosition::TopRight,
        ToastPosition::TopLeft,
        ToastPosition::BottomRight,
        ToastPosition::BottomLeft,
    ] {
        assert_eq!(ToastPosition::parse(position.config_name()), Some(position));
    }
}
