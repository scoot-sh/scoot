//! What the lock screen's card says: the field's state and the message row
//! for the attempt policy's state. Everything is drawn by
//! [`scootui::auth_screen::view`], which the login screen shares.

use scootui::entry::{
    Account, FAILED, FieldMotion, FieldView, LOCKOUT_OVER, MessageKind, MessageLine,
    PasswordFieldState, RowShare, STILL_CHECKING, UNLOCKING,
};

use crate::auth::policy::{Progress, UiState};

pub use scootui::auth_screen::view::*;

#[cfg(test)]
mod motion_tests;
#[cfg(test)]
mod tests;

/// The rest line under an empty field (the lab's `hint`).
pub const REST_HINT: &str = "Type your password to unlock";

/// The field's state for the policy's.
pub fn field_state(state: UiState) -> PasswordFieldState {
    match state {
        UiState::Disabled => PasswordFieldState::Disabled,
        UiState::Idle => PasswordFieldState::Idle,
        UiState::Typing => PasswordFieldState::Typing,
        UiState::Checking { .. } => PasswordFieldState::Checking,
        UiState::Failed { .. } => PasswordFieldState::Failed,
        UiState::Lockout { .. } => PasswordFieldState::Lockout,
    }
}

/// What the message row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    /// Nothing (the field's own lines, such as "Caps Lock is on", may
    /// still show).
    Empty,
    Line(MessageKind, &'a str),
    /// A lockout with `left_ms` to go; PAM's own text in place of scoot's
    /// countdown when it gave one (the lock's account is known, so
    /// pam_faillock's text may show).
    Lockout {
        left_ms: u32,
        pam: Option<&'a str>,
    },
}

/// The row for `state` (the lab's `PasswordField` `primary`): a failure
/// or a lockout first; the busy line once the check has run 300 ms, "Still
/// checking…" past 10 s; "You can try again now." from a lockout's end to
/// the next key or Enter (`lockout_over`); the authenticator's `message`;
/// the rest hint under an empty field.
pub fn row_for<'a>(state: UiState, lockout_over: bool, message: Option<&'a str>) -> Row<'a> {
    match state {
        UiState::Lockout { seconds, .. } => Row::Lockout {
            left_ms: seconds.saturating_mul(1000),
            pam: message,
        },
        UiState::Failed { .. } => Row::Line(MessageKind::Error, message.unwrap_or(FAILED)),
        UiState::Checking { progress } => match progress {
            Progress::Quiet => Row::Empty,
            Progress::Working => Row::Line(MessageKind::Info, message.unwrap_or(UNLOCKING)),
            Progress::Slow => Row::Line(MessageKind::Info, STILL_CHECKING),
        },
        _ if lockout_over => Row::Line(MessageKind::Info, LOCKOUT_OVER),
        _ => match (message, state) {
            (Some(message), _) => Row::Line(MessageKind::Info, message),
            (None, UiState::Idle) => Row::Line(MessageKind::Hint, REST_HINT),
            (None, _) => Row::Empty,
        },
    }
}

/// Put `row` on `line` at `now_ms` (the line's clock). Saying the same
/// thing again changes nothing, so this runs every frame.
pub fn show_row(line: &mut MessageLine, now_ms: u32, row: Row<'_>) {
    match row {
        Row::Empty => line.clear(now_ms),
        Row::Line(kind, text) => line.set(now_ms, kind, text),
        Row::Lockout { left_ms, pam } => {
            line.set_lockout(now_ms, left_ms, Account::Known, pam);
        }
    }
}

/// The field's view this frame: focused (the card follows the keyboard),
/// settled, no time into its state. The locker sets `elapsed_ms` and
/// `reduced_motion`, and [`observe_field`] the frame's motion; the
/// output's field size and the row's share are filled in where the card
/// is painted ([`placed_field`]).
pub fn field_view(state: UiState, caps_lock: bool, layout: Option<&str>) -> FieldView<'_> {
    FieldView {
        state: field_state(state),
        focused: true,
        caps_lock,
        layout,
        layout_name: None,
        layout_switch: None,
        prompt: "",
        elapsed_ms: 0,
        reduced_motion: false,
        compact: false,
        motion: FieldMotion::SETTLED,
        row: RowShare::None,
    }
}
