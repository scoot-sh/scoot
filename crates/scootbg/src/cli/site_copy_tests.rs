//! The help text the docs site checks its `scootbg` examples against:
//! the command words it takes, checked here against the real parser, then
//! every page `scootbg help` prints, each under its command.

use std::ffi::OsString;

use super::{COMMAND_NAMES, Error, Topic, parse};

/// A word the parser refuses as unknown where `args` put it last.
fn refused(args: &[&str]) -> bool {
    let word = args[args.len() - 1];
    match parse(args.iter().map(OsString::from)) {
        Err(Error::Unknown(what) | Error::Hint { what, .. }) => what == word,
        _ => false,
    }
}

/// Every command that takes a command word, with the words it takes.
fn tree() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut top = COMMAND_NAMES.to_vec();
    top.push("help");
    vec![("scootbg", top), ("scootbg help", COMMAND_NAMES.to_vec())]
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
    text.push_str(&scoot_look::site_export::render_pages(
        [
            ("scootbg", Topic::Main),
            ("scootbg daemon", Topic::Daemon),
            ("scootbg set", Topic::Set),
            ("scootbg clear", Topic::Clear),
            ("scootbg query", Topic::Query),
            ("scootbg version", Topic::Version),
            ("scootbg kill", Topic::Kill),
            ("scootbg apply-config", Topic::ApplyConfig),
            ("scootbg check-image", Topic::CheckImage),
            ("scootbg sample-image", Topic::SampleImage),
        ]
        .into_iter()
        .map(|(command, topic)| (command, topic.text())),
    ));
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootbg.txt",
        &text,
    );
}
