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
fn every_listed_command_word_is_one_the_parser_takes_and_no_other_is() {
    for (command, words) in tree() {
        let mut args: Vec<&str> = command.split(' ').skip(1).collect();
        args.push("zz-not-a-command");
        assert!(refused(&args), "`{command}` takes a word it does not list");
        for word in words {
            let last = args.len() - 1;
            args[last] = word;
            assert!(!refused(&args), "`{command}` lists `{word}` but refuses it");
        }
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
