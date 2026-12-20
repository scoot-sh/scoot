//! Text entry, virtualized list, inline selector and focus chain: the
//! input-heavy widgets `scootlaunch` and `scootgreet` type and pick
//! through, drawn in the same tokens as the bar.
//!
//! Pure state machines plus paint into the caller's canvas: no Wayland
//! objects and no I/O, so every edit, scroll and golden is a unit test.
//! Behind the `entry` feature, which `scootbar` never enables.
//!
//! ## The minimal API, per consumer
//!
//! `scootlaunch`'s launch-ui needs a query entry plus a ranked list whose
//! rows carry match-highlight spans from its own matcher:
//! [`Entry`] (with [`Entry::apply_key`] fed from the seat's decoded keys)
//! plus [`List`] (with [`List::set_highlights`] fed from the matcher and
//! [`paint_list`](crate::entry::paint_list) drawing only
//! [`List::visible_range`]).
//!
//! `scootgreet` needs a password entry plus user and session selectors
//! across one focus chain: [`PasswordEntry`] (masked, into a
//! never-resized [`SecretBuf`], refusing copy, IME and undo, pasting only
//! under [`PastePolicy::Allow`], with [`PasswordEntry::key`] turning
//! Enter and Escape into [`KeyOutcome::Submit`] and
//! [`KeyOutcome::Cancel`]), the [`UserPicker`] and [`SessionPicker`]
//! (each over a [`Selector`]), and [`FocusChain`]
//! (Tab/Shift+Tab with an accent focus ring). A future `scootlock` needs
//! exactly the entry, focus and lock-key pieces, so this set is built once
//! for both. A visible (echoed) PAM prompt uses the plain [`Entry`].
//!
//! Both draw the password entry with [`FieldPainter`]: the lab auth
//! kit's capsule field (in the `surface::auth` tokens) through a
//! [`PasswordFieldState`], with the Caps Lock mark, the layout chip, the
//! spinner and the failure [`shake_offset`] as functions of the caller's
//! clock, PAM's prompt as a label above it, the row under it (Caps Lock,
//! the first-focus layout hint), and [`FieldGeometry`]'s damage rects per
//! keystroke and per state change. A visible PAM prompt draws its plain
//! [`Entry`] in the same field ([`FieldPainter::paint_echo`]). A
//! [`FieldClock`], fed every frame, runs the tweens between states and
//! says what each frame repaints and when the next is due.
//! [`paint_password`] stays the launcher's plain one-line mask.
//!
//! Around the field, both draw [`ButtonPainter`] (primary, quiet, danger
//! and bare text buttons on the state ladder, busy with a bounded spinner) and
//! [`IconButtonPainter`] (the power, switch-user and back circles), each
//! with the shared [`FocusRing`] after keyboard navigation, and route every
//! key through an [`AuthChain`]: Tab and Shift+Tab across the screen's
//! stops, Escape back to the field, Enter and Space to the focused control,
//! and stray typing into the field.
//!
//! In the greeter's corner, [`PowerActions`] holds the power row's state
//! (Suspend, Restart and Shut down each through an inline confirm with a
//! 400 ms guard and a 10 s revert, never acting on its own) and
//! [`PowerPainter`] draws the row and the confirm's capsule; the app
//! performs what [`PowerOutcome::Perform`] names.
//!
//! Under the field, a [`MessageLine`] (drawn by [`MessagePainter`]) says
//! what happened: PAM's untrusted text bounded on arrival, the busy line,
//! a failure, or a lockout counting down on the caller's clock (scoot's
//! uniform line, never PAM's, for a typed username: [`Account`]). It
//! shares the row with the field's own lines through
//! [`FieldView::row`]. An [`Attempt`] times one submit: the busy line after
//! [`BUSY_DELAY_MS`](crate::surface::auth::BUSY_DELAY_MS), a refusal held
//! until the busy state has shown its minimum, then the field's failure
//! and shake. Above it all, [`ClockPainter`] draws the big clock and its
//! date, a minute at a time ([`next_tick_ms`], [`HourCycle`] from
//! `LC_TIME`).
//!
//! ## The secret's path
//!
//! A [`SecretBuf`] holds the typed password (and, in the greeter, a second
//! one holds the auth frame built from it). It is fixed-capacity, wiped
//! with volatile stores on clear and on drop, has no `Clone`, `Display` or
//! `Serialize`, and its and the entry's `Debug` print neither the bytes
//! nor the length. With the `locked-secret` feature,
//! [`SecretBuf::locked`] keeps it in `mlock`ed, `MADV_DONTDUMP` pages
//! (`scootbg_mem::LockedRegion`), degrading to unlocked pages, never to a
//! failure, when the kernel refuses the lock. Nothing public says more
//! about the secret than the mask does: the byte length and byte caret are
//! crate-private, and [`PasswordEntry::is_empty`] is the one fact a caller
//! may log. `https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a` ("The secret's path") has the rest
//! of the design.
//!
//! Picking a row yields an [`Activate`] carrying an **owned** id: the
//! popup's [`Activate`](crate::popup::Activate) keeps its `&'static str`
//! (the bar's modules are compiled in; changing it would rebuild every
//! module for nothing), while these widgets name rows the caller's data
//! owns (desktop file ids, usernames, session ids), so the id is a
//! `String` taken at activation time.
//!
//! ## Allocation
//!
//! Nothing here allocates on the content path after warm-up: the entry
//! owns one buffer sized once to its cap (the password entry owns none
//! of its own, writing into its fixed [`SecretStore`]), and the list owns row
//! indices and one reused highlight scratch, never row text. The unit
//! tests pin this with `scootbg_mem::count_allocations` (the crate's lib
//! test target installs the counting allocator): zero per keystroke and
//! zero per scroll after the first fill.
//!
//! ## No `unsafe`
//!
//! This module is safe Rust throughout (the volatile wipe and the locked
//! region are `scootbg-mem`'s audited `unsafe`): no `unwrap`, no `expect`, no
//! `panic!`, no indexing past what a length check allowed. Every fallible
//! operation reports through `Option` or a small outcome enum.

