use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn bare_locks_and_flags_parse() {
    assert_eq!(
        parse(&args(&[])),
        Ok(Command::Lock {
            font: None,
            ready_fd: None,
            output: None
        })
    );
    assert_eq!(
        parse(&args(&["--font", "/f.ttf"])),
        Ok(Command::Lock {
            font: Some(PathBuf::from("/f.ttf")),
            ready_fd: None,
            output: None
        })
    );
    assert_eq!(
        parse(&args(&["--font=/f.ttf"])),
        Ok(Command::Lock {
            font: Some(PathBuf::from("/f.ttf")),
            ready_fd: None,
            output: None
        })
    );
    assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
    assert_eq!(parse(&args(&["-V"])), Ok(Command::Version));
}

#[test]
fn anything_else_is_an_error() {
    for bad in [
        &["--font"][..],
        &["--font="],
        &["--font", "a", "--font", "b"],
        &["--pam-service", "x"],
        &["--auth", "fake"],
        &["lock"],
        &["-"],
    ] {
        assert!(parse(&args(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn no_flag_or_word_in_the_help_selects_an_authenticator() {
    assert!(!HELP.contains("--pam"));
    assert!(!HELP.contains("--auth"));
    assert!(HELP.contains("scootlock"));
}

#[test]
fn ready_fd_takes_a_descriptor_of_three_or_more() {
    assert_eq!(
        parse(&args(&["--ready-fd", "3"])),
        Ok(Command::Lock {
            font: None,
            ready_fd: Some(3),
            output: None
        })
    );
    assert_eq!(
        parse(&args(&["--ready-fd=17", "--font", "/f.ttf"])),
        Ok(Command::Lock {
            font: Some(PathBuf::from("/f.ttf")),
            ready_fd: Some(17),
            output: None
        })
    );
}

#[test]
fn a_ready_fd_that_is_missing_stdio_or_not_a_number_is_an_error() {
    for bad in [
        &["--ready-fd"][..],
        &["--ready-fd="],
        &["--ready-fd", ""],
        &["--ready-fd", "0"],
        &["--ready-fd", "1"],
        &["--ready-fd", "2"],
        &["--ready-fd", "-1"],
        &["--ready-fd", "+3"],
        &["--ready-fd", "3x"],
        &["--ready-fd", "x"],
        &["--ready-fd", "99999999999"],
        &["--ready-fd", "3", "--ready-fd", "4"],
        &["--ready-fd=3", "--ready-fd=3"],
    ] {
        assert!(parse(&args(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn the_help_names_the_ready_fd_and_both_failure_statuses() {
    assert!(HELP.contains("--ready-fd FD"));
    assert!(HELP.contains("1 did not lock"));
    assert!(HELP.contains("4 stopped after asking for the lock"));
}

#[test]
fn output_names_the_output_the_field_starts_on() {
    for argv in [&["--output", "HDMI-A-1"][..], &["--output=HDMI-A-1"]] {
        assert_eq!(
            parse(&args(argv)),
            Ok(Command::Lock {
                font: None,
                ready_fd: None,
                output: Some(String::from("HDMI-A-1"))
            }),
            "{argv:?}"
        );
    }
    // The longest name scootlock keeps from the compositor still parses.
    let longest = "x".repeat(OUTPUT_NAME_MAX);
    assert!(parse(&args(&["--output", &longest])).is_ok());
}

#[test]
fn an_output_that_is_missing_empty_too_long_or_given_twice_is_an_error() {
    let too_long = "x".repeat(OUTPUT_NAME_MAX + 1);
    for bad in [
        &["--output"][..],
        &["--output="],
        &["--output", ""],
        &["--output", &too_long],
        &["--output", "DP-1\n"],
        &["--output", "DP-1", "--output", "DP-2"],
        &["--output=DP-1", "--output", "DP-1"],
    ] {
        assert!(parse(&args(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn the_help_names_the_output_flag() {
    assert!(HELP.contains("--output NAME"));
}

#[test]
fn the_help_says_the_named_output_wins_and_how_it_falls_back() {
    // The help wraps at a fixed width: compare with the line breaks gone.
    let help = HELP.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains("on the output named NAME"), "{help}");
    assert!(help.contains("whichever output has the keyboard"), "{help}");
    assert!(
        help.contains("unplugged or its screen is off), the field is on the output with the keyboard, else the first lit output"),
        "{help}"
    );
}
