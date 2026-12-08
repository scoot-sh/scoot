//! The control socket: newline-delimited JSON, one connection per client.
//!
//! Every byte in and out of here moves on the compositor's *only* thread, the
//! one that also runs wayland dispatch, input and the render loop -- so
//! nothing in this module may block, ever. A blocking read of half a request
//! line, or a blocking write to a client that has stopped reading, does not
//! stall one connection: it stalls the whole compositor, for every client, for
//! as long as the offender likes. Both used to happen (see
//! `https://linear.app/yackey-labs/document/milestone-10-non-blocking-ipc-connection-loop-ead3b9b06a4e`). The shape that replaces them:
//!
//! - the accepted socket is non-blocking, and a line that has only half
//!   arrived leaves its bytes in [`line::Lines`] to be finished on a later
//!   wakeup ([`line::LineRead::Incomplete`]);
//! - one wakeup answers *every* request already buffered, not just the first,
//!   because a level-triggered readiness source will not fire again for bytes
//!   that have already left the kernel -- and stops there, so whatever is still
//!   in the kernel waits its turn behind every other source;
//! - a reply the socket will not take in one go waits in [`outbound::Outbound`]
//!   and goes out when the event loop reports the socket writable, with the
//!   connection's read interest dropped while too much is queued so it cannot
//!   be made to buffer without bound.
//!
//! This file holds the socket's setup and what a request *means*
//! ([`State::handle_request`]); [`connection`] holds the event-loop machinery
//! that gets requests in and replies out.

pub(super) mod accept;
mod accessibility;
mod columns;
mod connection;
mod events;
mod line;
mod listener;
pub(super) mod look_apply;
mod outbound;
pub(crate) mod reload_wait;
mod slots;
#[cfg(test)]
mod tests;
mod toast;
mod workspace;

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use scoot_core::{Action, OutputId, WindowId};
use scoot_ipc::{
    OutputSnapshot, OutputTarget, PROTOCOL_VERSION, Rect as WireRect, Request, Response,
    WindowSnapshot, encode, socket_path,
};
use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::{EventLoop, Interest, Mode};

use self::connection::Limits;
pub(crate) use self::events::Subscriber;
pub(crate) use self::outbound::Outbound;
use self::slots::{MAX_CONNECTIONS, Slot, Slots};
use super::State;
use super::drawn::drawn_rect;
use super::fd_pressure::{IPC_RESERVE_FDS, Table};
use super::headless::FRAME_INTERVAL;
use super::tty::{Tty, VtSwitchOutcome};

/// A `wait-idle` request that hasn't been answered yet.
///
/// Its connection has already left the event loop (see the `WaitIdle` arm of
/// `Connection::serve`), so this carries everything needed to finish with it
/// from the render loop: the socket, when the request started and how long it
/// may run, and the outbound queue it inherited.
pub struct PendingIdle {
    stream: UnixStream,
    /// How long the screen must stay unchanged before this is answered.
    quiet: Duration,
    /// How long the client is prepared to wait in total -- both for the screen
    /// to settle and, afterwards, for its answer to be written (see
    /// [`PendingIdle::push`]).
    timeout: Duration,
    started: Instant,
    /// When a byte of this waiter's queue last went out -- or, if none has,
    /// when its answer was queued. `started` until one of those happens.
    last_progress: Instant,
    /// Whether this request's own answer has been decided and queued.
    ///
    /// Not derivable from `outbound`: that is also non-empty *before* the
    /// answer exists, when it holds a tail inherited from the connection, and
    /// empty again once the answer has gone out.
    answered: bool,
    /// This request's answer on its way out, plus -- ahead of it -- whatever
    /// the connection had not finished writing when it handed over.
    outbound: Outbound,
    /// The connection slot this waiter inherited, released when it is done
    /// with (answered and written, or given up on). Held, never read: a
    /// waiter's fd is one of the [`MAX_CONNECTIONS`] this compositor serves
    /// just as much as a live connection's is. `Option` only because that is
    /// how it moves out of the connection handing over; always `Some` here.
    _slot: Option<Slot>,
}

/// Identifies an IPC connection to `State` for as long as it lives.
///
/// What a screenshot parked by a connection is filed under (see
/// `screenshot.rs`), so its reply finds its way back after `serve` has
/// returned. Never reused within a process -- a wrapping counter could hand
/// a late completion to a connection that happened to inherit its number, so
/// this starts at 1 and a `u64` simply never wraps in practice. Relaxed
/// ordering: assigned once per accept, never read-modify-written against
/// anything else.
static NEXT_CONN: AtomicU64 = AtomicU64::new(1);

/// The most characters one `Request::Type` may carry.
///
/// A separate, smaller cap than [`line::MAX_REQUEST_BYTES`]: each character
/// becomes two to four key events run synchronously on the event-loop thread,
/// so a megabyte of text stalls wayland dispatch, input and rendering for
/// seconds (see `https://linear.app/yackey-labs/issue/YAC-744`). Sized by
/// measurement, not feel: release `--headless` on the dev VM types 50,000
/// characters in ~99ms all-lowercase and ~215ms all-shifted, i.e. ~2us and
/// ~4.3us per character, so 16,384 worst-case characters cost ~75ms --
/// comfortably sub-second -- while a real shell command line (a few hundred
/// characters, under a millisecond) never notices it.
///
/// Counted in characters, not bytes: a character is the cost unit (each one
/// becomes key events), whatever its UTF-8 length. Even 16,384 four-byte
/// characters encode to well under the 1 MiB line limit, so this cap always
/// fires first -- the layering is deliberate, not incidental.
pub(super) const MAX_TYPE_CHARS: usize = 16 * 1024;

