//! Seat reconnect: a scoot-side second chance after the seat daemon loses
//! the VT-switch-back master race.
//!
//! Background: on a VT switch back, seatd re-acquires DRM master for the
//! session with exactly one `SET_MASTER` and never retries. If it loses the
//! race with the previous VT's owner, the client keeps a master-less fd for
//! the rest of the session: `reactivate` fails, the probe diagnoses
//! vacant-but-untakeable (`EACCES`), and every output reports `live: false`.
//! A same-client re-open cannot fix that -- seatd hands back the *same*
//! master-less file (see
//! `https://linear.app/yackey-labs/issue/YAC-849`). What
//! can fix it is a *new* seat client: dropping the seat connection frees
//! seatd's per-client entry, so a fresh connect-plus-open is first-to-open
//! and seatd-as-root takes vacant master while handing the fd over.
//!
//! That is what this module does, once per `ActivateSession`, but only on
//! the vacant diagnosis. Proven live on the Asahi M2 (greeter-on-tty1 case
//! and no-greeter case, plus a root control): every lost race in the matrix
//! recovered, with the input gap measured in the tens of milliseconds --
//! see the ticket for the numbers.
//!
//! Shape of one attempt (all inside an event-loop idle, never a spin):
//! drop the heads first (teardown-first: the old pools' framebuffers would
//! fail the new `DrmDevice`'s snapshot -- the parent ticket measured
//! `MODE_OBJ_GETPROPERTIES` `EINVAL` on our own dumb framebuffer), drop the
//! seat connection (removing the session notifier closes it, which frees
//! seatd's entry), connect fresh, open the same node, rebuild the device
//! and its heads, re-init libinput on the new session, rewire the loop,
//! re-bind the existing outputs, and prove master synchronously
//! (`pause` + `activate` runs `reset_state`'s atomic commit -- the same
//! commit the normal path proves with) before reporting `live: true`.
//! Anything that fails short of a built device falls back to rebuilding
//! the heads on the *old* device -- or, when the old device itself drives
//! nothing any more (every display unplugged while switched away), to
//! keeping the old wiring dark with no heads at all: today's `live: false`
//! with a working keyboard and future retries, never a stranded session
//! and never a process exit. Only a dead seat itself (the fresh connect
//! failing, which dooms the old connection too) exits, through the same
//! supervisor-restarts-into-a-fresh-session contract as any other seat
//! loss.
//!
//! Both tiers rebuild through the same shape. On the CPU tier the heads
//! carry dumb pools and surfaces; on the GPU tier they carry a
//! `DrmCompositor` each, and the fresh build carries a renderer per head
//! that is handed to the output's existing render backend through
//! `Backend::replace_scanout` -- never a new output, never a mixed tier.
//! A fresh device that comes up on the other tier than the session runs is
//! not a recovery but a tier switch, so it restores the old device instead.
//! In-flight flips need no refuse-and-retry here: the pause path already
//! discarded the CPU tier's numbers and drained the GPU tier's queue in
//! `reactivate` before this idle runs, the old DRM registration is removed
//! before the old backend drops (so no late completion can settle a new
//! head early), and a `DrmCompositor` queues behind a pending flip rather
//! than refusing it -- dropping one with frames queued releases its client
//! buffers unwaited, exactly like the pause path does.
//!
//! Hard edges, as the ticket pins them: held-vs-vacant discrimination
//! unchanged (this acts only on `LostVacant`); privileged self-recovery
//! untouched (it never reaches here); `live: false` until the synchronous
//! proof passes; one attempt per `ActivateSession`, event-driven via an
//! idle, never a spin; input re-initialised on the new session with the
//! swap gap measured and logged; no allocation on any per-frame path
//! (everything here runs once per VT switch, on the calloop thread).

use std::time::Instant;

use scoot_core::OutputId;
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::session::Session;
use smithay::backend::session::libseat::{LibSeatSession, LibSeatSessionNotifier};
use smithay::reexports::drm::control::Device as ControlDevice;
use smithay::reexports::drm::control::connector;
use smithay::reexports::input::Libinput;

use super::hotplug;
use super::stale_vblanks::StaleVblanks;
use super::swap_bind;
use super::{Reactivation, State, Tty};
use crate::cli::RendererKind;
use crate::compositor::output_config::ModeRequests;

/// Whether `outcome` earns a reconnect attempt right now. Only the vacant
/// shape does: held master belongs to a live session (reconnecting would
/// abandon a device that is rightfully busy), and every other failure is
/// something a fresh fd cannot fix. One attempt per `ActivateSession`,
/// event-driven, never a spin: each activation arms at most one idle (see
/// `arm`), and each idle runs exactly one attempt.
pub(super) fn should_attempt(outcome: Reactivation) -> bool {
    matches!(outcome, Reactivation::LostVacant)
}

/// Arms this activation's one reconnect attempt: an event-loop idle that
/// runs `run` once dispatch settles. Called with every non-recovered
/// activation diagnosis, not just the vacant one: the first vacant
/// activation arms the idle and snapshots its diagnosis, and a later
/// activation before the idle runs overwrites the snapshot without
/// arming a second idle -- so a queued idle never acts on a superseded
/// diagnosis (see `run`'s re-check). Called with the vacant diagnosis
/// already established; re-checks nothing itself.
pub(super) fn arm(state: &mut State, outcome: Reactivation) {
    let Some(tty) = state.tty.as_mut() else {
        return;
    };
    if let Some(stored) = tty.reconnect_armed.as_mut() {
        // Already armed: record the latest diagnosis so `run` can stand
        // down on a superseded one. No second idle: exactly one attempt
        // per arming window, event-driven, never a spin.
        *stored = outcome;
        return;
    }
    if !should_attempt(outcome) {
        return;
    }
    tty.reconnect_armed = Some(outcome);
    tracing::info!(
        "seat reconnect armed: the seat daemon lost the master race on a vacant device; \
         trying one fresh seat client"
    );
    state.loop_handle.insert_idle(run);
}

/// Whether a queued attempt may still proceed: the diagnosis it armed on
/// must still be the vacant one, the session must not have recovered
/// under it, and the session must not have been switched away again
/// meanwhile. A pure predicate so the N1/N2 skip rules are pinned by
/// headless tests -- the fd half needs real seat hardware, this half
/// must not rot silently.
fn should_proceed(diagnosis: Reactivation, active: bool, session_paused: bool) -> bool {
    diagnosis == Reactivation::LostVacant && !active && !session_paused
}

