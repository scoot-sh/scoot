//! The help text the docs site checks its `scootbar` examples against:
//! the main, daemon and msg pages. Pinned for the default build only, the
//! one the site documents (a build without a module drops its text).
#![cfg(all(
    feature = "clock",
    feature = "workspaces",
    feature = "window-title",
    feature = "minimap",
    feature = "volume",
    feature = "microphone",
    feature = "network",
    feature = "brightness",
    feature = "battery",
    feature = "tray",
    feature = "media",
    feature = "bluetooth",
    feature = "button",
    feature = "push",
    feature = "exec",
    feature = "popup",
    feature = "power",
    feature = "looks"
))]

use std::ffi::OsString;

use super::{Error, MsgError, Topic, parse};

/// A word the parser refuses as unknown where `args` put it last.
fn refused(args: &[&str]) -> bool {
    let word = args[args.len() - 1];
    match parse(args.iter().map(OsString::from)) {
        Err(
            Error::Unknown(what) | Error::Msg(MsgError::Unknown(what)) | Error::Hint { what, .. },
        ) => what == word,
        _ => false,
    }
}

/// Every command that takes a command word, with the words it takes.
fn tree() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("scootbar", vec!["daemon", "msg", "help"]),
        ("scootbar help", vec!["daemon", "msg", "help"]),
        (
            "scootbar msg",
            crate::help::MSG_COMMANDS
                .iter()
                .map(|command| command.name)
                .collect(),
        ),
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
    text.push_str(&scoot_look::site_export::render_pages([
        ("scootbar", Topic::Main.text()),
        ("scootbar daemon", Topic::Daemon.text()),
        ("scootbar msg", Topic::Msg.text()),
    ]));
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootbar.txt",
        &text,
    );
}