mod attempt;
mod auth_chain;
mod avatar;
mod button;
mod clock;
mod elapsed;
mod field;
mod field_geometry;
mod field_glyph;
mod field_motion;
mod field_text;
mod focus;
mod icon_button;
mod icon_glyph;
mod line;
mod list;
mod login_line;
mod maths;
mod message;
mod paint;
mod password;
mod power;
mod power_paint;
mod ring;
mod secret;
mod session_picker;
mod session_picker_paint;
mod user_picker;
mod user_picker_paint;

#[cfg(test)]
mod attempt_tests;
#[cfg(test)]
mod auth_chain_tests;
#[cfg(all(test, feature = "png"))]
mod auth_previews;
#[cfg(test)]
mod avatar_tests;
#[cfg(test)]
mod button_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod elapsed_tests;
#[cfg(test)]
mod field_glyph_tests;
#[cfg(test)]
mod field_goldens;
#[cfg(test)]
mod field_motion_tests;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod field_text_tests;
#[cfg(test)]
mod goldens;
#[cfg(test)]
mod maths_tests;
#[cfg(test)]
mod message_tests;
#[cfg(test)]
mod password_tests;
#[cfg(test)]
mod picker_login_line_tests;
#[cfg(test)]
mod picker_paint_tests;
#[cfg(all(test, feature = "png"))]
mod picker_previews;
#[cfg(test)]
mod picker_tests;
#[cfg(test)]
mod power_paint_tests;
#[cfg(test)]
mod power_tests;
#[cfg(test)]
mod ring_spinner_goldens;
#[cfg(test)]
mod round_tests;
#[cfg(test)]
mod tests;

pub use attempt::{Answer, Attempt, AttemptFrame, Busy};
pub use auth_chain::{
    AuthChain, ChainOutcome, KEY_ISO_LEFT_TAB, KEY_KP_SPACE, KEY_SPACE, KeyMods, MAX_STOPS, Stop,
    StopKind,
};
pub use avatar::{Avatar, AvatarPainter, AvatarPicture, initials};
pub use button::{ButtonKind, ButtonPainter, ButtonView, ControlState, busy_turn};
pub use clock::{
    ClockAlign, ClockLayout, ClockPainter, ClockTime, ClockView, HourCycle, TIME_WEIGHTS,
    next_tick_ms,
};
pub use field::{
    FieldGeometry, FieldPainter, FieldStyle, FieldView, MaskState, PasswordFieldState, RowShare,
    shake_offset, spinner_turn,
};
pub use field_motion::{FieldClock, FieldFrame, FieldMotion};
pub use focus::FocusChain;
pub use icon_button::{IconButtonPainter, IconButtonView};
pub use icon_glyph::AuthIcon;
pub use line::{
    Entry, InsertOutcome, KEY_BACKSPACE, KEY_DELETE, KEY_DOWN, KEY_END, KEY_ESCAPE, KEY_HOME,
    KEY_KP_ENTER, KEY_LEFT, KEY_PAGE_DOWN, KEY_PAGE_UP, KEY_RETURN, KEY_RIGHT, KEY_TAB, KEY_UP,
    MASK_CHAR, MAX_ENTRY_BYTES,
};
pub use list::{Activate, Highlight, List, MAX_HIGHLIGHT_ROWS, MAX_SPANS_PER_ROW, Selector};
pub use message::{
    Account, FAILED, FAILED_TYPED_NAME, LOCKOUT_OVER, MessageFrame, MessageKind, MessageLine,
    MessagePainter, SIGNING_IN, STILL_CHECKING, UNLOCKING, lockout_wake_ms, newest_messages,
};
pub use paint::{
    Geometry, paint_entry, paint_list, paint_list_over, paint_list_over_ink, paint_password,
    paint_selector,
};
pub use password::{KeyOutcome, PasswordEntry, PasteError, PastePolicy};
pub use power::{ConfirmFocus, PowerAction, PowerActions, PowerCan, PowerOutcome};
pub use power_paint::{ConfirmLayout, LeadSlot, PowerHit, PowerLayout, PowerPainter, PowerView};
pub use ring::FocusRing;
pub use secret::{MAX_SECRET_BYTES, SecretBuf, SecretProtection, SecretStorage, SecretStore};
pub use session_picker::{
    MAX_SESSIONS, NO_SESSIONS, PickerKind, Pickers, SessionPicker, UNNAMED_SESSION,
};
pub use session_picker_paint::{
    POPUP_GAP, PopupPlacement, SessionPickerPainter, SessionPickerView,
};
pub use user_picker::{
    OTHER_TITLE, OTHER_USER, PickerMode, PickerOutcome, PickerUser, TYPED_NAME_BYTES, UserPicker,
};
pub use user_picker_paint::{MENU_GAP, MENU_ROW, NAME_MAX, UserPickerPainter, UserPickerView};