/// One armed attempt. See the module doc for the shape; each numbered step
/// below names its fallback, so a reader can check that no failure leaves
/// the session worse than today's `live: false`.
fn run(state: &mut State) {
    let started = Instant::now();
    // The attempt is spent whatever happens below: taking first means an
    // early return cannot leave a stale arm behind, and a second activation
    // arms its own attempt afterwards.
    let wanted = state.renderer;
    let Some(tty) = state.tty.as_mut() else {
        return;
    };
    let Some(diagnosis) = tty.reconnect_armed.take() else {
        return;
    };
    // `should_proceed` is the single gate; the branches below only name the reason.
    if !should_proceed(diagnosis, tty.active, tty.session_paused) {
        if diagnosis != Reactivation::LostVacant {
            // A later activation superseded the vacant diagnosis. Acting on the stale one
            // would tear down a backend whose race is settled, or swap in a fresh fd
            // against a held master.
            tracing::info!(
                ?diagnosis,
                "seat reconnect skipped: a later activation superseded the vacant diagnosis"
            );
        } else if tty.active {
            // Recovered since the arm: an active session holds master, so there is nothing
            // to reconnect.
            tracing::info!(
                "seat reconnect skipped: the session re-acquired drm master before the attempt ran"
            );
        } else {
            // Switched away again: rebuilding while paused would open on an inactive
            // client, tear down a backend another activation will settle, and wrongly clear
            // `session_paused`. The next switch back arms its own attempt.
            tracing::info!(
                "seat reconnect skipped: the session switched away again before the attempt ran"
            );
        }
        return;
    }
    // Branch on the session's own tier, not the heads: after an empty restore there
    // are no heads, and an empty session would misread as the CPU tier, rebuilding
    // GPU heads with no binding and reporting `live: true` with nothing presenting.
    // The CPU tier swaps heads alone; the GPU tier also hands each fresh renderer to
    // its output's existing backend (see `run_scanout`).
    let gpu_tier = wanted != RendererKind::Pixman;
    if gpu_tier {
        return run_scanout(state, started, wanted);
    }
    // Snapshot everything the rebuild needs while the old backend is whole.
    // Connectors plus their outputs, so the new heads re-bind to the
    // outputs the rest of the compositor already has.
    let bindings: Vec<(connector::Handle, OutputId)> = tty
        .heads
        .iter()
        .filter_map(|head| Some((head.connector, head.output?)))
        .collect();
    let path = tty.path.clone();
    let modes = tty.modes.clone();
    let session_token = tty.session_token;

    // Teardown first: drop the heads (pools, surfaces, flip state) before
    // the new `DrmDevice` is built, while the old device and session are
    // still in place. The old pools' framebuffers would fail the new
    // device's snapshot; the old device itself holds no framebuffers, so
    // only the heads have to go. Single-threaded dispatch means no event
    // can observe the headless interval.
    {
        let Some(tty) = state.tty.as_mut() else {
            return;
        };
        std::mem::take(&mut tty.heads);
    }

    // Drop the seat connection: removing the session notifier drops the
    // one strong `Rc` keeping libseat's client alive, which closes the
    // socket, which frees seatd's per-client device entry. Only then can
    // a fresh client's open be first-to-open. The DRM and libinput sources
    // stay registered across this: their fds are still open in the old
    // backend, nothing dispatches mid-idle, and keeping them is what lets
    // the restore path below reuse them untouched.
    state.loop_handle.remove(session_token);

    // Failure here means the seat itself is gone, which dooms the old connection
    // too: exiting now is the seat-loss contract one event early, and a supervisor
    // restart re-acquires master through the seat daemon.
    let (mut session, notifier) = match LibSeatSession::new() {
        Ok(pair) => pair,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect failed: no new seat connection after dropping the old one; \
                 the seat is gone, so stopping (a supervisor restarts into a fresh session, \
                 which re-acquires master through the seat daemon)"
            );
            std::process::exit(1);
        }
    };
    let session_came_up_active = session.is_active();
    tracing::info!(
        came_up_active = session_came_up_active,
        "seat reconnect: fresh seat client connected"
    );

    // Rebuild input on the new session before touching the old backend's
    // registration: failure below restores with the old input still wired.
    let input = match rebuild_input(&session) {
        Ok(input) => input,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect failed: {}; restoring the old device",
                restore_guidance()
            );
            restore(state, session, notifier, &bindings, &modes, wanted);
            return;
        }
    };

    // First open on the freed entry, so seatd takes vacant master while handing the
    // fd over; dropping the heads first is what lets `DrmDevice::new` pass its
    // framebuffer snapshot. The request follows the session's resolved tier.
    let request = match wanted {
        RendererKind::Pixman => crate::cli::RendererRequest::Cpu,
        RendererKind::Gles => crate::cli::RendererRequest::Gpu,
    };
    let device = match super::open_device(&mut session, &path, &modes, request) {
        Ok(device) => device,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect failed: {}; restoring the old device",
                restore_guidance()
            );
            restore(state, session, notifier, &bindings, &modes, wanted);
            return;
        }
    };

    // Prove master synchronously, in the normal path's own shape: `pause`
    // then `activate` runs `reset_state`'s atomic commit, which only a
    // master-holding fd passes. `live` stays false until this succeeds.
    let mut device = device;
    device.drm.pause();
    match device.drm.activate(true) {
        Ok(()) => {
            swap(
                state,
                session,
                notifier,
                input,
                device,
                &bindings,
                SwapLive::Live,
                started,
                session_came_up_active,
            );
        }
        Err(error) => {
            // A fresh fd that still cannot modeset: the holder came back
            // between the open and the proof, or the device refused for its
            // own reasons. Keep the fresh device anyway -- unlike the old
            // poisoned fd it joins future races normally, so the next
            // switch back retries on a healthy fd.
            swap(
                state,
                session,
                notifier,
                input,
                device,
                &bindings,
                SwapLive::Dark {
                    proof: error.to_string(),
                },
                started,
                session_came_up_active,
            );
        }
    }
}

/// The GPU-tier attempt: the same teardown-first shape as [`run`], plus
/// the renderer handoff. Only compiled with the GPU tier present; without
/// it the tier cannot exist (the resolver keeps such a session on the CPU
/// tier), so reaching here is a loud decline rather than a rebuild.
///
/// The arm is already spent by [`run`] (it took the snapshot before
/// dispatching here), so this never re-takes it. Every failure short of a
/// dead seat restores the old device through [`restore_scanout`]; only a
/// dead seat exits, through the same contract [`run`] documents.
#[cfg(feature = "gpu-scanout")]
fn run_scanout(state: &mut State, started: Instant, wanted: RendererKind) {
    // Snapshot everything the rebuild needs while the old backend is whole.
    // Connectors plus their outputs, so the new heads re-bind to the
    // outputs the rest of the compositor already has.
    let (bindings, path, modes, session_token) = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished before a GPU-tier reconnect with no dispatch between"
            );
            tracing::error!(
                "seat reconnect: lost the old backend before the attempt; keeping the session"
            );
            return;
        };
        // One tier per session: every head shares it, so the first head's
        // answer is the session's. A head with no output never presents,
        // but it still drives its connector and must be rebuilt -- so the
        // bindings snapshot keeps the output-claimed shape the CPU path
        // rebinds by, while the teardown below drops every head.
        let bindings: Vec<(connector::Handle, OutputId)> = tty
            .heads
            .iter()
            .filter_map(|head| Some((head.connector, head.output?)))
            .collect();
        (
            bindings,
            tty.path.clone(),
            tty.modes.clone(),
            tty.session_token,
        )
    };

    // Teardown first, as on the CPU path: the old swapchain's framebuffers would
    // fail the new device's snapshot. The render backends stay (their renderer
    // holds only an EGL context and exported dma-bufs) until the swap hands them
    // fresh renderers. Single-threaded dispatch means no event can observe the
    // headless interval.
    {
        let Some(tty) = state.tty.as_mut() else {
            return;
        };
        // Future-proofing, not today's guarantee: the GPU tier's `flip_in_flight` is
        // always `false` (see `Presenter::flip_in_flight`). Safety here comes from the
        // pause-path drain and from removing the old DRM registration before the old
        // backend drops. A head that ever reports a flip in flight is a presenter shape
        // this path does not know, and standing down is safer than tearing down under it.
        if tty.heads.iter().any(|head| head.presenter.flip_in_flight()) {
            tracing::info!(
                "seat reconnect skipped: a flip is still in flight on the GPU tier; \
                 the next switch back retries"
            );
            return;
        }
        std::mem::take(&mut tty.heads);
    }

    // Drop the seat connection: removing the session notifier drops the
    // one strong `Rc` keeping libseat's client alive, which closes the
    // socket, which frees seatd's per-client device entry. Only then can
    // a fresh client's open be first-to-open. The DRM and libinput sources
    // stay registered across this: their fds are still open in the old
    // backend, nothing dispatches mid-idle, and keeping them is what lets
    // the restore path below reuse them untouched.
    state.loop_handle.remove(session_token);

    // A fresh seat client. Failure here means the seat itself is gone (the
    // socket the old connection lived on is unreachable), which dooms the
    // old connection too -- its next dispatch would fail the same way and
    // exit through the seat-loss contract. Exiting now, loudly, is that
    // contract arriving one event early, and the supervisor's fresh start
    // is the documented way back (it re-acquires master through the seat
    // daemon, which is exactly what this attempt wanted).
    let (mut session, notifier) = match LibSeatSession::new() {
        Ok(pair) => pair,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect failed: no new seat connection after dropping the old one; \
                 the seat is gone, so stopping (a supervisor restarts into a fresh session, \
                 which re-acquires master through the seat daemon)"
            );
            std::process::exit(1);
        }
    };
    let session_came_up_active = session.is_active();
    tracing::info!(
        came_up_active = session_came_up_active,
        "seat reconnect: fresh seat client connected"
    );

    // Rebuild input on the new session before touching the old backend's
    // registration: failure below restores with the old input still wired.
    let input = match rebuild_input(&session) {
        Ok(input) => input,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect failed: {}; restoring the old device",
                restore_guidance()
            );
            restore_scanout(state, session, notifier, &bindings, &modes, wanted);
            return;
        }
    };

    // First open on the freed entry, so seatd takes vacant master while handing the
    // fd over; dropping the heads first lets `DrmDevice::new` pass its framebuffer
    // snapshot. This attempt runs only for the GPU tier, so a refusal logs as a
    // forced `gpu` would, never as an expected `auto` outcome.
    let request = match wanted {
        RendererKind::Pixman => crate::cli::RendererRequest::Cpu,
        RendererKind::Gles => crate::cli::RendererRequest::Gpu,
    };
    let device = match super::open_device(&mut session, &path, &modes, request) {
        Ok(device) => device,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect failed: {}; restoring the old device",
                restore_guidance()
            );
            restore_scanout(state, session, notifier, &bindings, &modes, wanted);
            return;
        }
    };
    // One tier per session: a fresh device that fell back to the CPU tier
    // is not a recovery but a tier switch, so it restores the old device
    // instead of mixing tiers (a CPU head in a GPU session would be
    // rebuilt as the offscreen pipeline the tier choice exists to avoid).
    if !fresh_tier_matches(device.renderer, wanted) {
        tracing::error!(
            "seat reconnect failed: the fresh device came up on the CPU tier while this \
             session runs on the GPU tier; {}; restoring the old device",
            restore_guidance()
        );
        restore_scanout(state, session, notifier, &bindings, &modes, wanted);
        return;
    }

    // Prove master synchronously, in the normal path's own shape: `pause`
    // then `activate` runs `reset_state`'s atomic commit, which only a
    // master-holding fd passes. `live` stays false until this succeeds.
    let mut device = device;
    device.drm.pause();
    match device.drm.activate(true) {
        Ok(()) => {
            swap_scanout(
                state,
                session,
                notifier,
                input,
                device,
                &bindings,
                SwapLive::Live,
                started,
                session_came_up_active,
            );
        }
        Err(error) => {
            // A fresh fd that still cannot modeset: the holder came back
            // between the open and the proof, or the device refused for its
            // own reasons. Keep the fresh device anyway -- unlike the old
            // poisoned fd it joins future races normally, so the next
            // switch back retries on a healthy fd.
            swap_scanout(
                state,
                session,
                notifier,
                input,
                device,
                &bindings,
                SwapLive::Dark {
                    proof: error.to_string(),
                },
                started,
                session_came_up_active,
            );
        }
    }
}

