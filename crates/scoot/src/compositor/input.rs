//! Injected input: what an agent sends in place of a keyboard and mouse.

use std::time::Instant;

use scoot_core::Action;
use scoot_ipc::{KeyCombo, KeyboardLayout, Modifier, PointerButton, ShellAction};
use smithay::backend::input::{
    Axis, AxisRelativeDirection, AxisSource, ButtonState, InputTime, KeyState,
};
use smithay::desktop::WindowSurfaceType;
use smithay::input::keyboard::{FilterResult, KeyboardHandle, Keycode, Keysym, xkb};
use smithay::input::pointer::{
    AxisFrame, ButtonEvent, ClickGrab, MotionEvent, PointerHandle, RelativeMotionEvent,
};
use smithay::utils::{IsAlive, Logical, Point, Rectangle, SERIAL_COUNTER, Serial};
use smithay::wayland::pointer_constraints::{PointerConstraint, with_pointer_constraint};
use smithay::wayland::seat::WaylandFocus;

use super::State;
use super::bind_repeat::bind_action_repeats;
use super::hit_shape;
use super::keybindings::Bound;
use super::layer_shell;
use super::output_scale::logical_size;
use super::pointer_focus::PointerFocus;
use super::relative_pointer::{AbsoluteTarget, absolute_target, leaves_an_x_window};
use super::tty::VtSwitchOutcome;
use modifiers::{HeldKeys, KeyPlan, NamedKey, Untypable};

mod compose;
#[cfg(test)]
mod global_tests;
pub(super) mod interaction;
#[cfg(test)]
mod keymap_fd;
mod modifiers;
#[cfg(test)]
mod tests;

// Linux input event codes, which is what Wayland carries.
pub(super) const BTN_LEFT: u32 = 0x110;
pub(super) const BTN_RIGHT: u32 = 0x111;
pub(super) const BTN_MIDDLE: u32 = 0x112;
pub(super) const BTN_BACK: u32 = 0x115;
pub(super) const BTN_FORWARD: u32 = 0x116;

/// Every injected-input entry point needs the seat's keyboard, both to send
/// keys and to read the keymap. `State::new` always adds one and nothing
/// removes it, so this is a guard rather than an expected outcome -- but it
/// is a distinct answer from anything the *keymap* could say, and saying so
/// is what keeps "this layout has no `é`" from also meaning "there is no
/// keyboard".
const NO_KEYBOARD: &str = "this seat has no keyboard";

/// What handling one key press/release actually did. `Default` gives the
/// right answer (`intercepted: false, vt_switch: None`) for the
/// no-keyboard-yet early return in [`State::key`] and for `keyboard.input`'s
/// own `None` case. Per the pinned Smithay rev's
/// `KeyboardHandle::input_from_source` (`src/input/keyboard/mod.rs`), that
/// `None` covers two things, neither of which is about focus: this exact
/// keycode transition already being absorbed by another input source
/// holding it (the `!is_transition` check -- avoids double-running the
/// filter and forwarding a duplicate), or the filter closure below
/// returning `FilterResult::Forward` (forwarded to the focused client via
/// `input_forward`, nothing intercepted). Either way it's "nothing
/// happened," not "something happened and nothing switched."
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct KeyOutcome {
    /// Whether this press or release was intercepted by a keybinding rather
    /// than forwarded to the focused client.
    pub intercepted: bool,
    /// `Some` only when this exact call is the one that invoked
    /// `change_vt` (the `Bound::ChangeVt` arm below, on a press) -- `None`
    /// for a plain forwarded key, an `Action` binding, or any release, all
    /// of which never touch VT switching.
    pub vt_switch: Option<VtSwitchOutcome>,
}

/// One axis of a scroll event, as the compositor forwards it to clients.
///
/// Every scroll source (tty libinput, the nested host pointer, injected
/// [`State::scroll`]) describes its motion through this, and
/// [`scroll_frame`] turns the pair into the [`AxisFrame`] clients actually
/// see -- which is what keeps the three from disagreeing about what, say, a
/// zero finger amount means. Plain data, no allocation.
#[derive(Clone, Copy, Debug)]
pub(super) struct ScrollAxis {
    /// Continuous value, in cursor-motion units (a scroll of 1 covers the
    /// same distance as 1 of pointer motion). `None` when the source
    /// carried nothing for this axis.
    pub value: Option<f64>,
    /// Discrete steps in 120ths, for stepped sources (one wheel click is
    /// 120). `None` for step-less sources -- a touchpad never sends one.
    pub v120: Option<i32>,
    /// This axis has stopped: the host's `axis_stop`, passed through
    /// verbatim. Backends never synthesize this; the finger terminator
    /// below is derived by [`scroll_frame`] instead.
    pub stop: bool,
    /// Which way the device moved to produce this axis's direction (the
    /// natural-scroll setting, on sources that have one).
    pub direction: AxisRelativeDirection,
}

/// Builds the [`AxisFrame`] one scroll event becomes, or `None` when there
/// is nothing to send (no motion, no steps, no stop on either axis -- a
/// bare source with no motion is not a scroll, and no client hears about
/// it).
///
/// Pure: everything the backends know (libinput's `amount` / `amount_v120`
/// / `relative_direction`, the host's `axis` / `axis_value120` /
/// `axis_discrete` / `axis_stop` / `axis_relative_direction`) arrives as an
/// argument, so this is unit-testable with no device attached. No
/// allocation: the frame is a stack struct, and this only fills it in.
///
/// A zero continuous value on an [`AxisSource::Finger`] axis is that
/// scroll's terminator, not motion: libinput guarantees a finger sequence
/// ends with one, and the protocol requires the matching `axis_stop` (which
/// is what tells clients like Chrome the gesture is over). A zero from any
/// other source means nothing -- only `Finger` promises it does -- and is
/// ignored, as is any non-finite value no device could have produced.
pub(super) fn scroll_frame(
    time: InputTime,
    source: Option<AxisSource>,
    horizontal: ScrollAxis,
    vertical: ScrollAxis,
) -> Option<AxisFrame> {
    let mut frame = AxisFrame::new(time);
    if let Some(source) = source {
        frame = frame.source(source);
    }
    let mut dirty = false;
    for (axis, report) in [(Axis::Horizontal, horizontal), (Axis::Vertical, vertical)] {
        frame = frame.relative_direction(axis, report.direction);
        if let Some(steps) = report.v120
            && steps != 0
        {
            frame = frame.v120(axis, steps);
            dirty = true;
        }
        if report.stop {
            frame = frame.stop(axis);
            dirty = true;
        }
        match (report.value, source) {
            (Some(value), _) if value.is_finite() && value != 0.0 => {
                frame = frame.value(axis, value);
                dirty = true;
            }
            (Some(0.0), Some(AxisSource::Finger)) => {
                frame = frame.stop(axis);
                dirty = true;
            }
            _ => {}
        }
    }
    dirty.then_some(frame)
}

/// One axis of an injected [`State::scroll`]: a wheel that also carries its
/// detents, so clients that only listen for steps still see the scroll.
///
/// Eight v120 units per scroll unit, so the `pointer scroll 0 15` the
/// coordinator verified scrolling Chrome carries exactly one detent (120).
/// A nonzero motion that would round to zero steps still carries its sign
/// as one step rather than arriving stepless. Zero and non-finite deltas
/// carry nothing, and [`scroll_frame`] then drops a fully empty scroll
/// rather than sending a sourceless no-op frame.
fn injected_axis(delta: f64) -> ScrollAxis {
    let v120 = if delta.is_finite() && delta != 0.0 {
        let steps = (delta * 8.0).round() as i32;
        Some(if steps == 0 {
            delta.signum() as i32
        } else {
            steps
        })
    } else {
        None
    };
    ScrollAxis {
        value: (delta.is_finite() && delta != 0.0).then_some(delta),
        v120,
        stop: false,
        direction: AxisRelativeDirection::Identical,
    }
}

/// Whether an implicit button grab holds the pointer on a live surface, or on
/// none (a press on bare desktop). One whose surface died holds nothing:
/// Smithay drops it at the next motion.
fn button_holds(pointer: &PointerHandle<State>) -> bool {
    pointer
        .with_grab(|_, grab| {
            grab.downcast_ref::<ClickGrab<State>>().is_some()
                && grab
                    .start_data()
                    .focus
                    .as_ref()
                    .is_none_or(|(focus, _)| focus.alive())
        })
        .unwrap_or(false)
}

impl State {
    pub fn pointer_move(&mut self, x: f64, y: f64) {
        self.announce_activity();
        self.note_pointer_activity();
        self.move_absolute(x, y, None, true);
    }

    /// [`State::pointer_move`] for a motion no user made: the compositor
    /// re-running its own hit test, or placing its own pointer. It announces
    /// no activity (that would restart every idle timer on each lock
    /// transition), and a surface it enters gets `enter` alone. Every real
    /// motion source -- libinput (`pointer_move_relative`), the host
    /// (`nested_dispatch`), IPC injection -- goes through `pointer_move`.
    fn pointer_move_quietly(&mut self, x: f64, y: f64) {
        self.move_absolute(x, y, None, false);
    }

