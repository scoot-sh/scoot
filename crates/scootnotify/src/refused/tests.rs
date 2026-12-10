use super::*;
use crate::config;

const PATH: &str = "/home/u/.config/scoot/notify.toml";

/// The card's body as it reads: markup parsed, as the store keeps it.
fn read(asked: Option<&str>, error: &str) -> String {
    let card = notification(Path::new(PATH), asked, error);
    crate::markup::plain(&crate::markup::parse(&card.body))
}

/// The body for the loader's own refusal of `file`.
fn refused(file: &str) -> String {
    let error = config::parse(file.as_bytes()).expect_err("the file is refused");
    read(None, &error)
}

/// The error sentence the body ends with.
fn error_part(body: &str) -> &str {
    body.split_once("; using built-in defaults. ")
        .expect("the body says what applies")
        .1
}

#[test]
fn the_card_names_the_file_the_line_and_the_check() {
    let error = config::parse(b"max_live = 3\nmax_lvie = 3\n").unwrap_err();
    let card = notification(Path::new(PATH), None, &error);
    assert_eq!(card.app_name, "scootnotify");
    assert_eq!(card.summary, "notify.toml refused");
    assert_eq!(card.hints.urgency, crate::bus::hints::Urgency::Normal);
    assert!(!card.hints.transient);
    assert_eq!(
        read(None, &error),
        "Check: scootnotify daemon --check; using built-in defaults. \
         Line 2: unknown field `max_lvie`"
    );
}

#[test]
fn the_check_names_the_config_that_was_asked_for() {
    let body = read(Some("./my.toml"), "config is not UTF-8");
    assert!(
        body.starts_with("Check: scootnotify daemon --check --config ./my.toml;"),
        "{body}"
    );
    let body = read(Some("/tmp/a b's.toml"), "config is not UTF-8");
    assert!(body.contains(r"--config '/tmp/a b'\''s.toml';"), "{body}");
}

#[test]
fn every_refusal_shape_reads_as_one_line() {
    // Out of range: the loader's own sentence.
    assert_eq!(
        error_part(&refused("max_live = 0\n")),
        "max_live is 0 (1 to 1024)"
    );
    // A wrong type keeps what was expected.
    let body = refused("max_live = \"ten\"\n");
    assert!(
        error_part(&body).starts_with("Line 1: invalid type: string \"ten\", expected"),
        "{body}"
    );
    // Broken syntax.
    let body = refused("max_live = \n");
    assert!(error_part(&body).starts_with("Line 1: "), "{body}");
    assert!(!body.contains('^') && !body.contains('|'), "{body}");
    // Unreadable: the path is the summary's business.
    let error = format!("cannot read {PATH}: Permission denied (os error 13)");
    assert_eq!(
        error_part(&read(None, &error)),
        "Cannot read it: Permission denied (os error 13)"
    );
}

#[test]
fn markup_and_control_characters_from_the_file_show_literally() {
    // A quoted key with markup in it and a backspace escape.
    let body = refused("\"<b>&\\bx\" = 1\n");
    assert_eq!(error_part(&body), "Line 1: unknown field `<b>&x`");
}

#[test]
fn a_long_error_is_cut_and_the_check_stays() {
    let body = refused(&format!("\"{}\" = 1\n", "é".repeat(4000)));
    let first = error_part(&body);
    assert_eq!(first.chars().count(), MAX_ERROR + 1, "{first}");
    assert!(first.ends_with('…'), "{first}");
    assert!(
        body.starts_with("Check: scootnotify daemon --check; using built-in defaults. "),
        "{body}"
    );
}

#[test]
fn the_cards_own_app_name_is_the_one_the_layouts_test() {
    let card = notification(Path::new(PATH), None, "config is not UTF-8");
    assert!(is_own(&card.app_name));
    assert!(!is_own("foot"));
    assert!(!is_own("scootnotify-extra"));
}
