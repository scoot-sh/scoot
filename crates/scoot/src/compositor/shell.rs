//! Keeping Wayland and the core in step: events in, arrangement out.

use scoot_core::{Action, Effect, Event, Rect, Size, SizeHints, WindowId, WindowInfo};
use smithay::desktop::{Window, WindowSurface};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::utils::SERIAL_COUNTER;
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::xdg::SurfaceCachedState;
use smithay::wayland::shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData};

use super::State;
use super::fullscreen::{LayoutState, set_layout_states};
use super::keyboard_focus::KeyboardFocus;
use super::output_clip;
use super::show_keymap::{
    FALLBACK_TERMINAL, XDG_TERMINAL_EXEC, program_on_path, show_keymap_command,
};

#[cfg(test)]
mod tests;

impl State {
    /// Registers a new toplevel with the core, which decides where it goes.
    ///
    /// Refused, and its client disconnected, past the client's live-toplevel
    /// cap (see `toplevel_cap.rs`): the window then reaches neither the core
    /// nor any other list.
    pub fn add_window(&mut self, surface: ToplevelSurface) {
        self.next_id += 1;
        let id = WindowId(self.next_id);
        if !self.claim_toplevel(&surface, id) {
            return;
        }
        self.windows.insert(id, Window::new_wayland_window(surface));
        // Its first commit decides whether it floats (see `floating.rs`).
        // Only an xdg window's: an X window decides at its map request (see
        // `xwayland/manage.rs`) and never waits here.
        self.awaiting_map.push(id);
        // An xdg window always takes focus when it opens -- the rule
        // `activation.rs` documents; the X focus gate is the one place that
        // passes `false`.
        self.open_window(id, true);
        self.apply();
    }

    /// Tells the core -- and both foreign-toplevel lists -- about a window
    /// already in `self.windows`: the half of opening a window shared by an
    /// xdg toplevel (`add_window`) and a managed X window
    /// (`xwayland/manage.rs`). Leaves the `apply()` to the caller, which may
    /// have more to tell the core first.
    pub(super) fn open_window(&mut self, id: WindowId, focus: bool) {
        let info = self.info_of(id);
        // Before the core hears about it, though nothing depends on the order:
        // these are the other two lists of windows scoot publishes (see
        // `foreign_toplevel.rs` for `ext-foreign-toplevel-list-v1` and
        // `foreign_toplevel_management.rs` for the wlr protocol every
        // Quickshell-based shell actually binds), and both cover the same
        // lifetime as this one -- from here to `remove_window`, not from first
        // buffer to last. Announced together so the two can never disagree
        // about when a window came into existence.
        self.open_foreign_toplevel(id, &info);
        self.open_wlr_toplevel(id, &info);
        // Into the focus history at the back; one that opens focused moves
        // to the front in `set_focus` (see `switcher.rs`).
        self.switcher_window_opened(id);
        // The pointer's output, falling back to the primary when the pointer
        // names no output (or, before any output exists, to nothing -- the
        // core parks the window until one appears). The milestone-19 focus
        // doctrine: the pointer position picks the output. With one output
        // this reads as the first id either way, which is what the
        // single-output session has always filed.
        let output = self
            .pointer_output()
            .and_then(|output| self.outputs.id_of(&output))
            .or_else(|| self.outputs.primary_id());
        self.world.handle_event(Event::WindowOpened {
            id,
            info,
            output,
            focus,
        });
    }

    pub fn remove_window(&mut self, id: WindowId) {
        // Releases both caps' claims first, so each count follows its
        // window on every path here -- an xdg destroy, a disconnect, an X
        // window's death (which holds only the X claim), an X refusal
        // (which holds neither). Both releases are idempotent by their
        // owner maps.
        self.toplevel_cap.release(&id);
        #[cfg(feature = "xwayland")]
        self.x11_toplevel_cap.release(&id);
        // A drag of this window ends now rather than at the next motion; the
        // `apply()` below is the one it asks for.
        if self.floating_grab_window() == Some(id) {
            self.end_floating_grab();
        }
        // A close snaps: there is no close fade (see
        // [`super::animation::Fade`] for why a retained window draws nothing
        // against a real client). The opening fade (if any) goes with the
        // window, and so does its slide: both are pruned by id on the next
        // `update_slides`.
        if let Some(window) = self.windows.remove(&id) {
            self.space.unmap_elem(&window);
            output_clip::unstamp(&window);
        }
        self.decoration_bound.remove(&id);
        self.awaiting_map.retain(|&w| w != id);
        // Paired with `add_window`'s announcements: these send `closed` to
        // every client watching either list, so a taskbar drops the entry.
        // Before the focus is cleared below, so nothing tries to publish an
        // activation change for a window that has just been closed.
        self.close_foreign_toplevel(id);
        self.close_wlr_toplevel(id);
        if self.focus == Some(id) {
            self.focus = None;
            self.focus_generation = self.focus_generation.wrapping_add(1);
        }
        // Out of the focus history and any open switcher, before the
        // `apply()` below refocuses: the switcher never names a window
        // that is gone.
        self.switcher_window_closed(id);
        self.world.handle_event(Event::WindowClosed { id });
        self.apply();
    }

