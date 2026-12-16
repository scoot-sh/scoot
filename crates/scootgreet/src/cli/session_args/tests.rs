use super::super::parse as parse_argv;
use super::*;

fn run(args: &[&str]) -> Result<Command, Error> {
    let argv: Vec<String> = ["scootgreet"]
        .iter()
        .chain(args)
        .map(|arg| (*arg).to_owned())
        .collect();
    parse_argv(&argv)
}

#[test]
fn session_has_a_default_for_every_path() {
    assert_eq!(
        run(&["session"]),
        Ok(Command::Session(SessionArgs {
            cage: "/usr/bin/cage".into(),
            greeter: None,
            config: "/etc/scoot/greet.toml".into(),
            log: "/var/lib/scootgreet/fallback.log".into(),
            parent: None,
        }))
    );
}

#[test]
fn session_takes_each_path_attached_or_as_the_next_word() {
    assert_eq!(
        run(&[
            "session",
            "--cage=/a/cage",
            "--greeter",
            "/b/greeter",
            "--config",
            "/c.toml",
            "--log=/d.log",
            "--parent",
            "42",
        ]),
        Ok(Command::Session(SessionArgs {
            cage: "/a/cage".into(),
            greeter: Some("/b/greeter".into()),
            config: "/c.toml".into(),
            log: "/d.log".into(),
            parent: Some(42),
        }))
    );
    assert_eq!(run(&["session", "--help"]), Ok(Command::Help));
}

#[test]
fn session_usage_errors() {
    for (args, error) in [
        (&["--cage", "cage"][..], Error::NotAbsolute("--cage")),
        (&["--log="], Error::NotAbsolute("--log")),
        (&["--greeter"], Error::MissingValue("--greeter")),
        (&["--log", "/a", "--log", "/b"], Error::Repeated("--log")),
        (
            &["--user", "alice"],
            Error::UnknownSessionFlag("--user".into()),
        ),
        (&["--parent", "0"], Error::BadParent),
        (&["--parent=hunter2"], Error::BadParent),
        (&["--parent"], Error::MissingValue("--parent")),
        (&["--parent=1", "--parent=2"], Error::Repeated("--parent")),
        (&["hunter2"], Error::Positional),
    ] {
        let mut full = vec!["session"];
        full.extend_from_slice(args);
        let got = run(&full);
        assert_eq!(got, Err(error), "{args:?}");
        assert!(!got.expect_err("refused").to_string().contains("hunter2"));
    }
}

#[test]
fn the_stage_takes_exactly_a_pid_and_two_absolute_paths() {
    assert_eq!(
        run(&[CAGE_STAGE, "42", "/a/cage", "/b/greeter"]),
        Ok(Command::CageStage(StageArgs {
            parent: 42,
            cage: "/a/cage".into(),
            greeter: "/b/greeter".into(),
        }))
    );
    for args in [
        &[CAGE_STAGE][..],
        &[CAGE_STAGE, "42", "/a/cage"],
        &[CAGE_STAGE, "x", "/a/cage", "/b/greeter"],
        &[CAGE_STAGE, "42", "cage", "/b/greeter"],
        &[CAGE_STAGE, "42", "/a/cage", "/b/greeter", "more"],
    ] {
        assert!(run(args).is_err(), "{args:?}");
    }
}
