//! The CLI's contract: every flag, the help text, and the exit-code
//! shape. A bare `daemon` owns the name; `--check` never touches a bus.

use super::{Args, Command, Msg, parse_args};
use crate::control::protocol::EventKind;

/// Parses `words` (with `words[0]` the binary name) the way `main` feeds
/// `argv`.
fn parse(words: &[&str]) -> Result<Args, String> {
    parse_args(
        &words
            .iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>(),
    )
}

#[test]
fn daemon_with_no_flags_owns_the_name() {
    let args = parse(&["scootnotify", "daemon"]).unwrap();
    assert!(matches!(args.command, Command::Daemon));
    assert!(!args.check && args.config.is_none() && !args.help && !args.version);
}

#[test]
fn check_and_config_combine() {
    let args = parse(&["scootnotify", "daemon", "--check", "--config", "/x/y.toml"]).unwrap();
    assert!(args.check);
    assert_eq!(args.config.as_deref(), Some("/x/y.toml"));
}

#[test]
fn a_missing_command_is_a_misuse() {
    assert!(parse(&["scootnotify"]).is_err());
}

#[test]
fn an_unknown_command_names_itself() {
    let error = parse(&["scootnotify", "notify"]).unwrap_err();
    assert!(error.contains("notify"), "{error}");
}

#[test]
fn an_unknown_flag_names_itself() {
    let error = parse(&["scootnotify", "daemon", "--verbose"]).unwrap_err();
    assert!(error.contains("--verbose"), "{error}");
}

#[test]
fn check_without_a_value_is_a_misuse() {
    assert!(parse(&["scootnotify", "daemon", "--config"]).is_err());
}

#[test]
fn a_config_value_may_look_like_a_flag() {
    let args = parse(&["scootnotify", "daemon", "--config", "--check"]).unwrap();
    assert_eq!(args.config.as_deref(), Some("--check"));
}

#[test]
fn help_and_version_win_over_usage_errors() {
    assert!(parse(&["scootnotify", "bogus", "--help"]).unwrap().help);
    assert!(
        parse(&["scootnotify", "daemon", "--bogus", "--version"])
            .unwrap()
            .version
    );
}

#[test]
fn msg_list_defaults_to_human_and_json_is_a_flag() {
    assert_eq!(
        parse(&["scootnotify", "msg", "list"]).unwrap().command,
        Command::Msg(Msg::List { json: false })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "list", "--json"])
            .unwrap()
            .command,
        Command::Msg(Msg::List { json: true })
    );
    assert!(parse(&["scootnotify", "msg", "list", "--all"]).is_err());
}

#[test]
fn msg_dismiss_takes_an_id_or_all_but_not_both_or_neither() {
    assert_eq!(
        parse(&["scootnotify", "msg", "dismiss", "3"])
            .unwrap()
            .command,
        Command::Msg(Msg::Dismiss {
            id: Some(3),
            all: false
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "dismiss", "--all"])
            .unwrap()
            .command,
        Command::Msg(Msg::Dismiss {
            id: None,
            all: true
        })
    );
    assert!(parse(&["scootnotify", "msg", "dismiss"]).is_err());
    assert!(parse(&["scootnotify", "msg", "dismiss", "0"]).is_err());
    assert!(parse(&["scootnotify", "msg", "dismiss", "-1"]).is_err());
    assert!(parse(&["scootnotify", "msg", "dismiss", "soon"]).is_err());
    assert!(parse(&["scootnotify", "msg", "dismiss", "3", "--all"]).is_err());
}

#[test]
fn msg_invoke_needs_an_id_and_defaults_its_action() {
    assert_eq!(
        parse(&["scootnotify", "msg", "invoke", "3"])
            .unwrap()
            .command,
        Command::Msg(Msg::Invoke {
            id: 3,
            action: String::from("default")
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "invoke", "3", "open"])
            .unwrap()
            .command,
        Command::Msg(Msg::Invoke {
            id: 3,
            action: String::from("open")
        })
    );
    assert!(parse(&["scootnotify", "msg", "invoke"]).is_err());
    assert!(parse(&["scootnotify", "msg", "invoke", "0"]).is_err());
    assert!(parse(&["scootnotify", "msg", "invoke", "3", "a", "b"]).is_err());
}