/// What a client past [`MAX_CONNECTIONS`] is told, encoded once.
///
/// A constant answer to a constant question, so it is built on the first
/// refusal and reused: the path is not hot (it takes a client in a connect
/// loop to reach it at all), but a fresh `format!` and `encode` per refusal
/// would be allocation handed out in response to exactly the behaviour this
/// bound exists to discourage.
static REFUSAL: LazyLock<String> = LazyLock::new(|| {
    encode(&Response::error(format!(
        "refused: scoot serves at most {MAX_CONNECTIONS} ipc connections at once, \
         and every slot is in use. Close one, or send this request on a connection \
         that is already open -- requests pipeline, so one connection is enough for \
         any number of them"
    )))
    // `Response::Error` is one `String`; serde cannot fail on it. An empty
    // line would simply mean a refused client is closed without a reason.
    .unwrap_or_default()
});

/// What a client arriving under compositor-wide fd pressure is told,
/// encoded once.
///
/// The same refused-with-a-reason shape as [`REFUSAL`] above, for the same
/// reason: unlike a Wayland connection, this channel can carry why. The
/// advice differs (retry shortly, not close-and-reuse: pressure lifts when
/// whoever is holding fds lets go, and holding connections is not what
/// caused it), and so does the log level at the refusal site (`warn`,
/// matching the accept-loop shed: pressure means the table is nearly full,
/// not merely that a cap is).
static PRESSURE_REFUSAL: LazyLock<String> = LazyLock::new(|| {
    encode(&Response::error(format!(
        "refused: scoot is under file-descriptor pressure (fewer than {IPC_RESERVE_FDS} \
         fds free); retry in a moment -- this connection cost nothing, and pressure \
         lifts as soon as whoever is holding fds lets go"
    )))
    // Same infallibility argument as [`REFUSAL`].
    .unwrap_or_default()
});

pub fn init(
    event_loop: &mut EventLoop<'static, State>,
    state: &mut State,
    socket: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = socket
        .or_else(socket_path)
        .ok_or("no socket path: set SCOOT_SOCKET or XDG_RUNTIME_DIR")?;
    let listener = listener::bind(&path)?;

    // Owned by the accept loop rather than by `State`: the count is nobody
    // else's business, and every live connection holds its own claim on it
    // (see `slots`).
    let slots = Slots::new();
    // The spare fd the accept loop spends to shed a pending connection when
    // the process is out of fds (see `accept`): one fd held for the session,
    // owned here for the same reason as the slots.
    let spare = accept::Spare::new();
    event_loop.handle().insert_source(
        Generic::new(listener, Interest::READ, Mode::Level),
        move |_, listener, state: &mut State| {
            Ok(accept::drain(listener, &spare, &mut |stream| {
                if let Err(error) = accept(state, stream, &slots, Limits::REAL) {
                    tracing::warn!(%error, "could not take an ipc client");
                }
            }))
        },
    )?;

    state.ipc_path = Some(path);
    Ok(())
}

/// Takes one accepted socket into the event loop, or refuses it.
///
/// `limits` is [`Limits::REAL`] everywhere but the tests, which pass shorter
/// deadlines rather than parking a test thread for tens of seconds. Reads
/// the live fd table and delegates; the tests drive [`accept_under`]
/// directly with canned readings.
fn accept(
    state: &mut State,
    stream: UnixStream,
    slots: &Slots,
    limits: Limits,
) -> std::io::Result<()> {
    accept_under(state, stream, slots, limits, super::fd_pressure::table())
}

/// The testable half of [`accept`]: the same checks against a given table
/// reading instead of the live one.
///
/// Order matters: the peer check first (security, before this connection
/// costs anything), then non-blocking (every refusal below writes, and
/// that write must not block the compositor either), then the pressure
/// refusal, then the slot cap. The pressure line here is the IPC one
/// ([`Table::ipc_pressured`], 16 free), well below the Wayland shed line
/// (128): the agent's channel stays reachable while Wayland newcomers shed
/// (see `fd_pressure` for the sizing). A pressured table must not spend a
/// slot it cannot serve -- and, unlike the cap refusal past it, this one
/// names the pressure rather than the newcomer's own behaviour. An
/// unknown table (`None`) skips the pressure refusal: shedding on a
/// broken gauge would deny innocents, and the `EMFILE` shed still catches
/// real exhaustion underneath.
fn accept_under(
    state: &mut State,
    stream: UnixStream,
    slots: &Slots,
    limits: Limits,
    table: Option<Table>,
) -> std::io::Result<()> {
    // Checked first, before this connection costs anything: a client that is not
    // this compositor's own user gets only a closed socket.
    let peer = listener::peer_uid(&stream)?;
    let own = listener::own_uid();
    if !listener::peer_is_allowed(peer, own) {
        // Loud on purpose: this channel injects keystrokes and returns screenshots, so
        // another user's process reaching it is never routine.
        tracing::warn!(
            uid = peer,
            expected_uid = own,
            "refused an ipc connection from another user",
        );
        return Ok(());
    }

    // `accept(2)` does not inherit `O_NONBLOCK` on Linux, and every read and write in
    // `connection` assumes it. Set before the refusal below too, so its write cannot
    // block the compositor.
    stream.set_nonblocking(true)?;

    if let Some(observed) = table.filter(|observed| observed.ipc_pressured()) {
        // Refused like an over-cap connection and told to retry shortly: fd pressure
        // lifts on its own. No slot is claimed.
        tracing::warn!(
            used = observed.used,
            soft = observed.soft,
            free = observed.free(),
            "refused an ipc connection: file-descriptor pressure"
        );
        let _ = (&stream).write_all(PRESSURE_REFUSAL.as_bytes());
        return Ok(());
    }

    let Some(slot) = slots.claim() else {
        // Refused rather than queued, so waiting clients can't pile up unbounded, and
        // told why, so an agent holding every slot knows it. Best-effort write: a fresh
        // socket's buffer is empty and the line is short.
        tracing::debug!(
            max = MAX_CONNECTIONS,
            "refused an ipc connection: every connection slot is taken"
        );
        let _ = (&stream).write_all(REFUSAL.as_bytes());
        return Ok(());
    };

    state
        .loop_handle
        .insert_source(
            connection::source(
                stream,
                slot,
                limits,
                NEXT_CONN.fetch_add(1, Ordering::Relaxed),
            )?,
            // A connection leaving the loop takes its subscription with
            // it: a client that subscribes and disconnects leaves no
            // record (and no fd) behind, even if no event ever fires to
            // reap it (see `events.rs`).
            |_readiness, connection, state: &mut State| {
                let step = connection.step(state);
                if matches!(step, connection::Step::Close) {
                    state.drop_subscriber(connection.id());
                    // A dead registrant's chords go quiet on disconnect
                    // (see `global_shortcuts.rs`).
                    state.drop_global_shortcuts_for(connection.id());
                }
                step
            },
        )
        // The message, not the error: an `InsertError` carries back the `Rc`-backed,
        // non-`Send` source. Dropping it releases the unused slot.
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    // Counted against the cached table reading, so a burst of accepts is
    // judged against a count that includes itself (see `fd_pressure::table`).
    super::fd_pressure::note_opened(1);
    Ok(())
}