    /// Re-reads a window's app id, title, minimum size and parent.
    ///
    /// Called only from `XdgShellHandler`'s `title_changed`/`app_id_changed`/
    /// `parent_changed`, which the pinned Smithay rev raises only when the
    /// value really changed
    /// -- and each foreign-toplevel publish compares once more against what
    /// its own handles were last sent, so only the field that moved goes out
    /// with the `done` that closes it.
    pub fn refresh_window(&mut self, id: WindowId) {
        let info = self.info_of(id);
        // Before `info` moves into the event below.
        self.publish_foreign_toplevel(id, &info);
        self.publish_wlr_toplevel(id, &info);
        self.world.handle_event(Event::WindowChanged { id, info });
        self.apply();
    }

    /// Tells the core what size a window actually took, so it can learn the
    /// minimums of windows that refuse to shrink.
    ///
    /// Paired against the size of the configure this commit *answers* -- the
    /// one the client acked before making it (Smithay's committed state) --
    /// not the latest one sent. The two differ for every commit a client
    /// makes between a configure going out and its ack, and a client drawing
    /// at 60fps makes one routinely: leaving fullscreen sends the tiled size
    /// while the client's next frame is still the whole output's, and pairing
    /// that frame with the new, smaller request read it as a refusal to
    /// shrink -- a learned minimum near the output's width, and a column that
    /// never came back to its size. The same race shrank any column that a
    /// width change narrowed faster than the client acked.
    ///
    /// No frame is reported when the answered configure carried the
    /// `fullscreen` or `maximized` state (a frame sized for the whole output
    /// -- or the usable area -- says nothing about the tiled minimum; the
    /// core ignores those too, and skipping here also skips the event), or
    /// -- for a tiled window -- named no size (there is nothing to compare
    /// against).
    ///
    /// A floating window's frames are reported whatever it was asked for
    /// (usually nothing: it chooses its own size), with a zero `requested`
    /// when it was asked for none: it is placed at the size it drew, which
    /// the core takes from `actual` and never learns a minimum from.
    ///
    /// Returns whether the frame changed the arrangement -- a raised learned
    /// minimum, or a moved floating window -- as [`World::handle_event`]
    /// answers. The caller ([`State::flush_window_commits`]) applies once
    /// for the whole dispatch when any frame did; nothing here applies
    /// itself, so a floating video committing every frame at the same size
    /// costs no relayout.
    pub fn observe_frame(&mut self, id: WindowId) -> bool {
        let Some(window) = self.window(id) else {
            return false;
        };
        #[cfg(feature = "xwayland")]
        if window.x11_surface().is_some() {
            return self.observe_x11_frame(id);
        }
        let Some(toplevel) = window.toplevel() else {
            return false;
        };
        let answered = toplevel.with_committed_state(|state| {
            state.map(|state| {
                (
                    state.size,
                    state.states.contains(xdg_toplevel::State::Fullscreen),
                    state.states.contains(xdg_toplevel::State::Maximized),
                )
            })
        });
        let floating = self.world.floating_size(id);
        let requested = match answered {
            Some((Some(requested), false, false)) => Size::new(requested.w, requested.h),
            Some((None, false, false)) if floating.is_some() => Size::default(),
            _ => return false,
        };
        let size = window.geometry().size;
        self.world.handle_event(Event::FrameObserved {
            id,
            requested,
            actual: Size::new(size.w, size.h),
        })
    }

