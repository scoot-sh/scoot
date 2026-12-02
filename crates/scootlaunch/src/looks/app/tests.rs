use std::path::PathBuf;

use super::FontSource;

fn source(given: Option<&str>) -> FontSource {
    FontSource {
        given: given.map(PathBuf::from),
        family: "Inter".to_owned(),
        file: Some(PathBuf::from("/fonts/Inter.otf")),
        weight: 400,
        pending: false,
    }
}

#[test]
fn a_preview_of_another_font_rebuilds_the_text_once() {
    let mut font = source(None);
    font.follow("JetBrains Mono".to_owned(), None, 400);
    assert!(font.pending);
    assert_eq!(font.family, "JetBrains Mono");
    assert_eq!(font.file, None);
    font.pending = false;
    font.follow("JetBrains Mono".to_owned(), None, 400);
    assert!(!font.pending, "the same font again rebuilds nothing");
}

#[test]
fn the_same_font_rebuilds_nothing() {
    let mut font = source(None);
    font.follow(
        "Inter".to_owned(),
        Some(PathBuf::from("/fonts/Inter.otf")),
        400,
    );
    assert!(!font.pending);
}

#[test]
fn another_file_of_the_same_family_rebuilds() {
    let mut font = source(None);
    font.follow(
        "Inter".to_owned(),
        Some(PathBuf::from("/other/Inter.ttf")),
        400,
    );
    assert!(font.pending);
}

#[test]
fn a_font_the_user_named_always_wins() {
    let mut font = source(Some("/mine.ttf"));
    font.follow("JetBrains Mono".to_owned(), None, 400);
    assert!(!font.pending);
    assert_eq!(font.family, "Inter");
}

#[test]
fn another_weight_rebuilds_the_text_even_in_the_users_font() {
    let mut font = source(None);
    font.follow(
        "Inter".to_owned(),
        Some(PathBuf::from("/fonts/Inter.otf")),
        500,
    );
    assert!(font.pending);
    assert_eq!(font.weight, 500);
    let mut font = source(Some("/mine.ttf"));
    font.follow("JetBrains Mono".to_owned(), None, 500);
    assert!(font.pending, "the user's font redraws at the look's weight");
    assert_eq!((font.family.as_str(), font.weight), ("Inter", 500));
}