impl State {
    pub fn handle_request(&mut self, request: Request) -> Response {
        match request {
            Request::Version => Response::Version {
                version: scoot_version::VERSION.to_string(),
                protocol: PROTOCOL_VERSION,
            },
            // Session-level, not an `action`: it re-reads the config file and applies under
            // lock (see `reload.rs`). The scoped tag is distinct, so an older server answers
            // it with an unknown-request error rather than a plain reload.
            Request::Reload => self.reload(),
            Request::ReloadLook => self.reload_scoped(),
            // A brief confirmation a script just earned (a screenshot
            // written or copied). The `[toast]` table gates it; an off
            // source answers success without an event, because the caller
            // asked for a confirmation, not for the settings. Composed
            // before the gate so a malformed request is still refused.
            Request::Toast {
                source,
                message,
                value,
                max,
                muted,
            } => match self.compose_toast(&source, message.as_deref(), value, max, muted) {
                Ok(toast) if self.toast.allows(&toast.source) => {
                    let response = Response::Toast(toast);
                    if self.emit_toast_response(&response) {
                        response
                    } else {
                        // A script with an OSD fallback reads this as
                        // "nobody is drawing toasts"; the request itself
                        // was fine.
                        Response::Warning {
                            message: String::from(
                                "no toast subscriber is running; nothing was shown",
                            ),
                        }
                    }
                }
                Ok(_) => self.ok(),
                Err(message) => Response::error(message),
            },
            // `Connection::step()` parks this variant before `handle_request` is called. If
            // it reaches here the interception was bypassed: answer an error rather than run
            // a second, synchronous wait.
            Request::ReloadWaitWallpaper => {
                debug_assert!(
                    false,
                    "ReloadWaitWallpaper reached handle_request; Connection::serve must intercept it"
                );
                Response::error("could not wait for the wallpaper: internal routing error")
            }
            Request::Outputs => Response::Outputs {
                outputs: self.output_snapshots(),
            },
            Request::Windows => Response::Windows {
                windows: self.window_snapshots(),
            },
            // Session-level like `outputs`: read live off the seat
            // keyboard's keymap (see `keyboard_layout`), never refused
            // while locked -- an agent typing a password needs to know
            // which layout it is typing it in.
            Request::Keyboard => match self.keyboard_layout() {
                Some(layout) => Response::Keyboard(layout),
                None => Response::error("this seat has no keyboard"),
            },
            // Never refused while locked: an agent must know the lock state before acting,
            // and the desktop clipboard probes it on every copy.
            Request::Locked => Response::Locked {
                locked: self.session_lock.is_locked(),
            },
            // Read-only, so never refused while locked: a lock cancels any
            // open switcher, so it answers closed then.
            Request::Switcher => Response::Switcher(self.switcher_state()),
            // Never refused while locked; read off the running table on every request (see
            // `binds::snapshot`).
            Request::Binds => super::binds::snapshot(&self.keybindings, &self.skipped_binds),
            // Output power is hardware state, so unlike every `Action` it applies while
            // locked; the idle cycle needs that. Unknown ids are refused so an agent knows
            // whether its change landed; `None` powers every output.
            Request::OutputPower { output, powered } => {
                let ids: Vec<scoot_core::OutputId> = match output {
                    Some(wanted) => {
                        let id = scoot_core::OutputId(wanted);
                        if self.outputs.get(id).is_none() {
                            return Response::error(format!("no such output: {wanted}"));
                        }
                        vec![id]
                    }
                    None => self.outputs.iter_with_ids().map(|(id, _)| id).collect(),
                };
                for id in ids {
                    self.set_output_powered(id, powered);
                }
                self.ok()
            }
            // Applies while locked, like a reload. Refused under `--nested`, where the host
            // owns the scale, and for unknown outputs or out-of-range scales (never clamped).
            // Kept by connector name, which is stable across replugs, until a reload or
            // restart goes back to the file. Outputs re-lay-out only when the scale moves.
            Request::OutputScale { output, scale } => {
                if self.host.is_some() {
                    return Response::error(
                        "refused: this session is nested, so the host compositor owns the \
                         output scale; change it there instead",
                    );
                }
                let scale = match scale.map(Self::resolve_ipc_scale).transpose() {
                    Ok(scale) => scale,
                    Err(reason) => return Response::error(reason),
                };
                let found = match output {
                    OutputTarget::Id(wanted) => self
                        .outputs
                        .get(OutputId(wanted))
                        .map(|live| (live.name(), super::output_scale::scale_of(live)))
                        .ok_or_else(|| wanted.to_string()),
                    OutputTarget::Name(wanted) => {
                        match self.outputs.iter().find(|live| live.name() == wanted) {
                            Some(live) => Ok((wanted, super::output_scale::scale_of(live))),
                            None => Err(wanted),
                        }
                    }
                };
                let (name, current) = match found {
                    Ok(found) => found,
                    Err(wanted) => return Response::error(format!("no such output: {wanted}")),
                };
                // The scale this output runs at from here on: the one just
                // set, or (dropped) the config file's.
                let target = match scale {
                    Some(scale) => {
                        self.runtime_scales.insert(name, scale);
                        scale
                    }
                    None => {
                        self.runtime_scales.remove(&name);
                        self.configured_scale(&name)
                    }
                };
                if target != current {
                    self.rescale_outputs();
                    self.resend_output_scale();
                    self.apply();
                }
                self.ok()
            }
            // The only request refused while locked: `Spawn`, `Quit` and layout actions
            // would bypass the lock screen. Injected input is still served, since it goes
            // through the same focus paths as real input and can only reach the lock surface.
            // `lock` is the exception: locking a locked session is already done, so it
            // answers `ok` and runs nothing -- unless the locker is gone (the red screen),
            // when it starts the configured one to take the lock over (`lock_command.rs`).
            Request::Action(action) => {
                if self.session_lock.is_locked() {
                    if action == scoot_ipc::Action::Lock {
                        return match self.run_lock_command() {
                            Ok(()) => self.ok(),
                            Err(message) => Response::error(message),
                        };
                    }
                    return Response::error(
                        "refused: the session is locked; window-management actions are not \
                         available until the lock client unlocks it (injected keyboard and \
                         pointer input still works, and reaches only the lock screen)",
                    );
                }
                // Actions that move window focus spend a click that gave an `on_demand` layer
                // surface the keyboard, as `focus_under_pointer` and activation do; otherwise
                // `layer_keyboard_focus` hands the keyboard straight back to the panel while IPC
                // reports the new focus. Layout actions leave it alone. After the lock gate, so a
                // refused request keeps the click; a `FocusWindowId` naming no window keeps it too.
                let spends_click = match &action {
                    scoot_ipc::Action::FocusWindowId { id } => {
                        self.windows.contains_key(&WindowId(*id))
                    }
                    scoot_ipc::Action::FocusColumn { .. }
                    | scoot_ipc::Action::FocusWindow { .. }
                    | scoot_ipc::Action::FocusWorkspace { .. }
                    | scoot_ipc::Action::FocusWorkspaceIndex { .. }
                    | scoot_ipc::Action::FocusOutputWorkspaceIndex { .. }
                    | scoot_ipc::Action::FocusOutput { .. }
                    | scoot_ipc::Action::FocusOutputIndex { .. }
                    | scoot_ipc::Action::FocusOutputDirection { .. }
                    | scoot_ipc::Action::ScrollViewToColumn { .. }
                    | scoot_ipc::Action::ToggleFloatingFocus => true,
                    _ => false,
                };
                if spends_click {
                    self.clicked_layer = None;
                }
                // A `focus-recent` that names a window and a commit the open cycle takes move
                // focus, so they spend the click; steps, cancels, refused commits and a
                // `focus-recent` past the history's end keep it.
                if let Some(shell) = action.as_shell() {
                    if self.shell_moves_focus(shell) {
                        self.clicked_layer = None;
                    }
                    return match self.run_shell(shell, super::switcher::Origin::Ipc) {
                        Ok(()) => self.ok(),
                        Err(message) => Response::error(message),
                    };
                }
                // Skip `act` for a focus action already on its target, so a client repeating it
                // can't drive a full `apply` per write. The click is still spent and the keyboard
                // half below still runs.
                if self.focus_action_is_noop(&action) {
                    self.refresh_keyboard_focus();
                    return self.ok();
                }
                // `set-fullscreen`/`set-maximized` may name a window that is
                // not visible, which `act`'s `apply` does not configure; it
                // is told here (see `fullscreen.rs`). The toggles act on the
                // focused window, which `apply` always reaches.
                let told_fullscreen = match &action {
                    scoot_ipc::Action::SetFullscreen { id, .. } => Some(WindowId(*id)),
                    _ => None,
                };
                let told_maximized = match &action {
                    scoot_ipc::Action::SetMaximized { id, .. } => Some(WindowId(*id)),
                    _ => None,
                };
                // A resize is clamped to the window's own limits, which the
                // core only has as fresh as the last title change; read them
                // now (see `floating/grab.rs`).
                if let scoot_ipc::Action::ResizeFloating { id, .. } = &action
                    && self.windows.contains_key(&WindowId(*id))
                {
                    self.sync_size_hints(WindowId(*id));
                }
                // `as_shell` already took every action without a core twin, so this cannot
                // fail; answered as an error all the same.
                let Ok(action) = Action::try_from(action) else {
                    return Response::error("this action is not a layout action");
                };
                self.act(action);
                if let Some(id) = told_fullscreen {
                    self.tell_fullscreen(id);
                }
                if let Some(id) = told_maximized {
                    self.tell_maximized(id);
                }
                self.ok()
            }
            // `Connection::step()` answers this variant itself, through the encode worker.
            // If it reaches here the interception was bypassed: answer an error rather than
            // abort over a routing bug, and fail loudly in debug builds.
            Request::Screenshot { .. } => {
                debug_assert!(
                    false,
                    "Screenshot reached handle_request; Connection::serve must intercept it"
                );
                Response::error("could not take a screenshot: internal routing error")
            }
            // Like `Screenshot` above: `Connection::serve` answers
            // `Subscribe` itself (and dedicates the connection), so reaching
            // here is a bypass -- an error rather than an abort, loud in
            // debug builds.
            Request::Subscribe { .. } => {
                debug_assert!(
                    false,
                    "Subscribe reached handle_request; Connection::serve must intercept it"
                );
                Response::error("could not subscribe: internal routing error")
            }
            Request::PointerMove { x, y } => {
                self.pointer_move(x, y);
                self.ok()
            }
            Request::PointerButton { button, pressed } => {
                self.pointer_button(button, pressed);
                self.ok()
            }
            Request::Click { x, y, button } => {
                self.pointer_move(x, y);
                self.pointer_button(button, true);
                self.pointer_button(button, false);
                self.ok()
            }
            Request::Scroll { dx, dy } => {
                self.scroll(dx, dy);
                self.ok()
            }
            // Each `VtSwitchOutcome` needs its own reply:
            // - `Requested`: a real switch was asked of libseat, which does not guarantee it
            //   happens; warn, since this connection may be the caller's only way back.
            // - `IgnoredSameVt`: already on that VT, checked against the kernel; plain `Ok`.
            // - `IgnoredPaused`: libseat was never asked; an agent retrying a switch-back
            //   while paused must hear that it can't work from here.
            // - `Failed`: libseat returned an error.
            // Plain `Ignored` (no `--tty` backend) and `None` (no VT binding) are `Ok`.
            Request::Key { keys } => match self.press(&keys) {
                Ok(Some(VtSwitchOutcome::Requested)) => Response::Warning {
                    message: "requested a VT switch away from --tty (libseat \
                              does not guarantee this actually happens, e.g. \
                              it is a no-op if already on the target VT); if \
                              it takes effect, the compositor will be paused, \
                              and only a VT switch from outside this \
                              compositor -- a physical Ctrl+Alt+Fn, or \
                              `sudo chvt N` from a shell on this machine -- \
                              not IPC, can reactivate it"
                        .to_string(),
                },
                Ok(Some(VtSwitchOutcome::IgnoredPaused)) => Response::Warning {
                    message: "ignored: this session is already paused; a VT \
                              switch from outside this compositor -- a \
                              physical Ctrl+Alt+Fn, or `sudo chvt N` from a \
                              shell on this machine -- is needed before a VT \
                              switch can succeed from here; other IPC \
                              requests still work"
                        .to_string(),
                },
                Ok(Some(VtSwitchOutcome::Failed)) => Response::error(
                    "requested a VT switch away from --tty, but libseat \
                     rejected the request (see the compositor log for why)",
                ),
                // Spelled out rather than `Ok(_)`, so a new `VtSwitchOutcome` variant fails to
                // compile here instead of silently becoming `Ok`.
                Ok(None)
                | Ok(Some(VtSwitchOutcome::Ignored))
                | Ok(Some(VtSwitchOutcome::IgnoredSameVt)) => self.ok(),
                Err(error) => Response::error(error),
            },
            Request::Type { text } => {
                // Refused rather than delayed: typing runs synchronously on the event-loop
                // thread. Checked before `type_text`, so a refused request types nothing.
                let chars = text.chars().count();
                if chars > MAX_TYPE_CHARS {
                    return Response::error(format!(
                        "refused: `type` carries at most {MAX_TYPE_CHARS} characters per \
                         request (this one has {chars}), because each character becomes \
                         key events typed synchronously on the event-loop thread. Split \
                         the text across several `type` requests"
                    ));
                }
                match self.type_text(&text) {
                    Ok(()) => self.ok(),
                    Err(error) => Response::error(error),
                }
            }
            // `Connection::step()` answers this variant itself, since its reply waits on
            // `pending_idle`.
            Request::WaitIdle { .. } => unreachable!("WaitIdle is answered by Connection::step"),
            // `Connection::step()` parks this variant until the apply child exits. If it
            // reaches here the interception was bypassed: answer an error rather than run a
            // second, synchronous swap path, and fail loudly in debug builds.
            Request::LookApply { .. } => {
                debug_assert!(
                    false,
                    "LookApply reached handle_request; Connection::serve must intercept it"
                );
                Response::error("could not swap the look: internal routing error")
            }
            // Session-level like `outputs`: the catalog the tool reads
            // from local files, for a client that has no files -- answered
            // synchronously, never refused while locked.
            Request::Looks => self.request_looks(),
            // Portal global shortcuts (see `global_shortcuts.rs`): answered even while
            // locked, since the grab itself never fires then. Registrations are filed under
            // `current_conn`, so a disconnect drops them.
            Request::ShortcutRegister {
                app_id,
                shortcut_id,
                preferred_trigger,
                description,
            } => {
                if !valid_shortcut_id(&app_id, &shortcut_id) {
                    return Response::error(
                        "refused: app_id and shortcut_id must be non-empty, \
                         at most 128 chars, of [a-zA-Z0-9._-]",
                    );
                }
                let owner = self.current_conn;
                if let Err(message) = self.global_shortcuts.register(
                    app_id,
                    shortcut_id,
                    preferred_trigger,
                    description,
                    owner,
                ) {
                    return Response::error(message);
                }
                self.emit_shortcuts_changed();
                self.shortcuts_response()
            }
            Request::ShortcutUnregister {
                app_id,
                shortcut_id,
            } => {
                if !self.global_shortcuts.unregister(&app_id, &shortcut_id) {
                    return Response::error(format!("no such shortcut: {app_id}:{shortcut_id}"));
                }
                self.emit_shortcuts_changed();
                self.shortcuts_response()
            }
            Request::Shortcuts => self.shortcuts_response(),
            Request::ShortcutBind {
                app_id,
                shortcut_id,
                combo,
            } => {
                let bind = match combo {
                    Some(keys) => match super::global_shortcuts::resolve_combo(&keys) {
                        Some(bind) => Some(bind),
                        None => {
                            return Response::error(format!("unknown key or bad combo `{keys}`"));
                        }
                    },
                    None => None,
                };
                if !self.global_shortcuts.bind(&app_id, &shortcut_id, bind) {
                    return Response::error(format!("no such shortcut: {app_id}:{shortcut_id}"));
                }
                self.emit_shortcuts_changed();
                self.shortcuts_response()
            }
        }
    }