    /// Rebuilds a toplevel's pending configure state from where the layout
    /// has it, for the initial configure that answers a (re-)map. Called
    /// wherever that configure can go out first: `send_initial_configure`,
    /// and `discard_fullscreen_if_unmapped`, whose relayout sends it for a
    /// window that unmapped while fullscreen.
    ///
    /// Smithay throws away everything pending when a toplevel unmaps (a null
    /// buffer): size, states, decoration mode -- xdg-shell says the surface
    /// returns to its state right after `get_toplevel`. The window keeps its
    /// slot, its focus and its column in the layout, but nothing re-arranges
    /// on a re-map, so without this the configure answering it would carry
    /// no size (the client picks its own), no tiled states (so `foot`
    /// rounds that size to whole cells), no `activated`, and -- because the
    /// decoration mode is re-sent with every initial configure -- `ClientSide`
    /// in place of the `ServerSide` scoot chose, telling the client to draw
    /// its own titlebar.
    ///
    /// On a first map every value here is already pending (`add_window`'s
    /// `apply()`, and the decoration handlers), so this changes nothing
    /// there. The size is only set for a visible placement or a floating one:
    /// a hidden tiled one may be a window stacked behind a fullscreen
    /// sibling, whose placement is the sibling's frame -- not a size to
    /// configure it to (see `answer_fullscreen_request`) -- and the next
    /// `apply()` that shows it sizes it anyway. A floating window's
    /// `requested` is its size either way (usually none: it chooses). The decoration mode is restored only under
    /// `prefer_no_csd`: without it scoot does what the client asked, and an
    /// unmapped client's earlier request is gone with the rest of its state.
    ///
    /// Runs once per (re-)map, so the full arrangement it reads is no
    /// per-frame cost.
    pub(super) fn restore_layout_state(&self, id: WindowId) {
        let Some(toplevel) = self.window(id).and_then(Window::toplevel) else {
            return;
        };
        let arrangement = self.world.arrange();
        let placement = arrangement.get(id);
        let focused = self.focus == Some(id);
        let server_side = self.appearance.prefer_no_csd;
        toplevel.with_pending_state(|state| {
            if let Some(placement) = placement {
                // A floating placement's size is right whether or not it
                // shows (see `apply()`).
                if placement.visible || placement.floating {
                    state.size = placement.requested.map(|size| (size.w, size.h).into());
                }
                set_layout_states(state, LayoutState::of(placement));
            }
            if focused {
                state.states.set(xdg_toplevel::State::Activated);
            }
            if server_side {
                state.decoration_mode = Some(Mode::ServerSide);
            }
        });
    }

    /// Runs a window-management action: the one path every *requested*
    /// action goes through, whichever of the three asked for it (a
    /// keybinding, an IPC `action` request, or an `ext-workspace-v1` client
    /// activating a workspace).
    ///
    /// Which is why the session-lock gate is here as well as at each of
    /// those: `Spawn` would put a new client's window on a locked screen,
    /// `Quit` would tear the session down, `Close` would reach a window the
    /// user cannot see, and every layout action would rearrange a session
    /// behind the lock screen. Each caller still has its own check where it
    /// needs to *report* the refusal (`ipc.rs` answers an error;
    /// `input.rs::key` forwards the keystroke to the lock client instead of
    /// swallowing it), and this is the backstop that makes a caller added
    /// later safe by default rather than by remembering.
    ///
    /// Deliberately *not* a gate on the compositor's own window lifecycle:
    /// `add_window`/`remove_window`/`refresh_window` drive the core directly
    /// through `handle_event`, never through here, so a client mapping or
    /// closing a window while locked is still tracked (it is simply not
    /// drawn) and the session is intact when it unlocks.
    ///
    /// Reports whether every spawn the action produced was accepted by
    /// [`State::spawn`] -- vacuously `true` for actions that spawn nothing,
    /// `false` when locked (nothing ran). Only the config-reload delta
    /// reads it, to keep a failed spawn pending for the next reload; every
    /// other caller ignores it.
    pub fn act(&mut self, action: Action) -> bool {
        if self.session_lock.is_locked() {
            tracing::debug!(?action, "ignoring an action: the session is locked");
            return false;
        }
        self.run_action(action)
    }

    /// The keybinding path into [`State::act`]: runs `action`, honoring a
    /// bind's `allow_when_locked` while the session is locked. An opted-in
    /// `spawn` fires (volume, brightness, media keys from the lock screen);
    /// everything else refuses exactly as `act` does. The shape check is
    /// here rather than trusted from the flag, so a non-`spawn` action can
    /// never reach this path's locked half no matter which table looked it
    /// up -- and `act` itself stays the backstop that refuses everything
    /// while locked for every other caller (IPC, ext-workspace, tests
    /// driving actions directly).
    ///
    /// Safe to run a spawn under lock: spawning only forks the
    /// config-pinned command (the key path looked the bind up in the
    /// session's own table, so a locked session can never be made to
    /// launch anything but the opted-in commands), and the `apply()` it
    /// ends in re-derives keyboard and pointer focus onto the lock surface
    /// (see `refresh_keyboard_focus` and `surface_under`), never onto a
    /// window the user cannot see. See `bind_repeat.rs` for why IPC stays
    /// refused while this path fires.
    pub fn act_bind(&mut self, action: Action, allow_when_locked: bool) -> bool {
        if self.session_lock.is_locked()
            && !(allow_when_locked && matches!(action, Action::Spawn(_)))
        {
            tracing::debug!(
                ?action,
                "ignoring a keybinding action: the session is locked"
            );
            return false;
        }
        self.run_action(action)
    }

