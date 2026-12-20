//! The row's keys and pointer, from the outcomes: Tab reaches the row and
//! comes back, every action (Suspend too) acts only after its confirm, and
//! a cancel or a wait does nothing.

use scootui::auth_screen::input::KeyAction::{
    self, Cancel, Cleared, Edited, Indicators, Next, Previous, Submit,
};
use scootui::entry::{
    KEY_DOWN, KEY_ESCAPE, KEY_RETURN, KEY_SPACE, KEY_UP, PickerKind, PowerAction, PowerCan,
    PowerHit, Stop, StopKind,
};
use scootui::surface::auth::{CONFIRM_GUARD_MS, CONFIRM_REVERT_MS};

use super::{Control, Effect, Route};

const ALL: PowerCan = PowerCan {
    suspend: true,
    restart: true,
    shut_down: true,
};
const NONE: PowerCan = PowerCan {
    suspend: false,
    restart: false,
    shut_down: false,
};

fn offered(can: PowerCan) -> Control {
    let mut control = Control::new();
    control.set_can(can);
    control
}

/// Feeds `keys` at `now`; what was performed.
fn keys(control: &mut Control, keys: &[KeyAction], now: u32) -> Vec<PowerAction> {
    keys.iter()
        .filter_map(|&key| match control.key(key, now) {
            Route::Taken(Effect { perform, .. }) => perform,
            Route::Field | Route::Picker(..) => None,
        })
        .collect()
}

#[test]
fn tab_walks_the_field_and_the_three_buttons_and_wraps() {
    let mut control = offered(ALL);
    assert!(!control.has_focus());
    assert_eq!(
        control.key(Next, 0),
        Route::Taken(Effect {
            repaint: true,
            perform: None
        })
    );
    assert_eq!(control.ring(), Some(PowerAction::Suspend));
    control.key(Next, 0);
    assert_eq!(control.ring(), Some(PowerAction::Restart));
    control.key(Next, 0);
    assert_eq!(control.ring(), Some(PowerAction::ShutDown));
    control.key(Next, 0);
    assert!(!control.has_focus(), "back on the field");
    control.key(Previous, 0);
    assert_eq!(
        control.ring(),
        Some(PowerAction::ShutDown),
        "Shift+Tab wraps"
    );
    control.key(Previous, 0);
    control.key(Previous, 0);
    control.key(Previous, 0);
    assert!(!control.has_focus());
}

#[test]
fn every_key_but_tab_on_the_field_is_the_fields() {
    let mut control = offered(ALL);
    for key in [
        Submit,
        Cancel,
        Edited,
        Indicators,
        KeyAction::Cleared,
        KeyAction::Ignored,
    ] {
        assert_eq!(control.key(key, 0), Route::Field, "{key:?}");
    }
    assert!(!control.has_focus());
}

#[test]
fn with_nothing_offered_tab_stays_the_fields() {
    let mut control = offered(NONE);
    assert_eq!(control.key(Next, 0), Route::Field);
    assert_eq!(control.key(Previous, 0), Route::Field);
    assert!(!control.has_focus());
}

#[test]
fn tab_skips_what_is_not_offered() {
    let mut control = offered(PowerCan {
        suspend: false,
        restart: true,
        shut_down: false,
    });
    control.key(Next, 0);
    assert_eq!(control.ring(), Some(PowerAction::Restart));
    control.key(Next, 0);
    assert!(!control.has_focus());
}

#[test]
fn suspend_needs_its_confirm_and_acts_not_twice_while_its_call_is_out() {
    let mut control = offered(ALL);
    control.key(Next, 0);
    // Enter arms the confirm with Cancel focused: Enter again cancels.
    assert!(keys(&mut control, &[Submit], 10).is_empty());
    assert_eq!(control.widget().armed(), Some(PowerAction::Suspend));
    assert!(keys(&mut control, &[Submit], 1000).is_empty());
    assert_eq!(control.widget().armed(), None, "Enter on Cancel closes it");
    // Enter, Tab to its action, Enter past the guard: suspended.
    assert!(keys(&mut control, &[Submit, Next], 2000).is_empty());
    assert_eq!(keys(&mut control, &[Submit], 2500), [PowerAction::Suspend]);
    control.set_busy(PowerAction::Suspend, true);
    assert!(keys(&mut control, &[Submit, Next], 3000).is_empty());
    assert!(keys(&mut control, &[Submit], 3500).is_empty(), "busy");
}