    /// Answers `wait-idle` requests whose quiet period has passed, or timed
    /// out, and pushes out the ones whose answer didn't fit in one write.
    pub fn settle_idle_waiters(&mut self) {
        if self.pending_idle.is_empty() {
            return;
        }
        let now = Instant::now();
        let last_commit = self.last_commit;
        let mut waiting = std::mem::take(&mut self.pending_idle);
        waiting.retain_mut(|wait| wait.advance(now, last_commit));
        self.pending_idle = waiting;
    }

    pub(super) fn window_snapshots(&self) -> Vec<WindowSnapshot> {
        let arrangement = self.world.arrange();
        // Resolved once per request, not per window.
        let grab_holder = self.popup_grab_holder();
        arrangement
            .placements
            .iter()
            .map(|placement| {
                let info = self
                    .world
                    .window_info(placement.id)
                    .cloned()
                    .unwrap_or_default();
                // The connector name comes from the shell's live origins; an origin whose
                // restore already consumed the record still reports adopted, with no name.
                let (_, workspace, origin) = self.world.window_workspace(placement.id).unwrap_or((
                    placement.output,
                    0,
                    None,
                ));
                WindowSnapshot {
                    id: placement.id.0,
                    app_id: info.app_id,
                    title: info.title,
                    // Read off the surface: the core knows nothing about Wayland protocols.
                    icon: self.icon_name_of(placement.id),
                    pid: self.pid_of(placement.id),
                    output: placement.output.0,
                    workspace,
                    adopted: origin.is_some(),
                    origin: origin.and_then(|origin| self.origin_names.get(&origin).cloned()),
                    // What is drawn and clickable, not the slot (see `drawn.rs`), so an agent aiming
                    // inside it lands on the window. A hidden window draws nothing at its placement,
                    // so it reports the layout's rect.
                    rect: wire(if placement.visible {
                        drawn_rect(placement.rect, self.windows.get(&placement.id))
                    } else {
                        placement.rect
                    }),
                    visible: placement.visible,
                    focused: arrangement.focused == Some(placement.id),
                    popup_grab: grab_holder == Some(placement.id),
                    fullscreen: placement.fullscreen,
                    maximized: placement.maximized,
                    floating: placement.floating,
                    recent: self.switcher.mru.rank(placement.id),
                }
            })
            .collect()
    }