    /// Runs an action's effects and re-derives the arrangement: the shared
    /// body of [`State::act`] past its lock gate and [`State::act_bind`]
    /// past its own.
    fn run_action(&mut self, action: Action) -> bool {
        let mut accepted = true;
        for effect in self.world.handle_action(action) {
            match effect {
                Effect::Close(id) => self.close_window(id),
                // `&=`, not `&&=`: every entry must be attempted even after
                // an earlier one failed, so a bad program mid-list cannot
                // stop the entries after it.
                Effect::Spawn(command) => accepted &= self.spawn(&command),
                Effect::ShowKeymap => accepted &= self.show_keymap(),
                Effect::Quit => self.loop_signal.stop(),
            }
        }
        self.apply();
        accepted
    }

    /// Opens the live keymap in a terminal: the command built at fire time
    /// from the live table (see `show_keymap`), spawned like any other.
    ///
    /// The one case that runs nothing: no `xdg-terminal-exec` on `PATH`, no
    /// usable `Super+Return` spawn to derive a terminal from, and no
    /// fallback terminal either. Then one warning names everything that was
    /// tried, rather than the empty terminal a bare failed spawn would show
    /// (or nothing at all, which is what a failed spawn outside a terminal
    /// looks like). A derived terminal that is simply absent (rebound to a
    /// terminal that is not installed) still goes through `spawn`, whose own
    /// warning names the command that failed.
    fn show_keymap(&mut self) -> bool {
        let has_xdg = program_on_path(XDG_TERMINAL_EXEC);
        let command = show_keymap_command(&self.keybindings, has_xdg);
        if !has_xdg
            && command
                .first()
                .is_some_and(|program| program == FALLBACK_TERMINAL)
            && !program_on_path(FALLBACK_TERMINAL)
        {
            let derived = super::show_keymap::super_return_terminal(&self.keybindings)
                .map(|argv| argv.join(" "))
                .unwrap_or_else(|| "no terminal spawn on Super+Return".to_owned());
            tracing::warn!(
                "show-keymap: no terminal to open the keymap in (no {XDG_TERMINAL_EXEC} \
                 on PATH, Super+Return runs `{derived}`, and no {FALLBACK_TERMINAL} on \
                 PATH as the fallback); doing nothing"
            );
            return false;
        }
        self.spawn(&command)
    }