#[test]
fn restart_acts_only_on_its_confirms_action_past_the_guard() {
    let mut control = offered(ALL);
    control.key(Next, 0);
    control.key(Next, 0);
    // Enter arms; Cancel holds focus, so a second Enter cancels.
    assert!(keys(&mut control, &[Submit], 0).is_empty());
    assert_eq!(control.widget().armed(), Some(PowerAction::Restart));
    assert!(keys(&mut control, &[Submit], 10).is_empty());
    assert_eq!(control.widget().armed(), None, "Enter on Cancel closes it");
    // Armed again; Tab to the action; Enter inside the guard is ignored.
    keys(&mut control, &[Submit], 1000);
    keys(&mut control, &[Next], 1010);
    assert!(keys(&mut control, &[Submit], 1000 + CONFIRM_GUARD_MS - 1).is_empty());
    assert_eq!(control.widget().armed(), Some(PowerAction::Restart));
    assert_eq!(
        keys(&mut control, &[Submit], 1000 + CONFIRM_GUARD_MS),
        [PowerAction::Restart]
    );
    assert_eq!(control.widget().armed(), None);
    assert!(
        control.has_focus(),
        "focus stays on the button that armed it"
    );
    assert_eq!(control.ring(), Some(PowerAction::Restart));
}

#[test]
fn shut_down_is_never_performed_by_escape_a_tab_out_or_the_wait() {
    let enter = |control: &mut Control, now| {
        control.key(Previous, now);
        assert_eq!(control.ring(), Some(PowerAction::ShutDown));
        keys(control, &[Submit], now);
        assert_eq!(control.widget().armed(), Some(PowerAction::ShutDown));
    };
    let mut control = offered(ALL);
    enter(&mut control, 0);
    assert!(keys(&mut control, &[Cancel], 1000).is_empty());
    assert_eq!(control.widget().armed(), None, "Escape closes it");
    assert!(control.has_focus(), "on the button that opened it");

    let mut control = offered(ALL);
    enter(&mut control, 0);
    assert!(keys(&mut control, &[Next, Next], 1000).is_empty());
    assert_eq!(
        control.widget().armed(),
        None,
        "a Tab past the action closes it"
    );
    assert!(!control.has_focus(), "and moves on, to the field");

    let mut control = offered(ALL);
    enter(&mut control, 0);
    assert!(keys(&mut control, &[Previous], 1000).is_empty());
    assert_eq!(
        control.widget().armed(),
        None,
        "a Shift+Tab before Cancel closes it"
    );
    assert_eq!(control.ring(), Some(PowerAction::Restart));

    let mut control = offered(ALL);
    enter(&mut control, 0);
    assert_eq!(control.tick(CONFIRM_REVERT_MS - 1), Effect::default());
    assert_eq!(control.widget().armed(), Some(PowerAction::ShutDown));
    assert_eq!(control.next_wake(CONFIRM_REVERT_MS - 1), Some(1));
    assert_eq!(control.tick(CONFIRM_REVERT_MS).perform, None);
    assert_eq!(
        control.widget().armed(),
        None,
        "ten seconds untouched close it"
    );
    assert_eq!(control.next_wake(CONFIRM_REVERT_MS), None);
    // An Enter that comes after the wait, before the tick, finds it closed.
    let mut control = offered(ALL);
    enter(&mut control, 0);
    keys(&mut control, &[Next], 10);
    assert!(keys(&mut control, &[Submit], 10 + CONFIRM_REVERT_MS).is_empty());
    assert_eq!(control.widget().armed(), None);
}

#[test]
fn escape_on_a_button_goes_back_to_the_field() {
    let mut control = offered(ALL);
    control.key(Next, 0);
    assert!(control.has_focus());
    assert!(keys(&mut control, &[Cancel], 0).is_empty());
    assert!(!control.has_focus());
}