    /// The process id of the client owning window `id`: a Wayland
    /// window's client credentials (`SO_PEERCRED` at connect), an X
    /// window's `_NET_WM_PID` (the X client's own claim; the Wayland
    /// client behind it is Xwayland, whose pid would name the wrong
    /// process). `None` when neither is known.
    fn pid_of(&self, id: WindowId) -> Option<u32> {
        let window = self.window(id)?;
        #[cfg(feature = "xwayland")]
        if let Some(x11) = window.x11_surface() {
            return x11.pid();
        }
        let client =
            smithay::reexports::wayland_server::Resource::client(window.toplevel()?.wl_surface())?;
        let credentials = client.get_credentials(&self.display_handle).ok()?;
        u32::try_from(credentials.pid).ok().filter(|pid| *pid != 0)
    }

    /// Whether an IPC focus action would move nothing, so `handle_request`
    /// can skip `act`'s full `apply` and run only the keyboard half.
    ///
    /// What "already there" means is defined per variant, each read off the
    /// state the core's own action would resolve against -- a wrong answer
    /// here silently drops a focus change, which is worse than a redundant
    /// arrange, so anything that cannot be answered exactly stays on the
    /// full path:
    /// - `FocusWindowId`: `State::focus` already names that window, the
    ///   same compare `wlr_toplevel_activate`'s fast path makes. An unknown
    ///   id never equals it (`remove_window` clears `focus`, and ids are
    ///   never reused), so it stays on the full path and keeps whatever
    ///   handling `act` gives it today.
    /// - `FocusWorkspaceIndex`: the focused output's active workspace
    ///   already is that index. Out of range can never equal `active`
    ///   (`active < count` always), so it stays on the full path too. Read
    ///   off the focused output rather than the primary one
    ///   `ext_workspace.rs` reads because that is the list the core's own
    ///   `reshape` resolves the index against.
    /// - `FocusOutputWorkspaceIndex`: the focused output already is that id
    ///   *and* that output's active workspace already is that index. Either
    ///   half failing means the core would move something -- a switch, a
    ///   focus move, or both -- so it stays on the full path, like the
    ///   out-of-range index above. An unknown id and a stale index both
    ///   land here, and both keep whatever handling `act` gives them today
    ///   (which is nothing -- the core ignores both).
    /// - `FocusWorkspace`: the step clamps -- up from the first workspace,
    ///   or down from the last. The same lookup as the index case; the core
    ///   then only re-sets the index it already has and re-normalises an
    ///   already-normalised tree, which is the reasoning PR #54's fast path
    ///   states for skipping `act` there.
    /// - `FocusOutput`: the focused output already is that id -- one `Copy`
    ///   compare, no workspace lookup. `MoveFocusedWindowToOutput` is not a
    ///   focus action by this function's cut (like every other `Move*` it
    ///   stays on the full path), even though the core follows the window:
    ///   the same line `MoveWindowToWorkspaceIndex` already holds.
    ///   `MoveFocusedWindowToOutputIndex` and `MoveWindowToOutputDirection`
    ///   stay out for the same reason.
    /// - `FocusOutputIndex`: the focused output already is the output at
    ///   that position -- one index plus one `Copy` compare, through the
    ///   allocation-free `World::output_at`, no workspace lookup. This used
    ///   to be what the default `Super+comma` / `Super+period` binds sent,
    ///   so a held key repeating on an already-focused screen landed here
    ///   rather than paying a full `apply` per repeat; the stepping binds
    ///   that replaced them stay on the full path instead (see below).
    /// - `FocusColumn` / `FocusWindow`: relative steps whose no-op-ness
    ///   needs the focused column's position in its workspace (and the
    ///   stack position within it), which `World` does not expose.
    ///   Deliberately left on the full path rather than guessed; resolving
    ///   them would mean new core accessors for a socket-speed micro-opt,
    ///   and they keep today's behavior exactly, clear included.
    /// - `FocusOutputDirection`: the same cut as the column/window steppers
    ///   -- answering "already there" exactly would mean resolving the
    ///   geometry ring (a lone output steps nowhere), which `World` does not
    ///   expose without allocating. Left on the full path rather than
    ///   guessed, like the steppers above.
    ///
    /// No allocation: an enum match plus, for the workspace variants, two
    /// `Copy` reads off the core.
    fn focus_action_is_noop(&self, action: &scoot_ipc::Action) -> bool {
        match action {
            scoot_ipc::Action::FocusWindowId { id } => self.focus == Some(WindowId(*id)),
            scoot_ipc::Action::FocusWorkspaceIndex { index } => self
                .world
                .focused_output()
                .and_then(|output| self.world.workspaces(output))
                .is_some_and(|workspaces| workspaces.active == *index),
            // Both halves, since the core moves focus even onto another output's already
            // active workspace. The index is read off the named output's list, which is the
            // one the core resolves it against.
            scoot_ipc::Action::FocusOutputWorkspaceIndex { output, index } => {
                self.world
                    .focused_output()
                    .is_some_and(|focused| focused.0 == *output)
                    && self
                        .world
                        .workspaces(scoot_core::OutputId(*output))
                        .is_some_and(|workspaces| workspaces.active == *index)
            }
            scoot_ipc::Action::FocusWorkspace { direction } => self
                .world
                .focused_output()
                .and_then(|output| self.world.workspaces(output))
                .is_some_and(|workspaces| {
                    (*direction == scoot_ipc::Vertical::Up && workspaces.active == 0)
                        || (*direction == scoot_ipc::Vertical::Down
                            && workspaces.active + 1 >= workspaces.count)
                }),
            // An unknown id never equals the focused one, so it stays on the full path.
            scoot_ipc::Action::FocusOutput { output } => self
                .world
                .focused_output()
                .is_some_and(|focused| focused.0 == *output),
            // Out of range resolves to no output, so it stays on the full path.
            scoot_ipc::Action::FocusOutputIndex { index } => self
                .world
                .output_at(*index)
                .is_some_and(|at| Some(at) == self.world.focused_output()),
            _ => false,
        }
    }

