use super::*;

fn argv(args: &[&str]) -> Vec<String> {
    std::iter::once("scootgreet")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect()
}

fn login(args: &[&str]) -> Result<Command, Error> {
    let mut full = vec!["login"];
    full.extend_from_slice(args);
    parse(&argv(&full))
}

#[test]
fn login_takes_user_session_and_answers_fd() {
    assert_eq!(
        login(&["--user", "alice"]),
        Ok(Command::Login(LoginArgs {
            user: "alice".into(),
            session: None,
            answers_fd: None,
            max_attempts: DEFAULT_ATTEMPTS
        }))
    );
    assert_eq!(
        login(&["--user=bob", "--session=gnome", "--answers-fd", "3"]),
        Ok(Command::Login(LoginArgs {
            user: "bob".into(),
            session: Some("gnome".into()),
            answers_fd: Some(3),
            max_attempts: DEFAULT_ATTEMPTS
        }))
    );
}

#[test]
fn help_and_version() {
    assert_eq!(parse(&argv(&["--help"])), Ok(Command::Help));
    assert_eq!(parse(&argv(&["-h"])), Ok(Command::Help));
    assert_eq!(parse(&argv(&["--version"])), Ok(Command::Version));
    assert_eq!(parse(&argv(&["-V"])), Ok(Command::Version));
    assert_eq!(login(&["--help"]), Ok(Command::Help));
}

#[test]
fn usage_errors() {
    assert_eq!(parse(&argv(&[])), Err(Error::NoCommand));
    assert_eq!(login(&[]), Err(Error::NoUser));
    assert_eq!(login(&["--user="]), Err(Error::EmptyUser));
    assert_eq!(login(&["--user"]), Err(Error::MissingValue("--user")));
    assert_eq!(
        login(&["--user", "a", "--user", "b"]),
        Err(Error::Repeated("--user"))
    );
    assert_eq!(
        login(&["--user", "a", "--verbose"]),
        Err(Error::UnknownFlag("--verbose".into()))
    );
    for bad in ["-1", "x", "2147483648", ""] {
        assert_eq!(
            login(&["--user", "a", "--answers-fd", bad]),
            Err(Error::BadFd(bad.into()))
        );
    }
    assert_eq!(
        login(&["--user", "a", "--answers-fd", "2147483647"]),
        Ok(Command::Login(LoginArgs {
            user: "a".into(),
            session: None,
            answers_fd: Some(2147483647),
            max_attempts: DEFAULT_ATTEMPTS
        }))
    );
}

#[test]
fn an_answer_on_argv_is_refused_and_never_echoed() {
    for args in [
        &["--user", "a", "--password", "hunter2"][..],
        &["--user", "a", "--password=hunter2"],
        &["--user", "a", "--pass=hunter2"],
        &["--user", "a", "--answer", "hunter2"],
        &["--user", "a", "--otp=123456"],
        &["--user", "a", "--secret=hunter2"],
    ] {
        let error = login(args).expect_err("refused");
        assert!(
            matches!(error, Error::AnswerOnArgv(_)),
            "{args:?}: {error:?}"
        );
        let text = error.to_string();
        assert!(
            !text.contains("hunter2") && !text.contains("123456"),
            "{text}"
        );
        assert!(text.contains("stdin"), "{text}");
    }
}

#[test]
fn stray_words_are_never_echoed() {
    // A password typed where a flag goes must not reach the terminal.
    let error = login(&["--user", "a", "hunter2"]).expect_err("refused");
    assert_eq!(error, Error::Positional);
    assert!(!error.to_string().contains("hunter2"));
    let error = parse(&argv(&["hunter2"])).expect_err("refused");
    assert_eq!(error, Error::UnknownCommand);
    assert!(!error.to_string().contains("hunter2"));
    let error = parse(&argv(&["--hunter2=x"])).expect_err("refused");
    assert!(!error.to_string().contains("=x"));
}

#[test]
fn help_names_every_flag() {
    for flag in [
        "--user",
        "--session",
        "--answers-fd",
        "--help",
        "--version",
        "GREETD_SOCK",
    ] {
        assert!(HELP.contains(flag), "{flag}");
    }
}