#[test]
fn typing_on_the_row_goes_back_to_the_field_and_closes_a_confirm() {
    let mut control = offered(ALL);
    control.key(Next, 0);
    assert_eq!(control.key(Indicators, 0), Route::Field);
    assert!(control.has_focus(), "Caps Lock leaves focus where it is");
    assert_eq!(control.key(Edited, 0), Route::Field);
    assert!(
        !control.has_focus(),
        "a typed key takes focus back to the field"
    );
    // From an open confirm too, and the confirm closes.
    control.key(Previous, 0);
    keys(&mut control, &[Submit], 0);
    assert_eq!(control.widget().armed(), Some(PowerAction::ShutDown));
    assert_eq!(control.key(Cleared, 10), Route::Field);
    assert_eq!(control.widget().armed(), None);
    assert!(!control.has_focus());
    assert!(keys(&mut control, &[Submit], CONFIRM_GUARD_MS + 10).is_empty());
}

#[test]
fn tab_on_a_typed_username_is_the_fields_and_shift_tab_reaches_the_row() {
    let mut control = offered(ALL);
    control.set_field_keys(true, false);
    assert_eq!(control.key(Next, 0), Route::Field, "Tab enters the name");
    assert!(!control.has_focus());
    assert_ne!(control.key(Previous, 0), Route::Field);
    assert_eq!(
        control.ring(),
        Some(PowerAction::ShutDown),
        "Shift+Tab wraps to Shut down"
    );
    // Once on the row, Tab walks it as ever.
    assert_ne!(control.key(Next, 0), Route::Field);
    // Everywhere else, Tab from the field reaches Suspend.
    let mut control = offered(ALL);
    control.set_field_keys(false, false);
    assert_ne!(control.key(Next, 0), Route::Field);
    assert_eq!(control.ring(), Some(PowerAction::Suspend));
}

#[test]
fn shift_tab_after_the_username_is_the_fields_and_on_it_reaches_shut_down() {
    // A step after the username: Shift+Tab is the login's, back to it.
    let mut control = offered(ALL);
    control.set_field_keys(false, true);
    assert_eq!(control.key(Previous, 0), Route::Field);
    assert!(!control.has_focus());
    // Tab from there still reaches the row.
    assert_ne!(control.key(Next, 0), Route::Field);
    assert_eq!(control.ring(), Some(PowerAction::Suspend));
    // Back on the username: Shift+Tab goes to Shut down and walks back.
    let mut control = offered(ALL);
    control.set_field_keys(false, false);
    assert_ne!(control.key(Previous, 0), Route::Field);
    assert_eq!(control.ring(), Some(PowerAction::ShutDown));
    assert_ne!(control.key(Previous, 0), Route::Field);
    assert_eq!(control.ring(), Some(PowerAction::Restart));
}

#[test]
fn with_no_button_offered_tab_and_shift_tab_stay_on_the_field() {
    let mut control = offered(NONE);
    assert_eq!(control.key(Next, 0), Route::Field);
    assert_eq!(control.key(Previous, 0), Route::Field);
    assert!(!control.has_focus());
}

#[test]
fn tab_then_enters_from_the_field_never_perform() {
    // Tab lands on Suspend, Enter opens its confirm on Cancel, and Enter
    // again closes it.
    let mut control = offered(ALL);
    assert!(keys(&mut control, &[Next, Submit, Submit], 0).is_empty());
    assert_eq!(control.widget().armed(), None);
    // Tab, Enter, Tab, Enter all at once: the action is inside its guard.
    let mut control = offered(ALL);
    assert!(keys(&mut control, &[Next, Submit, Next, Submit], 0).is_empty());
    assert_eq!(control.widget().armed(), Some(PowerAction::Suspend));
}

#[test]
fn withdrawing_the_armed_action_closes_it_and_the_focused_one_frees_focus() {
    let mut control = offered(ALL);
    control.key(Previous, 0);
    keys(&mut control, &[Submit], 0);
    assert_eq!(control.widget().armed(), Some(PowerAction::ShutDown));
    control.set_can(PowerCan {
        shut_down: false,
        ..ALL
    });
    assert_eq!(control.widget().armed(), None);
    assert!(!control.has_focus(), "a disabled button holds no focus");
    // And nothing that comes after performs it.
    assert!(keys(&mut control, &[Submit, Submit], 5000).is_empty());
}