    /// Success, carrying the session-lock state the response was built
    /// under -- see `Response::Ok`'s doc for what `locked` does and does
    /// not promise. One constructor rather than seven literals, so a new
    /// `Ok` site cannot forget the flag.
    fn ok(&self) -> Response {
        Response::Ok {
            locked: self.session_lock.is_locked(),
        }
    }

    pub(super) fn output_snapshots(&self) -> Vec<OutputSnapshot> {
        self.world
            .outputs()
            .into_iter()
            .map(|(id, area)| OutputSnapshot {
                id: id.0,
                // The same `wl_output.name` a bar or `wlr-randr` shows; empty for an id only
                // the core knows, which nothing produces.
                name: self
                    .outputs
                    .get(id)
                    .map(|output| output.name())
                    .unwrap_or_default(),
                rect: wire(area),
                // This output's own scale: outputs need not share one, and an agent needs it to
                // convert `rect` into screenshot pixels.
                scale: self
                    .outputs
                    .get(id)
                    .map_or(1.0, super::output_scale::scale_of),
                // An unknown output reports an all-zero `usable`, the documented "predates the
                // field" sentinel, rather than a wrong area.
                usable: wire(self.world.usable_area(id).unwrap_or_default()),
                powered: !self.output_power.is_off(id),
                // Whether the output is driven right now: always `true` off `--tty`, otherwise
                // the session's DRM master state. A screenshot of a `live: false` output is
                // stale, since the composited frame outlives master.
                live: self.tty.as_ref().is_none_or(Tty::is_active),
                // The gap the layout actually uses (validated, so never
                // negative), not the configured one.
                gap: Some(u32::try_from(self.world.config().gap).unwrap_or(0)),
            })
            .collect()
    }
}