/// Without the GPU tier the session cannot be on it (the resolver keeps
/// such a session on the CPU tier), so a GPU-tier attempt there declines
/// loudly before any teardown -- keeping today's path whole. This is the
/// only `run_scanout` a build without the feature has.
#[cfg(not(feature = "gpu-scanout"))]
fn run_scanout(state: &mut State, started: Instant, wanted: RendererKind) {
    let _ = (state, started, wanted);
    tracing::info!(
        "seat reconnect not attempted: this session is on the GPU tier, \
         which this build does not carry; keeping live:false until a \
         later switch back wins the race"
    );
}

/// Whether the fresh device came up on the tier the session runs: the
/// reconnect must never mix tiers. A pure predicate so headless tests pin
/// it -- the fd half needs real seat hardware, this half must not rot
/// silently. Only the GPU-tier attempt calls it outside tests, so it is
/// gated on either.
#[cfg(any(test, feature = "gpu-scanout"))]
fn fresh_tier_matches(fresh: RendererKind, wanted: RendererKind) -> bool {
    fresh == wanted
}

/// Whether the swapped-in device proved master and may report `live: true`.
pub(super) enum SwapLive {
    /// The synchronous proof passed: master is held, re-probe and render.
    Live,
    /// The proof failed: keep the fresh device dark (it still joins
    /// future races normally) with today's message. Carries the proof's
    /// own error for the log line.
    Dark { proof: String },
}

/// The post-swap darkness rule for a proven GPU-tier swap: a fresh device
/// whose proof passed but that lost every renderer handoff, or that
/// presents nothing (no rebuilt head reached an output), is dark -- the
/// same `Dark` a failed proof produces, with the failure's own wording.
/// Answers the `SwapLive` to report *and* the `Tty` shape that goes with
/// it: `active` must be false on every dark answer (the fresh `Tty` is
/// built `live_flag`, so the caller writes this back -- without it IPC
/// reports `live: true` on a dark screen), and `nothing_connected` follows
/// the restore shape (only a swap with no heads at all holds the primary;
/// heads that merely missed their outputs retry through the normal
/// re-probe, exactly like the master-less restore).
/// A pure function so the downgrade is pinned by headless tests -- the fd
/// half needs real seat hardware, this half must not rot silently.
/// Both tiers' swaps call it (the CPU one through `swap_bind::verdict`).
pub(super) fn swap_downgrade(
    live: SwapLive,
    handoff_failed: bool,
    nothing_presenting: bool,
    heads_empty: bool,
) -> (SwapLive, bool, bool) {
    if !(handoff_failed || nothing_presenting) {
        let active = matches!(live, SwapLive::Live);
        return (live, active, false);
    }
    match live {
        SwapLive::Live => {
            let proof = if handoff_failed {
                "the fresh renderers could not join their outputs".to_owned()
            } else {
                "no rebuilt head reached an output".to_owned()
            };
            (SwapLive::Dark { proof }, false, heads_empty)
        }
        dark => (dark, false, false),
    }
}

