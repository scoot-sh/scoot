use super::keys;

#[test]
fn the_group_option_is_named_wherever_it_is_in_the_list() {
    assert_eq!(keys("grp:alt_shift_toggle"), Some("Alt+Shift"));
    assert_eq!(
        keys("compose:ralt, grp:win_space_toggle,caps:escape"),
        Some("Super+Space")
    );
    for nothing in ["", "compose:ralt", "grp:", "grp:made_up", "grp_led:caps"] {
        assert_eq!(keys(nothing), None, "{nothing}");
    }
}