fn wire(rect: scoot_core::Rect) -> WireRect {
    WireRect {
        x: rect.x,
        y: rect.y,
        width: rect.w,
        height: rect.h,
    }
}

/// Whether a screenshot request arriving at `now` should be refused because
/// this connection was already handed one less than a frame ago.
///
/// `last` is when the previous capture *finished* (see the call site), so the
/// window this enforces is a gap *between* captures: one connection can cost
/// the event loop a capture no more often than the compositor already spends
/// a frame, and everything else gets that gap to be served in. A refused
/// caller waits at most one [`FRAME_INTERVAL`] and asks again.
///
/// Deliberately not justified as "the pixels cannot have changed yet" --
/// that would be a stronger claim than the code makes good on. `render()`
/// runs on demand (`needs_render`), not on frame boundaries, and this window
/// starts whenever the last capture happened to finish, so two captures a
/// frame apart can legitimately differ. Bounding the *cost* is the point.
///
/// Deliberately not a sleep: this runs on the event-loop thread, so waiting
/// here would block every other client in order to slow one down. A refusal
/// is answered in microseconds, so a client that ignores it and hammers
/// anyway costs the compositor a JSON reply per attempt, not a render.
///
/// Per connection, not global, so what it bounds on its own is one connection
/// issuing back-to-back captures; a client could otherwise reconnect for every
/// capture and get a fresh allowance each time. That is what [`MAX_CONNECTIONS`]
/// closes: reconnecting is still free, but only 64 connections can exist at
/// once, so the captures a client can extract per frame are bounded too.
///
/// `duration_since` saturates to zero rather than panicking when `last` is
/// somehow later than `now`, so a clock that fails to be monotonic makes this
/// throttle (harmlessly) rather than abort the compositor.
fn screenshot_throttled(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|last| now.duration_since(last) < FRAME_INTERVAL)
}