#[test]
fn the_same_offer_again_changes_nothing() {
    let mut control = offered(ALL);
    assert_eq!(control.set_can(ALL), Effect::default());
}

#[test]
fn a_click_arms_when_pressed_and_released_on_the_same_button() {
    let mut control = offered(ALL);
    let suspend = Some(PowerHit::Row(PowerAction::Suspend));
    control.pointer_down(suspend, 0);
    assert_eq!(control.pressed(), suspend);
    assert_eq!(control.pointer_up(suspend, 5).perform, None);
    assert_eq!(control.widget().armed(), Some(PowerAction::Suspend));
    // Pressed on one, released off it: nothing.
    let mut control = offered(ALL);
    control.pointer_down(suspend, 10);
    assert_eq!(control.pointer_up(None, 15).perform, None);
    assert_eq!(control.pressed(), None);
    assert_eq!(control.widget().armed(), None);
    // A disabled one takes no press.
    let mut control = offered(PowerCan {
        suspend: false,
        ..ALL
    });
    control.pointer_down(suspend, 0);
    assert_eq!(control.pointer_up(suspend, 5).perform, None);
    assert_eq!(control.widget().armed(), None);
}

/// Clicks Suspend, then its confirm's action past the guard, from `at`.
fn click_suspend(control: &mut Control, at: u32) -> Option<PowerAction> {
    let suspend = Some(PowerHit::Row(PowerAction::Suspend));
    let action = Some(PowerHit::Action);
    control.pointer_down(suspend, at);
    control.pointer_up(suspend, at + 5);
    control.pointer_down(action, at + 600);
    control.pointer_up(action, at + 605).perform
}

#[test]
fn a_double_click_while_the_call_is_out_performs_once() {
    let mut control = offered(ALL);
    assert_eq!(click_suspend(&mut control, 0), Some(PowerAction::Suspend));
    // The call went out: confirming again does nothing.
    control.set_busy(PowerAction::Suspend, true);
    assert_eq!(click_suspend(&mut control, 1000), None);
    // Answered: it acts again.
    control.set_busy(PowerAction::Suspend, false);
    control.pointer_off_row();
    assert_eq!(
        click_suspend(&mut control, 3000),
        Some(PowerAction::Suspend)
    );
}

#[test]
fn a_clicked_restart_needs_its_confirms_action_clicked_past_the_guard() {
    let mut control = offered(ALL);
    let restart = Some(PowerHit::Row(PowerAction::Restart));
    let action = Some(PowerHit::Action);
    control.pointer_down(restart, 0);
    assert_eq!(control.pointer_up(restart, 10).perform, None);
    assert_eq!(control.widget().armed(), Some(PowerAction::Restart));
    // The second half of a double click lands inside the guard.
    control.pointer_down(action, 100);
    assert_eq!(control.pointer_up(action, 110).perform, None);
    control.pointer_down(action, 600);
    assert_eq!(
        control.pointer_up(action, 610).perform,
        Some(PowerAction::Restart)
    );
    assert_eq!(control.widget().armed(), None);
}

#[test]
fn a_click_on_cancel_or_off_the_row_performs_nothing() {
    let mut control = offered(ALL);
    let shut_down = Some(PowerHit::Row(PowerAction::ShutDown));
    control.pointer_down(shut_down, 0);
    control.pointer_up(shut_down, 0);
    control.pointer_down(Some(PowerHit::Cancel), 1000);
    assert_eq!(
        control.pointer_up(Some(PowerHit::Cancel), 1000).perform,
        None
    );
    assert_eq!(control.widget().armed(), None);

    control.pointer_down(shut_down, 2000);
    control.pointer_up(shut_down, 2000);
    assert_eq!(
        control.pointer_off_row(),
        Effect {
            repaint: true,
            perform: None
        }
    );
    assert_eq!(control.widget().armed(), None);
    assert!(!control.has_focus());

    control.pointer_down(shut_down, 3000);
    control.pointer_up(shut_down, 3000);
    assert_eq!(control.pointer_down(None, 4000).perform, None);
    assert_eq!(
        control.widget().armed(),
        None,
        "a press beside the row closes it"
    );
}