#[test]
fn msg_reload_takes_an_optional_look_scope() {
    assert_eq!(
        parse(&["scootnotify", "msg", "reload"]).unwrap().command,
        Command::Msg(Msg::Reload { look: false })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "reload", "--look"])
            .unwrap()
            .command,
        Command::Msg(Msg::Reload { look: true })
    );
    assert!(parse(&["scootnotify", "msg", "reload", "--config"]).is_err());
}

#[test]
fn msg_subscribe_names_kinds_or_takes_them_all() {
    assert_eq!(
        parse(&["scootnotify", "msg", "subscribe"]).unwrap().command,
        Command::Msg(Msg::Subscribe {
            events: EventKind::ALL.to_vec()
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "subscribe", "close"])
            .unwrap()
            .command,
        Command::Msg(Msg::Subscribe {
            events: vec![EventKind::Close]
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "subscribe", "dnd"])
            .unwrap()
            .command,
        Command::Msg(Msg::Subscribe {
            events: vec![EventKind::Dnd]
        })
    );
    let error = parse(&["scootnotify", "msg", "subscribe", "bogus"]).unwrap_err();
    assert!(error.contains("bogus"), "{error}");
}

#[test]
fn msg_dnd_reads_or_steers() {
    use super::DndModeCli;
    assert_eq!(
        parse(&["scootnotify", "msg", "dnd"]).unwrap().command,
        Command::Msg(Msg::Dnd { mode: None })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "dnd", "status"])
            .unwrap()
            .command,
        Command::Msg(Msg::Dnd { mode: None })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "dnd", "on"]).unwrap().command,
        Command::Msg(Msg::Dnd {
            mode: Some(DndModeCli::On)
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "dnd", "toggle"])
            .unwrap()
            .command,
        Command::Msg(Msg::Dnd {
            mode: Some(DndModeCli::Toggle)
        })
    );
    assert!(parse(&["scootnotify", "msg", "dnd", "loud"]).is_err());
    assert!(parse(&["scootnotify", "msg", "dnd", "on", "off"]).is_err());
}

#[test]
fn msg_history_defaults_to_human_and_json_is_a_flag() {
    assert_eq!(
        parse(&["scootnotify", "msg", "history"]).unwrap().command,
        Command::Msg(Msg::History { json: false })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "history", "--json"])
            .unwrap()
            .command,
        Command::Msg(Msg::History { json: true })
    );
    assert!(parse(&["scootnotify", "msg", "history", "--all"]).is_err());
}

#[test]
fn msg_restore_takes_an_optional_entry() {
    assert_eq!(
        parse(&["scootnotify", "msg", "restore"]).unwrap().command,
        Command::Msg(Msg::Restore { entry: None })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "restore", "12"])
            .unwrap()
            .command,
        Command::Msg(Msg::Restore { entry: Some(12) })
    );
    for bad in ["0", "-1", "x", "18446744073709551616"] {
        assert!(
            parse(&["scootnotify", "msg", "restore", bad]).is_err(),
            "{bad}"
        );
    }
    assert!(parse(&["scootnotify", "msg", "restore", "1", "2"]).is_err());
}

#[test]
fn msg_wait_filters_are_optional_and_the_timeout_has_a_default() {
    assert_eq!(
        parse(&["scootnotify", "msg", "wait"]).unwrap().command,
        Command::Msg(Msg::Wait {
            app: None,
            summary: None,
            timeout_secs: 30
        })
    );
    assert_eq!(
        parse(&[
            "scootnotify",
            "msg",
            "wait",
            "--app",
            "Firefox",
            "--summary-contains",
            "complete",
            "--timeout",
            "5",
        ])
        .unwrap()
        .command,
        Command::Msg(Msg::Wait {
            app: Some(String::from("Firefox")),
            summary: Some(String::from("complete")),
            timeout_secs: 5,
        })
    );
    assert!(parse(&["scootnotify", "msg", "wait", "--timeout"]).is_err());
    assert!(parse(&["scootnotify", "msg", "wait", "--timeout", "soon"]).is_err());
    assert!(parse(&["scootnotify", "msg", "wait", "--app"]).is_err());
    assert!(parse(&["scootnotify", "msg", "wait", "--nearby"]).is_err());
}