impl PendingIdle {
    /// Moves this waiter along by one frame tick: `true` to keep waiting,
    /// `false` once it is finished with (answered and written, or given up on).
    fn advance(&mut self, now: Instant, last_commit: Instant) -> bool {
        // Anything queued goes first, for the same reason the connection did
        // it first: this waiter may have inherited the tail of an earlier
        // reply, and the answer below must not overtake it.
        if !self.push(now) {
            return false;
        }
        if !self.answered {
            let response = match idle_outcome(now, last_commit, self) {
                IdleOutcome::StillWaiting => return true,
                IdleOutcome::Idle { waited_ms } => Response::Idle { waited_ms },
                IdleOutcome::TimedOut => {
                    Response::error("timed out waiting for the screen to settle")
                }
            };
            let Ok(line) = encode(&response) else {
                // `Response::Idle` and `Response::Error` are a `u64` and a
                // `String`; serde cannot fail on either. Nothing to answer
                // with if it somehow did.
                return false;
            };
            self.answered = true;
            // The no-progress window starts here, not at the request; otherwise a timed-out
            // waiter would be given up on at the first tick that could not write it.
            self.last_progress = now;
            let PendingIdle {
                stream, outbound, ..
            } = self;
            if outbound.send(&mut &*stream, line).is_err() {
                return false;
            }
        }
        // Kept only while there is still something to write.
        !self.outbound.is_empty()
    }

    /// Pushes out as much of the queue as the socket will take. `false` when
    /// this waiter is finished with: the peer is gone, or it has stopped making
    /// room for long enough to count as gone.
    ///
    /// The socket is non-blocking (it is a `try_clone` of the connection's,
    /// which shares its file status flags -- verified, not assumed), so a
    /// write here can come up short even for an answer this small: a client
    /// that pipelined requests and never read the replies has its own receive
    /// buffer full. Retried on the next frame tick instead of dropped, because
    /// dropping it would leave the client waiting on an answer that was
    /// decided and then thrown away -- and, when there is an inherited tail
    /// ahead of it, would truncate a response mid-way.
    ///
    /// Giving up is bounded by lack of *progress*, not by total time: a client
    /// draining a multi-megabyte screenshot reply slowly is making progress and
    /// is never given up on, however long it takes. The window is as long as the
    /// `timeout_ms` the client itself asked for, measured from the last byte
    /// that went out -- or, if none ever has, from when the answer was queued
    /// (see [`PendingIdle::advance`], which is where that clock starts, and
    /// why). The client said how long it was prepared to wait on this request,
    /// and a peer that has not taken a single byte in that long is not reading.
    fn push(&mut self, now: Instant) -> bool {
        if self.outbound.is_empty() {
            return true;
        }
        let before = self.outbound.pending();
        let PendingIdle {
            stream, outbound, ..
        } = self;
        if outbound.flush(&mut &*stream).is_err() {
            return false;
        }
        if self.outbound.pending() < before {
            self.last_progress = now;
            return true;
        }
        if now.duration_since(self.last_progress) >= self.timeout {
            tracing::warn!(
                pending = self.outbound.pending(),
                "gave up writing a wait-idle reply: the client stopped reading"
            );
            return false;
        }
        true
    }
}

enum IdleOutcome {
    StillWaiting,
    Idle { waited_ms: u64 },
    TimedOut,
}

/// Whether a `wait-idle` request should be answered yet.
///
/// "Idle" means `quiet` has elapsed with no commit *since the request was
/// made* -- not merely since whenever the last commit happened to be. Using
/// `last_commit` alone would let a request reply idle on the very first tick
/// whenever the client was already commit-idle when it arrived, before the
/// client has had any chance to react to input sent moments earlier: the
/// same "stale screenshot" race the flush bugs produced, but from a missing
/// baseline instead of a missing flush. So the quiet window is measured from
/// `last_commit.max(wait.started)`, which only equals `last_commit` once a
/// commit has actually happened after the request began.
///
/// The timeout is kept as a duration since `started` rather than a precomputed
/// deadline `Instant`, which is overflow-free by construction: `Instant +
/// Duration` panics if it overflows, and `timeout_ms` is a client-chosen `u64`
/// that goes straight into a `Duration`. Nothing was actually reachable there
/// (Linux's `Instant` is a `timespec` whose `tv_sec` is an `i64`, which
/// `u64::MAX` milliseconds fits inside with room to spare), so this is not a
/// fixed bug -- it is one fewer client-controlled value feeding arithmetic that
/// can panic at all.
fn idle_outcome(now: Instant, last_commit: Instant, wait: &PendingIdle) -> IdleOutcome {
    let baseline = last_commit.max(wait.started);
    if now.duration_since(baseline) >= wait.quiet {
        let waited_ms = now.duration_since(wait.started).as_millis() as u64;
        IdleOutcome::Idle { waited_ms }
    } else if now.duration_since(wait.started) >= wait.timeout {
        IdleOutcome::TimedOut
    } else {
        IdleOutcome::StillWaiting
    }
}

/// Whether an `(app_id, shortcut_id)` pair is well-formed: non-empty, at
/// most 128 chars each, of `[a-zA-Z0-9._-]`. The portal spec leaves id
/// syntax to the implementation; this keeps ids log-safe, socket-safe and
/// sortable without quoting.
fn valid_shortcut_id(app_id: &str, shortcut_id: &str) -> bool {
    fn ok(s: &str) -> bool {
        !s.is_empty()
            && s.len() <= 128
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    }
    ok(app_id) && ok(shortcut_id)
}