#[test]
fn a_press_on_the_capsule_keeps_the_confirm_open_longer() {
    let mut control = offered(ALL);
    let restart = Some(PowerHit::Row(PowerAction::Restart));
    control.pointer_down(restart, 0);
    control.pointer_up(restart, 0);
    control.pointer_down(Some(PowerHit::Capsule), CONFIRM_REVERT_MS - 10);
    assert_eq!(control.tick(CONFIRM_REVERT_MS).perform, None);
    assert_eq!(control.widget().armed(), Some(PowerAction::Restart));
}

#[test]
fn a_pointer_on_a_button_moves_focus_there_without_a_ring() {
    let mut control = offered(ALL);
    control.pointer_down(Some(PowerHit::Row(PowerAction::Restart)), 0);
    assert!(control.has_focus());
    assert_eq!(control.ring(), None);
    assert!(control.pointer_motion(Some(PowerHit::Row(PowerAction::Suspend))));
    assert!(!control.pointer_motion(Some(PowerHit::Row(PowerAction::Suspend))));
    assert!(control.pointer_leave());
    assert_eq!(control.hover(), None);
}

fn performed(route: Route) -> Option<PowerAction> {
    match route {
        Route::Taken(effect) => effect.perform,
        Route::Field | Route::Picker(..) => None,
    }
}

#[test]
fn space_activates_the_focused_button_and_is_the_fields_off_the_row() {
    let mut control = offered(ALL);
    assert_eq!(
        control.space(0),
        Route::Field,
        "off the row, Space is typing"
    );
    // Suspend: Space arms it with Cancel focused; Space there cancels.
    control.key(Next, 0);
    assert_eq!(control.ring(), Some(PowerAction::Suspend));
    assert_eq!(performed(control.space(10)), None);
    assert_eq!(control.widget().armed(), Some(PowerAction::Suspend));
    assert_eq!(performed(control.space(1000)), None);
    assert_eq!(control.widget().armed(), None, "Space on Cancel closes it");
    // Restart: armed, Tab to its action, Space past the guard.
    control.key(Next, 1100);
    control.space(2000);
    control.key(Next, 2100);
    assert_eq!(performed(control.space(2500)), Some(PowerAction::Restart));
}

/// The user row's and the chip's stops: offered or not, open or not.
fn choices(control: &mut Control, users: bool, sessions: bool, open: Option<PickerKind>) {
    let stop = |kind, enabled, open| Stop {
        enabled,
        open,
        ..Stop::new(kind)
    };
    control.set_choices(
        stop(StopKind::UserPicker, users, open == Some(PickerKind::Users)),
        stop(
            StopKind::SessionChip,
            sessions,
            open == Some(PickerKind::Sessions),
        ),
    );
}

/// Where focus is, by name.
fn at(control: &Control) -> &'static str {
    match (control.picker_focus(), control.ring(), control.has_focus()) {
        (Some(PickerKind::Users), ..) => "users",
        (Some(PickerKind::Sessions), ..) => "sessions",
        (None, Some(PowerAction::Suspend), _) => "suspend",
        (None, Some(PowerAction::Restart), _) => "restart",
        (None, Some(PowerAction::ShutDown), _) => "shut down",
        (None, None, false) => "field",
        (None, None, true) => "a button without a ring",
    }
}

#[test]
fn tab_follows_the_visual_order_from_the_user_row_to_shut_down_and_wraps() {
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    let mut walked = vec![at(&control)];
    for _ in 0..6 {
        control.key(Next, 0);
        walked.push(at(&control));
    }
    assert_eq!(
        walked,
        [
            "field",
            "sessions",
            "suspend",
            "restart",
            "shut down",
            "users",
            "field"
        ]
    );
    let mut back = vec![at(&control)];
    for _ in 0..6 {
        control.key(Previous, 0);
        back.push(at(&control));
    }
    assert_eq!(
        back,
        [
            "field",
            "users",
            "shut down",
            "restart",
            "suspend",
            "sessions",
            "field"
        ]
    );
    assert!(!control.picker_ring(PickerKind::Sessions));
}