/// Installs a built device: removes the old DRM and input registrations,
/// drops the old backend, wires the new sources, binds the existing
/// outputs to the new heads, and -- only on [`SwapLive::Live`] -- re-runs
/// the while-away re-probe and asks for the frame the modeset rides on.
#[allow(clippy::too_many_arguments)]
fn swap(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    input: (Libinput, LibinputInputBackend),
    device: super::Device,
    bindings: &[(connector::Handle, OutputId)],
    live: SwapLive,
    started: Instant,
    session_came_up_active: bool,
) {
    let (context, backend) = input;
    let super::Device {
        drm,
        notifier: drm_notifier,
        heads,
        renderer: _,
        reason: _,
        driver: _,
        gl_renderer: _,
    } = device;
    let device_id = drm.device_id();
    // The session's tier, for the re-probe below: after an empty restore
    // there are no heads to read it from.
    let tier = state.renderer;

    // Read the old registrations while the old backend is still in place. `None` is
    // unreachable single-threaded (`state.tty` is set once at init and taken only in
    // this swap), so assert and return rather than exit: an exit would take every
    // client's unsaved state with it.
    let (old_drm_token, old_libinput_token, path, modes) = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-swap with no dispatch between"
            );
            tracing::error!(
                "seat reconnect: lost the old backend mid-swap; keeping the old session"
            );
            return;
        };
        (
            tty.drm_token,
            tty.libinput_token,
            tty.path.clone(),
            tty.modes.clone(),
        )
    };
    // Remove the old registrations while the old backend still owns its
    // fds, so no fd number can be reused underneath the poll registry;
    // then drop the old backend whole (its `pause` plus closing the old
    // fds, after their loop registrations are already gone).
    let input_gap = Instant::now();
    state.loop_handle.remove(old_drm_token);
    state.loop_handle.remove(old_libinput_token);
    // Cannot fail: single-threaded, nothing dispatches between the read above and
    // here.
    debug_assert!(
        state.tty.is_some(),
        "tty vanished mid-swap with no dispatch between"
    );
    state.tty.take();
    // An insert refuses only while the loop is shutting down, and a
    // `process::exit(1)` then would report a clean teardown as a crash to the
    // supervisor. So a refusal logs and returns; the session runs backend-less
    // until the shutdown completes.
    let session_token = match state
        .loop_handle
        .insert_source(notifier, super::session_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(%error, "seat reconnect: cannot re-register the session during shutdown");
            return;
        }
    };
    let drm_token = match state
        .loop_handle
        .insert_source(drm_notifier, super::drm_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(%error, "seat reconnect: cannot re-register the drm device during shutdown");
            return;
        }
    };
    let libinput_token = match state
        .loop_handle
        .insert_source(backend, super::libinput_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(%error, "seat reconnect: cannot re-register input during shutdown");
            return;
        }
    };
    let input_gap_ms = input_gap.elapsed().as_millis();
    // The new heads arrive unbound (`build_head` sets no output); the
    // scanout handoffs are spent here -- on the dumb tier they are empty
    // (a scanout session never reaches this swap; see `run`).
    let heads = heads
        .into_iter()
        .map(|(head, _scanout)| head)
        .collect::<Vec<_>>();
    let live_flag = matches!(live, SwapLive::Live);
    state.tty = Some(Tty {
        session,
        drm,
        heads,
        stale_vblanks: StaleVblanks::new(),
        device_id,
        modes,
        nothing_connected: false,
        libinput: context,
        active: live_flag,
        session_paused: false,
        path,
        session_token,
        drm_token,
        libinput_token,
        reconnect_armed: None,
    });
    // Unlike `rebind`, heads no binding covers are kept: after an empty restore the
    // snapshot is empty, and dropping every fresh head would leave the new `Tty`
    // `active` with nothing presenting (see `swap_bind`). Unbound heads take the
    // hotplug `Added` shape instead, as in `swap_scanout`.
    for (connector, id) in bindings {
        let connector = *connector;
        super::attach_where(
            state,
            move |head| head.connector == connector && head.output.is_none(),
            *id,
        );
    }
    remove_orphaned_outputs(state, bindings);
    let added = unbound_changes(state);
    hotplug::apply(state, added);
    // `apply` drops a head whose output creation refused, so what remains
    // and presents is the truth `live` has to report.
    let bound: Vec<bool> = state.tty.as_ref().map_or_else(Vec::new, |tty| {
        tty.heads.iter().map(|head| head.output.is_some()).collect()
    });
    let (live, active, nothing_connected) = swap_bind::verdict(live, &bound);
    {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(state.tty.is_some(), "new backend vanished mid-swap");
            tracing::error!("seat reconnect: lost the new backend mid-swap; skipping its re-probe");
            return;
        };
        tty.active = active;
        tty.nothing_connected = nothing_connected;
    }
    match live {
        SwapLive::Live => {
            // As the normal reactivation arm does after a win: ask the device what it says
            // now, apply it, and render the modeset's frame. `None` is unreachable
            // single-threaded; assert and skip the render rather than exit, since the fresh
            // backend is already in place and dark-safe.
            let outcomes = {
                let Some(tty) = state.tty.as_mut() else {
                    debug_assert!(state.tty.is_some(), "new backend vanished mid-swap");
                    tracing::error!(
                        "seat reconnect: lost the new backend mid-swap; skipping its re-probe"
                    );
                    return;
                };
                tty.reconfigure(tier)
            };
            hotplug::apply(state, outcomes);
            state.request_render();
            state.update_cursor_hide(Instant::now());
            tracing::info!(
                came_up_active = session_came_up_active,
                input_gap_ms,
                total_ms = started.elapsed().as_millis(),
                "seat reconnect recovered the display: fresh seat client holds drm master"
            );
        }
        SwapLive::Dark { proof } => {
            tracing::error!(
                %proof,
                "seat reconnect opened a fresh device but cannot modeset on it: {}; \
                 keeping the fresh device dark (every output reports live:false) until a \
                 later switch back -- switch VTs away and back to retry the reactivation; \
                 if it never comes back, restart the session",
                keep_dark_guidance()
            );
        }
    }
}

/// Installs a built GPU-tier device: the same registration swap as
/// [`swap`], plus handing each fresh renderer to its output's existing
/// render backend. Only compiled with the GPU tier present.
///
/// The handoffs ride alongside the heads by connector: each fresh head's
/// connector names the output it re-binds to (see `rebind`), and the same
/// connector names the backend its renderer joins through
/// `Backend::replace_scanout`. A backend that is missing or not on the
/// GPU tier is a caller bug (one tier per session, outputs already bound)
/// -- asserted in debug builds, and turned dark loudly otherwise rather
/// than left mismatched: the fresh device stays, `live: false`, retryable
/// on the next switch back, exactly like [`SwapLive::Dark`].
#[cfg(feature = "gpu-scanout")]
#[allow(clippy::too_many_arguments)]
fn swap_scanout(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    input: (Libinput, LibinputInputBackend),
    device: super::Device,
    bindings: &[(connector::Handle, OutputId)],
    live: SwapLive,
    started: Instant,
    session_came_up_active: bool,
) {
    let (context, backend) = input;
    let super::Device {
        drm,
        notifier: drm_notifier,
        heads: built,
        renderer,
        reason: _,
        driver: _,
        gl_renderer: _,
    } = device;
    debug_assert_eq!(
        renderer,
        RendererKind::Gles,
        "a GPU-tier swap was handed a CPU-tier device"
    );
    let device_id = drm.device_id();
    // The session's tier, for the re-probe below: after an empty restore
    // there are no heads to read it from.
    let tier = state.renderer;

    // Keyed by connector so the handoff below cannot attach one screen's renderer to
    // another's backend.
    let mut heads: Vec<super::head::Head> = Vec::with_capacity(built.len());
    let mut handoffs: Vec<(connector::Handle, crate::compositor::render::ScanoutHandoff)> =
        Vec::with_capacity(built.len());
    for (head, handoff) in built {
        handoffs.push((head.connector, handoff));
        heads.push(head);
    }

    let (old_drm_token, old_libinput_token, path, modes) = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-swap with no dispatch between"
            );
            tracing::error!(
                "seat reconnect: lost the old backend mid-swap; keeping the old session"
            );
            return;
        };
        (
            tty.drm_token,
            tty.libinput_token,
            tty.path.clone(),
            tty.modes.clone(),
        )
    };
    let input_gap = Instant::now();
    state.loop_handle.remove(old_drm_token);
    state.loop_handle.remove(old_libinput_token);
    debug_assert!(
        state.tty.is_some(),
        "tty vanished mid-swap with no dispatch between"
    );
    state.tty.take();
    let session_token = match state
        .loop_handle
        .insert_source(notifier, super::session_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(%error, "seat reconnect: cannot re-register the session during shutdown");
            return;
        }
    };
    let drm_token = match state
        .loop_handle
        .insert_source(drm_notifier, super::drm_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(%error, "seat reconnect: cannot re-register the drm device during shutdown");
            return;
        }
    };
    let libinput_token = match state
        .loop_handle
        .insert_source(backend, super::libinput_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(%error, "seat reconnect: cannot re-register input during shutdown");
            return;
        }
    };
    let input_gap_ms = input_gap.elapsed().as_millis();
    let live_flag = matches!(live, SwapLive::Live);
    state.tty = Some(Tty {
        session,
        drm,
        heads,
        stale_vblanks: StaleVblanks::new(),
        device_id,
        modes,
        nothing_connected: false,
        libinput: context,
        active: live_flag,
        session_paused: false,
        path,
        session_token,
        drm_token,
        libinput_token,
        reconnect_armed: None,
    });
    // Unlike `rebind`, heads no binding covers are kept (see below): an
    // empty-bindings retry or a display that arrived mid-switch still needs outputs,
    // and dropping them would strand the session headless until restart.
    for (connector, id) in bindings {
        let connector = *connector;
        super::attach_where(
            state,
            move |head| head.connector == connector && head.output.is_none(),
            *id,
        );
    }
    remove_orphaned_outputs(state, bindings);
    // No separate `reapply_output_power`: `remove_orphaned_outputs` already
    // re-applies it.
    let mut handoff_failed = false;
    for (connector, id) in bindings {
        let position = handoffs
            .iter()
            .position(|(head_connector, _)| *head_connector == *connector);
        let Some(position) = position else {
            continue;
        };
        let (_, handoff) = handoffs.remove(position);
        let Some(handoff) = handoff.backend else {
            continue;
        };
        let replaced = state
            .backends
            .get_mut(id)
            .is_some_and(|backend| backend.replace_scanout(handoff));
        if !replaced {
            tracing::error!(
                output = id.0,
                "seat reconnect: no GPU-tier backend to hand the fresh renderer to; \
                 keeping the fresh device dark until a later switch back retries it"
            );
            handoff_failed = true;
        }
    }
    // Heads no binding covers take the hotplug `Added` shape (the path a physical
    // replug runs), which keeps an empty restore retryable rather than terminal. A
    // renderer whose head is gone drops here; its backend keeps its old renderer and
    // draws nothing until the next switch back.
    let mut added: Vec<hotplug::Change> = Vec::new();
    for (connector, handoff) in handoffs {
        let Some(head) = state
            .tty
            .as_ref()
            .and_then(|tty| tty.heads.iter().find(|head| head.connector == connector))
        else {
            continue;
        };
        if head.output.is_some() {
            continue;
        }
        let Some(renderer) = handoff.backend else {
            continue;
        };
        added.push(hotplug::Change::Added {
            connector,
            name: head.name.clone(),
            identity: head.identity.clone(),
            width: head.width,
            height: head.height,
            scanout: crate::compositor::render::ScanoutHandoff {
                backend: Some(renderer),
            },
        });
    }
    hotplug::apply(state, added);
    // `apply` itself removes outputs left with no presenting head. A handoff
    // failure, or a fresh device with nothing presenting, is a dark device:
    // reporting `live: true` would lie to every capture consumer that checks the
    // flag before trusting pixels. `swap_downgrade` owns that rule, including
    // clearing `active` on the fresh `Tty`.
    let nothing_presenting = state
        .tty
        .as_ref()
        .is_none_or(|tty| !tty.heads.iter().any(|head| head.output.is_some()));
    let heads_empty = state.tty.as_ref().is_some_and(|tty| tty.heads.is_empty());
    let (live, active, nothing_connected) =
        swap_downgrade(live, handoff_failed, nothing_presenting, heads_empty);
    {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(state.tty.is_some(), "new backend vanished mid-swap");
            tracing::error!("seat reconnect: lost the new backend mid-swap; skipping its re-probe");
            return;
        };
        tty.active = active;
        tty.nothing_connected = nothing_connected;
    }
    match live {
        SwapLive::Live => {
            let outcomes = {
                let Some(tty) = state.tty.as_mut() else {
                    debug_assert!(state.tty.is_some(), "new backend vanished mid-swap");
                    tracing::error!(
                        "seat reconnect: lost the new backend mid-swap; skipping its re-probe"
                    );
                    return;
                };
                tty.reconfigure(tier)
            };
            hotplug::apply(state, outcomes);
            state.request_render();
            state.update_cursor_hide(Instant::now());
            tracing::info!(
                came_up_active = session_came_up_active,
                input_gap_ms,
                total_ms = started.elapsed().as_millis(),
                scanout = "gpu",
                "seat reconnect recovered the display: fresh seat client holds drm master"
            );
        }
        SwapLive::Dark { proof } => {
            tracing::error!(
                %proof,
                "seat reconnect opened a fresh device but cannot modeset on it: {}; \
                 keeping the fresh device dark (every output reports live:false) until a \
                 later switch back -- switch VTs away and back to retry the reactivation; \
                 if it never comes back, restart the session",
                keep_dark_guidance()
            );
        }
    }
}

