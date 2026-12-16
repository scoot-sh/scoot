//! What the shared card draws for text in plain sight; the password's side
//! is pinned by scootlock's tests, against its own states.

use super::*;
use crate::auth_screen::layout::{self, Side};
use crate::bound_text::LOCK_MESSAGE;

const W: u32 = 1280;
const H: u32 = 800;

fn test_text() -> Text {
    static FONT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let path = FONT.get_or_init(|| {
        let path = std::env::temp_dir().join(format!(
            "scootui-auth-screen-font-{}.ttf",
            std::process::id()
        ));
        std::fs::write(&path, crate::testfont::build()).unwrap();
        path
    });
    crate::font::text(Some(path), &[]).unwrap()
}

fn painted<T: Typed>(entry: &T, text: Option<&mut Text>) -> Vec<u8> {
    let look = Look::default();
    let l = layout::layout(W, H, 1, Side::Left, true).without_avatar();
    let card = l.card.unwrap();
    let kit = Kit::new(&look, true, 1, &card);
    let line = MessageLine::new(LOCK_MESSAGE);
    let mut scene = vec![0u8; (W * H * 4) as usize];
    let mut canvas = Canvas::new(&mut scene, W, H).unwrap();
    paint_card(
        &mut canvas,
        text,
        &look,
        &card,
        &CardContent {
            name: "Sign in",
            entry,
            field: FieldView {
                state: PasswordFieldState::Typing,
                focused: true,
                caps_lock: false,
                layout: None,
                layout_name: None,
                layout_switch: None,
                prompt: "",
                elapsed_ms: 0,
                reduced_motion: true,
                compact: false,
                motion: crate::entry::FieldMotion::SETTLED,
                row: crate::entry::RowShare::None,
            },
            message: &line,
        },
        &kit,
        &Avatar::new("", ""),
    );
    scene
}

#[test]
fn plain_text_is_drawn_and_a_password_of_the_same_text_is_only_dots() {
    let mut text = test_text();
    let typed = |s: &str| {
        let mut entry = Entry::new(64);
        entry.insert_text(s);
        entry
    };
    let masked = |s: &str| {
        let mut entry = PasswordEntry::new(SecretBuf::new(64));
        entry.insert_text(s);
        entry
    };
    assert_ne!(
        painted(&typed("ab"), Some(&mut text)),
        painted(&typed("ba"), Some(&mut text)),
        "a username shows"
    );
    assert_eq!(
        painted(&masked("ab"), Some(&mut text)),
        painted(&masked("ba"), Some(&mut text)),
        "a password does not"
    );
}

#[test]
fn without_a_font_typed_text_still_shows_as_dots() {
    let empty = Entry::new(64);
    let mut typed = Entry::new(64);
    typed.insert_text("alice");
    assert_ne!(painted(&empty, None), painted(&typed, None));
}

#[test]
fn capitals_fit_their_buffer() {
    let mut buf = [0u8; 8];
    assert_eq!(ascii_upper("tuesday, december", &mut buf), "TUESDAY,");
    let mut buf = [0u8; 3];
    assert_eq!(ascii_upper("aé", &mut buf), "Aé");
    let mut buf = [0u8; 2];
    assert_eq!(ascii_upper("aé", &mut buf), "A");
}

#[test]
fn the_capsule_distance_is_negative_inside() {
    let r = Rect {
        x: 10,
        y: 10,
        w: 100,
        h: 40,
    };
    assert!(capsule_distance(60.0, 30.0, r) < 0.0);
    assert!((capsule_distance(60.0, 10.0, r)).abs() < 1e-4);
    assert!(capsule_distance(5.0, 30.0, r) > 0.0);
    // A corner sits outside a capsule.
    assert!(capsule_distance(11.0, 11.0, r) > 0.0);
}