    /// Pushes the core's arrangement onto the windows: position, size, focus.
    pub fn apply(&mut self) {
        // What a floating grab's resync asks for is exactly this.
        self.floating_grab_resync = false;
        // Before the arrangement is read: an X window floated by the toggle
        // needs a size the core would otherwise wait for a frame to learn.
        #[cfg(feature = "xwayland")]
        self.size_undrawn_x11_floats();
        let arrangement = self.world.arrange();
        // Slides track targets, never pixels: before the space remaps, the
        // space still holds the old targets, so a move starts from what is
        // on screen. Disabled or locked snaps (clears). Input hit-testing,
        // focus and `scoot msg windows` keep reading the targets below.
        let locked = self.session_lock.is_locked();
        self.update_slides(&arrangement, std::time::Instant::now(), locked);
        for placement in &arrangement.placements {
            let Some(window) = self.windows.get(&placement.id).cloned() else {
                continue;
            };
            // An X window's whole configure, visible or not: its fullscreen
            // property follows the core either way, and it is configured
            // only where it is shown (see `xwayland/manage.rs`).
            #[cfg(feature = "xwayland")]
            if let Some(x11) = window.x11_surface() {
                super::xwayland::manage::configure_x11(x11, placement, self.x11_scale());
            }
            // A swipe in progress also keeps the columns it has scrolled out
            // of view mapped (see `gesture.rs`); one empty-list test when none.
            if placement.visible || self.gestures.reveals(placement) {
                self.space
                    .map_element(window.clone(), (placement.rect.x, placement.rect.y), false);
                // Beside the position, from the same placement: what the hit
                // test filters by (see `output_clip.rs`), so the two cannot
                // describe different arrangements.
                output_clip::stamp(&window, placement.output);
            } else {
                self.space.unmap_elem(&window);
                output_clip::unstamp(&window);
                // Invisible tiled windows are not configured here at all;
                // `fullscreen.rs` answers the one that asked while invisible.
                // A floating one is: one that has not drawn yet is invisible
                // precisely because it is waiting for this configure (see
                // `floating.rs`).
                if !placement.floating {
                    continue;
                }
            }
            if let Some(toplevel) = window.toplevel() {
                // The size and the layout states in one configure, so a
                // client entering fullscreen is never told the output's size
                // without being told why (or leaving it, its tiled size while
                // still flagged fullscreen), and a window floating is told it
                // chooses its own size in the configure that stops calling it
                // tiled.
                toplevel.with_pending_state(|state| {
                    state.size = placement.requested.map(|size| (size.w, size.h).into());
                    set_layout_states(state, LayoutState::of(placement));
                });
                toplevel.send_pending_configure();
            }
        }
        self.set_focus(arrangement.focused);
        // The one place cross-output moves reach `wlr-foreign-toplevel-management-v1`:
        // every event and action that can move a window ends here, so diffing
        // the arrangement just published against what each handle was last
        // told sends `output_leave` + `output_enter` for exactly the windows
        // that changed screens -- and nothing for the ones that didn't.
        self.refresh_wlr_output_membership(&arrangement);
        // ...and the scale a window is told, from the same arrangement: a
        // window that changed outputs is re-told its new output's scale (see
        // `output_scale.rs`). Only while the outputs disagree on a scale --
        // one `bool` read otherwise, which is every session without
        // `[[outputs]]` entries.
        if self.mixed_scales {
            self.refresh_window_scales(&arrangement);
        }
        // ...and its `fullscreen` state bit, from the same arrangement: every
        // way a window's fullscreen can change (its own request, a taskbar,
        // the bind, a move or focus change that ends it) ends in this call.
        self.refresh_wlr_fullscreen(&arrangement);
        // ...and its `maximized` state bit, from the same arrangement: every
        // way a window's maximized can change ends in this call too.
        self.refresh_wlr_maximized(&arrangement);
        // The one place workspace changes reach `ext-workspace-v1` clients:
        // every event and action that can add, drop or switch a workspace
        // ends here (see `ext_workspace.rs`). Costs one snapshot compare per
        // output when nothing about the workspaces changed, which is the
        // common case, and no allocation either way.
        self.refresh_workspaces();
        // ...and the active strips, for `columns` subscribers (a bar's
        // minimap): one subscriber-list walk without one (see
        // `ipc/columns.rs`).
        self.refresh_column_snapshots();
        // Last, once the space holds the new arrangement: a change in what
        // covers an output, or in what floats on it, moves what the pointer
        // is over. Both are asked every time (each remembers its own state),
        // and the pointer is re-derived at most once.
        let floating_moved = self.refresh_floating_cover(&arrangement);
        let cover_moved = self.refresh_fullscreen_cover();
        if floating_moved || cover_moved {
            self.refresh_pointer_focus();
        }
        // What covers an output may have changed (or the pointer's output
        // may have): re-derive the cursor hide, which arms over a new cover
        // and disarms off an old one. Cheap while the feature is off.
        self.update_cursor_hide(std::time::Instant::now());
        // Last, once every placement above is published: a parent that moved
        // (or an output/usable area that changed) re-constrains the reactive
        // popups hanging off it -- see `popup_reconstrain.rs`. Here rather
        // than at each caller so layout actions, resizes, output add/remove
        // and layer commits all reach it, and after the deferred commit
        // flush's own `apply()` for the same reason: the target walk reads
        // where the parent is, never mid-batch. Gated on any popup being
        // open, so the common path pays one length check.
        self.reconstrain_reactive_popups();
        self.request_render();
    }

    /// Moves *window* focus -- activation, and with it the focus ring -- and
    /// then re-derives who actually gets the keys.
    ///
    /// The two are no longer the same question, and the second half runs
    /// unconditionally for a reason worth spelling out: clicking away from an
    /// `on_demand` layer surface onto the window that was already focused
    /// arrives here with `focus` unchanged, and that unconditional refresh is
    /// the only thing that takes the keyboard back off the layer surface.
    fn set_focus(&mut self, focus: Option<WindowId>) {
        if self.focus != focus {
            self.focus = focus;
            self.focus_generation = self.focus_generation.wrapping_add(1);
            // The focus history's one writer of recency: every way window
            // focus moves (a bind, a click, IPC, activation, a taskbar, a
            // close refocusing, a switcher commit) ends here. A move to no
            // window leaves the history as it was.
            if let Some(id) = focus {
                self.switcher_focused(id);
            }
            for (id, window) in &self.windows {
                window.set_activated(Some(*id) == focus);
                if let Some(toplevel) = window.toplevel() {
                    toplevel.send_pending_configure();
                }
            }
            // The X stacking order follows focus too, so what the X server
            // believes is on top -- which its own pointer and grab logic,
            // and `_NET_CLIENT_LIST_STACKING`, go by -- is the window the
            // user is using.
            #[cfg(feature = "xwayland")]
            self.raise_focused_x11();
            // The third reader of the same `focus`, alongside `set_activated`
            // above and the focus ring the render path draws from
            // `State::focus`: `wlr-foreign-toplevel-management-v1`'s
            // `activated` state bit (see
            // `foreign_toplevel_management.rs`). Deliberately re-derived from
            // `self.focus` there rather than handed the two ids that moved --
            // `remove_window` writes that field directly without coming
            // through here, so the field is the only thing always current.
            // Sends nothing for the windows whose bit did not move, which is
            // every window but at most two.
            self.refresh_wlr_activation();
        }
        self.refresh_keyboard_focus();
    }