/// The libinput half of a reconnect: a fresh context on `session` plus the
/// backend the loop will drive it through. Pure construction, no loop
/// interaction, so failure leaves every existing registration in place.
fn rebuild_input(session: &LibSeatSession) -> Result<(Libinput, LibinputInputBackend), String> {
    let interface = LibinputSessionInterface::from(session.clone());
    let mut context = Libinput::new_with_udev(interface);
    context
        .udev_assign_seat(&session.seat())
        .map_err(|()| "could not assign the seat to the new libinput context".to_owned())?;
    let backend = LibinputInputBackend::new(context.clone());
    Ok((context, backend))
}

/// Rebuilds heads on the *old* device after the fresh build (or the fresh
/// input) failed, and rewires the session and input on the new seat
/// client: today's `live: false` with a working keyboard, working
/// `change_vt`, and future retries -- never a stranded session and never a
/// process exit (a compositor exit takes every client's unsaved state with
/// it; see the N3 hardening).
///
/// When the old device itself drives nothing any more -- every display
/// unplugged while switched away, with the switch back losing the race in
/// the same cycle -- there are no heads to rebuild. That used to be a
/// `process::exit(1)`; it is now the same survival shape with an empty
/// head list: the old wiring stays dark, every output reports `live:
/// false` (all but the last are removed the way a hotplug would), the new
/// seat client still takes over session and input, and the next switch
/// back retries. Today's no-reconnect path survives exactly this window
/// (`live: false` + hotplug reconfiguration on the next win), so turning
/// it into a kill would be strictly worse.
///
/// The `state.tty is None` guards below are unreachable single-threaded
/// (`state.tty` is `Some` for the whole idle: set once at init, taken only
/// inside `swap`, where no dispatch interleaves) -- each is a
/// `debug_assert` plus a loud early return, never an exit. The loop-insert
/// refusals can only fire while the loop is shutting down (nothing else
/// refuses an insert): they log and return so a clean teardown is not
/// misreported as a crash to the supervisor.
fn restore(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    bindings: &[(connector::Handle, OutputId)],
    modes: &ModeRequests,
    wanted: RendererKind,
) {
    // Fresh probe, not the startup cache: the connectors may have moved
    // while the session was away, and the restore must see what is there
    // now (same freshness the hotplug path probes with). An unreadable
    // device probes as nothing-connected rather than exiting: the empty
    // survival below keeps the session alive for the retry.
    let connected = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        match tty.drm.resource_handles() {
            Ok(resources) => {
                super::gpu::find_all(&tty.drm, &resources, modes, super::gpu::Freshness::Reprobe)
            }
            Err(error) => {
                tracing::error!(
                    %error,
                    "seat reconnect restore: cannot re-read the old device; keeping the session dark \
                     until a later switch back retries it"
                );
                Vec::new()
            }
        }
    };
    // The session's tier is settled; keep it rather than re-deciding, so a head
    // that cannot rejoin its tier is refused as at startup and the refusal logs the
    // way that tier's startup path would.
    let (heads, _decided, _failures, _trying) = {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        let drm_fd = tty.drm.device_fd().clone();
        let request = match wanted {
            RendererKind::Pixman => crate::cli::RendererRequest::Cpu,
            RendererKind::Gles => crate::cli::RendererRequest::Gpu,
        };
        super::build_heads(
            &mut tty.drm,
            &drm_fd,
            connected,
            Some(wanted),
            crate::compositor::render::policy::device_plan_for_resolved_tier(wanted),
            request,
        )
    };
    let heads: Vec<super::head::Head> = heads.into_iter().map(|(head, _scanout)| head).collect();
    // Input first: the old context's interface holds the dropped session and
    // cannot survive the swap. A rebuild failure keeps the old wiring rather than
    // exiting, so the session stays alive for IPC and the next switch back retries.
    match rebuild_input(&session) {
        Ok((context, backend)) => {
            restore_with_input(state, session, notifier, context, backend, heads, bindings)
        }
        Err(error) => restore_without_input(state, session, notifier, heads, bindings, error),
    }
}

