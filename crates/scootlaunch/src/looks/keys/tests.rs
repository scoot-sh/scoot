use super::*;

#[test]
fn arrows_and_ctrl_hjkl_move_and_bare_letters_type() {
    assert_eq!(action(0xff51, 0, ""), Action::Move(-1, 0));
    assert_eq!(action(0xff54, MOD_SUPER, ""), Action::Move(0, 1));
    assert_eq!(action(0x68, MOD_CTRL, "h"), Action::Move(-1, 0));
    assert_eq!(action(0x6c, MOD_CTRL, "l"), Action::Move(1, 0));
    assert_eq!(action(0x6a, MOD_CTRL, "j"), Action::Move(0, 1));
    assert_eq!(action(0x6b, MOD_CTRL | MOD_SHIFT, "K"), Action::Move(0, -1));
    // Super+h/j/k/l belong to the compositor; if one ever arrives it
    // neither moves nor types.
    assert_eq!(action(0x68, MOD_SUPER, "h"), Action::None);
    assert_eq!(action(0x6a, MOD_SUPER, "j"), Action::None);
    assert_eq!(action(0x68, 0, "h"), Action::Type("h"));
    assert_eq!(action(0x61, MOD_SUPER, "a"), Action::None);
    assert_eq!(action(0x61, MOD_ALT, "a"), Action::None);
}

#[test]
fn tab_walks_the_wallpapers_and_the_rest_do_what_they_say() {
    assert_eq!(action(0xff09, 0, "\t"), Action::Move(0, 1));
    assert_eq!(action(0xff09, MOD_SHIFT, ""), Action::Move(0, -1));
    assert_eq!(action(0xfe20, MOD_SHIFT, ""), Action::Move(0, -1));
    assert_eq!(action(0xff0d, 0, "\r"), Action::Keep);
    assert_eq!(action(0xff8d, 0, "\r"), Action::Keep);
    assert_eq!(action(0xff1b, 0, "\u{1b}"), Action::Escape);
    assert_eq!(action(0xff08, 0, "\u{8}"), Action::Backspace);
    assert_eq!(action(0xffe1, 0, ""), Action::None, "a bare Shift");
    assert_eq!(action(0x0, 0, "\u{7f}"), Action::None, "control text");
}