/// Each picker on or off, with the buttons offered or not: Tab and
/// Shift+Tab from the field reach the next thing that is there, and stay
/// on the field with nothing. The user row sits before the field: Tab
/// never wraps round to it from the field, so with no chip and no button
/// Tab stays in the field.
#[test]
fn tab_from_the_field_skips_what_is_not_offered() {
    for users in [false, true] {
        for sessions in [false, true] {
            for can in [ALL, NONE] {
                let mut control = offered(can);
                choices(&mut control, users, sessions, None);
                let power = can == ALL;
                let next = if sessions {
                    "sessions"
                } else if power {
                    "suspend"
                } else {
                    "field"
                };
                let previous = if users {
                    "users"
                } else if power {
                    "shut down"
                } else if sessions {
                    "sessions"
                } else {
                    "field"
                };
                let case = format!("users {users}, sessions {sessions}, power {power}");
                let route = control.key(Next, 0);
                assert_eq!(at(&control), next, "Tab: {case}");
                if next == "field" {
                    assert_eq!(route, Route::Field, "{case}");
                }
                if next == "users" || next == "sessions" {
                    assert!(
                        control.picker_ring(control.picker_focus().unwrap()),
                        "{case}"
                    );
                }
                let mut control = offered(can);
                choices(&mut control, users, sessions, None);
                control.key(Previous, 0);
                assert_eq!(at(&control), previous, "Shift+Tab: {case}");
            }
        }
    }
}

/// With the person picked on the user row, Shift+Tab and Escape from
/// their password both go to the row, ringed; without a pick (a typed
/// name, or no row) they are the field's, which goes back to the username.
#[test]
fn shift_tab_or_escape_from_a_picked_persons_password_goes_to_the_row() {
    for key in [Previous, Cancel] {
        for sessions in [false, true] {
            for can in [ALL, NONE] {
                let case = format!("{key:?}, sessions {sessions}, power {}", can == ALL);
                let mut control = offered(can);
                choices(&mut control, true, sessions, None);
                control.set_field_keys(false, true);
                control.set_back_to_row(true);
                assert!(matches!(control.key(key, 0), Route::Taken(_)), "{case}");
                assert_eq!(at(&control), "users", "{case}");
                assert!(control.picker_ring(PickerKind::Users), "{case}");
                // A typed name: the field's.
                let mut control = offered(can);
                choices(&mut control, true, sessions, None);
                control.set_field_keys(false, true);
                control.set_back_to_row(false);
                assert_eq!(control.key(key, 0), Route::Field, "{case}");
                assert_eq!(at(&control), "field", "{case}");
                // No row offered: the field's too.
                let mut control = offered(can);
                choices(&mut control, false, sessions, None);
                control.set_field_keys(false, true);
                control.set_back_to_row(true);
                assert_eq!(control.key(key, 0), Route::Field, "{case}");
            }
        }
    }
}

#[test]
fn shift_tab_on_a_later_step_of_a_typed_name_stays_the_fields_with_a_user_row() {
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    control.set_field_keys(false, true);
    assert_eq!(control.key(Previous, 0), Route::Field);
    assert_eq!(at(&control), "field");
    control.set_field_keys(true, false);
    assert_eq!(
        control.key(Next, 0),
        Route::Field,
        "a typed username enters"
    );
    control.set_field_keys(false, false);
    control.key(Previous, 0);
    assert_eq!(at(&control), "users");
}