/// The restore tail when the fresh input built: swaps session and input
/// onto the new seat client and puts `heads` back -- possibly empty (see
/// `restore`'s doc for the drives-nothing survival shape).
fn restore_with_input(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    context: Libinput,
    backend: LibinputInputBackend,
    heads: Vec<super::head::Head>,
    bindings: &[(connector::Handle, OutputId)],
) {
    let empty = heads.is_empty();
    let old_libinput_token = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        tty.libinput_token
    };
    state.loop_handle.remove(old_libinput_token);
    let session_token = match state
        .loop_handle
        .insert_source(notifier, super::session_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect restore: cannot re-register the session during shutdown"
            );
            return;
        }
    };
    let libinput_token = match state
        .loop_handle
        .insert_source(backend, super::libinput_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect restore: cannot re-register input during shutdown"
            );
            return;
        }
    };
    // The display stays dark: `active` is set false again rather than trusted, so a
    // restored backend reports `live: false` until a later switch back proves master.
    {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        tty.session = session;
        tty.libinput = context;
        tty.session_token = session_token;
        tty.libinput_token = libinput_token;
        // An empty restore holds the primary the way a fully-unplugged
        // hotplug does (see `hotplug.rs`'s `Hold`): the next connector
        // change retries rather than planning `Keep` on nothing. Only an
        // actually empty probe holds: a master-less rebuild left
        // connected displays behind, and claiming a hold would throw away
        // the retry the next identical probe owes.
        tty.nothing_connected = empty;
        tty.active = false;
        tty.heads = heads;
    }
    rebind(state, bindings);
    if empty {
        tracing::error!(
            "seat reconnect did not recover the display: {}; the session stays alive \
             (keyboard and `scoot msg` answer, every output reports live:false) -- switch \
             VTs away and back to retry once a display is connected, or restart the session",
            empty_device_guidance()
        );
        return;
    }
    tracing::error!(
        "seat reconnect did not recover the display: {}; the session stays alive \
         (keyboard and `scoot msg` answer, every output reports live:false) -- switch \
         VTs away and back to retry, or restart the session",
        restore_guidance()
    );
}

/// The restore tail when the fresh input refused to build: swaps the
/// session onto the new seat client but keeps the old input wiring
/// untouched, then puts `heads` back. The keyboard may be dead with the
/// old context, but IPC answers and the next switch back retries -- never
/// a stranded session, never an exit.
fn restore_without_input(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    heads: Vec<super::head::Head>,
    bindings: &[(connector::Handle, OutputId)],
    input_error: String,
) {
    let empty = heads.is_empty();
    let session_token = match state
        .loop_handle
        .insert_source(notifier, super::session_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect restore: cannot re-register the session during shutdown"
            );
            return;
        }
    };
    {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        tty.session = session;
        tty.session_token = session_token;
        tty.nothing_connected = empty;
        tty.active = false;
        tty.heads = heads;
    }
    rebind(state, bindings);
    tracing::error!(
        %input_error,
        "seat reconnect did not recover the display ({}); the session stays alive \
         (`scoot msg` answers, every output reports live:false) -- switch VTs away and \
         back to retry, or restart the session",
        restore_guidance()
    );
}

/// Rebuilds GPU-tier heads on the *old* device after the fresh build (or
/// the fresh input) failed, and rewires the session and input on the new
/// seat client: today's `live: false` with a working keyboard, working
/// `change_vt`, and future retries -- never a stranded session and never a
/// process exit. Only compiled with the GPU tier present.
///
/// Mirrors [`restore`] one step at a time, with the renderer handoff added:
/// the old device is re-probed fresh (connectors may have moved while the
/// session was away), heads are rebuilt on the session's own tier through
/// `build_heads` (a head that cannot rejoin the GPU tier is refused rather
/// than mixed in, exactly as at startup -- see `hotplug.rs`'s per-head
/// plan), and each rebuilt renderer joins its output's backend through
/// `Backend::replace_scanout`. An unreadable device probes as
/// nothing-connected; an empty rebuild keeps the session headless-dark
/// with the same survival shape [`restore`] documents.
///
/// The `state.tty is None` guards below are unreachable single-threaded
/// (see [`restore`]'s doc) -- each is a `debug_assert` plus a loud early
/// return, never an exit. Loop-insert refusals can only fire while the loop
/// is shutting down: they log and return so a clean teardown is not
/// misreported as a crash.
#[cfg(feature = "gpu-scanout")]
fn restore_scanout(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    bindings: &[(connector::Handle, OutputId)],
    modes: &ModeRequests,
    wanted: RendererKind,
) {
    // Fresh probe, not the startup cache: the connectors may have moved
    // while the session was away, and the restore must see what is there
    // now (same freshness the hotplug path probes with). An unreadable
    // device probes as nothing-connected rather than exiting: the empty
    // survival below keeps the session alive for the retry.
    let connected = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        match tty.drm.resource_handles() {
            Ok(resources) => {
                super::gpu::find_all(&tty.drm, &resources, modes, super::gpu::Freshness::Reprobe)
            }
            Err(error) => {
                tracing::error!(
                    %error,
                    "seat reconnect restore: cannot re-read the old device; keeping the session dark \
                     until a later switch back retries it"
                );
                Vec::new()
            }
        }
    };
    // The session's tier is settled; keep it rather than re-deciding, so a head
    // that cannot rejoin its tier is refused as at startup. An empty rebuild with
    // displays still connected is the master-less shape (a GPU compositor needs
    // master even to test a modeset), not an unplug, and its message must say so.
    let anything_connected = !connected.is_empty();
    let (built, _decided, _failures, _trying) = {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        let drm_fd = tty.drm.device_fd().clone();
        let request = match wanted {
            RendererKind::Pixman => crate::cli::RendererRequest::Cpu,
            RendererKind::Gles => crate::cli::RendererRequest::Gpu,
        };
        super::build_heads(
            &mut tty.drm,
            &drm_fd,
            connected,
            Some(wanted),
            crate::compositor::render::policy::device_plan_for_resolved_tier(wanted),
            request,
        )
    };
    let mut heads: Vec<super::head::Head> = Vec::with_capacity(built.len());
    let mut handoffs: Vec<(connector::Handle, crate::compositor::render::ScanoutHandoff)> =
        Vec::with_capacity(built.len());
    for (head, handoff) in built {
        handoffs.push((head.connector, handoff));
        heads.push(head);
    }
    // Input first: the old context's interface holds the dropped session and
    // cannot survive the swap. A rebuild failure keeps the old wiring rather than
    // exiting, so the session stays alive for IPC and the next switch back retries.
    match rebuild_input(&session) {
        Ok((context, backend)) => {
            restore_scanout_with_input(
                state,
                session,
                notifier,
                context,
                backend,
                heads,
                handoffs,
                bindings,
                anything_connected,
            );
        }
        Err(error) => {
            restore_scanout_without_input(
                state,
                session,
                notifier,
                heads,
                handoffs,
                bindings,
                anything_connected,
                error,
            );
        }
    }
}

