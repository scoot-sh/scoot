//! The help text the docs site checks its `scoot` examples against: the
//! command words each command takes, checked here against the real parser,
//! then every page `scoot help` prints, each under the command it belongs
//! to.

use std::borrow::Cow;

use super::{Error, HelpPage, parse};

/// A word the parser refuses as unknown where `args` put it last.
fn refused(args: &[&str]) -> bool {
    let word = args[args.len() - 1];
    match parse(args.iter().map(|arg| (*arg).to_owned())) {
        Err(Error::Unknown(what) | Error::Hinted { what, .. }) => what == word,
        _ => false,
    }
}

/// Every command that takes a command word, with the words it takes, and
/// `record`, which takes none (so `scoot record extra` is refused on the site).
fn tree() -> Vec<(&'static str, Vec<&'static str>)> {
    // `scoot msg help` has the client's pages only; `scoot help` adds its own.
    let mut msg_help: Vec<&str> = scootctl::help::Topic::names().collect();
    msg_help.extend(scootctl::help::REQUESTS.iter().map(|request| request.verb));
    let mut help = vec!["config", "look", "help"];
    help.extend(&msg_help);
    let mut msg = vec!["help"];
    msg.extend(scootctl::help::REQUESTS.iter().map(|request| request.verb));
    let mut look = scootctl::look::COMMANDS.to_vec();
    look.push("help");
    vec![
        ("scoot", vec!["msg", "look", "record", "help"]),
        ("scoot help", help),
        ("scoot msg", msg),
        ("scoot msg help", msg_help),
        (
            "scoot msg action",
            scootctl::help::ACTIONS
                .iter()
                .map(|action| action.name)
                .collect(),
        ),
        ("scoot look", look),
        ("scoot look target", vec!["add"]),
        ("scoot record", Vec::new()),
    ]
}

#[test]
fn each_command_takes_its_listed_words_and_refuses_the_other_commands_words() {
    scoot_look::site_export::check_commands(&tree(), refused);
}

#[test]
fn help_text_matches_its_site_copy() {
    let mut pages = vec![
        ("scoot", HelpPage::Main),
        ("scoot help", HelpPage::Config),
        ("scoot msg", HelpPage::Client),
        ("scoot look", HelpPage::Look),
    ];
    pages.extend(
        scootctl::help::Topic::names()
            .filter_map(scootctl::help::Topic::parse)
            .map(|topic| ("scoot msg", HelpPage::ClientTopic(topic))),
    );
    let mut text = scoot_look::site_export::render_commands(&tree());
    text.push_str(&scoot_look::site_export::render_pages(
        pages
            .iter()
            .map(|(command, page)| (*command, Cow::Owned(page.text()))),
    ));
    scoot_look::site_export::pin(env!("CARGO_MANIFEST_DIR"), "site/cli-help/scoot.txt", &text);
}
