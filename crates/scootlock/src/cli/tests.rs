use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn bare_locks_and_flags_parse() {
    assert_eq!(parse(&args(&[])), Ok(Command::Lock { font: None }));
    assert_eq!(
        parse(&args(&["--font", "/f.ttf"])),
        Ok(Command::Lock {
            font: Some(PathBuf::from("/f.ttf"))
        })
    );
    assert_eq!(
        parse(&args(&["--font=/f.ttf"])),
        Ok(Command::Lock {
            font: Some(PathBuf::from("/f.ttf"))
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