/// The GPU-tier restore tail when the fresh input built: swaps session and
/// input onto the new seat client, puts `heads` back -- possibly empty (see
/// [`restore`]'s doc for the drives-nothing survival shape) -- and hands
/// each rebuilt renderer to its output's backend. Only compiled with the
/// GPU tier present.
#[cfg(feature = "gpu-scanout")]
#[allow(clippy::too_many_arguments)]
fn restore_scanout_with_input(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    context: Libinput,
    backend: LibinputInputBackend,
    heads: Vec<super::head::Head>,
    mut handoffs: Vec<(connector::Handle, crate::compositor::render::ScanoutHandoff)>,
    bindings: &[(connector::Handle, OutputId)],
    anything_connected: bool,
) {
    let empty = heads.is_empty();
    // An empty rebuild with displays still connected is the master-less
    // shape, not an unplug (see `restore_scanout`): its message must name
    // the missing master and the seat-level retry, not a missing display.
    // A genuinely empty probe keeps the unplug wording and the hold.
    let masterless_empty = empty && anything_connected;
    let old_libinput_token = {
        let Some(tty) = state.tty.as_ref() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        tty.libinput_token
    };
    state.loop_handle.remove(old_libinput_token);
    let session_token = match state
        .loop_handle
        .insert_source(notifier, super::session_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect restore: cannot re-register the session during shutdown"
            );
            return;
        }
    };
    let libinput_token = match state
        .loop_handle
        .insert_source(backend, super::libinput_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect restore: cannot re-register input during shutdown"
            );
            return;
        }
    };
    // The display stays dark: `active` is set false again rather than trusted, so a
    // restored backend reports `live: false` until a later switch back proves master.
    {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        tty.session = session;
        tty.libinput = context;
        tty.session_token = session_token;
        tty.libinput_token = libinput_token;
        // An empty restore holds the primary the way a fully-unplugged
        // hotplug does (see `hotplug.rs`'s `Hold`): the next connector
        // change retries rather than planning `Keep` on nothing. Only an
        // actually empty probe holds: a master-less rebuild left
        // connected displays behind, and claiming a hold would throw away
        // the retry the next identical probe owes.
        tty.nothing_connected = empty && !anything_connected;
        tty.active = false;
        tty.heads = heads;
    }
    rebind(state, bindings);
    // A head the rebind dropped takes its renderer with it; a backend without one
    // keeps its old renderer and draws nothing until the next switch back: dark, but
    // never mismatched mid-frame.
    for (connector, id) in bindings {
        let position = handoffs
            .iter()
            .position(|(head_connector, _)| *head_connector == *connector);
        let Some(position) = position else {
            continue;
        };
        let (_, handoff) = handoffs.remove(position);
        let Some(handoff) = handoff.backend else {
            continue;
        };
        if !state
            .backends
            .get_mut(id)
            .is_some_and(|backend| backend.replace_scanout(handoff))
        {
            tracing::error!(
                output = id.0,
                "seat reconnect restore: no GPU-tier backend to hand the rebuilt renderer to"
            );
        }
    }
    if empty {
        let guidance = if masterless_empty {
            masterless_rebuild_guidance()
        } else {
            empty_device_guidance()
        };
        tracing::error!(
            "seat reconnect did not recover the display: {}; the session stays alive \
             (keyboard and `scoot msg` answer, every output reports live:false) -- switch \
             VTs away and back to retry once a display is connected, or restart the session",
            guidance
        );
        return;
    }
    tracing::error!(
        "seat reconnect did not recover the display: {}; the session stays alive \
         (keyboard and `scoot msg` answer, every output reports live:false) -- switch \
         VTs away and back to retry, or restart the session",
        restore_guidance()
    );
}

/// The GPU-tier restore tail when the fresh input refused to build: swaps
/// the session onto the new seat client but keeps the old input wiring
/// untouched, then puts `heads` back and hands each rebuilt renderer to
/// its output's backend. The keyboard may be dead with the old context,
/// but IPC answers and the next switch back retries -- never a stranded
/// session, never an exit. Only compiled with the GPU tier present.
#[cfg(feature = "gpu-scanout")]
#[allow(clippy::too_many_arguments)]
fn restore_scanout_without_input(
    state: &mut State,
    session: LibSeatSession,
    notifier: LibSeatSessionNotifier,
    heads: Vec<super::head::Head>,
    mut handoffs: Vec<(connector::Handle, crate::compositor::render::ScanoutHandoff)>,
    bindings: &[(connector::Handle, OutputId)],
    anything_connected: bool,
    input_error: String,
) {
    let empty = heads.is_empty();
    let session_token = match state
        .loop_handle
        .insert_source(notifier, super::session_event)
    {
        Ok(token) => token,
        Err(error) => {
            tracing::error!(
                %error,
                "seat reconnect restore: cannot re-register the session during shutdown"
            );
            return;
        }
    };
    {
        let Some(tty) = state.tty.as_mut() else {
            debug_assert!(
                state.tty.is_some(),
                "tty vanished mid-restore with no dispatch between"
            );
            tracing::error!("seat reconnect restore: lost the old backend; keeping the session");
            return;
        };
        tty.session = session;
        tty.session_token = session_token;
        // Only an actually empty probe holds the primary (see
        // `restore_scanout_with_input`): a master-less rebuild left
        // connected displays behind.
        tty.nothing_connected = empty && !anything_connected;
        tty.active = false;
        tty.heads = heads;
    }
    rebind(state, bindings);
    for (connector, id) in bindings {
        let position = handoffs
            .iter()
            .position(|(head_connector, _)| *head_connector == *connector);
        let Some(position) = position else {
            continue;
        };
        let (_, handoff) = handoffs.remove(position);
        let Some(handoff) = handoff.backend else {
            continue;
        };
        if !state
            .backends
            .get_mut(id)
            .is_some_and(|backend| backend.replace_scanout(handoff))
        {
            tracing::error!(
                output = id.0,
                "seat reconnect restore: no GPU-tier backend to hand the rebuilt renderer to"
            );
        }
    }
    tracing::error!(
        %input_error,
        "seat reconnect did not recover the display ({}); the session stays alive \
         (`scoot msg` answers, every output reports live:false) -- switch VTs away and \
         back to retry, or restart the session",
        restore_guidance()
    );
}

/// The `Change::Added` for every CPU-tier head no output claims yet: the
/// same shape a physical replug runs (a new output, attached by connector,
/// displaced windows restored). Which heads those are is
/// [`swap_bind::unbound_heads`]'s call. A CPU head carries no renderer, so
/// the scanout handoff is the empty default.
fn unbound_changes(state: &State) -> Vec<hotplug::Change> {
    let Some(tty) = state.tty.as_ref() else {
        return Vec::new();
    };
    let bound: Vec<bool> = tty.heads.iter().map(|head| head.output.is_some()).collect();
    swap_bind::unbound_heads(&bound)
        .into_iter()
        .filter_map(|index| tty.heads.get(index))
        .map(|head| hotplug::Change::Added {
            connector: head.connector,
            name: head.name.clone(),
            identity: head.identity.clone(),
            width: head.width,
            height: head.height,
            scanout: crate::compositor::render::ScanoutHandoff::default(),
        })
        .collect()
}

/// Binds rebuilt heads to the outputs the compositor already has, by the
/// connector snapshot taken before teardown; drops heads no output claims
/// and removes outputs no head drives (mirroring the hotplug path's
/// remove/retain discipline, with reconnect-specific log lines).
fn rebind(state: &mut State, bindings: &[(connector::Handle, OutputId)]) {
    for (connector, id) in bindings {
        let connector = *connector;
        super::attach_where(
            state,
            move |head| head.connector == connector && head.output.is_none(),
            *id,
        );
    }
    super::retain_attached(state);
    remove_orphaned_outputs(state, bindings);
}

/// Outputs whose head is gone (their connector vanished mid-switch):
/// remove them the way a hotplug would, so no output points at a head
/// that no longer exists. Shared by [`rebind`], the CPU-tier `swap` and the GPU-tier
/// swap, the latter two of which bind the same way but must not drop the heads no binding
/// covers (see `swap_scanout`).
fn remove_orphaned_outputs(state: &mut State, bindings: &[(connector::Handle, OutputId)]) {
    // Outputs whose head is gone (their connector vanished mid-switch):
    // remove them the way a hotplug would, so no output points at a head
    // that no longer exists.
    let orphaned: Vec<OutputId> = bindings
        .iter()
        .map(|(_, id)| *id)
        .filter(|id| {
            state
                .tty
                .as_ref()
                .is_none_or(|tty| !tty.heads.iter().any(|head| head.presents(*id)))
        })
        .collect();
    for id in orphaned {
        tracing::info!(
            output = id.0,
            "seat reconnect: the display this output drove is gone; removing its output"
        );
        if !state.remove_output(id) {
            tracing::error!(
                output = id.0,
                "seat reconnect: could not remove the output of a display that went away"
            );
        }
    }
    state.reapply_output_power();
}

/// The actionable half of a reconnect that fell back to the old device:
/// what happened, in the log line's own words. A pure function so
/// headless tests pin its wording -- the fd half needs real seat
/// hardware, this half must not rot silently.
fn restore_guidance() -> String {
    "the seat reconnect did not produce a working device".to_owned()
}