    /// Hands the keyboard to whatever should have it: a lock surface if the
    /// session is locked, otherwise a layer surface if the layer-shell policy
    /// says so (see `layer_shell.rs`), otherwise the focused window's
    /// toplevel, otherwise nobody.
    ///
    /// The lock branch is a replacement for the rest, not a first entry in
    /// it: while the session is locked, "nobody" is a correct answer and a
    /// window or a layer surface never is (see `session_lock.rs`).
    ///
    /// An active `xdg_popup.grab` is the one thing that can override the
    /// answer below, because Smithay's `PopupKeyboardGrab` ignores a
    /// `set_focus` while it is live. That is intended for a window and for a
    /// click-focused layer surface -- a menu is meant to hold the keyboard
    /// -- and unacceptable for the two cases handled here explicitly: a lock
    /// screen would never receive the password, and a launcher would never
    /// receive a keystroke. Both dismiss the grab outright rather than
    /// quietly losing to it; see `popup.rs` for the whole precedence order
    /// and why dismissal (not just unsetting the seat grab) is the right
    /// verb.
    ///
    /// Safe to call as often as anything might have changed. Smithay's own
    /// `set_focus` compares against the current focus and does nothing when
    /// it matches, so a redundant call costs a serial and two locks rather
    /// than a spurious `leave`/`enter` pair to two clients.
    ///
    /// Callers must not be holding a layer-map guard: this takes one (via
    /// `layer_keyboard_focus`) and then re-enters Smithay through
    /// `set_focus`. See `layer_shell.rs`'s guard-discipline note.
    pub(super) fn refresh_keyboard_focus(&mut self) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        self.forget_dead_clicked_layer();
        let surface = if self.session_lock.is_locked() {
            // Not a layer surface, whatever the layer map says -- so the
            // gate `commit_layer_surface` reads must say so too, or a bar
            // committing while locked would re-derive focus for nothing.
            self.keyboard_on_layer = false;
            self.dismiss_popup_grab();
            self.lock_keyboard_focus().map(KeyboardFocus::Surface)
        } else {
            // Owned, so the layer-map guard is already gone by the time
            // `dismiss_popup_grab` re-enters Smithay -- see this module's
            // guard-discipline note in `layer_shell.rs`.
            let layer = self.layer_keyboard_focus();
            self.keyboard_on_layer = layer.is_some();
            // An `exclusive` surface pre-empts a grab -- unless the grab is
            // its own menu (see `popup.rs`): the launcher that opened the
            // dropdown does not dismiss it. The root comes from the held
            // grab's own start data, since no grab request is in hand here;
            // a grab rooted anywhere else is still dismissed.
            let pre_empted = match &layer {
                Some(found) if found.exclusive => !self.popup_grab_rooted_on(&found.surface),
                _ => false,
            };
            if pre_empted {
                self.dismiss_popup_grab();
            }
            layer
                .map(|found| KeyboardFocus::Surface(found.surface))
                .or_else(|| self.window_keyboard_focus())
        };
        let serial = SERIAL_COUNTER.next_serial();
        // The keyboard half of the popup-grab history (`popup.rs`): when
        // this `set_focus` below actually delivers an `enter`, that serial
        // is what a toolkit passes to `xdg_popup.grab` if the menu was
        // opened without a newer button or key event. Recorded under the
        // entered client, like everything else in `interaction_serials`.
        //
        // Two guards, each load-bearing:
        // - the focus must really move. A redundant derivation mints a
        //   serial but sends nothing, and filing it would put a serial the
        //   client never saw under its name -- guessable from the one it
        //   did see, which is exactly the hole the client half of each
        //   entry exists to close.
        // - no popup grab may be live. Smithay's `PopupKeyboardGrab`
        //   swallows a `set_focus` while it holds the seat, so nothing is
        //   delivered -- and the install path in `popup.rs` deliberately
        //   sets focus to the popup with the *grab's own* serial, which must
        //   never be filed as fresh evidence for the grabbing client.
        //   (`has_ended` without a preceding `cleanup` can over-report a
        //   grab as live; that only skips recording, the safe direction.)
        //   An input-method grab, by contrast, forwards `set_focus`, so an
        //   enter delivered through one is recorded normally.
        //
        // Costs one seat lock and a surface-handle clone per focus
        // derivation -- not per event or per frame, so no hot-path concern.
        if self.popup_grab.as_ref().is_none_or(|grab| grab.has_ended())
            && keyboard.current_focus().as_ref() != surface.as_ref()
            && let Some(entered) = surface.as_ref().and_then(WaylandFocus::wl_surface)
            && let Some(client) = self.client_of(&entered)
        {
            self.interaction_serials.record_focus(serial, client);
        }
        // A move to a surface bumps `focus_generation` in `focus_changed`;
        // a move to nothing is not reported there by Smithay, so here.
        if surface.is_none() && keyboard.current_focus().is_some() {
            self.focus_generation = self.focus_generation.wrapping_add(1);
        }
        keyboard.set_focus(self, surface, serial);
    }

    /// The keyboard focus the focused *window* takes, if any: its toplevel's
    /// surface. Only `refresh_keyboard_focus` asks, once per derivation.
    ///
    /// An X window's focus is its `X11Surface` with the surface XWayland
    /// associated -- see `keyboard_focus.rs` -- and so exists only once it
    /// *has* one: a window focused before XWayland paired it gets the
    /// keyboard when the pairing lands (`xwayland/manage.rs`). One that says
    /// it takes no keyboard input at all (ICCCM's `None` input model: no
    /// `WM_HINTS` input flag and no `WM_TAKE_FOCUS`) gets none: Smithay's
    /// target would set no X focus for it and still forward keys to its
    /// surface, i.e. to whatever X window holds the X focus instead.
    fn window_keyboard_focus(&self) -> Option<KeyboardFocus> {
        let window = self.focus.and_then(|id| self.windows.get(&id))?;
        if let Some(toplevel) = window.toplevel() {
            return Some(KeyboardFocus::Surface(toplevel.wl_surface().clone()));
        }
        #[cfg(feature = "xwayland")]
        if let Some(x11) = window.x11_surface() {
            use smithay::xwayland::xwm::WmInputModel;
            if x11.input_model() == WmInputModel::None {
                return None;
            }
            return x11.wl_surface().map(|surface| KeyboardFocus::X11 {
                window: x11.clone(),
                surface,
            });
        }
        None
    }

    /// Asks a window to close: `xdg_toplevel.close`, or for an X window
    /// `WM_DELETE_WINDOW` (Smithay destroys the window outright when the
    /// client does not speak that protocol). Unknown ids are ignored. The
    /// one close path, so `Effect::Close` and a taskbar's close cannot
    /// disagree about what closing an X window means.
    pub(super) fn close_window(&self, id: WindowId) {
        let Some(window) = self.window(id) else {
            return;
        };
        match window.underlying_surface() {
            WindowSurface::Wayland(toplevel) => toplevel.send_close(),
            #[cfg(feature = "xwayland")]
            WindowSurface::X11(x11) => {
                if let Err(error) = x11.close() {
                    tracing::debug!(?id, %error, "could not ask an X11 window to close");
                }
            }
        }
    }

    /// Raises the focused window in the X server's stacking order, when it
    /// is an X window. Once per focus change.
    #[cfg(feature = "xwayland")]
    fn raise_focused_x11(&mut self) {
        let Some(x11) = self
            .focus
            .and_then(|id| self.windows.get(&id))
            .and_then(Window::x11_surface)
            .cloned()
        else {
            return;
        };
        if let Some(wm) = self.xwm.as_mut()
            && let Err(error) = wm.raise_window(&x11)
        {
            tracing::debug!(xid = x11.window_id(), %error, "could not raise an X11 window");
        }
    }

    pub(super) fn info_of(&self, id: WindowId) -> WindowInfo {
        #[cfg(feature = "xwayland")]
        if let Some(x11) = self.window(id).and_then(Window::x11_surface) {
            return self.x11_info(x11);
        }
        let Some(toplevel) = self.window(id).and_then(Window::toplevel) else {
            return WindowInfo::default();
        };
        // Computed before the `with_states` closure rather than inside it:
        // that guard is a plain non-reentrant mutex (see `cursor.rs`'s
        // hotspot lookup for the same rule), and there is no reason to hold
        // it while walking the core's outputs.
        //
        // The gap read here is already `Config::validated`'s (`World::new`
        // runs it), so it is in `0..=Config::MAX_GAP` and `Rect::inset`'s
        // `2 * gap` cannot overflow.
        let limit = hint_limit(
            self.world.usable_areas().into_iter(),
            self.world.config().gap,
        );
        let (info, parent) = with_states(toplevel.wl_surface(), |states| {
            let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() else {
                return (WindowInfo::default(), None);
            };
            let attributes = data.lock().expect("toplevel attributes");
            let mut limits = states.cached_state.get::<SurfaceCachedState>();
            let (min, max) = (limits.current().min_size, limits.current().max_size);
            (
                WindowInfo {
                    app_id: attributes.app_id.clone().unwrap_or_default(),
                    title: attributes.title.clone().unwrap_or_default(),
                    hints: SizeHints {
                        min: clamp_hint(Size::new(min.w, min.h), limit),
                        // A maximum only ever shrinks what a floating resize
                        // asks for, so it needs no upper bound; a negative
                        // one is none.
                        max: Size::new(max.w.max(0), max.h.max(0)),
                    },
                    parent: None,
                },
                attributes.parent.clone(),
            )
        });
        // Outside the `with_states` guard, like the limit above: there is no
        // reason to hold it while walking every window. A parent this
        // compositor does not know as a window is no parent.
        WindowInfo {
            parent: parent.and_then(|surface| self.id_of(&surface)),
            ..info
        }
    }
}