#[test]
fn a_pickers_own_keys_go_to_it() {
    for kind in [PickerKind::Users, PickerKind::Sessions] {
        let mut control = offered(ALL);
        choices(&mut control, true, true, None);
        control.pointer_picker(kind);
        assert_eq!(control.picker_focus(), Some(kind));
        assert!(!control.picker_ring(kind), "a click shows no ring");
        assert_eq!(control.key(Submit, 0), Route::Picker(kind, KEY_RETURN));
        assert_eq!(control.space(0), Route::Picker(kind, KEY_SPACE));
        assert_eq!(
            control.picker_key(KEY_DOWN, "", 0),
            Route::Picker(kind, KEY_DOWN)
        );
        assert_eq!(
            control.picker_key(KEY_UP, "", 0),
            Route::Picker(kind, KEY_UP)
        );
        assert_eq!(
            control.picker_focus(),
            Some(kind),
            "none of them moves focus"
        );
    }
}

/// A letter is type-ahead in the user row's open menu only: on the closed
/// row, as on the chip, it is the field's typing, so a password typed
/// there is never taken for a person.
#[test]
fn a_letter_is_the_open_user_menus_type_ahead_and_elsewhere_the_fields_typing() {
    let g = u32::from('g');
    let mut control = offered(ALL);
    choices(&mut control, true, true, Some(PickerKind::Users));
    control.pointer_picker(PickerKind::Users);
    assert_eq!(
        control.picker_key(g, "g", 0),
        Route::Picker(PickerKind::Users, g)
    );
    assert_eq!(at(&control), "users");
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    control.pointer_picker(PickerKind::Users);
    assert_eq!(control.picker_key(g, "g", 0), Route::Field);
    assert_eq!(
        at(&control),
        "field",
        "typing on the closed row goes to the field"
    );
    control.pointer_picker(PickerKind::Sessions);
    assert_eq!(control.picker_key(g, "g", 0), Route::Field);
    assert_eq!(
        at(&control),
        "field",
        "typing on the chip goes to the field"
    );
    // Typed text arrives decoded as an edit too: back to the field.
    for kind in [PickerKind::Users, PickerKind::Sessions] {
        control.pointer_picker(kind);
        assert_eq!(control.key(Edited, 0), Route::Field);
        assert_eq!(at(&control), "field");
    }
}

#[test]
fn escape_closes_an_open_popup_and_on_a_closed_one_goes_back_to_the_field() {
    for kind in [PickerKind::Users, PickerKind::Sessions] {
        let mut control = offered(ALL);
        choices(&mut control, true, true, None);
        control.pointer_picker(kind);
        choices(&mut control, true, true, Some(kind));
        assert_eq!(control.key(Cancel, 0), Route::Picker(kind, KEY_ESCAPE));
        choices(&mut control, true, true, None);
        assert!(matches!(control.key(Cancel, 0), Route::Taken(_)));
        assert_eq!(at(&control), "field");
    }
}

#[test]
fn tab_out_of_an_open_popup_moves_on() {
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    control.pointer_picker(PickerKind::Sessions);
    choices(&mut control, true, true, Some(PickerKind::Sessions));
    assert!(matches!(control.key(Next, 0), Route::Taken(_)));
    assert_eq!(at(&control), "suspend");
}

#[test]
fn a_picker_withdrawn_with_focus_on_it_gives_focus_to_the_field() {
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    control.pointer_picker(PickerKind::Users);
    let stop = |kind, enabled| Stop {
        enabled,
        ..Stop::new(kind)
    };
    assert!(control.set_choices(
        stop(StopKind::UserPicker, false),
        stop(StopKind::SessionChip, true)
    ));
    assert_eq!(at(&control), "field");
    assert!(!control.set_choices(
        stop(StopKind::UserPicker, false),
        stop(StopKind::SessionChip, true)
    ));
}

#[test]
fn a_click_on_a_picker_closes_an_open_confirm_and_never_performs() {
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    control.key(Next, 0);
    control.key(Next, 0);
    assert_eq!(at(&control), "suspend");
    assert_eq!(performed(control.key(Submit, 0)), None);
    assert!(control.widget().armed().is_some());
    let effect = control.pointer_picker(PickerKind::Sessions);
    assert_eq!(effect.perform, None);
    assert!(control.widget().armed().is_none());
    assert_eq!(at(&control), "sessions");
}

