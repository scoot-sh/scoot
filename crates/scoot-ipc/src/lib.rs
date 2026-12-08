//! The scoot control protocol: newline-delimited JSON over a Unix socket.
//!
//! A connection is a simple loop -- write one [`Request`] per line, read one
//! [`Response`] per line. Nothing here is Wayland- or macOS-specific, so any
//! scoot shell can host it and any script or agent can speak it.

#![forbid(unsafe_code)]

mod action;
#[cfg(unix)]
mod client;
mod codec;
#[cfg(feature = "core")]
mod convert;
mod event;
mod help;
mod key;
mod request;
mod response;
mod socket;

pub use action::{Action, Horizontal, ShellAction, SwitcherStep, Vertical};
#[cfg(unix)]
pub use client::Client;
pub use codec::{decode, encode, encode_into, read_message, read_message_buffered, write_message};
pub use event::{
    Accessibility, ColumnInfo, ColumnsSnapshot, EventKind, KeyboardLayout, OutputAdded,
    OutputChanged, OutputRemoved, OutputRestored, ShortcutEvent, SwitcherState, SwitcherWindow,
    TOAST_DURATION_DEFAULT_MS, TOAST_DURATION_MAX_MS, TOAST_DURATION_MIN_MS, Toast, ToastPosition,
    WorkspaceSnapshot,
};
pub use help::{DOCS_URL, docs_tail, suggest};
pub use key::{KeyCombo, Modifier, ParseKeyComboError};
pub use request::{OutputTarget, PointerButton, ReloadScope, Request, SCREENSHOT_CURSOR_DEFAULT};
pub use response::{
    BindRow, LookEntry, LookFade, OutputSnapshot, Rect, Response, Screenshot, ShortcutInfo,
    SkippedBind, WindowSnapshot,
};
pub use socket::{SOCKET_ENV, socket_path};