    /// The absolute-motion core every pointer source reaches: `pointer_move`
    /// (IPC, `--nested`, absolute tablets), `pointer_move_relative` (`--tty`
    /// libinput) after clamping, and the quiet re-derivations above.
    ///
    /// `user` says a person (or an agent) moved the pointer. Such a move
    /// sends a surface it enters a `motion` after the `enter`, so that
    /// `enter` alone means the surface came to the pointer: it appeared, or
    /// moved, under a still one. A client can then leave its hover state --
    /// a selection, a paused timer -- to `motion`, and a toast that appears
    /// under a resting pointer still expires.
    ///
    /// `device` is `Some((delta, unaccel))` only on the libinput path, which
    /// is the one source that reports relative device motion rather than an
    /// absolute position: the accelerated pair moves the absolute position
    /// (after clamping, by the caller), the pre-accel pair is what the
    /// relative event reports as unaccelerated. `None` derives both from the
    /// position change itself -- every absolute source applies no
    /// acceleration of its own, so delta and unaccelerated delta are the
    /// same number there (see `relative_pointer.rs`).
    ///
    /// Relative motion is emitted against pre-move focus on every focused
    /// move with a nonzero delta -- except one that takes focus off an X
    /// window (`leaves_an_x_window`) -- *before* the absolute motion (Smithay
    /// routes by the seat's current focus, so this order is what credits the
    /// surface the pointer is leaving; see `relative_pointer.rs`). It is --
    /// this is the point of the protocol -- unclipped: a move the output
    /// edge or an active lock/confinement trims still reports the full
    /// vector. A locked pointer moves nothing absolute at all
    /// ([`AbsoluteTarget::Held`]); the event and the frame still go out.
    ///
    /// Cost on the hot path, measured before/after on the dev VM (200k
    /// `pointer_move` events x 5 reps, temporary bench since removed).
    /// Debug: unfocused 3129-3426 ns/event after vs 3415-3623 before --
    /// ranges overlapping, no measurable regression; focused with no
    /// relative pointers bound 10688-11501 vs 8555-9090 before. Release
    /// (the profile that ships): unfocused 336-388 after vs 354-362
    /// before -- overlapping, noise; focused 950-998 vs 757-823 before,
    /// a ~190ns residual: one `current_location` read, one
    /// constraint-map lookup and Smithay's empty-list lock per event.
    /// At a real 1000Hz device rate that residual is ~190us/s -- about
    /// 1.2% of a single 16ms frame per second, 0.02% of a core -- and a
    /// session with a live relative pointer pays per-object socket writes
    /// beside it either way. The baseline everywhere is the hit test plus
    /// idle announce plus socket work, not this check (an unfocused move
    /// never reads the location and never touches the constraint map).
    fn move_absolute(
        &mut self,
        x: f64,
        y: f64,
        device: Option<(Point<f64, Logical>, Point<f64, Logical>)>,
        user: bool,
    ) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let location = Point::<f64, Logical>::from((x, y));
        let under = self.surface_under(location);
        // Motion is not recorded in `interaction_serials`: it is continuous and often
        // synthesized, and counting it would give every client a self-refreshing
        // activation serial, defeating the gate in `activation.rs`.
        let serial = SERIAL_COUNTER.next_serial();
        // Exception for the popup-grab gate (`popup.rs`): a motion that changes pointer
        // focus delivers an `enter` with this serial, which a toolkit passes to
        // `xdg_popup.grab` for a hover-opened menu. Recorded only when focus really moves
        // and no grab holds the pointer, per arm below, since a move held by a lock or
        // confinement delivers no `enter`.
        let time = InputTime::from_millis(self.millis());
        // The move the absolute position actually makes, resolved against the pre-move
        // focus's lock or confinement; the relative event still carries the full vector.
        let focus = pointer.current_focus();
        let (target, delta, unaccel) = match &focus {
            Some(_) => {
                let from = pointer.current_location();
                let derived = location - from;
                let (delta, unaccel) = device.unwrap_or((derived, derived));
                let target =
                    absolute_target(self, &pointer, focus.as_ref(), from, location, &under);
                (target, delta, unaccel)
            }
            None => (
                AbsoluteTarget::Free,
                Point::from((0.0, 0.0)),
                Point::from((0.0, 0.0)),
            ),
        };
        let moves = Self::focus_moves(&pointer, &focus, &target, &under);
        // Focus-gated, not lock-gated (see `relative_pointer.rs`). Zero deltas stay
        // silent, and so does a move off an X window: XWayland would apply the delta
        // again after its next `enter`.
        if focus.is_some()
            && (delta.x != 0.0 || delta.y != 0.0)
            && !leaves_an_x_window(focus.as_ref(), moves)
        {
            pointer.relative_motion(
                self,
                under.clone(),
                &RelativeMotionEvent {
                    delta,
                    delta_unaccel: unaccel,
                    time,
                },
            );
        }
        match target {
            AbsoluteTarget::Free => {
                let entered = under.as_ref().map(|(entered, _)| entered);
                // Asked before the delivery, as `moves` is, but regardless of a grab:
                // a popup grab still lets the pointer enter its client's surfaces.
                let crosses = user && focus.as_ref() != entered;
                if self.record_pointer_enter(moves, entered, serial) {
                    // Focus just landed on a new surface: engage a constraint waiting on it.
                    self.engage_pending_constraint(&pointer, &under, location);
                }
                self.move_pointer_to(&pointer, under, location, serial, time, crosses);
            }
            AbsoluteTarget::Clamped { point, under } => {
                self.record_pointer_enter(moves, Some(&under.0), serial);
                self.move_pointer_to(&pointer, Some(under), point, serial, time, false);
            }
            AbsoluteTarget::Held => {
                // Locked or confined: nothing moves or redraws, but the frame still releases the
                // relative event, where one went out. No `enter` is recorded: nothing was
                // delivered. A refresh under a locked pointer sends no relative event, and an
                // empty frame per client repaint would be noise.
                if delta.x != 0.0 || delta.y != 0.0 {
                    pointer.frame(self);
                }
            }
        }
        // A drag that changed outputs or ended here asked for an `apply()` it could not
        // run inside the pointer lock (see `floating/grab.rs`).
        self.settle_floating_grab();
    }

    /// Records a focus-changing motion's `enter` serial for the popup-grab
    /// gate, or records nothing when the motion delivers no `enter`.
    ///
    /// Split out of [`State::move_absolute`] so each resolution arm records
    /// against the surface its motion is actually delivered with -- not, in
    /// particular, the target hit test of a move confinement clamped
    /// elsewhere, and never anything on the held path, which delivers no
    /// motion at all. Answers whether focus moved, so the free arm knows
    /// whether a pending constraint wants engaging.
    ///
    /// `moves` is [`State::focus_moves`], read by `move_absolute` before
    /// anything was delivered (afterwards the seat's focus already names
    /// the surface entered and the move is unobservable); `entered` is the
    /// surface the arm's motion is delivered to, `None` for bare desktop.
    fn record_pointer_enter(
        &mut self,
        moves: bool,
        entered: Option<&PointerFocus>,
        serial: Serial,
    ) -> bool {
        if moves
            && let Some(entered) = entered
            && let Some(client) = self.client_of(entered.surface())
        {
            self.interaction_serials.record_focus(serial, client);
        }
        moves
    }

    /// Activates a still-inactive lock or confinement on a newly entered
    /// surface -- the late half of
    /// [`new_constraint`](super::relative_pointer::PointerConstraintsHandler),
    /// which only fires at creation time.
    ///
    /// Without this, a lock taken before first focus (a game arming its
    /// mouse mode at startup, ahead of any pointer motion) would sit
    /// inactive forever: Smithay reports `locked`/`confined` only from an
    /// explicit `activate`, and nothing else ever calls it. The region gate
    /// is anvil's: a constraint whose region does not contain the arrival
    /// point stays disarmed. Called only on focus-changing moves (see the
    /// free arm above), so the steady-state motion path never pays for it.
    fn engage_pending_constraint(
        &mut self,
        pointer: &PointerHandle<Self>,
        under: &Option<(PointerFocus, Point<f64, Logical>)>,
        location: Point<f64, Logical>,
    ) {
        let Some((entered, origin)) = under else {
            return;
        };
        with_pointer_constraint(entered.surface(), pointer, |constraint| {
            let Some(constraint) = constraint else {
                return;
            };
            if constraint.is_active() {
                return;
            }
            if constraint
                .region()
                .is_none_or(|region| region.contains((location - *origin).to_i32_round()))
            {
                constraint.activate();
            }
        });
    }

    /// Delivers one absolute motion and its frame, redrawing the cursor on
    /// `--tty` (the only backend that draws one) when the pointer moved.
    ///
    /// Split out of [`State::move_absolute`] so the free and clamped arms
    /// share the delivery: both move the pointer, both end the frame, and
    /// only they redraw. The held arm does neither (see above).
    ///
    /// `crosses` is a user's move to another surface: once the pointer is on
    /// it, the same motion is delivered again, which the surface receives as
    /// `motion` behind its `enter`.
    fn move_pointer_to(
        &mut self,
        pointer: &PointerHandle<Self>,
        under: Option<(PointerFocus, Point<f64, Logical>)>,
        location: Point<f64, Logical>,
        serial: Serial,
        time: InputTime,
        crosses: bool,
    ) {
        // What `refresh_pointer_focus` compares the screen against. A clone is a
        // reference count, never a heap allocation.
        self.pointer_under.clone_from(&under);
        self.pointer_position_behind = false;
        let event = MotionEvent {
            location,
            serial,
            time,
        };
        let target = under.as_ref().map(|(focus, _)| focus);
        // Whether the seat already holds this surface, so that what goes out
        // is a `motion` rather than an `enter`.
        let held = target.is_some() && pointer.current_focus().as_ref() == target;
        let mut moved = held;
        if crosses && under.is_some() {
            pointer.motion(self, under.clone(), &event);
            // Not where a grab kept the pointer off it.
            if pointer.current_focus().as_ref() == under.as_ref().map(|(focus, _)| focus) {
                pointer.motion(self, under, &event);
                moved = true;
            }
        } else {
            pointer.motion(self, under, &event);
        }
        self.pointer_hovered = moved;
        pointer.frame(self);
        // Only `--tty` draws a visible cursor, so only it redraws on plain motion;
        // capture sessions that asked for the pointer are kept current without a render.
        // This only marks the frame dirty, so 1000Hz motion still renders once per tick.
        self.cursor_changed();
    }

    /// Whether the motion `target` resolves to moves pointer focus -- a
    /// `leave` of `focus`, an `enter` of the surface the motion is delivered
    /// to, or both -- with no grab holding the pointer.
    ///
    /// The surface delivered to is the arm's: a held move delivers nothing,
    /// so moves nothing; a clamped one is delivered to its own hit test
    /// (always the focus surface); a free one to `under`. Under a grab the
    /// recipient is the grab's own logic, not `under` -- a popup grab
    /// confines the pointer to its own tree, an implicit button grab keeps
    /// it on the pressed surface -- so a grabbed move counts as moving
    /// nothing. `focus` is the pre-move focus, read before
    /// [`PointerHandle::motion`] runs (nothing between that read and this
    /// call can move seat focus: `current_location` and `absolute_target`
    /// are read-only).
    ///
    /// Cost: one focus comparison per move (surface ids first, no lock);
    /// the grab check's seat lock only when the comparison says focus
    /// changes -- rare next to the hit test and socket write every move
    /// already pays.
    fn focus_moves(
        pointer: &PointerHandle<Self>,
        focus: &Option<PointerFocus>,
        target: &AbsoluteTarget,
        under: &Option<(PointerFocus, Point<f64, Logical>)>,
    ) -> bool {
        let next = match target {
            AbsoluteTarget::Held => return false,
            AbsoluteTarget::Free => under.as_ref().map(|(next, _)| next),
            AbsoluteTarget::Clamped { under, .. } => Some(&under.0),
        };
        focus.as_ref() != next && !pointer.is_grabbed()
    }

    /// Centres the pointer on the output, once, at startup.
    ///
    /// Called from `headless::init_named` -- the one init point every
    /// backend (`--headless`, `--nested`, `--tty`) reaches -- so the cursor
    /// does not sit wedged in the top-left corner until the first motion.
    /// Reads the *logical* extent off the output itself (the same rectangle
    /// the core and the `Space` lay out in, and the space the pointer lives
    /// in), not a hardcoded rect, so a scale other than 1 -- or a future
    /// second output -- cannot silently misplace it. No output yet (the
    /// `None` arm, unreachable once `init_named` has run) centres on
    /// nothing, i.e. the origin Smithay starts at.
    ///
    /// Goes through [`State::pointer_move_quietly`], never the announcing
    /// path: startup placement is not a user at the machine, so it must not
    /// reset the idle timers, and with no client under it yet it derives no
    /// focus and mints no interaction serial. Deliberately *not* repeated
    /// on resize or VT-switch reactivation -- both leave the pointer where
    /// the user left it (`resize_output` never touches it, and neither does
    /// `session_event`'s reactivation arm).
    pub(super) fn place_pointer_at_output_centre(&mut self) {
        let (width, height) = self.outputs.primary().map(logical_size).unwrap_or((0, 0));
        let (origin_x, origin_y) = self.primary_origin;
        self.pointer_move_quietly(
            f64::from(origin_x) + f64::from(width) / 2.0,
            f64::from(origin_y) + f64::from(height) / 2.0,
        );
    }

    /// Puts the pointer back inside the desktop after the outputs changed
    /// under it -- an output it sat on was removed, or the rest were
    /// repacked -- clamped into the union exactly as relative motion is,
    /// quietly (the compositor moving its own pointer is not user activity).
    /// A pointer already inside stays where it is and is only re-hit-tested.
    pub(super) fn rehome_pointer(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let location = pointer.current_location();
        let (x, y) = self.clamp_to_output_union(location.x, location.y);
        // Unmoved is the usual case, and then it is a re-hit-test like any
        // other: no motion for a pointer that did not move.
        if (x, y) == (location.x, location.y) {
            self.refresh_pointer_focus();
        } else {
            self.pointer_move_quietly(x, y);
        }
    }

    /// Re-runs the hit test where the pointer already is, so pointer focus
    /// follows a change in *what is on screen* rather than waiting for the
    /// user to move the mouse.
    ///
    /// `wl_pointer.button` and `wl_pointer.axis` go to whatever surface the
    /// pointer last *entered*, never to whatever is under it now. Without
    /// this, a press on a window that has just appeared under a resting
    /// pointer goes nowhere, or to the window it covers, and the first click
    /// after a lock lands in the window underneath.
    ///
    /// Two callers cover every change: [`State::apply`] (layout, map, close,
    /// outputs) and, for what only a client's own commit or destroy changes (a
    /// first buffer, an unmap, a popup, a layer or lock surface),
    /// [`State::flush_stale_pointer_focus`]. Sends nothing unless the hit test
    /// answers something else than the last motion delivered: a video
    /// repainting under the pointer is not told anything. Not user activity:
    /// no idle timer restarts and no hidden cursor returns.
    ///
    /// A surface that comes to the pointer gets `enter` alone. One that only
    /// moved under it gets `motion` if the user has moved on it since its
    /// `enter` (`pointer_hovered`), as a window dragged or resized by a key
    /// does; if not, the position waits for the next button, scroll or
    /// gesture ([`State::send_held_back_position`]), because a `motion` would
    /// read as the user's.
    ///
    /// A held button is left alone, as is a press on its way to a client: the
    /// implicit grab keeps the pointer on the pressed surface, and a motion
    /// sent to it because the view scrolled would read as a drag. The release
    /// calls this again. Other grabs decide for themselves what a motion does
    /// (a popup grab admits its own client's surfaces, a drag-and-drop follows
    /// what is drawn).
    ///
    /// Never call this from inside a pointer callback: it takes the pointer
    /// lock.
    pub(super) fn refresh_pointer_focus(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        if self.delivering_press {
            return;
        }
        // Asked once: with no grab, which is nearly always, neither of the
        // two grab checks below takes the pointer lock again.
        let grabbed = pointer.is_grabbed();
        if grabbed && button_holds(&pointer) {
            return;
        }
        let location = pointer.current_location();
        if grabbed && let Some(id) = self.floating_grab_window() {
            // A floating window's drag holds no client focus, and a motion that
            // moved nothing would still ask a resize for a size. Only one whose
            // window can no longer be dragged is moved, which ends it.
            let draggable = self.world.floating_geometry(id).is_some()
                && self
                    .window(id)
                    .is_some_and(|window| self.space.element_location(window).is_some());
            if !draggable {
                self.pointer_move_quietly(location.x, location.y);
            }
            return;
        }
        // A confinement holds while only a layer surface or a menu was drawn
        // over its window: the hit test would answer the cover, and a
        // confinement that does not find its surface gives the pointer up.
        if let Some(focus) = pointer.current_focus()
            && self.confinement_holds(&pointer, &focus, location)
        {
            return;
        }
        let under = self.surface_under(location);
        let focus = under.as_ref().map(|(focus, _)| focus);
        // The seat's focus is compared as well as the last hit: a grab that
        // ends without restoring it leaves it behind.
        if focus == self.pointer_under.as_ref().map(|(focus, _)| focus)
            && (grabbed || pointer.current_focus().as_ref() == focus)
        {
            if under == self.pointer_under {
                self.pointer_position_behind = false;
                return;
            }
            // It only moved. A surface the user is over is told; one that
            // came to the pointer waits for the user.
            if !self.pointer_hovered {
                self.pointer_position_behind = true;
                return;
            }
        }
        self.pointer_move_quietly(location.x, location.y);
    }

    /// Whether `focus` holds an active confinement and is still the window
    /// surface at `location`, whatever is drawn over it there short of
    /// another window: a layer surface, an X menu or its own window's menu.
    fn confinement_holds(
        &self,
        pointer: &PointerHandle<Self>,
        focus: &PointerFocus,
        location: Point<f64, Logical>,
    ) -> bool {
        let confined = with_pointer_constraint(focus.surface(), pointer, |constraint| {
            constraint.is_some_and(|constraint| {
                constraint.is_active() && matches!(&*constraint, PointerConstraint::Confined(_))
            })
        });
        confined
            && self
                .window_element_under(location)
                .is_some_and(|(window, origin)| {
                    let toplevel = WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE;
                    window
                        .surface_under(location - origin.to_f64(), toplevel)
                        .is_some_and(|(surface, _)| surface == *focus.surface())
                })
    }

    /// Sends the position [`State::refresh_pointer_focus`] held back, ahead of
    /// a button, scroll or gesture that lands where the surface is now. One
    /// flag test when nothing moved under the pointer. Not under a held
    /// button, which is still a press where it was made.
    pub(super) fn send_held_back_position(&mut self) {
        if !self.pointer_position_behind {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        if button_holds(&pointer) {
            return;
        }
        let location = pointer.current_location();
        self.pointer_move_quietly(location.x, location.y);
    }

    /// [`State::refresh_pointer_focus`], once, if what a client committed
    /// since the last time changed a tree's shape (`hit_shape.rs`: a repaint
    /// does not), or a surface was destroyed. Called after each dispatch of
    /// client requests -- after the bounding boxes the hit test reads are
    /// recomputed (`window_commit.rs`) -- and at the end of each loop
    /// iteration, for a commit that explicit sync held back until another
    /// source released it. Never per commit; one flag test and one length
    /// test when nothing happened.
    pub(super) fn flush_stale_pointer_focus(&mut self) {
        let mut stale = std::mem::take(&mut self.pointer_stale);
        for root in self.pointer_committed.drain(..) {
            // Every one, stale or not: each files its shape to compare next.
            stale |= hit_shape::changed(&root);
        }
        if stale {
            #[cfg(test)]
            {
                self.pointer_rechecks += 1;
            }
            self.refresh_pointer_focus();
        }
    }

    /// Moves the pointer by a relative delta, clamped to the union of every
    /// output's bounds (see [`State::clamp_to_output_union`]). `--tty`'s only
    /// source of pointer motion: unlike
    /// nested's host-forwarded motion (already absolute) or IPC's
    /// `pointer move X Y`, libinput reports relative dx/dy for a plain
    /// mouse, with no absolute position of its own -- this is what turns
    /// that into the same absolute `pointer_move` every other input source
    /// already uses. Kept backend-neutral like every other method here:
    /// nothing about it is `--tty`-specific, it just happens to be the one
    /// caller that needs it today.
    ///
    /// Two pairs, not one: `(dx, dy)` is the accelerated delta libinput
    /// reports (what the absolute position moves by, after clamping), and
    /// `(dx_unaccel, dy_unaccel)` is the pre-acceleration device delta --
    /// what `zwp_relative_pointer_v1.relative_motion` reports as the
    /// unaccelerated vector (see `relative_pointer.rs`). Passing the
    /// accelerated pair twice would label accelerated motion unaccelerated,
    /// which is exactly the misreport the protocol exists to let clients
    /// avoid.
    pub fn pointer_move_relative(&mut self, dx: f64, dy: f64, dx_unaccel: f64, dy_unaccel: f64) {
        self.announce_activity();
        self.note_pointer_activity();
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let current = pointer.current_location();
        let (x, y) = self.clamp_to_output_union(current.x + dx, current.y + dy);
        // The absolute core, not `pointer_move`: activity was already announced, and the
        // relative event must report the raw, unclipped deltas.
        self.move_absolute(
            x,
            y,
            Some((Point::from((dx, dy)), Point::from((dx_unaccel, dy_unaccel)))),
            true,
        );
    }

    pub fn pointer_button(&mut self, button: PointerButton, pressed: bool) {
        self.announce_activity();
        self.note_pointer_activity();
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        // Before the press picks a window: what moved under the pointer is
        // hit where it is now.
        self.send_held_back_position();
        if pressed {
            self.dismiss_launcher_on_outside_press();
            // Focusing what was pressed can scroll the view. The press is still
            // for what the user pressed, so pointer focus stays until it has
            // been delivered; the release catches up.
            self.delivering_press = true;
            self.focus_under_pointer();
            self.delivering_press = false;
        }
        let serial = SERIAL_COUNTER.next_serial();
        // After the focus change and before the press is delivered: a modifier press on
        // a floating window starts a drag whose grab swallows this press (see
        // `floating/grab.rs`).
        if pressed {
            self.begin_modifier_drag(&pointer, button, serial);
        }
        // Recorded against the surface the pointer last entered, which is who
        // `pointer.button` delivers to. Both press and release: clients choose which one
        // they mint an activation token from (GTK uses release).
        if let Some(client) = pointer
            .current_focus()
            .and_then(|focus| self.client_of(focus.surface()))
        {
            self.interaction_serials.record(serial, client);
        }
        let time = InputTime::from_millis(self.millis());
        let state = if pressed {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        };
        // Whether this release may end an implicit grab (see below).
        let held = !pressed && button_holds(&pointer);
        pointer.button(
            self,
            &ButtonEvent {
                button: button_code(button),
                state,
                serial,
                time,
            },
        );
        pointer.frame(self);
        // A click outside an open menu dismisses it inside the call above and leaves the
        // keyboard on the popup's root; settle now so focus policy stays in step.
        self.settle_popup_grab();
        // A release (or a second press) that ended a floating window's drag
        // did it inside the pointer lock; the arrangement catches up here.
        self.settle_floating_grab();
        // What changed under a held button: the implicit grab kept the pointer
        // on the pressed surface, and ends without saying where it is now. Only
        // where this release ended one: a lock drops the grab first and then
        // releases the virtual buttons to whoever still holds them.
        if held && !button_holds(&pointer) {
            self.refresh_pointer_focus();
        }
    }

    pub fn scroll(&mut self, dx: f64, dy: f64) {
        let time = InputTime::from_millis(self.millis());
        let frame = scroll_frame(
            time,
            Some(AxisSource::Wheel),
            injected_axis(dx),
            injected_axis(dy),
        );
        if let Some(frame) = frame {
            self.emit_scroll(frame);
        }
    }

    /// Emits one already-built scroll frame to whatever has pointer focus.
    /// Every scroll source (libinput, the nested host pointer, injected
    /// [`State::scroll`]) funnels through here, so there is exactly one
    /// place that decides the frame boundary: one frame per event.
    ///
    /// The frame is offered to the scroll binds first (see
    /// `scroll_binds.rs`): whatever a bind claims never reaches the client,
    /// and a scroll nothing claims goes on exactly as it came.
    pub(super) fn emit_scroll(&mut self, frame: AxisFrame) {
        self.emit_scroll_with(frame, true);
    }

    /// [`State::emit_scroll`], with the scroll binds on or off. A virtual
    /// pointer's scroll runs them only where `[virtual_input] binds` lets
    /// virtual input run binds at all (see `virtual_input.rs`).
    pub(super) fn emit_scroll_with(&mut self, frame: AxisFrame, binds: bool) {
        self.announce_activity();
        self.note_pointer_activity();
        let frame = if binds {
            match self.filter_scroll(frame) {
                Some(frame) => frame,
                None => return,
            }
        } else {
            frame
        };
        self.send_held_back_position();
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    /// Presses and releases a combination, holding its modifiers around it.
    ///
    /// *Exactly* the combination named, and nothing else: the key pressed is
    /// the one carrying `combo.key`'s keysym with nothing held, and the only
    /// modifiers held are the ones `combo` lists. A name this layout only
    /// carries further up (`exclam`, `at`, `A`) is refused rather than
    /// pressed, because the key carrying it types a *different* character
    /// when pressed bare -- `scoot msg key exclam` typed `1` for as long as
    /// it resolved names the way Smithay's `keycode_for_keysym` does, which
    /// takes the lowest keycode carrying a keysym at any level. Working out
    /// which modifiers a character needs is [`State::type_text`]'s job; this
    /// one does what it is told.
    ///
    /// If `combo` matches a keybinding, `key` runs it exactly as a real
    /// keypress would -- this doesn't bypass keybindings the way
    /// `Request::Action` does. That's deliberate: an agent using `press` is
    /// asking for input-level fidelity, and `Request::Action` already exists
    /// as the direct, binding-independent way to invoke a window-management
    /// action.
    ///
    /// Returns whichever [`VtSwitchOutcome`] any press in this sequence
    /// produced, if any. In practice only the *main* key's press can ever
    /// carry one: every `ChangeVt` binding is keyed on an `F1`..`F12` keysym
    /// (see `Keybindings::vt_switch_bindings`, the only place that
    /// constructs one -- `tty::init` only applies it),
    /// never on a modifier's own keysym (whichever hand it is on), so
    /// pressing one of this combo's modifiers on its own --
    /// the loop below -- structurally cannot match one, no matter what's
    /// configured in `[binds]`. Accumulated across *every* press below
    /// (via `Option::or`, so the first hit wins) rather than read from just
    /// the main key's call, so this stays correct even if that guarantee
    /// ever stopped holding, instead of silently depending on it. `ipc.rs`'s
    /// `Request::Key` handler uses the result to warn a caller whose only
    /// input/output is this IPC connection when a switch-away request just
    /// went out, since it may have just cost that connection the one
    /// channel that could switch the session back.
    pub fn press(&mut self, combo: &KeyCombo) -> Result<Option<VtSwitchOutcome>, String> {
        let (code, held) = self.resolve_combo(combo)?;
        let mut vt_switch = None;
        for &modifier in held.as_slice() {
            vt_switch = vt_switch.or(self.key(modifier, KeyState::Pressed).vt_switch);
        }
        vt_switch = vt_switch.or(self.key(code, KeyState::Pressed).vt_switch);
        self.key(code, KeyState::Released);
        for &modifier in held.as_slice().iter().rev() {
            self.key(modifier, KeyState::Released);
        }
        Ok(vt_switch)
    }

    /// The key [`State::press`] will press for `combo`, and the modifier
    /// keys to hold around it -- or why this layout can press neither.
    ///
    /// Resolved in one pass, before anything is pressed: these are pure
    /// lookups against the static keymap (no dependency on what's currently
    /// held), so doing it up front means a name this layout can't press is
    /// rejected before any key state changes, rather than after some
    /// modifiers are already down. Otherwise a failure partway through would
    /// leave a modifier (e.g. Super) permanently held at the seat level,
    /// silently corrupting every keypress after it.
    /// `pub(super)`: the global-shortcut integration tests resolve chords
    /// against the live keymap the same way, rather than hardcoding
    /// evdev codes that only hold for one layout.
    pub(super) fn resolve_combo(
        &mut self,
        combo: &KeyCombo,
    ) -> Result<(Keycode, HeldKeys), String> {
        let keysym =
            keysym_named(&combo.key).ok_or_else(|| format!("unknown key `{}`", combo.key))?;
        let keyboard = self
            .seat
            .get_keyboard()
            .ok_or_else(|| NO_KEYBOARD.to_owned())?;
        self.with_keymap(&keyboard, |keymap, layout| {
            let code = unmodified_key(keymap, layout, keysym, &combo.key)?;
            let mut held = HeldKeys::default();
            // One press per distinct modifier: a combo like `shift+shift+...+a` is legal and
            // would otherwise overrun `HeldKeys`' fixed buffer. Matched exhaustively so a new
            // modifier is a compile error, not an aliased bit.
            let mut seen = 0u8;
            // The probe walks the whole keymap, so it is built lazily and shared by every
            // modifier in the combo.
            let mut modifier_keys = None;
            for &modifier in &combo.modifiers {
                let bit = match modifier {
                    Modifier::Ctrl => 1 << 0,
                    Modifier::Shift => 1 << 1,
                    Modifier::Alt => 1 << 2,
                    Modifier::Super => 1 << 3,
                };
                if seen & bit != 0 {
                    continue;
                }
                seen |= bit;
                // Asked of the keymap, not a hard-coded `_L` keysym, so a layout that moved the
                // modifier still resolves.
                let code = modifiers::modifier_key(keymap, layout, &mut modifier_keys, modifier)
                    .ok_or_else(|| format!("no key for `{}` in this layout", modifier.name()))?;
                held.push(code);
            }
            Ok((code, held))
        })
    }

    /// The keycode [`State::press`] would press for `combo`, without pressing
    /// anything: what a test holds down across several `key` calls to prove
    /// a bind repeats (or does not). Test-only -- production callers go
    /// through `press`, which holds the modifiers around the press itself.
    #[cfg(test)]
    pub(crate) fn keycode_for_combo(&mut self, combo: &KeyCombo) -> Result<Keycode, String> {
        self.resolve_combo(combo).map(|(code, _)| code)
    }

    /// Types text by pressing whichever keys produce those characters, with
    /// whatever the active layout needs held down around each one -- Shift
    /// for `A` and `!`, AltGr for a German layout's `@`, nothing at all for
    /// the level-0 characters that make up most text.
    ///
    /// A character no single keypress produces -- `é` on a `de` layout, `~`
    /// on a Nordic one -- goes through a second path instead of failing: the
    /// dead-key sequence from the session-locale compose table (see the
    /// `compose` module), pressed as the two keypresses a person would
    /// type. What stays refused, loudly: a character with no sequence on the
    /// active layout (plain `us` has no dead keys, so `é` is still "no
    /// key"), one that lives on an inactive layout group, and one only a
    /// locking or latching modifier reaches.
    ///
    /// Errors on the first character the layout cannot produce, leaving
    /// everything before it typed. That is deliberate, and the same trade
    /// this function has always made: the alternative is resolving the whole
    /// string up front so it is all-or-nothing, which buys atomicity for a
    /// case an agent hits by mistyping a request, at the cost of a per-call
    /// buffer on the IPC path. Loud and partial beats silent and wrong,
    /// which is what this used to be: every shifted character came out as
    /// its unshifted twin, with no error at all.
    pub fn type_text(&mut self, text: &str) -> Result<(), String> {
        // Checked up front so "no keyboard" is not reported as `Untypable::NoKey`, which
        // would read like "this layout has no `é`".
        let keyboard = self
            .seat
            .get_keyboard()
            .ok_or_else(|| NO_KEYBOARD.to_owned())?;
        // Built by the first character that needs a modifier held, so lowercase text
        // never pays for the keymap walk.
        let mut modifier_keys = None;
        // The compose fallback's table, built on the first character the direct path
        // cannot type. `Some(None)` remembers there is no usable table, so untypable
        // characters fail fast instead of re-reading the locale each time.
        let mut composed: Option<Option<compose::SequenceMap>> = None;
        for character in text.chars() {
            let keysym = keysym_for_char(character);
            let direct = self.with_keymap(&keyboard, |keymap, layout| {
                modifiers::plan(keymap, layout, keysym, &mut modifier_keys)
            });
            // Both halves of a compose sequence are resolved before either is pressed, so
            // each character is all-or-nothing.
            let (first, second) = match direct {
                Ok(plan) => (plan, None),
                Err(reason) => {
                    match self.compose_plan(&keyboard, character, &mut composed, &mut modifier_keys)
                    {
                        Some((dead, base)) => (dead, Some(base)),
                        None => {
                            return Err(match reason {
                                Untypable::NoKey => {
                                    format!("no key for `{character}` in this layout")
                                }
                                Untypable::NoModifiers => format!(
                                    "`{character}` needs a modifier this layout only locks or latches"
                                ),
                            });
                        }
                    }
                }
            };
            // Each character is sent with only the modifiers its level needs, so a binding
            // fires only if one is really on that combination. Modifier presses are checked
            // too: Smithay updates xkb state before this filter, so a `shift+shift_l` bind
            // matches and would swallow the press the client needs. Warn when that happens.
            let mut intercepted = self.press_plan(&first);
            if let Some(second) = &second {
                intercepted |= self.press_plan(second);
            }
            if intercepted {
                tracing::warn!(%character, "a keybinding intercepted a character from type_text");
            }
        }
        Ok(())
    }

    /// Presses and releases one planned key with its modifiers held around
    /// it, answering whether a keybinding intercepted any of it. Split out
    /// of [`State::type_text`] so a composed character's two halves share
    /// the press/release shape with a direct character's one.
    fn press_plan(&mut self, plan: &KeyPlan) -> bool {
        let mut intercepted = false;
        for &code in plan.modifiers.as_slice() {
            intercepted |= self.key(code, KeyState::Pressed).intercepted;
        }
        intercepted |= self.key(plan.code, KeyState::Pressed).intercepted;
        self.key(plan.code, KeyState::Released);
        for &code in plan.modifiers.as_slice().iter().rev() {
            self.key(code, KeyState::Released);
        }
        intercepted
    }

    /// The dead-key sequence that types `character`, or `None` when the
    /// active layout has none (in which case the caller reports its direct
    /// refusal, still the honest answer).
    ///
    /// `composed` is the per-request cache described at its declaration:
    /// built once, on the first character that needs it, from the session
    /// locale's compose table over the active layout. `modifier_keys` is the
    /// shared probe cache both resolution paths plan through.
    fn compose_plan(
        &mut self,
        keyboard: &KeyboardHandle<Self>,
        character: char,
        composed: &mut Option<Option<compose::SequenceMap>>,
        modifier_keys: &mut Option<modifiers::ModifierKeys>,
    ) -> Option<(KeyPlan, KeyPlan)> {
        if composed.is_none() {
            *composed = Some(self.with_keymap(keyboard, |keymap, layout| {
                compose::table_from_session_locale()
                    .map(|table| compose::build_map(keymap, layout, &table))
            }));
        }
        let map = composed.as_ref()?.as_ref()?;
        self.with_keymap(keyboard, |keymap, layout| {
            compose::plan_sequence(keymap, layout, map, character, modifier_keys)
        })
    }

    /// Releases every key this seat believes held: what a keyboard that
    /// lost focus without delivering its releases needs (`--nested`'s host
    /// keyboard `leave` -- an Alt+Tab in the host keeps Alt's release on the
    /// host side). Without it the seat's modifier state stays held, which
    /// with `[floating] modifier` set to that key turns every click on a
    /// floating window into a drag. Each goes through [`State::key`], so a
    /// release a binding intercepted is still intercepted and the focused
    /// client sees the rest. Rare (a focus change), so the snapshot's
    /// allocation is fine.
    pub(super) fn release_held_keys(&mut self) {
        let held: Vec<Keycode> = self.held_keys.iter().copied().collect();
        for keycode in held {
            self.key(keycode, KeyState::Released);
        }
    }

    /// The seat's keyboard lost focus without its releases (`--nested`'s
    /// host keyboard `leave`): an open window switcher is cancelled, then
    /// every held key released. Cancelled first, because the releases go
    /// through [`State::key`], and the switcher's modifier coming up there
    /// would commit it: a switch the user never confirmed. A VT switch
    /// cancels for the same reason (`tty/mod.rs`).
    pub(super) fn keyboard_focus_lost(&mut self) {
        self.switcher_cancel();
        self.release_held_keys();
    }

    /// Presses the modifiers among `evdev` (a `wl_keyboard.enter`'s key
    /// array) that this seat does not believe held, so a modifier held as
    /// focus arrives counts. Modifiers only: pressing an ordinary held key
    /// would deliver a keystroke nobody typed. And without binding
    /// dispatch: a bind on a bare modifier (`Super_L`) must not fire.
    /// Matched by evdev code against the default layout the seat uses (see
    /// `nested_dispatch.rs`).
    pub(super) fn press_held_modifiers(&mut self, evdev: &[u32]) {
        // Ctrl, Shift, Alt and Meta, left and right.
        const MODIFIERS: [u32; 8] = [29, 97, 42, 54, 56, 100, 125, 126];
        for &code in evdev.iter().filter(|code| MODIFIERS.contains(code)) {
            let keycode = Keycode::new(code + 8);
            if !self.held_keys.contains(&keycode) {
                // No bindings: this re-states a key already down, it is not
                // a keystroke (see `key_with`).
                self.key_with(keycode, KeyState::Pressed, false);
            }
        }
    }

    /// `pub(super)` rather than private: `nested_dispatch.rs` forwards real
    /// host keyboard events through this exact same path IPC-injected key
    /// presses already use, rather than duplicating the `keyboard.input`
    /// call.
    pub(super) fn key(&mut self, keycode: Keycode, state: KeyState) -> KeyOutcome {
        self.key_with(keycode, state, true)
    }

    /// [`State::key`], with keybinding dispatch on (`bindings`) or off. Off
    /// is for a press that re-states a key already down rather than a
    /// keystroke (`press_held_modifiers`): a `Super_L = "spawn ..."`
    /// launcher bind must not fire because focus came back with Super held.
    fn key_with(&mut self, keycode: Keycode, state: KeyState, bindings: bool) -> KeyOutcome {
        // Announced before the keyboard check, not after: a key event with
        // no keyboard on the seat reaches no client, but it is still a
        // user at the machine rather than an idle one.
        self.announce_activity();
        let Some(keyboard) = self.seat.get_keyboard() else {
            return KeyOutcome::default();
        };
        let serial = SERIAL_COUNTER.next_serial();
        // Read before the filter runs: a keybinding can move focus, and this key's
        // serial must not follow it.
        let recipient = keyboard.current_focus().and_then(|focus| {
            focus
                .wl_surface()
                .and_then(|surface| self.client_of(&surface))
        });
        let transition = self.note_held(keycode, state);
        let time = InputTime::from_millis(self.millis());
        let outcome = keyboard
            .input::<KeyOutcome, _>(self, keycode, state, serial, time, |data, mods, handle| {
                match state {
                    KeyState::Pressed if !bindings => FilterResult::Forward,
                    KeyState::Pressed => {
                        // The unshifted (level 0) symbol: see the module
                        // comment on `keybindings` for why this, not
                        // `modified_sym()`.
                        let Some(&keysym) = handle.raw_syms().first() else {
                            return FilterResult::Forward;
                        };
                        let mods: super::keybindings::Modifiers = mods.into();
                        // An open window switcher takes its keys first and swallows press and release;
                        // any other key cancels it and carries on (see `switcher.rs`).
                        if data.switcher.cycle.is_open()
                            && let Some(key) = data.switcher_key(keysym, mods)
                        {
                            data.suppressed_keys.insert(keycode);
                            // A held Tab steps at the keyboard's repeat
                            // rate, whatever the bind's flags: the
                            // switcher's own behavior, not an opt-in.
                            if let super::switcher::CycleKey::Step(direction) = key
                                && data.switcher.cycle.is_open()
                            {
                                data.arm_bind_repeat(
                                    keycode,
                                    Bound::Shell(super::switcher::step_action(direction)),
                                    false,
                                    Instant::now(),
                                );
                            }
                            return FilterResult::Intercept(KeyOutcome {
                                intercepted: true,
                                vt_switch: None,
                            });
                        }
                        let Some((bound, flags)) = data.keybindings.match_key(keysym, mods) else {
                            // Portal global shortcuts fire only after compositor binds miss, so those always
                            // win, and never while locked. Smithay absorbs key repeat before this filter, so
                            // only the first press emits `Activated`.
                            if !data.global_shortcuts.is_empty()
                                && !data.session_lock.is_locked()
                                && let Some(hit) = data.global_shortcuts.match_key(keysym, mods)
                                && !data.global_shadowed(mods, keysym)
                            {
                                let (app_id, shortcut_id) =
                                    (hit.app_id.clone(), hit.shortcut_id.clone());
                                data.global_suppressed
                                    .insert(keycode, (app_id.clone(), shortcut_id.clone()));
                                let timestamp_ms = data.millis();
                                data.emit_shortcut_activated(app_id, shortcut_id, timestamp_ms);
                                return FilterResult::Intercept(KeyOutcome {
                                    intercepted: true,
                                    vt_switch: None,
                                });
                            }
                            return FilterResult::Forward;
                        };
                        // While locked, keybindings must not fire; the key is forwarded instead, before
                        // `suppressed_keys`, so its release is forwarded too. Three exceptions: `ChangeVt`,
                        // the recovery path when a lock client wedges, `spawn` binds flagged
                        // `allow_when_locked` (volume, brightness, media), re-checked in `act_bind`, and
                        // `lock` while the locker is gone (its red screen), which starts the configured
                        // locker to take the lock over. Anything more, like a terminal, would bypass the lock.
                        if data.session_lock.is_locked() {
                            let allowed = match &bound {
                                Bound::ChangeVt(_) => true,
                                Bound::Action(action) => {
                                    flags.allow_when_locked && matches!(action, Action::Spawn(_))
                                }
                                Bound::Shell(ShellAction::Lock) => data.session_lock.abandoned(),
                                // The switcher never runs behind a lock.
                                Bound::Shell(_) => false,
                            };
                            if !allowed {
                                return FilterResult::Forward;
                            }
                        }
                        // So the matching release is intercepted too, rather than reaching whatever
                        // gains focus meanwhile as a lone release.
                        data.suppressed_keys.insert(keycode);
                        let vt_switch = match bound {
                            Bound::Action(action) => {
                                // A flagged bind re-fires while held at the keyboard's repeat rate; `quit` and
                                // `close` never repeat (see `bind_action_repeats`). The clone is paid only for a
                                // bind that repeats.
                                if flags.repeat && bind_action_repeats(&action) {
                                    data.act_bind(action.clone(), flags.allow_when_locked);
                                    data.arm_bind_repeat(
                                        keycode,
                                        Bound::Action(action),
                                        flags.allow_when_locked,
                                        Instant::now(),
                                    );
                                } else {
                                    data.act_bind(action, flags.allow_when_locked);
                                }
                                None
                            }
                            Bound::ChangeVt(vt) => Some(data.change_vt(vt)),
                            Bound::Shell(action) => {
                                data.run_shell_bind(action, mods);
                                // A switcher step that left a cycle open repeats while its key is held.
                                if super::switcher::is_step(action) && data.switcher.cycle.is_open()
                                {
                                    data.arm_bind_repeat(
                                        keycode,
                                        Bound::Shell(action),
                                        false,
                                        Instant::now(),
                                    );
                                }
                                None
                            }
                        };
                        FilterResult::Intercept(KeyOutcome {
                            intercepted: true,
                            vt_switch,
                        })
                    }
                    KeyState::Released => {
                        // The key this repeat belongs to came up; releases of other keys leave it alone.
                        data.cancel_bind_repeat_for(keycode);
                        if data.suppressed_keys.remove(&keycode) {
                            FilterResult::Intercept(KeyOutcome {
                                intercepted: true,
                                vt_switch: None,
                            })
                        } else if !data.global_suppressed.is_empty()
                            && let Some((app_id, shortcut_id)) =
                                data.global_suppressed.remove(&keycode)
                        {
                            // A global shortcut's press intercepted this keycode, so its release is too, even
                            // across a focus change, and reported as `Deactivated` for the identity filed at
                            // press time.
                            let timestamp_ms = data.millis();
                            data.emit_shortcut_deactivated(app_id, shortcut_id, timestamp_ms);
                            FilterResult::Intercept(KeyOutcome {
                                intercepted: true,
                                vt_switch: None,
                            })
                        } else {
                            FilterResult::Forward
                        }
                    }
                }
            })
            .unwrap_or_default();
        // The serial is recorded after the call, below, and only for a key actually
        // delivered: an intercepted key never reached the focused client, and recording
        // it would file a guessable serial under its name. Press and release both count
        // (see `interaction.rs`).
        //
        // The layout check is here too: a group toggle changes xkb state even when the
        // key is intercepted, and this catches every input path.
        self.check_keyboard_layout();
        // After `input`, so the seat's modifier state includes this key; the switcher
        // commits once its bind's modifiers are all up.
        if self.switcher.cycle.is_open() {
            let modifiers = keyboard.modifier_state();
            self.switcher_check_release(&modifiers);
        }
        if transition
            && !outcome.intercepted
            && let Some(client) = recipient
        {
            self.interaction_serials.record(serial, client);
        }
        outcome
    }

    /// Tracks this keycode's held state, answering whether the event actually
    /// changes it -- which is what decides whether Smithay delivers it at all.
    ///
    /// A mirror of the pinned rev's `KbdInternal::key_input`, which absorbs a
    /// press of a key already held and a release of a key it has no record of,
    /// returning `None` from `KeyboardHandle::input` *before* the filter and
    /// before forwarding. That `None` is indistinguishable from "the filter
    /// said forward", so [`KeyOutcome`] alone cannot tell a delivered key from
    /// an absorbed one, and neither can `pressed_keys()` (it clones a
    /// `HashSet` per call, which this path must not do). Both absorbed cases
    /// are reachable here: a lone release arrives under `--nested` for an
    /// ordinary key held as the keyboard entered scoot's window
    /// (`nested_dispatch` re-states only the modifiers of `enter`'s held-key
    /// array, see `press_held_modifiers`), and under `--tty` when a press
    /// lands while the session is paused.
    ///
    /// Invariant, same as [`State::suppressed_keys`]: this stays in step with
    /// Smithay's own set only because [`State::key`] (through `key_with`) is
    /// the one caller of
    /// `KeyboardHandle::input` in this compositor. Virtual keyboards feed
    /// the same seat through `KeyboardHandle::input_from_source` instead
    /// (see `virtual_input.rs`) -- under per-device auxiliary sources, so
    /// Smithay tracks their held state separately and this mirror (which
    /// covers the physical `MAIN` source) stays exact. Anything else that
    /// ever feeds the seat keyboard another way (`input_forward`,
    /// `release_source`) must update this too, or a real key will be
    /// mistaken for an absorbed one.
    ///
    /// [`State::suppressed_keys`]: super::State::suppressed_keys
    fn note_held(&mut self, keycode: Keycode, state: KeyState) -> bool {
        match state {
            KeyState::Pressed => self.held_keys.insert(keycode),
            KeyState::Released => self.held_keys.remove(&keycode),
        }
    }

    /// Runs `read` against the seat keyboard's keymap and the layout (xkb
    /// group) currently in effect.
    ///
    /// Everything read through here is static keymap data, not live keyboard
    /// state: the answer is "what does this layout say", not "what is held
    /// right now". The active *layout* is the one exception, and it is read
    /// here rather than passed in precisely so every question about the
    /// keymap is asked of the same group -- the group the client will decode
    /// the resulting keypress in.
    ///
    /// The single place the raw keymap is borrowed, so the reasoning for
    /// that lives here once rather than at each call site.
    fn with_keymap<T>(
        &mut self,
        keyboard: &KeyboardHandle<Self>,
        // `FnMut`, not `FnOnce`, only because Smithay's `with_xkb_state`
        // asks for one; every caller here is run exactly once.
        mut read: impl FnMut(&xkb::Keymap, xkb::LayoutIndex) -> T,
    ) -> T {
        keyboard.with_xkb_state(self, |context| {
            let xkb = context.xkb().lock().expect("xkb state");
            let layout = xkb.active_layout().0;
            // SAFETY: the pinned Smithay rev's contract on `Xkb::keymap` is
            // that no ref-count on the keymap may outlive the `Xkb`. This
            // borrow is confined to the call below: `read` returns an owned
            // value that borrows nothing from the keymap, and the scratch
            // `xkb::State` `modifiers::plan` may build from it is dropped
            // before this closure returns. The keymap is only read, and the
            // keyboard's own state is left untouched (nothing here reports
            // `mods_changed`, so Smithay has nothing to broadcast on the way
            // out).
            let keymap = unsafe { xkb.keymap() };
            read(keymap, layout)
        })
    }

    /// The seat keyboard's currently effective layout (xkb group) index, or
    /// `None` with no keyboard on the seat.
    ///
    /// The index half of [`Self::keyboard_layout`]: this one allocates
    /// nothing, so the per-key change check can call it on every keypress
    /// without touching the allocator.
    fn keyboard_layout_index(&mut self) -> Option<xkb::LayoutIndex> {
        let keyboard = self.seat.get_keyboard()?;
        Some(self.with_keymap(&keyboard, |_, layout| layout))
    }

    /// The seat keyboard's currently effective layout: its xkb group index
    /// and the keymap's name for it. `None` with no keyboard on the seat.
    ///
    /// Read live off the keymap every time -- `last_keyboard_layout` is a
    /// change detector, not a cache, so this is what the `keyboard` query
    /// answers with. The same group `msg type` resolves in (see
    /// `with_keymap`), which is the whole point: an agent reads off which
    /// layout its next `type` will produce.
    pub(super) fn keyboard_layout(&mut self) -> Option<KeyboardLayout> {
        let keyboard = self.seat.get_keyboard()?;
        Some(
            self.with_keymap(&keyboard, |keymap, layout| KeyboardLayout {
                name: keymap.layout_get_name(layout).to_owned(),
                index: layout,
            }),
        )
    }

    /// Re-reads the live group into `last_keyboard_layout` without
    /// emitting -- what `Request::Subscribe` does on the way in, so the
    /// per-key check's skipped reads while unsubscribed cannot report the
    /// unsubscribed interval as one change later.
    pub(super) fn refresh_keyboard_layout(&mut self) {
        if let Some(current) = self.keyboard_layout() {
            self.last_keyboard_layout = current.index;
        }
    }

    /// Emits a `keyboard_changed` event if this key moved the effective
    /// layout (xkb group), and records the new group either way.
    ///
    /// Called after every `keyboard.input` in [`State::key_with`] -- the one
    /// funnel every keyboard source reaches -- so a group toggle is caught
    /// whichever key carried it. At most one event per key, and none when
    /// the group did not move: typing on one layout sends nothing, which is
    /// what "coalesced" means here (a toggle is a deliberate keypress, not
    /// a per-frame occurrence, so there is no batch to collapse).
    ///
    /// Costs nothing with no subscribers: the first check is one short walk
    /// of the subscriber list, and the keymap is not read at all -- not
    /// even the index. With an output-only subscriber list the same walk
    /// finds no keyboard kind among them. `Request::Subscribe` refreshes
    /// the recorded group, so skipping the read while unsubscribed cannot
    /// report the unsubscribed interval as one change later.
    pub(super) fn check_keyboard_layout(&mut self) {
        if !self
            .subscribers
            .iter()
            .any(|subscriber| subscriber.wants(scoot_ipc::EventKind::Keyboard))
        {
            return;
        }
        let Some(index) = self.keyboard_layout_index() else {
            return;
        };
        if index == self.last_keyboard_layout {
            return;
        }
        self.last_keyboard_layout = index;
        if let Some(current) = self.keyboard_layout() {
            debug_assert_eq!(current.index, index, "no key ran between the two reads");
            self.emit_keyboard_changed(current);
        }
    }

    /// Clicking focuses what is under the pointer, which the core then tracks.
    ///
    /// Walks the same front-to-back order `surface_under` does, because
    /// "what did the user click" has exactly one answer and it is whatever is
    /// drawn on top. Two rules come out of that:
    ///
    /// - A click on a layer-shell surface never moves *window* focus. The
    ///   window under a bar is not what the user clicked, and activating it
    ///   would move the focus ring for a click that never reached a window.
    /// - A click is also how keyboard focus leaves an `on_demand` layer
    ///   surface again -- on a window, on a bar that doesn't want keys, or on
    ///   bare desktop. The one thing it cannot do is take the keyboard off an
    ///   `exclusive` surface, which by protocol keeps it until it unmaps;
    ///   `layer_keyboard_focus` answers that before `clicked_layer` is ever
    ///   consulted, so nothing here has to special-case it. A `scootlaunch`
    ///   panel (or scootnotify's notification center) is the one exception, and it is not this function that makes
    ///   it: `dismiss_launcher_on_outside_press` runs just before and asks
    ///   the panel to close, after which the unmap hands the keyboard back.
    fn focus_under_pointer(&mut self) {
        // While locked, window focus must not move behind the lock screen, and the lock
        // surface already holds the keyboard.
        if self.session_lock.is_locked() {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let location = pointer.current_location();
        if let Some(layer) = self.layer_under(&layer_shell::ABOVE_WINDOWS, location) {
            self.click_layer(&layer);
            return;
        }
        // A click in an override-redirect X window -- a menu item, a
        // drop-down entry -- focuses nothing: the window is not a window
        // scoot manages, and the click must not reach the one beneath it.
        #[cfg(feature = "xwayland")]
        if self.x11_unmanaged_under(location).is_some() {
            return;
        }
        // The same output-confined search the pointer focus uses (see
        // `output_clip.rs`): a click lands on what is drawn under it, never
        // on another output's window overhanging this one.
        if let Some(window) = self.window_element_under(location).map(|(w, _)| w.clone()) {
            let found = self
                .windows
                .iter()
                .find(|(_, candidate)| **candidate == window)
                .map(|(&id, _)| id);
            if let Some(id) = found {
                self.clicked_layer = None;
                // Ends in `apply()`, and so in `refresh_keyboard_focus()`,
                // which is what hands the keyboard back to this window even
                // when it was already the focused one.
                self.act(Action::FocusWindowId(id));
                return;
            }
            // An unknown `Space` element is still a click on a window, not the desktop:
            // leave focus as it was.
            return;
        }
        if let Some(layer) = self.layer_under(&layer_shell::BELOW_WINDOWS, location) {
            self.click_layer(&layer);
            return;
        }
        // Bare desktop: nothing to focus, but clicking it is a legitimate way
        // to dismiss an `on_demand` layer surface.
        self.clicked_layer = None;
        self.refresh_keyboard_focus();
    }
}

/// Clamps a pointer target to the union of every output's logical geometry
/// (milestone 19, phase D).
///
/// The union, not the output under the pointer: the milestone's focus
/// decision is that the pointer position picks the output, and a clamp to
/// the output the pointer is already on would make that unreachable --
/// relative motion past the first output's edge would clamp back onto it,
/// trapping the pointer on one screen forever. The union lets motion cross
/// onto the next output, and the existing focus derivation then applies
/// there unchanged.
///
/// The union is a bounding box, not a union of pixels: with uneven outputs
/// it contains dead zones over no output, where the pointer may rest and
/// where [`State::output_under`] misses exactly as an off-output absolute
/// move does. Bounds are half-open like [`State::output_under`]'s, so the
/// seam pixel between two adjacent outputs belongs to the one on its
/// right/below and the far edge clamps to `right - 1`.
///
/// Logical, not physical: the pointer lives in logical coordinates
/// (`pointer_move`, the core and every surface all use them), while
/// `current_mode()` is the physical framebuffer size. Clamping against the
/// physical size at a scale != 1 lets the pointer be driven past the last
/// logical pixel. [`State::space`]'s geometries are the same logical
/// rectangles the core lays out in (see [`logical_size`], which agrees with
/// them by construction), so the clamp can never disagree with what is on
/// screen.
///
/// Costs one geometry lookup per output -- on the per-motion hot path, but
/// a linear scan over a handful of outputs against the hit test,
/// constraint resolution and socket writes every motion already pays (see
/// `move_absolute`'s measured ranges). A single output takes the old
/// per-extent clamp exactly (see below), so one-output sessions neither
/// behave nor measure differently.
///
/// [`State::space`]: super::State::space
impl State {
    fn clamp_to_output_union(&self, x: f64, y: f64) -> (f64, f64) {
        if self.outputs.len() == 1 {
            // Fast path for one output: shifted by the remembered `primary_origin` with no
            // `Space` lookup, keeping the hot relative-motion path cheap.
            let (width, height) = self.outputs.primary().map(logical_size).unwrap_or((0, 0));
            let (origin_x, origin_y) = self.primary_origin;
            return (
                clamp_to_extent(x - f64::from(origin_x), width) + f64::from(origin_x),
                clamp_to_extent(y - f64::from(origin_y), height) + f64::from(origin_y),
            );
        }
        let Some(union) = self.output_union() else {
            return (0.0, 0.0);
        };
        let (left, top) = (union.loc.x, union.loc.y);
        (
            clamp_to_extent(x - f64::from(left), union.size.w) + f64::from(left),
            clamp_to_extent(y - f64::from(top), union.size.h) + f64::from(top),
        )
    }

    /// The bounding box of every output's logical geometry -- the desktop's
    /// extent, which relative motion is clamped into and absolute devices
    /// (tablets, vfkit's digitizer) are mapped across. `None` before any
    /// output exists. Uneven outputs leave dead zones inside the box, which
    /// is the documented clamp shape (see [`State::clamp_to_output_union`]).
    ///
    /// Saturating: the sum is config-derived, not client-derived, and a
    /// saturated edge merely stacks two outputs rather than wrapping one into
    /// negative coordinates (same reasoning as `add_output`'s). No
    /// allocation: one pass over at most `MAX_OUTPUTS` outputs.
    pub(super) fn output_union(&self) -> Option<Rectangle<i32, Logical>> {
        let mut bounds: Option<(i32, i32, i32, i32)> = None;
        for output in self.outputs.iter() {
            let Some(geometry) = self.space.output_geometry(output) else {
                continue;
            };
            let right = geometry.loc.x.saturating_add(geometry.size.w);
            let bottom = geometry.loc.y.saturating_add(geometry.size.h);
            bounds = Some(match bounds {
                Some((left, top, right_edge, bottom_edge)) => (
                    left.min(geometry.loc.x),
                    top.min(geometry.loc.y),
                    right_edge.max(right),
                    bottom_edge.max(bottom),
                ),
                None => (geometry.loc.x, geometry.loc.y, right, bottom),
            });
        }
        bounds.map(|(left, top, right, bottom)| {
            Rectangle::new(
                (left, top).into(),
                (right.saturating_sub(left), bottom.saturating_sub(top)).into(),
            )
        })
    }
}

/// Clamps a coordinate to `[0, extent)`, `extent` being a dimension in
/// logical pixels (so `extent == 0` -- no output yet -- clamps everything to
/// `0`, same as the pointer starting at the origin before any output exists).
/// Logical, not physical: see [`State::clamp_to_output_union`] on why the two
/// differ once an output scale is set.
/// Pulled out of `pointer_move_relative` so it's testable without a live
/// seat, same rationale as `first_free` in `nested/buffers.rs`.
///
/// [`State::clamp_to_output_union`]: super::State::clamp_to_output_union
fn clamp_to_extent(value: f64, extent: i32) -> f64 {
    value.clamp(0.0, (extent - 1).max(0) as f64)
}

/// The Linux `BTN_*` code Wayland carries for a button (`pub(super)` for
/// the floating grab, which ends on its own button's release).
pub(super) fn button_code(button: PointerButton) -> u32 {
    match button {
        PointerButton::Left => BTN_LEFT,
        PointerButton::Right => BTN_RIGHT,
        PointerButton::Middle => BTN_MIDDLE,
        PointerButton::Back => BTN_BACK,
        PointerButton::Forward => BTN_FORWARD,
    }
}

/// The key [`State::press`] may press for a name, or the message explaining
/// why this layout has none it may press.
///
/// The refusal is the point. `press` holds only the modifiers its caller
/// named, so a keysym that lives above the unmodified level has no honest
/// answer here: the key carrying it types something else when pressed bare,
/// and guessing which modifiers to add would be `type_text`'s job done
/// badly. `at` on a German layout isn't even expressible as a combo -- its
/// modifier is AltGr, which `Modifier` has no name for -- which is why the
/// message points at `type` rather than promising a spelling that works.
fn unmodified_key(
    keymap: &xkb::Keymap,
    layout: xkb::LayoutIndex,
    keysym: Keysym,
    name: &str,
) -> Result<Keycode, String> {
    match modifiers::named_key(keymap, layout, keysym) {
        NamedKey::Unmodified(code) => Ok(code),
        NamedKey::OnlyModified => Err(format!(
            "`{name}` is not on this layout's unmodified level, and `key` holds only the \
             modifiers you name, so pressing it would type a different character; name the \
             unmodified key and its modifiers instead (`shift+1`, not `exclam`), or use `type`, \
             which works the modifiers out from the layout"
        )),
        NamedKey::Absent => Err(format!("no key for `{name}` in this layout")),
    }
}

/// Maps a character to the keysym that types it. `xkb::utf32_to_keysym` only
/// covers printable Latin-1 and a table of extra graphic Unicode mappings, so
/// C0 controls like `\n` fall through it entirely -- not to `Return`, to
/// nothing, which used to make `type_text("ls\n")` error out on the newline
/// and silently drop the rest of the string. Handle the controls a caller
/// would plausibly send before falling back to the general mapping.
fn keysym_for_char(character: char) -> Keysym {
    match character {
        '\n' | '\r' => Keysym::Return,
        '\t' => Keysym::Tab,
        _ => xkb::utf32_to_keysym(character as u32),
    }
}

/// `pub(super)`: also used by `config.rs` to resolve a `[binds]` combo's key
/// name.
pub(super) fn keysym_named(name: &str) -> Option<Keysym> {
    let exact = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
    let keysym = if exact.raw() == 0 {
        xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE)
    } else {
        exact
    };
    (keysym.raw() != 0).then_some(keysym)
}