#[test]
fn msg_wait_timeout_stops_at_a_year_and_refuses_anything_past_it() {
    let wait = |secs: &str| parse(&["scootnotify", "msg", "wait", "--timeout", secs]);
    assert_eq!(
        wait("31536000").unwrap().command,
        Command::Msg(Msg::Wait {
            app: None,
            summary: None,
            timeout_secs: 31_536_000
        })
    );
    for past in ["31536001", "18446744073709551615", "18446744073709551616"] {
        let error = wait(past).unwrap_err();
        assert!(
            error.contains("31536000"),
            "{past}: the refusal names the limit: {error}"
        );
    }
}

#[test]
fn msg_version_takes_no_arguments() {
    assert_eq!(
        parse(&["scootnotify", "msg", "version"]).unwrap().command,
        Command::Msg(Msg::Version)
    );
    assert!(parse(&["scootnotify", "msg", "version", "1"]).is_err());
}

#[test]
fn msg_without_a_command_is_a_misuse() {
    let error = parse(&["scootnotify", "msg"]).unwrap_err();
    assert!(error.contains("list"), "{error}");
}

#[test]
fn an_unknown_msg_command_names_itself() {
    let error = parse(&["scootnotify", "msg", "wat"]).unwrap_err();
    assert!(error.contains("wat"), "{error}");
}

/// The `msg` grammar the Home Manager bind guard in `nix/tests.nix` (the
/// `ok` / `!ok` asserts beside `idOk`) mirrors in Nix. That guard cannot
/// run the real parser, so these are the same accept and reject strings run
/// through it: if the CLI gets stricter or looser, this fails first. Change
/// this table and that guard together.
#[test]
fn the_msg_grammar_matches_the_nix_bind_guard() {
    let accepted = [
        "dismiss --all",
        "dismiss 1",
        "dismiss +5",
        "dismiss 4294967295",
        "dismiss 007",
        "dnd",
        "dnd status",
        "dnd on",
        "dnd off",
        "dnd toggle",
        "restore",
    ];
    let rejected = [
        "dismiss",
        "dismiss 0",
        "dismiss 000",
        "dismiss 4294967296",
        "dismiss 99999999999999999999",
        "dismiss -1",
        "dismiss 1 2",
        "dismiss 5 --all",
        "dnd maybe",
        "dnd on off",
        "restore now",
    ];
    let parse_msg = |case: &str| {
        let mut words = vec!["scootnotify", "msg"];
        words.extend(case.split(' '));
        parse(&words)
    };
    for case in accepted {
        assert!(parse_msg(case).is_ok(), "`msg {case}` should parse");
    }
    for case in rejected {
        assert!(parse_msg(case).is_err(), "`msg {case}` should be refused");
    }
}

#[test]
fn msg_clear_takes_an_entry_an_app_or_all() {
    use super::ClearCli;
    assert_eq!(
        parse(&["scootnotify", "msg", "clear", "7"])
            .unwrap()
            .command,
        Command::Msg(Msg::Clear(ClearCli::Entry(7)))
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "clear", "--app", "Signal"])
            .unwrap()
            .command,
        Command::Msg(Msg::Clear(ClearCli::App("Signal".into())))
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "clear", "--all"])
            .unwrap()
            .command,
        Command::Msg(Msg::Clear(ClearCli::All))
    );
    for bad in [
        &["scootnotify", "msg", "clear"][..],
        &["scootnotify", "msg", "clear", "0"],
        &["scootnotify", "msg", "clear", "--app"],
        &["scootnotify", "msg", "clear", "--app", ""],
        &["scootnotify", "msg", "clear", "1", "--all"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn msg_stack_is_a_read_and_takes_only_json() {
    assert_eq!(
        parse(&["scootnotify", "msg", "stack"]).unwrap().command,
        Command::Msg(Msg::Stack)
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "stack", "--json"])
            .unwrap()
            .command,
        Command::Msg(Msg::Stack)
    );
    assert!(parse(&["scootnotify", "msg", "stack", "extra"]).is_err());
    assert!(parse(&["scootnotify", "msg", "stack", "--wrong"]).is_err());
}

