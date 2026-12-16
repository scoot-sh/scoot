//! The help text the docs site checks its `scootnotify` examples against:
//! the command words each command takes, checked here against the real
//! parser, then the help page.

/// A word the parser refuses where `args` put it last (its refusals quote
/// the word they did not take).
fn refused(args: &[&str]) -> bool {
    let word = args[args.len() - 1];
    let argv: Vec<String> = std::iter::once("scootnotify")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    super::parse_args(&argv).is_err_and(|error| error.contains(&format!("'{word}'")))
}

/// Every command that takes a command word, with the words it takes.
fn tree() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("scootnotify", vec!["daemon", "msg"]),
        (
            "scootnotify msg",
            vec![
                "list",
                "history",
                "dnd",
                "restore",
                "clear",
                "center",
                "stack",
                "dismiss",
                "go",
                "invoke",
                "reload",
                "subscribe",
                "wait",
                "version",
            ],
        ),
        (
            "scootnotify msg center",
            vec!["open", "close", "toggle", "status"],
        ),
        ("scootnotify msg dnd", vec!["on", "off", "toggle", "status"]),
    ]
}

#[test]
fn each_command_takes_its_listed_words_and_refuses_the_other_commands_words() {
    scoot_look::site_export::check_commands(&tree(), refused);
}

#[test]
fn both_errors_that_list_the_msg_commands_list_every_one() {
    let commands = tree()
        .into_iter()
        .find(|(command, _)| *command == "scootnotify msg")
        .map(|(_, words)| words.join(", "))
        .expect("the msg commands");
    for args in [&["msg"][..], &["msg", "zz-not-a-command"]] {
        let argv: Vec<String> = std::iter::once(&"scootnotify")
            .chain(args)
            .map(|arg| (*arg).to_owned())
            .collect();
        let error = super::parse_args(&argv).expect_err("no such command");
        assert!(
            error.ends_with(&format!("(they are: {commands})")),
            "{error}"
        );
    }
}

#[test]
fn help_text_matches_its_site_copy() {
    let mut text = scoot_look::site_export::render_commands(&tree());
    text.push_str(super::HELP);
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootnotify.txt",
        &text,
    );
}
