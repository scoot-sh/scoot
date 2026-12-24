//! `--password`'s Enter: the secret goes from the entry to stdout's fd
//! with no `String` in between. The pick ends the panel with
//! [`Exit::PrintSecret`], which carries nothing, never with an
//! [`Exit::Print`] holding the password.

use std::io::Read as _;

use crate::dmenu::{DmenuUi, Print};
use crate::layout::Layout;
use crate::look::Look;
use crate::panel::{App, Exit, LaunchCtx, Model, dmenu_exit};
use crate::stage::Effects;

const KEY_RETURN: u32 = 0xff0d;

fn app(model: DmenuUi) -> App {
    let look = Look::default();
    let layout = Layout::dmenu(look.font_size_px);
    App::new(
        None,
        Model::Dmenu(model),
        300,
        layout.height(6),
        layout,
        6,
        LaunchCtx {
            state_home: None,
            home: None,
            display_set: false,
        },
        None,
        "",
        String::new(),
        Vec::new(),
        Effects::off(),
    )
}

fn type_secret(app: &mut App, secret: &str) {
    for c in secret.chars() {
        let mut tmp = [0u8; 4];
        app.apply_press(u32::from(c), c.encode_utf8(&mut tmp));
    }
}

#[test]
fn enter_on_a_password_exits_with_the_marker_not_a_string() {
    for ctrl in [false, true] {
        let mut app = app(DmenuUi::open_secret(Vec::new(), 6, false));
        type_secret(&mut app, "s3cret!");
        app.ctrl = ctrl;
        app.apply_press(KEY_RETURN, "\r");
        assert!(
            matches!(app.exit, Some(Exit::PrintSecret)),
            "ctrl {ctrl}: the pick must be the marker"
        );
        assert!(!matches!(app.exit, Some(Exit::Print(_))));
    }
}

#[test]
fn a_plain_prompt_still_prints_its_text() {
    let mut app = app(DmenuUi::open(Vec::new(), 6, false, true));
    type_secret(&mut app, "visible");
    app.apply_press(KEY_RETURN, "\r");
    match &app.exit {
        Some(Exit::Print(text)) => assert_eq!(text, "visible\n"),
        _ => panic!("a plain prompt prints its text"),
    }
}

#[test]
fn the_secret_marker_maps_to_print_secret() {
    let dui = DmenuUi::open_secret(Vec::new(), 6, false);
    assert!(matches!(
        dmenu_exit(Print::Secret, false, &dui),
        Exit::PrintSecret
    ));
    assert!(matches!(
        dmenu_exit(Print::Secret, true, &dui),
        Exit::PrintSecret
    ));
}

#[test]
fn write_secret_sends_the_bytes_and_a_newline_then_clears() {
    let mut dui = DmenuUi::open_secret(Vec::new(), 6, false);
    dui.key(0, false, "p\u{e9}ss word");
    let (reader, writer) = rustix::pipe::pipe().expect("pipe");
    dui.write_secret(&writer).expect("write");
    drop(writer);
    let mut out = Vec::new();
    std::fs::File::from(reader)
        .read_to_end(&mut out)
        .expect("read");
    assert_eq!(out, "p\u{e9}ss word\n".as_bytes());
    let entry = dui.secret_entry().expect("password mode");
    assert!(entry.is_empty(), "the entry is cleared after the write");
}

#[test]
fn a_failed_write_still_clears_the_entry() {
    let mut dui = DmenuUi::open_secret(Vec::new(), 6, false);
    dui.key(0, false, "hunter2");
    // Close-on-exec: a child another test spawns must not keep the read end
    // for as long as it runs.
    let (reader, writer) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).expect("pipe");
    drop(reader);
    scoot_rt::test_support::wait_for_hang_up(&writer);
    // No reader: EPIPE (the test harness ignores SIGPIPE, as Rust's
    // runtime does for every binary).
    assert!(dui.write_secret(&writer).is_err());
    assert!(dui.secret_entry().expect("password mode").is_empty());
}

/// Keys queued behind Enter (the compositor's next events, dispatched
/// before `finish` writes) must not change what prints: the pick is the
/// entry as it was when Enter landed.
#[test]
fn keys_after_enter_do_not_change_the_printed_password() {
    const KEY_BACKSPACE: u32 = 0xff08;
    let mut app = app(DmenuUi::open_secret(Vec::new(), 6, false));
    type_secret(&mut app, "s3cret");
    app.apply_press(KEY_RETURN, "\r");
    assert!(matches!(app.exit, Some(Exit::PrintSecret)));
    app.apply_press(u32::from(b'x'), "x");
    app.apply_press(KEY_BACKSPACE, "");
    app.ctrl = true;
    app.apply_press(u32::from(b'u'), "");
    app.ctrl = false;
    app.apply_press(u32::from(b'y'), "y");
    assert!(
        matches!(app.exit, Some(Exit::PrintSecret)),
        "the exit stands"
    );
    let Model::Dmenu(dui) = &mut app.model else {
        panic!("dmenu model");
    };
    let (reader, writer) = rustix::pipe::pipe().expect("pipe");
    dui.write_secret(&writer).expect("write");
    drop(writer);
    let mut out = Vec::new();
    std::fs::File::from(reader)
        .read_to_end(&mut out)
        .expect("read");
    assert_eq!(out, b"s3cret\n");
}