/// The largest minimum size a client's own `min_size` may declare, per axis:
/// the usable area (an output's area, minus anything a layer-shell surface
/// reserved, inset by the layout gap) of the largest output the core knows
/// about.
///
/// `xdg_toplevel.set_min_size` takes two raw, unvalidated `i32`s -- the
/// pinned Smithay rev stores them verbatim in `SurfaceCachedState`
/// (`handlers/surface/toplevel.rs`: `toplevel_data.min_size = (width,
/// height).into()`, no range check) -- so without this, a client can put
/// `i32::MAX` into `WindowState::min()` and from there into
/// `layout::column_width`'s `width.max(min)`, i.e. into a column that wide.
/// Two unchecked `i32` adds downstream of that overflow on it, both proven by
/// deliberately disabling this clamp and watching the tests below fail
/// (debug builds panic; release wraps):
///
/// - `scoot_core`'s own `World::place_workspace`, `x + width` in the
///   on-screen test -- reached first, during `arrange`, before any rendering;
/// - `decorations::ring_rects`'s `rect.w + 2 * width`, whose wrapped result
///   `clip` happens to discard in release.
///
/// This is the same bound `scoot_core`'s `learn_from_frame` already applies
/// to a *learned* minimum, with one deliberate difference: that one caps to
/// the usable area of the output the window is on, and this takes the largest
/// of every output instead. Nothing in `World`'s public surface says which
/// output a given window is on, and `info_of` runs for a brand-new toplevel
/// before it has been placed on one at all -- so a bound no tighter than any
/// single output's is the honest version: it can never wrongly shrink a hint
/// a window could legitimately fill its own screen with. With the one output
/// this compositor creates today the two bounds are identical.
///
/// The other end of the chain is the CLI: `--width`/`--height` are refused
/// past 65535 (`cli::MAX_OUTPUT_DIMENSION`, the most DRM itself can report
/// for a mode axis), so the largest area that can reach this limit is
/// 65535x65535 -- 131070 a side at the `[output] scale` floor of 0.5 -- and
/// the limit is at most that per axis. That is what keeps this clamp a real
/// bound rather than the ~2x10^9 no-op a flag-spelled output used to make it.
///
/// With no outputs at all the limit is zero, which drops the hint entirely.
/// That is unreachable (`headless::init` adds the output before the event
/// loop starts, and `State::remove_output` refuses to remove the last one),
/// and were it reached the consequence is a hint lost until the client's next
/// `app_id`/`title` change re-reads it -- not a bad size: a window the core
/// has no output for is `unplaced`, so it is neither arranged nor rendered.
pub(super) fn hint_limit(areas: impl Iterator<Item = Rect>, gap: i32) -> Size {
    areas.fold(Size::new(0, 0), |limit, area| {
        let usable = area.inset(gap);
        Size::new(limit.w.max(usable.w), limit.h.max(usable.h))
    })
}

/// Caps a client-declared minimum size to `limit`, and to zero from below
/// (`set_min_size` accepts negatives too, and a negative minimum is not a
/// minimum).
pub(super) fn clamp_hint(min: Size, limit: Size) -> Size {
    // Deliberately not `i32::clamp`, which panics when its own `min > max`:
    // `hint_limit` cannot return a negative limit today, but a clamp with a
    // panic in it is not worth the symmetry inside a compositor.
    Size::new(min.w.max(0).min(limit.w), min.h.max(0).min(limit.h))
}
