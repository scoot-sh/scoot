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
    assert_eq!(app.font_lines, 1);
    font_file(dir.path());
    assert!(app.ensure_text(), "the font is back: the next card draws");
    assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 30);
    // A load that worked ends the quiet: the font going away again is
    // said again.
    app.hide();
    std::fs::remove_file(&path).unwrap();
    assert!(!app.ensure_text());
    assert_eq!(app.font_lines, 2);
}

#[test]
fn a_refresh_with_no_cards_loads_no_font() {
    // A look or config reload, a do-not-disturb toggle: refreshes with no
    // card must not load the text, which nothing would drop again.
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with_font(&font_file(dir.path()));
    assert!(!app.text_for_refresh(false));
    assert!(app.text.is_none());
    assert!(app.text_for_refresh(true), "the first card loads it");
    assert!(app.text.is_some());
}

#[test]
fn a_stack_emptied_with_no_surface_drops_its_text() {
    // No output, or a surface the compositor closed, and then the cards
    // were dismissed: there is no surface to hide, and the text still goes.
    let mut app = App::new(Config::default(), Look::default());
    app.text = Some(make_text());
    assert!(app.live.is_none());
    app.emptied();
    assert!(app.text.is_none());
}

/// A look naming a family (no `font-file`) found in `dir`.
fn app_with_family(dir: &Path, family: &str) -> App {
    let look = Look {
        font_family: family.to_owned(),
        font_file: None,
        ..Look::default()
    };
    let mut app = App::new(Config::default(), look);
    app.font_dirs = Some(vec![dir.to_owned()]);
    app
}

#[test]
fn the_looks_family_is_looked_for_once_across_bursts() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Brand-Regular.ttf"),
        scootui::testfont::build(),
    )
    .unwrap();
    let mut app = app_with_family(dir.path(), "Brand");
    for burst in 0..3 {
        assert!(app.ensure_text(), "burst {burst}");
        assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 30);
        app.hide();
    }
    assert_eq!(app.font_walks, 1, "the directories are walked once");
    // A new family is looked for again, once.
    std::fs::write(
        dir.path().join("Other-Regular.ttf"),
        scootui::testfont::build_symbols_advance(['3'], 1200),
    )
    .unwrap();
    app.retheme(Look {
        font_family: "Other".to_owned(),
        font_file: None,
        ..Look::default()
    });
    for _ in 0..2 {
        assert!(app.ensure_text());
        assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 60);
        app.hide();
    }
    assert_eq!(app.font_walks, 2);
}

#[test]
fn a_note_about_the_looks_font_is_said_once() {
    // The look's file is not a font, so the family is looked for, with a
    // note. Built again (each burst), the same note is not said again.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Brand-Regular.ttf"),
        scootui::testfont::build(),
    )
    .unwrap();
    let broken = dir.path().join("broken.ttf");
    std::fs::write(&broken, b"not a font").unwrap();
    let mut app = app_with_family(dir.path(), "Brand");
    app.look.font_file = Some(broken);
    for _ in 0..3 {
        // Forget what was resolved, as a load that has to look again does,
        // so the note comes back each time.
        app.resolved = None;
        assert!(app.ensure_text());
        app.hide();
    }
    assert_eq!(app.font_lines, 1, "one note for three loads");
    assert_eq!(app.font_walks, 3);
}

#[test]
fn a_new_font_is_looked_for_at_the_reload_even_with_no_card_showing() {
    // The walk can take milliseconds on a large font tree: it belongs to
    // the reload, not to the next card's `Notify`.
    let dir = tempfile::tempdir().unwrap();
    for (name, font) in [
        ("Brand-Regular.ttf", scootui::testfont::build()),
        (
            "Other-Regular.ttf",
            scootui::testfont::build_symbols_advance(['3'], 1200),
        ),
    ] {
        std::fs::write(dir.path().join(name), font).unwrap();
    }
    let mut app = app_with_family(dir.path(), "Brand");
    assert!(app.ensure_text());
    app.hide();
    assert_eq!(app.font_walks, 1);
    app.retheme(Look {
        font_family: "Other".to_owned(),
        font_file: None,
        ..Look::default()
    });
    assert_eq!(app.font_walks, 2, "looked for at the reload");
    assert!(app.text.is_none(), "an idle stack still holds no font");
    assert!(app.ensure_text());
    assert_eq!(app.font_walks, 2, "the first card walks nothing");
    assert_eq!(app.text.as_ref().unwrap().measure(None, "3", 50.0), 60);
}