/// The actionable half of a reconnect that opened a fresh device but could
/// not modeset on it: why the fresh fd stays dark. A pure function so
/// headless tests pin its wording apart from [`restore_guidance`]'s.
fn keep_dark_guidance() -> String {
    "the fresh device refused its first modeset, so it holds no proven master".to_owned()
}

/// The actionable half of a restore that found the old device driving
/// nothing: why the session stays headless-dark. A pure function so
/// headless tests pin its wording apart from [`restore_guidance`]'s -- the
/// fd half needs real seat hardware, this half must not rot silently.
fn empty_device_guidance() -> String {
    "the old device drives nothing now, so the session stays headless-dark (every output \
     reports live:false) until a display is connected and a later switch back retries it"
        .to_owned()
}

/// The actionable half of a GPU-tier restore whose rebuild came back
/// empty while displays are still connected: the old fd holds no master
/// (that is why the reconnect is running at all), and building a GPU
/// compositor needs one even to test its modeset -- so the heads cannot
/// be rebuilt on it, unlike CPU heads, which need no master to build.
/// Why the session stays headless-dark, and what retries it. A pure
/// function so headless tests pin its wording apart from
/// [`empty_device_guidance`]'s -- the fd half needs real seat hardware,
/// this half must not rot silently. Only the GPU-tier restore calls it
/// outside tests, so it is gated on either.
#[cfg(any(test, feature = "gpu-scanout"))]
fn masterless_rebuild_guidance() -> String {
    "the old device is still master-less, so its GPU heads cannot be rebuilt on it \
     (every output reports live:false) -- switch VTs away and back to retry, which \
     reconnects the seat anew on a healthy fd, or restart the session"
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_vacant_shape_arms() {
        for outcome in [
            Reactivation::Recovered,
            Reactivation::LostHeld,
            Reactivation::LostVacant,
            Reactivation::Failed,
        ] {
            assert_eq!(
                should_attempt(outcome),
                matches!(outcome, Reactivation::LostVacant),
                "{outcome:?}"
            );
        }
    }

    #[test]
    fn the_restore_guidance_names_no_working_device() {
        let guidance = restore_guidance();
        assert!(
            guidance.contains("did not produce a working device"),
            "{guidance}"
        );
    }

    #[test]
    fn the_keep_dark_guidance_names_the_unproven_master() {
        let guidance = keep_dark_guidance();
        assert!(guidance.contains("no proven master"), "{guidance}");
    }

    #[test]
    fn only_a_vacant_idle_unpaused_session_proceeds() {
        assert!(should_proceed(Reactivation::LostVacant, false, false));
    }

    #[test]
    fn a_superseded_diagnosis_never_proceeds() {
        // A second activation overwrites the snapshot (see `arm`); acting on a stale
        // vacant diagnosis would tear down a backend the follow-up already settled.
        for diagnosis in [
            Reactivation::Recovered,
            Reactivation::LostHeld,
            Reactivation::Failed,
        ] {
            assert!(!should_proceed(diagnosis, false, false), "{diagnosis:?}");
        }
    }

    #[test]
    fn a_recovered_session_never_proceeds() {
        assert!(!should_proceed(Reactivation::LostVacant, true, false));
    }

    #[test]
    fn a_paused_session_never_proceeds() {
        // Rebuilding while paused would open on an inactive client and wrongly clear
        // `session_paused`.
        assert!(!should_proceed(Reactivation::LostVacant, false, true));
        assert!(!should_proceed(Reactivation::LostVacant, true, true));
    }

    #[test]
    fn the_masterless_rebuild_guidance_names_master_and_the_retry() {
        // Not an unplug: the message must name the missing master and the switch-back
        // retry, not a missing display.
        let guidance = masterless_rebuild_guidance();
        assert!(guidance.contains("master-less"), "{guidance}");
        assert!(guidance.contains("live:false"), "{guidance}");
        assert!(guidance.contains("switch VTs away and back"), "{guidance}");
    }

    #[test]
    fn the_empty_device_guidance_names_the_dark_session_and_the_retry() {
        // The message must say what stayed alive, what reads dead, and what retries it.
        let guidance = empty_device_guidance();
        assert!(guidance.contains("drives nothing"), "{guidance}");
        assert!(guidance.contains("live:false"), "{guidance}");
        assert!(guidance.contains("switch back"), "{guidance}");
    }

    #[test]
    fn only_a_matching_tier_swaps() {
        // A fresh device on the other tier restores the old one instead of mixing
        // tiers: a CPU head in a GPU session would rebuild as the offscreen pipeline the
        // tier choice exists to avoid.
        assert!(fresh_tier_matches(
            RendererKind::Pixman,
            RendererKind::Pixman
        ));
        assert!(fresh_tier_matches(RendererKind::Gles, RendererKind::Gles));
        assert!(!fresh_tier_matches(
            RendererKind::Pixman,
            RendererKind::Gles
        ));
        assert!(!fresh_tier_matches(
            RendererKind::Gles,
            RendererKind::Pixman
        ));
    }

    #[test]
    fn a_handoff_failure_downgrades_a_proven_swap_to_dark() {
        // A proven swap whose fresh renderers never joined must report `Dark` with
        // `active = false`, never `live: true` on a dark screen.
        let (live, active, _) = swap_downgrade(SwapLive::Live, true, false, false);
        assert!(
            matches!(live, SwapLive::Dark { .. }),
            "a handoff failure must downgrade a proven swap"
        );
        assert!(!active, "a downgraded swap must not report active");
    }

    #[test]
    fn nothing_presenting_downgrades_and_holds_only_when_headless() {
        // Nothing survived onto an output: `active` clears either way, but only a swap
        // with no heads at all holds the primary; heads that merely missed their outputs
        // retry through the normal re-probe.
        let (live, active, nothing_connected) = swap_downgrade(SwapLive::Live, false, true, true);
        assert!(
            matches!(live, SwapLive::Dark { .. }),
            "nothing presenting must downgrade a proven swap"
        );
        assert!(!active, "a downgraded swap must not report active");
        assert!(
            nothing_connected,
            "a headless downgrade holds the primary like the empty restore"
        );
        let (live, active, nothing_connected) = swap_downgrade(SwapLive::Live, false, true, false);
        assert!(
            matches!(live, SwapLive::Dark { .. }),
            "nothing presenting must downgrade"
        );
        assert!(!active, "a downgraded swap must not report active");
        assert!(
            !nothing_connected,
            "heads that missed their outputs must not claim the hold"
        );
    }

    #[test]
    fn both_triggers_pin_the_handoff_wording() {
        // Both triggers at once: the handoff wording wins, since it names the failure
        // that owns the fix.
        let (live, active, nothing_connected) = swap_downgrade(SwapLive::Live, true, true, false);
        let SwapLive::Dark { proof } = live else {
            panic!("both triggers must downgrade a proven swap");
        };
        assert_eq!(
            proof, "the fresh renderers could not join their outputs",
            "the handoff wording owns the both-triggers downgrade"
        );
        assert!(!active, "a downgraded swap must not report active");
        assert!(
            !nothing_connected,
            "heads that missed their outputs must not claim the hold"
        );
    }

    #[test]
    fn a_clean_proven_swap_stays_live_and_a_failed_proof_stays_dark() {
        let (live, active, nothing_connected) = swap_downgrade(SwapLive::Live, false, false, false);
        assert!(
            matches!(live, SwapLive::Live),
            "a clean swap must stay live"
        );
        assert!(active, "a clean proven swap reports active");
        assert!(!nothing_connected, "a clean swap claims no hold");
        let (live, active, _) = swap_downgrade(
            SwapLive::Dark {
                proof: "box-only".to_owned(),
            },
            true,
            true,
            true,
        );
        assert!(matches!(live, SwapLive::Dark { .. }), "dark must stay dark");
        assert!(!active, "a failed proof never reports active");
    }
}
