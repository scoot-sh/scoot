//! The card stack's text lives only while cards do: dropped when the
//! emptied stack hides, loaded again for the next card, drawing the same
//! pixels, and a font that cannot load leaves the card waiting.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::bus::hints::Urgency;
use crate::view::render::tests::{make_text, note};

/// The test font (a digit is 30 pixels at a 50-pixel em) as a file.
fn font_file(dir: &Path) -> PathBuf {
    let path = dir.join("card.ttf");
    std::fs::write(&path, scootui::testfont::build()).unwrap();
    path
}

/// A stack whose `--font` is `path`, with no text loaded yet.
fn app_with_font(path: &Path) -> App {
    let mut app = App::new(Config::default(), Look::default());
    app.font_path = Some(path.to_owned());
    app
}

/// One card laid out and painted with `text`: its layout and pixels.
fn card_with(text: &mut Text) -> (Stack, Vec<u8>) {
    let config = Config::default();
    let look = Look::default();
    let card = note(1, "Hello", "A body that wraps onto a second line");
    let stack = layout::layout(&[&card], &config, text, look.font_size_px, 2_000);
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    {
        let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
        render::paint(
            &mut canvas,
            text,
            &stack,
            &config,
            &look,
            &HashMap::from([(1, Urgency::Normal)]),
            None,
            &HashMap::new(),
            None,
            Dev::UNIT,
            &mut crate::view::under::Flat::default().under(),
            None,
            false,
        );
    }
    (stack, pixels)
}

#[test]
fn an_emptied_stack_drops_its_text_when_it_hides() {
    let mut app = App::new(Config::default(), Look::default());
    app.text = Some(make_text());
    assert!(app.stack.cards.is_empty());
    app.hide();
    assert!(app.text.is_none(), "an empty stack holds no font");
}

#[test]
fn a_surface_closed_with_cards_left_keeps_the_text() {
    // The compositor closing the surface while cards remain is a re-show,
    // not idle: the text the next frame draws with stays.
    let mut app = App::new(Config::default(), Look::default());
    app.text = Some(make_text());
    let card = note(1, "Card", "Body");
    app.stack = layout::layout(&[&card], &app.config, &make_text(), 13.0, 2_000);
    app.hide();
    assert!(app.text.is_some());
}

#[test]
fn the_first_card_after_idle_loads_the_text_and_draws_the_same_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with_font(&font_file(dir.path()));
    let (want_stack, want_pixels) = card_with(&mut make_text());
    for round in 0..2 {
        assert!(app.ensure_text(), "round {round}: the font loads");
        let text = app.text.as_mut().expect("loaded");
        let (stack, pixels) = card_with(text);
        assert_eq!(stack, want_stack, "round {round}: the same layout");
        assert!(pixels == want_pixels, "round {round}: the same pixels");
        app.hide();
        assert!(app.text.is_none(), "round {round}: idle again holds none");
    }
}

#[test]
fn a_loaded_text_is_kept_while_cards_show() {
    // Loading is once per burst, not once per card: with the text held,
    // the file is not read again (here it is gone, and nothing notices).
    let dir = tempfile::tempdir().unwrap();
    let path = font_file(dir.path());
    let mut app = app_with_font(&path);
    assert!(app.ensure_text());
    std::fs::remove_file(&path).unwrap();
    assert!(app.ensure_text());
    assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 30);
}

#[test]
fn with_no_font_a_card_waits_and_the_next_card_tries_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("card.ttf");
    let mut app = app_with_font(&path);
    // The `--font` file is gone (no fallback for a given file): nothing
    // to draw with, which is no panic and no text.
    assert!(!app.ensure_text());
    assert!(app.text.is_none());
    assert!(!app.ensure_text(), "still none, and said once");
    font_file(dir.path());
    assert!(app.ensure_text(), "the font is back: the next card draws");
    assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 30);
}