/// Bumped whenever a wire-format change would break existing clients.
///
/// `Response` is internally tagged (`#[serde(tag = "type", ...)]`), and this
/// scheme's own `unknown_request_types_are_rejected` test (see
/// `scoot-ipc/tests/wire.rs`) proves an unrecognized tag is a hard decode
/// error, not something an older client can silently ignore -- so adding
/// `Response::Warning` (2026-09, the IPC-VT-switch-warning item) is exactly
/// the kind of change this constant's doc warns about: a client built
/// against protocol 1 fails to decode a reply it's never seen the moment
/// the server sends one, rather than degrading gracefully.
///
/// The same bar moved this 2 → 3 for `Response::Reloaded` (2026-09, config
/// reload): only a client new enough to send `Request::Reload` ever receives
/// one, but the variant is still a new tag on the wire, and an older client
/// handed one would fail its decode. What did *not* move it is the request
/// half -- an unknown `Request` tag is a decode error the server answers
/// with an ordinary `Error` and keeps serving (see `unknown_request_types_are_rejected`),
/// so an older server meets a new `reload` client with an error, not a kill.
///
/// And the same bar moves it 3 → 4 for the event subscription (2026-09, the
/// output removed/restored event): `Response::Subscribed`,
/// `Response::OutputRemoved` and `Response::OutputRestored` are three new
/// tags at once, under one bump. A client that never sends
/// `Request::Subscribe` never receives any of them -- the bump costs
/// existing clients nothing at runtime -- while an unknown event kind in a
/// `subscribe` is answered with an ordinary `Error` like any unknown
/// request tag, so an older server meets a newer subscriber the same way.
///
/// And again 4 → 5 for the output-changed event (2026-10): one new tag,
/// `Response::OutputChanged`, under the same rule -- only a subscriber ever
/// receives one.
///
/// And again 5 → 6 for the keyboard layout query and event (2026-10): two
/// new tags, `Response::Keyboard` and `Response::KeyboardChanged`, under the
/// same rule -- only a client new enough to ask or subscribe ever receives
/// one.
///
/// And again 6 → 7 for the workspace occupancy event (2026-10): one new
/// tag, `Response::Workspaces`, under the same rule -- only a subscriber
/// ever receives one.
///
/// And again 7 → 8 for the side-effect-free lock query and event (2026-10):
/// two new tags, `Response::Locked` and `Response::LockChanged`, under the
/// same rule -- only a client new enough to ask or subscribe ever receives
/// one. An older server meets the new `locked` request tag and the new
/// `lock` subscribe kind with an ordinary `Error`, like any unknown tag.
///
/// And again 8 → 9 for the live keymap query (2026-10): one new tag,
/// `Response::Binds`, under the same rule -- only a client new enough to
/// ask ever receives one. An older server meets the new `binds` request
/// tag with an ordinary `Error`, like any unknown tag.
///
/// And again 9 → 10 for the output-added event (2026-10): one new tag,
/// `Response::OutputAdded`, under the same rule -- only a subscriber ever
/// receives one. It rides the existing `output` kind rather than a new one,
/// so an older subscriber handed one fails its decode: exactly the break
/// this constant exists to announce.
///
/// And again 10 → 11 for the look-layer event (2026-10): one new tag,
/// `Response::LookChanged`, under the same rule -- only a subscriber to the
/// new `look` kind ever receives one.
///
/// And again 11 → 12 for the look swap over IPC (2026-10): two new request
/// tags, `Request::LookApply` and `Request::Looks`, with their two new
/// reply tags, `Response::LookApplied` and `Response::Looks`, under the
/// same rule -- only a client new enough to ask ever receives one. The
/// request halves are additive (an older server meets either with an
/// ordinary `Error`, like any unknown tag); the reply halves are what move
/// the version. An older server meets a newer `look-apply` client with an
/// error, never a misapplied swap.
///
/// And again 12 → 13 for portal global shortcuts, stage 1 (2026-10): four
/// new request tags (`ShortcutRegister`, `ShortcutUnregister`, `Shortcuts`,
/// `ShortcutBind`) with one new list reply (`Response::Shortcuts`) and
/// three new event replies (`ShortcutActivated`, `ShortcutDeactivated`,
/// `ShortcutsChanged` on the new `GlobalShortcut` kind), under the same
/// rule -- only a client new enough to ask or subscribe ever receives one.
///
/// And again 13 → 14 for the strip event (2026-11): one new tag,
/// `Response::Columns`, on the new `columns` kind, under the same rule --
/// only a subscriber to that kind ever receives one. An older server meets
/// the new kind with an ordinary `Error`, like any unknown tag.
///
/// And again 14 → 15 for the app-colored minimap (2026-11): each
/// `ColumnInfo` of a `columns` event carries its focused window's
/// `app_id`. The field is `#[serde(default)]`, so a newer client reads an
/// older scoot's events with it empty, and an older client skips it as an
/// unknown field.
///
/// And again 15 → 16 for the window switcher (2026-12): one new tag,
/// `Response::Switcher`, the reply to the new `switcher` request and the
/// event on the new `switcher` kind, under the same rule -- only a client
/// new enough to ask or subscribe ever receives one. The new `focus_recent`
/// and `switcher` action tags and the `recent` field on `windows` are
/// additive and moved nothing.
///
/// And again 16 → 17 for frosted backdrops (2026-12): the new
/// `accessibility` event kind and its one reply tag,
/// `Response::Accessibility`, under the same rule -- only a subscriber to
/// that kind ever receives one. An older server meets the new kind with an
/// ordinary `Error`, which a shell app reads as "the setting is off".
///
/// And again 17 → 18 for toasts (2026-12): one new request tag,
/// `Request::Toast`, and its reply/event tag `Response::Toast`, under the
/// same rule -- only a client new enough to ask or subscribe ever receives
/// one. The request half is additive (an older server meets it with an
/// ordinary `Error`); the reply half is what moves the version.
pub const PROTOCOL_VERSION: u32 = 18;