#[test]
fn msg_center_takes_an_op_an_edge_an_output_and_json() {
    use crate::config::Edge;
    use crate::control::protocol::CenterOp;
    assert_eq!(
        parse(&["scootnotify", "msg", "center"]).unwrap().command,
        Command::Msg(Msg::Center {
            op: None,
            edge: None,
            output: None,
            bell: None,
            json: false
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "center", "status"])
            .unwrap()
            .command,
        Command::Msg(Msg::Center {
            op: None,
            edge: None,
            output: None,
            bell: None,
            json: false
        })
    );
    assert_eq!(
        parse(&[
            "scootnotify",
            "msg",
            "center",
            "toggle",
            "--edge",
            "bottom",
            "--output",
            "DP-1",
            "--json"
        ])
        .unwrap()
        .command,
        Command::Msg(Msg::Center {
            op: Some(CenterOp::Toggle),
            edge: Some(Edge::Bottom),
            output: Some("DP-1".into()),
            bell: None,
            json: true,
        })
    );
    assert_eq!(
        parse(&[
            "scootnotify",
            "msg",
            "center",
            "toggle",
            "--bell",
            "1594,1920",
        ])
        .unwrap()
        .command,
        Command::Msg(Msg::Center {
            op: Some(CenterOp::Toggle),
            edge: None,
            output: None,
            bell: crate::center::anchor::BellAt::new(1594, 1920),
            json: false,
        })
    );
    for bad in [
        &["scootnotify", "msg", "center", "spin"][..],
        &["scootnotify", "msg", "center", "open", "close"],
        &["scootnotify", "msg", "center", "--edge", "left"],
        &["scootnotify", "msg", "center", "--edge"],
        &["scootnotify", "msg", "center", "--output"],
        &["scootnotify", "msg", "center", "--bell"],
        &["scootnotify", "msg", "center", "--bell", "1921,1920"],
        &["scootnotify", "msg", "center", "--bell", "5,0"],
        &["scootnotify", "msg", "center", "--bell", "-5,10"],
        &["scootnotify", "msg", "center", "--bell", "5"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn msg_invoke_entry_takes_a_key_and_defaults_its_action() {
    assert_eq!(
        parse(&["scootnotify", "msg", "invoke", "--entry", "5"])
            .unwrap()
            .command,
        Command::Msg(Msg::InvokeEntry {
            entry: 5,
            action: "default".into()
        })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "invoke", "--entry", "5", "reply"])
            .unwrap()
            .command,
        Command::Msg(Msg::InvokeEntry {
            entry: 5,
            action: "reply".into()
        })
    );
    assert!(parse(&["scootnotify", "msg", "invoke", "--entry"]).is_err());
    assert!(parse(&["scootnotify", "msg", "invoke", "--entry", "x"]).is_err());
    assert!(parse(&["scootnotify", "msg", "invoke", "--entry", "1", "a", "b"]).is_err());
}

#[test]
fn msg_go_takes_an_optional_id() {
    assert_eq!(
        parse(&["scootnotify", "msg", "go"]).unwrap().command,
        Command::Msg(Msg::Go { id: None })
    );
    assert_eq!(
        parse(&["scootnotify", "msg", "go", "7"]).unwrap().command,
        Command::Msg(Msg::Go { id: Some(7) })
    );
    assert!(parse(&["scootnotify", "msg", "go", "seven"]).is_err());
    assert!(parse(&["scootnotify", "msg", "go", "1", "2"]).is_err());
}