/// With the chip on its own line under the buttons (a top corner), Tab
/// follows that order: the field, Suspend, Restart, Shut down, the chip,
/// the user row; Shift+Tab the reverse. Moved back beside them, the order
/// is the usual one again.
#[test]
fn with_the_chip_under_the_buttons_tab_reaches_them_before_it() {
    let mut control = offered(ALL);
    choices(&mut control, true, true, None);
    assert!(control.set_chip_last(true));
    assert!(!control.set_chip_last(true), "no change the second time");
    let walk = |control: &mut Control, key| {
        let mut walked = vec![at(control)];
        for _ in 0..6 {
            control.key(key, 0);
            walked.push(at(control));
        }
        walked
    };
    assert_eq!(
        walk(&mut control, Next),
        [
            "field",
            "suspend",
            "restart",
            "shut down",
            "sessions",
            "users",
            "field"
        ]
    );
    assert_eq!(
        walk(&mut control, Previous),
        [
            "field",
            "users",
            "sessions",
            "shut down",
            "restart",
            "suspend",
            "field"
        ]
    );
    assert!(control.set_chip_last(false));
    assert_eq!(
        walk(&mut control, Next),
        [
            "field",
            "sessions",
            "suspend",
            "restart",
            "shut down",
            "users",
            "field"
        ]
    );
}

/// Tab from the field reaches the next thing drawn after it, for each
/// order, with the chip and the buttons each offered or not; with neither
/// it stays in the field.
#[test]
fn tab_from_the_field_reaches_the_first_thing_drawn_after_it_in_either_order() {
    for last in [false, true] {
        for sessions in [false, true] {
            for can in [ALL, NONE] {
                let mut control = offered(can);
                choices(&mut control, true, sessions, None);
                control.set_chip_last(last);
                control.key(Next, 0);
                let want = match (can == ALL, sessions) {
                    (true, true) if last => "suspend",
                    (_, true) => "sessions",
                    (true, false) => "suspend",
                    (false, false) => "field",
                };
                let case = format!("chip last {last}, chip {sessions}, buttons {}", can == ALL);
                assert_eq!(at(&control), want, "{case}");
                // The chip, wherever it is, is reached and keeps its keys.
                if sessions {
                    while at(&control) != "sessions" {
                        control.key(Next, 0);
                    }
                    assert_eq!(
                        control.picker_key(KEY_DOWN, "", 0),
                        Route::Picker(PickerKind::Sessions, KEY_DOWN),
                        "{case}"
                    );
                }
            }
        }
    }
}

/// The order changing (the screen turned, the row moved to a top corner)
/// keeps focus where it is: on a button with its confirm open, or on the
/// chip with its popup open, and that one still takes its keys.
#[test]
fn a_new_order_keeps_focus_and_what_is_open() {
    for last in [true, false] {
        // On Restart, its confirm open.
        let mut control = offered(ALL);
        choices(&mut control, true, true, None);
        control.set_chip_last(!last);
        while at(&control) != "restart" {
            control.key(Next, 0);
        }
        control.key(Submit, 0);
        assert!(control.widget().armed().is_some());
        assert!(control.set_chip_last(last));
        assert_eq!(
            control.widget().armed(),
            Some(PowerAction::Restart),
            "last {last}"
        );
        assert!(control.has_focus(), "last {last}");
        // Escape closes the confirm, and focus is still on Restart.
        control.key(Cancel, 0);
        assert_eq!(control.widget().armed(), None, "last {last}");
        assert_eq!(at(&control), "restart", "last {last}");

        // On the chip, its popup open.
        let mut control = offered(ALL);
        choices(&mut control, true, true, None);
        control.set_chip_last(!last);
        while at(&control) != "sessions" {
            control.key(Next, 0);
        }
        choices(&mut control, true, true, Some(PickerKind::Sessions));
        assert!(control.set_chip_last(last));
        assert_eq!(at(&control), "sessions", "last {last}");
        assert_eq!(
            control.picker_key(KEY_UP, "", 0),
            Route::Picker(PickerKind::Sessions, KEY_UP),
            "last {last}"
        );
        // A Tab out of the open popup moves on in the new order, closing it.
        control.key(Next, 0);
        assert_eq!(
            at(&control),
            if last { "users" } else { "suspend" },
            "last {last}"
        );
    }
}
