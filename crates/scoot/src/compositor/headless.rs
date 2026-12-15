//! The headless backend: draw into memory on the CPU, with no display at all.
//!
//! This is what agents and tests drive. Nothing is shown anywhere; the way to
//! see the screen is a screenshot over IPC.

use std::error::Error;
use std::time::{Duration, Instant};

use scoot_core::{Event as CoreEvent, OutputId, Rect};
use smithay::desktop::layer_map_for_output;
use smithay::desktop::utils::send_frames_surface_tree;
use smithay::output::{Mode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point, Transform};

use super::State;
use super::output_clip::placed_on;
use super::output_config::OutputEntries;
use super::output_identity::OutputIdentity;
use super::output_scale::smithay_scale;
use super::reconnect::DisplacedOutput;
use super::render::{self, Backend, InPlace, ScanoutHandoff};
use super::session_lock::LOCK_VBLANK_TIMEOUT;
use super::tty::Tty;

/// The per-frame cost of [`State::render`], for the record CLAUDE.md asks
/// for. Printed, not asserted -- see the module's own doc.
#[cfg(test)]
mod bench;
#[cfg(test)]
mod frame_clock_tests;

/// How often a changed screen is redrawn, while there's something to redraw.
///
/// Visible to the rest of the compositor because it is also the natural unit
/// for "how much work may one client ask for": `ipc.rs` spaces a connection's
/// screenshots by it, so a capture costs at most what a frame already does.
/// Not a claim about the pixels -- `render()` runs on demand from
/// `needs_render`, not on frame boundaries, so two captures a frame apart can
/// legitimately differ.
pub(super) const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The output's name -- and model -- when no backend has a better one:
/// `--headless` and `--nested`, and every test. `--tty` passes its
/// connector's name to [`init_named`] instead.
pub const OUTPUT_NAME: &str = "headless";

/// [`init_named`] under the default name -- what every test harness wants,
/// and the same output every test has always had. `compositor::run` goes
/// through `init_named` for all three backends (with [`OUTPUT_NAME`] for the
/// two connector-less ones), so this is test-only.
#[cfg(test)]
pub fn init(state: &mut State, width: i32, height: i32) -> Result<(), Box<dyn Error>> {
    init_named(state, OUTPUT_NAME, width, height, ScanoutHandoff::default()).map(|_| ())
}

/// Creates the primary output and the render target behind it -- pixman's
/// image or, under `--renderer gpu`, a GLES renderbuffer (see `render`).
/// `name` is what clients see as `wl_output.name` (and `model`): a connector
/// name such as `HDMI-A-1` or `Virtual-1` under `--tty`, so a bar or shell
/// labels the screen the way it would under any other compositor, or
/// [`OUTPUT_NAME`] where there is no connector.
///
/// At its `[[outputs]]` position when the file places it, else at the
/// origin -- so a session whose primary is placed starts placed, exactly
/// where a reload would put it.
///
/// The output this creates is the one [`Outputs::primary`] hands back;
/// [`add_output`] puts further outputs beside it -- each with its own
/// [`Backend`] -- and refuses to run before it. Returns the id the output was
/// registered under, which `--tty` binds the connector's head to
/// (`tty::attach`).
///
/// [`Outputs::primary`]: super::outputs::Outputs::primary
pub fn init_named(
    state: &mut State,
    name: &str,
    width: i32,
    height: i32,
    scanout: ScanoutHandoff,
) -> Result<OutputId, Box<dyn Error>> {
    let position = state.output_entries.position_for(name).unwrap_or((0, 0));
    let output = create_output(state, name, width, height, position);

    // The renderer the session resolved at startup, not a per-call choice:
    // `State::resize_output` rebuilds the backend later and must build the same one.
    let backend = Backend::new(
        &output,
        width,
        height,
        state.renderer,
        scanout,
        state.gles_device(),
    )?;
    // The dmabuf global is advertised here, not in `State::new`: its tranche comes
    // from what this renderer can import, and this is the first point a renderer
    // exists. No client can see the delay: nothing is served until `event_loop.run`.
    let advertised = super::dmabuf::advertise(
        &state.display_handle,
        &mut state.screencopy.dmabuf,
        &backend,
    );
    // Only the GPU scanout tier's per-surface feedback reads this (`dmabuf/scanout.rs`).
    #[cfg(feature = "gpu-scanout")]
    {
        state.dmabuf_default = advertised;
    }
    #[cfg(not(feature = "gpu-scanout"))]
    drop(advertised);
    // `state.backends` is keyed by the ids `state.outputs` hands out; a second call
    // would add a second id with a second backend.
    debug_assert!(
        state.outputs.is_empty(),
        "the headless backend was initialised twice"
    );
    let area = logical_area(state, &output, width, height);
    let id = state.outputs.add(output);
    state.backends.insert(id, backend);
    // After registration, so `sync_cursor_scales` sees this output's scale.
    // Cursor bitmaps are built here, never on the frame path.
    sync_cursor_scales(state);
    state.note_output_scales();
    state.note_primary_origin();
    // Name-only; `--tty` upgrades it to the full connector identity later.
    // No restore and no added event: this is the first output, created before the
    // event loop serves any client.
    state
        .output_identities
        .insert(id, OutputIdentity::named(name));
    // Centered rather than at the origin Smithay leaves it at, here so every
    // backend starts the cursor in the same place.
    state.place_pointer_at_output_centre();
    // After the output is registered (the head is read from it) and before
    // `apply()`, so a manager bound during `State::new` hears about the head in the
    // same startup pass.
    state.refresh_output_heads();
    state
        .world
        .handle_event(CoreEvent::OutputAdded { id, area });
    // apply() ends in request_render(), which arms the frame timer via
    // ensure_ticking() -- this is what puts the very first frame on it.
    state.apply();

    Ok(id)
}

/// Adds another headless output -- at its `[[outputs]]` position when the
/// file places it, else immediately past the right edge of every output
/// there is -- and hands back the core id it was filed under.
///
/// This is what `--headless --outputs N` builds outputs 2..N with (see
/// `cli.rs`). It creates a real `wl_output` global, maps the output into the
/// `Space` and tells the core about it, so a client can address it and the
/// core gives it its own scrolling strip -- plus a render target of its own,
/// built with the session's renderer at the same size, so the render loop
/// composites every output's own strip.
///
/// A new output never moves an existing one: a placed replug lands exactly
/// on its entry while its neighbours stay where they are (the next full
/// layout -- a rescale, a removal, a mode change, or a reload that moves a
/// position -- repacks the unplaced outputs behind it).
///
/// Refuses before [`init_named`] has run rather than trusting `run`'s call
/// order: a later output must never become the primary, and there must never
/// be an output with no render target for a capture to be answered from
/// another one's framebuffer.
///
/// [`Outputs::primary`]: super::outputs::Outputs::primary
pub fn add_output(
    state: &mut State,
    name: &str,
    width: i32,
    height: i32,
) -> Result<OutputId, Box<dyn Error>> {
    add_output_with(state, name, width, height, ScanoutHandoff::default())
}

/// [`add_output`], with the render target taking over `scanout` when it
/// carries one: the GPU scanout renderer a `--tty` head built alongside its
/// `DrmCompositor` (see [`ScanoutHandoff`]). What `--tty` creates every
/// output after the primary with, at startup (`compositor::run`) and when a
/// connector is plugged in (`tty/hotplug.rs`). With an empty handoff this is
/// exactly [`add_output`].
pub fn add_output_with(
    state: &mut State,
    name: &str,
    width: i32,
    height: i32,
    scanout: ScanoutHandoff,
) -> Result<OutputId, Box<dyn Error>> {
    if state.outputs.is_empty() || state.backends.is_empty() {
        return Err("an additional output needs the primary one to exist first".into());
    }
    let position = state.origin_for_new_output(name);
    let output = create_output(state, name, width, height, position);
    // Built before the output is registered; on failure, undo what `create_output`
    // did (the `wl_output` global and the `Space` mapping) so no output ever exists
    // without its render target.
    //
    // Always on the primary's GLES device: the dma-buf formats advertised to clients
    // are that device's, and this renderer must be able to import them.
    let backend = match Backend::new(
        &output,
        width,
        height,
        state.renderer,
        scanout,
        state.gles_device(),
    ) {
        Ok(backend) => backend,
        Err(error) => {
            discard_output(state, &output);
            return Err(error);
        }
    };
    let area = logical_area(state, &output, width, height);
    let scale = super::output_scale::scale_of(&output);
    let id = state.outputs.add(output);
    state.backends.insert(id, backend);
    // After registration, so `sync_cursor_scales` sees the new scale. The `--tty`
    // hotplug path also comes through here.
    sync_cursor_scales(state);
    state.note_output_scales();
    state.note_primary_origin();
    // An output added under a removed output's identity gets that output's
    // windows back (`restore_displaced` is a no-op when nothing was filed).
    state
        .output_identities
        .insert(id, OutputIdentity::named(name));
    state
        .world
        .handle_event(CoreEvent::OutputAdded { id, area });
    // Output heads refresh only from here, `init_named` and `resize_output`;
    // without this a manager bound earlier never hears about this output.
    state.refresh_output_heads();
    // Before `apply()` configures any X window: a wider layout can outgrow X's
    // coordinates at the current X scale.
    #[cfg(feature = "xwayland")]
    state.refit_xwayland();
    state.apply();
    // Every add is announced, even one that restores nothing. After `apply()` so an
    // `outputs` query lists it; before the restore so subscribers see added, then
    // restored.
    state.emit_output_added(scoot_ipc::OutputAdded {
        output: id.0,
        name: name.to_owned(),
        width,
        height,
        scale,
    });
    state.restore_displaced(id);
    Ok(id)
}

/// An output with no render target, at the origin: in the `Space`, in
/// [`State::outputs`] and in the core, so windows are placed on it and the
/// pointer finds them there, but nothing draws it (`render()` skips an
/// output with no backend). For input suites on a bare harness that have no
/// use for a renderer -- they still need a real output, because a window
/// takes input only on the output it is placed on (see `output_clip.rs`).
///
/// [`State::outputs`]: super::State::outputs
#[cfg(test)]
pub(crate) fn add_output_without_backend(
    state: &mut State,
    name: &str,
    width: i32,
    height: i32,
) -> OutputId {
    let output = create_output(state, name, width, height, (0, 0));
    let area = logical_area(state, &output, width, height);
    let scale = super::output_scale::scale_of(&output);
    let id = state.outputs.add(output);
    // Test-only, but must sync like every other add path.
    sync_cursor_scales(state);
    state.note_output_scales();
    state.note_primary_origin();
    state
        .output_identities
        .insert(id, OutputIdentity::named(name));
    state
        .world
        .handle_event(CoreEvent::OutputAdded { id, area });
    #[cfg(feature = "xwayland")]
    state.refit_xwayland();
    state.emit_output_added(scoot_ipc::OutputAdded {
        output: id.0,
        name: name.to_owned(),
        width,
        height,
        scale,
    });
    state.restore_displaced(id);
    id
}

/// The `wl_output` half of creating an output: the global, its mode and scale,
/// and its place in the `Space`. Registering it with [`State::outputs`] and
/// telling the core about it are the caller's, because the two callers do
/// different work in between (see [`init_named`]).
///
/// [`State::outputs`]: super::State::outputs
fn create_output(
    state: &mut State,
    name: &str,
    width: i32,
    height: i32,
    position: (i32, i32),
) -> Output {
    let output = Output::new(
        name.to_owned(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "scoot".into(),
            model: name.to_owned(),
            serial_number: "0".into(),
        },
    );
    let global = output.create_global::<State>(&state.display_handle);
    // Kept on the output itself, so the one path that must take an output
    // back before it is registered (`discard_output`) can find its global.
    output
        .user_data()
        .insert_if_missing(|| OutputGlobal(global));
    // The output's configured scale (its `[[outputs]]` entry, else the session
    // default) is decided here for every output; from here on the `Output` carries it.
    let scale = state.configured_scale(name);
    set_mode(&output, width, height, Some(position.into()), scale);
    state.space.map_output(&output, position);
    // No cursor sync here: the output is not in `State::outputs` yet, so
    // `sync_cursor_scales` would miss its scale. Each caller syncs after registering.
    output
}

/// Builds cursor bitmaps for every live output's scale and drops bitmaps
/// for scales no output uses (see `cursor.rs`'s scale-aware bitmaps).
/// Called wherever the output set or any output's scale can change, always
/// after the registration is visible: output add (`init_named`,
/// `add_output_with` and its test-only twin `add_output_without_backend`,
/// which also covers the `--tty` hotplug path that funnels through
/// `add_output_with`), scale change (`rescale_outputs`), removal
/// (`remove_output`), cursor rebuild (`reload.rs`), and the add-failure path
/// (`discard_output`, a no-op safety -- the output was never registered).
/// Cold paths only; the frame path only selects entries.
///
/// A future add path must call this after `state.outputs.add`, never before:
/// `create_output` deliberately does not sync, because it runs before the
/// caller registers the output.
pub(super) fn sync_cursor_scales(state: &mut State) {
    let mut scales = Vec::new();
    for index in 0..state.outputs.len() {
        if let Some((_, output)) = state.outputs.at(index) {
            scales.push(super::output_scale::scale_of(&output));
        }
    }
    state.cursor.sync_scales(scales);
}

/// Lays one output into a running left-to-right layout: where an output
/// `width` logical pixels wide goes, and where the cursor -- the origin
/// the next unplaced output takes -- steps to afterwards.
///
/// A placed output (one with an `[[outputs]]` `position`) goes exactly to
/// its entry, and the cursor steps past its right edge when that is further
/// right than the cursor already is, so outputs created after a placed one
/// land behind it. An output without one goes to the cursor at y `0`. The
/// cursor only ever advances, so an earlier output -- the primary
/// included -- never moves aside for a later placed one, and two passes
/// over an unchanged session agree.
///
/// Pure (the entries are passed, not read off `State`) so the rule pins
/// without a backend. Saturating: the cursor is config-derived, and at
/// `MAX_OUTPUTS` modes of `MAX_OUTPUT_DIMENSION` at the `[output] scale`
/// floor it comes to ~1e6, four orders inside `i32`; a saturated edge
/// merely stacks two outputs rather than wrapping one into negative
/// coordinates.
fn place_in_layout(
    cursor: i32,
    name: &str,
    width: i32,
    entries: &OutputEntries,
) -> ((i32, i32), i32) {
    if let Some(position) = entries.position_for(name) {
        let right = position.0.saturating_add(width);
        (position, cursor.max(right))
    } else {
        ((cursor, 0), cursor.saturating_add(width))
    }
}

/// The `wl_output` global [`create_output`] made for an output.
struct OutputGlobal(smithay::reexports::wayland_server::backend::GlobalId);

/// Takes back what [`create_output`] did, for an output that was never
/// registered: unmaps it from the `Space` and retires its `wl_output` global
/// (see [`retire_global`]). [`add_output_with`]'s failure path -- at startup,
/// and at runtime when a `--tty` connector is plugged in and its render
/// target cannot be built.
fn discard_output(state: &mut State, output: &Output) {
    state.space.unmap_output(output);
    retire_global(state, output);
    sync_cursor_scales(state);
}

/// How long a withdrawn `wl_output` global stays bindable before it is
/// destroyed. A client whose `wl_registry.bind` for it was already in flight
/// when the output went away must find the global still there (binding a
/// destroyed global is a protocol error that kills the client); a few seconds
/// covers any bind racing the `global_remove` the withdrawal sends. The same
/// shape niri and wlroots use. Shorter under test, so a suite can watch the
/// destruction happen without sleeping for five seconds -- but still far
/// longer than any racing-bind test takes to land its bind (a few
/// milliseconds of dispatch), so that test cannot turn flaky.
#[cfg(not(test))]
const RETIRED_GLOBAL_GRACE: Duration = Duration::from_secs(5);
#[cfg(test)]
const RETIRED_GLOBAL_GRACE: Duration = Duration::from_millis(500);

/// Withdraws `output`'s `wl_output` global now and destroys it after
/// [`RETIRED_GLOBAL_GRACE`] -- the only removal that is safe while clients
/// are connected (see the constant). Before the event loop runs (startup)
/// the timer simply fires later, which is equally safe.
///
/// A timer that cannot be registered leaves the global withdrawn but alive
/// for the session: no new client sees it, a bound one keeps a resource
/// with nothing behind it, and nothing is killed -- the safe way to fail.
fn retire_global(state: &mut State, output: &Output) {
    let Some(OutputGlobal(global)) = output.user_data().get::<OutputGlobal>() else {
        return;
    };
    let global = global.clone();
    state.display_handle.disable_global::<State>(global.clone());
    let timer = Timer::from_duration(RETIRED_GLOBAL_GRACE);
    let registered = state.loop_handle.insert_source(timer, move |_, _, state| {
        state.display_handle.remove_global::<State>(global.clone());
        TimeoutAction::Drop
    });
    if let Err(error) = registered {
        tracing::warn!(
            %error,
            "could not schedule a removed output's wl_output global for destruction; \
             it stays withdrawn but alive"
        );
    }
}

/// What the core is told an output covers: the *logical* rectangle, which is
/// the same one Smithay's `Space` lays windows out in -- see
/// `output_scale.rs`'s `logical_size`. Handing the core the physical
/// framebuffer size instead (what this did before output scaling existed)
/// makes every window, gap and edge land at physical coordinates the render
/// path then scales a second time.
///
/// The fallback is for an output the `Space` does not have, which cannot
/// happen on either path here (both map it first) and would otherwise be a
/// silent zero-sized output.
fn logical_area(state: &State, output: &Output, width: i32, height: i32) -> Rect {
    state
        .space
        .output_geometry(output)
        .map(|geometry| {
            Rect::new(
                geometry.loc.x,
                geometry.loc.y,
                geometry.size.w,
                geometry.size.h,
            )
        })
        .unwrap_or_else(|| Rect::new(0, 0, width, height))
}

/// Updates an already-created output's mode and scale. `location` is only
/// meaningful the first time (see `init`); later callers
/// (`State::resize_output`) pass `None` to leave it where it is.
///
/// The third `change_current_state` argument is the scale slot the pre-output-
/// scaling code passed `None` for, which left every output at Smithay's
/// default `Scale::Integer(1)`. See `output_scale.rs` for why exactly 1.0 is
/// still spelled `Scale::Integer(1)`.
fn set_mode(
    output: &Output,
    width: i32,
    height: i32,
    location: Option<smithay::utils::Point<i32, smithay::utils::Logical>>,
    scale: f64,
) {
    let mode = Mode {
        size: (width, height).into(),
        refresh: 60_000,
    };
    // `set_preferred` first: `change_current_state` sends the mode to bound clients
    // immediately, with the `preferred` bit only if it already is the preferred mode.
    output.set_preferred(mode);
    output.change_current_state(
        Some(mode),
        Some(Transform::Normal),
        Some(smithay_scale(scale)),
        location,
    );
}

impl State {
    /// Draws a frame, if anything changed since the last one.
    pub fn render(&mut self) {
        self.render_at(Instant::now());
    }

    /// [`State::render`] on a frame clock of `now`: the one moment the whole
    /// frame happens at. The chrome fade, every output's draw (fade alpha,
    /// slide and workspace positions, the swipe's shift), the swipe settle
    /// and the upkeep that drops landed animations all read this `now`, so an
    /// animation is only ever dropped by a frame that drew it landed. A
    /// second clock read after the draw is exactly what let a fade that ended
    /// between the draw and the upkeep be dropped with its last frame still
    /// mid-fade, and nothing left to draw it opaque.
    pub(crate) fn render_at(&mut self, now: Instant) {
        // Applies at most one queued `--nested` host resize per frame, before the
        // clean-screen early return so it is acted on even when nothing else is dirty.
        super::nested::Host::drain_pending_resize(self);
        if !self.needs_render {
            return;
        }
        // While the `--tty` session holds no DRM master (`Tty::active` is
        // `false` -- VT-switched away, or a reactivation whose `drm.activate`
        // itself failed), `present()` drops every frame, so rendering one and
        // waking clients with frame callbacks is pure waste: compositor CPU
        // plus clients painting frames nobody shows. Skip both.
        //
        // `needs_render` is cleared, not left set: nothing can be shown until
        // a successful `reactivate()`, and that path unconditionally asks for
        // a fresh render (`session_event`'s `ActivateSession` arm maps even
        // `Reconfigured::Nothing` to `Render`), so no repaint is lost. With
        // the flag cleared the frame timer drops itself instead of ticking
        // 60-odd times a second to find the session still paused, and the
        // compositor idles until a client commit or the switch back re-arms
        // it. Damage needs no special handling: neither the damage tracker
        // (no `render_output` call advances its history) nor the dumb-buffer
        // ages (no `advance_generation`) move while renders are skipped, and
        // `reactivate()` invalidates the ages, so the first post-reactivate
        // render is a full repaint.
        //
        // Gated on `active` (no DRM master), deliberately *not*
        // `session_paused`: the failed-reactivation state (session active
        // again, master not reacquired) drops frames in `present()` exactly
        // like a paused one, so rendering there is the same waste. See
        // `Tty::active`'s doc for why the two differ.
        //
        // What this defers, all harmlessly: a session that locks while paused
        // stays bare-`pending` with no deadline armed -- `await_vblank`,
        // the sole site arming `blank_deadline`, and the fallback timer
        // beside it both live in the render tail past this gate, so neither
        // runs -- and confirms on the reactivation render, via vblank or
        // the fallback, both of which are intact there. No wedge: the wait
        // simply waits. Note the timing delta on this security-sensitive
        // path: pre-PR the locker got `locked` via the fallback about a
        // second after requesting it, with no blanked frame on scanout;
        // now `locked` waits for the switch-back, when one actually reaches
        // scanout -- arguably more protocol-correct, but a behaviour change
        // worth naming, not implying away; popup grabs, IME composition and keyboard
        // focus are seat state, untouched by withholding frame callbacks, and
        // only their *pacing* pauses (the same shape as a minimized window in
        // most compositors: no protocol promises a callback by any deadline);
        // dead-layer/popup cleanup and `flush_clients` wait for the next live
        // render. An IPC screenshot taken while paused reads back the last
        // pre-pause framebuffer -- the last thing anyone saw.
        if tty_blocks_render(self.tty.as_ref().map(Tty::is_active)) {
            self.needs_render = false;
            return;
        }
        // Each output draws into its own render target, never another's, so one
        // screen's pixels are never served as another's. Walked by index because drawing
        // takes `&mut State`; outputs change only at startup and hotplug, never mid-frame.
        // A taken backend must always be put back, or that output's captures and gamma
        // wedge.
        let locked = self.session_lock.is_locked();
        let count = self.outputs.len();
        if count == 0 {
            return;
        }
        // Stepped once per frame before any output gathers its rings, so every output
        // draws the same colors.
        self.advance_chrome_fade(now);
        // Arranged once per frame and shared by every output: the arrangement depends
        // only on the core's layout inputs, never per-output ones, and the frame path
        // never mutates the world. Skipped while locked, since no window is drawn then.
        let arrangement = (!locked).then(|| self.frame_arrangement());
        #[cfg(test)]
        self.arrange_calls_for_test
            .set(self.arrange_calls_for_test.get() + usize::from(arrangement.is_some()));
        // Cleared on the first attempted draw, not up front or after the loop: the tail
        // re-arms it on purpose, and a frame with nothing to draw must leave it alone.
        let mut attempted = false;
        // Whether something other than the cursor asked for this render. Given back if
        // any output's draw failed, since that change is still not on screen.
        let mut scene = false;
        let mut every_output_drew = true;
        let mut retry_render = false;
        let mut lock_dropped = false;
        let mut dead_layers = false;
        // Whether every output so far was skipped for being powered off; only that
        // case clears `needs_render` below.
        let mut all_off = true;
        let time = self.start_time.elapsed();
        for index in 0..count {
            let Some((id, output)) = self.outputs.at(index) else {
                continue;
            };
            if self.output_power.is_off(id) {
                // Powered off: no draw, present, frame callbacks or presentation feedback.
                // A pending session lock still confirms: dark counts as blank.
                if self.session_lock.awaiting_blank()
                    && self.session_lock.note_powered_off(id, count)
                {
                    self.confirm_lock();
                }
                continue;
            }
            all_off = false;
            let Some(mut backend) = self.take_backend(id) else {
                // No render target: reachable only in suites that take the primary's backend
                // out by hand. Not logged, since this runs every frame.
                continue;
            };
            if !attempted {
                attempted = true;
                self.needs_render = false;
                scene = std::mem::take(&mut self.scene_dirty);
            }
            let frame = render::draw_frame(
                self,
                &mut backend,
                &output,
                locked,
                arrangement.as_ref(),
                now,
            );
            self.put_backend(id, backend);
            // Bumped only when pixels moved and something other than the cursor asked for
            // the frame; `screencopy.rs` reads it as "has the scene moved since the last
            // capture".
            if frame.damaged && scene {
                self.frame_serial = self.frame_serial.wrapping_add(1);
            }
            every_output_drew &= frame.drew_a_frame;
            // A refused `--tty` flip has nothing in flight, so no `VBlank` will retry it;
            // re-armed once below for the whole frame. Bounded in `present_retry.rs`.
            retry_render |= frame.retry_render;

            // The frame a pending session lock has been waiting for. Only
            // after one has actually been drawn -- never after a failed bind
            // or a failed render, which would leave whatever was on screen
            // before the lock exactly where it was -- may the client be told
            // `locked`. A lock that could not be confirmed stays pending and
            // stays *locked*; the alternative, giving up and unlocking, would
            // turn a renderer failure into an unrequested unlock (see
            // `session_lock.rs`).
            //
            // Where there is something further to wait for, confirmation
            // additionally waits for it. Under `--tty` that is the vblank of
            // the flip carrying the blanked frame (see
            // `SessionLock::await_vblank`): the previous, possibly unlocked,
            // frame can otherwise stay on scanout for up to one more vblank
            // after `locked` has gone out. Under `--nested` it is the host's
            // commit of the frame (see `State::note_nested_frame`): a frame
            // the host holds no buffer for is drawn but never shown, and the
            // host keeps showing the last unlocked frame meanwhile. Only
            // headless has neither, so only there is the drawn frame the
            // shown one.
            //
            // Recorded per output, and confirmed only once every output's
            // blanked frame is in (see `SessionLock::note_blanked`): with
            // more than one screen, confirming on the first output's frame
            // would expose a live desktop on the ones that haven't blanked.
            // A second confirmation is a no-op, never an early unlock -- and
            // with one output the record completes on the first shown frame,
            // exactly as before.
            if frame.drew_a_frame {
                if self.session_lock.awaiting_blank() && self.tty.is_some() {
                    // Recorded per output (each head numbers its own flips). With several outputs,
                    // one still showing a placeholder for an undrawn lock surface records nothing.
                    let blocked = count > 1 && self.session_lock_output_blocks(&output);
                    // The lock's deadline runs on the wall clock, not the frame clock.
                    let drawn_at = Instant::now();
                    if !blocked
                        && self
                            .session_lock
                            .await_vblank(id, frame.blank_seq, drawn_at)
                    {
                        self.arm_blank_fallback();
                    }
                } else if self.host.is_some() && self.session_lock.awaiting_blank() {
                    // `--nested`: the drawn frame confirms only once the host has it, committed here
                    // or handed over (see `State::note_nested_handed_over`).
                    if self.note_nested_frame(
                        id,
                        &output,
                        count,
                        frame.host_committed,
                        Instant::now(),
                    ) {
                        self.arm_blank_fallback();
                    }
                } else if !self.session_lock.awaiting_blank()
                    || self.session_lock.note_blanked(id, &output, count)
                {
                    self.confirm_lock();
                }
            }

            // Presentation feedback before frame callbacks (Smithay's order). Taken only when
            // something was actually shown; a dropped frame leaves feedback queued for the
            // next presented one. `seq` is the issued-flip number on `--tty` and zero
            // elsewhere (see `presented_frame`).
            if let Some(seq) = super::presentation_time::presented_frame(
                self.host.is_some(),
                frame.host_committed,
                self.tty.is_some(),
                frame.blank_seq,
                frame.drew_a_frame,
            ) {
                self.present_feedback(
                    &output,
                    self.tty.is_some(),
                    frame.cursor_surface.as_ref(),
                    seq,
                    frame.zero_copy.as_ref(),
                );
            }

            // A client cursor surface is not in `self.space`, so it needs its own frame
            // callback or an animated cursor freezes on its first frame. Sent even when the
            // surface produced no element, since a client may ask before its first attach.
            // Outside the lock branch: while locked, only the lock client can own the cursor.
            if let Some(surface) = &frame.cursor_surface {
                send_frames_surface_tree(surface, &output, time, Some(Duration::ZERO), |_, _| {
                    Some(output.clone())
                });
            }
            if locked {
                // Only lock surfaces get frame callbacks while locked, as the protocol requires;
                // that also stops every other client drawing. OR-ed across outputs so focus is
                // re-derived once per drop.
                lock_dropped |= self.lock_post_frame(&output, time);
            } else {
                // A window is paced only by the output it is placed on (see `output_clip`), not
                // by every output its bounding box crosses, so it gets one callback per frame.
                for window in self.space.elements() {
                    if placed_on(window) == Some(id) {
                        window.send_frame(&output, time, Some(Duration::ZERO), |_, _| {
                            Some(output.clone())
                        });
                    }
                }
                // Override-redirect X windows are not in `self.space` either
                // (see `xwayland/unmanaged.rs`).
                #[cfg(feature = "xwayland")]
                self.x11_unmanaged_frames(&output, self.space.output_geometry(&output), time);
                // Layer surfaces are not in `self.space` either; without this a bar's clock
                // stops. Skipped only for a surface fully covered by opaque windows (see
                // `layer_shell::occlusion`); its callback stays queued, so none is lost.
                let dropped_dead = {
                    let mut layers = layer_map_for_output(&output);
                    for layer in layers.layers() {
                        if !super::layer_shell::occlusion::withhold_frame(self, &output, layer) {
                            layer.send_frame(&output, time, Some(Duration::ZERO), |_, _| {
                                Some(output.clone())
                            });
                        }
                    }
                    // Backstop for `layer_destroyed`: some client teardown orders leave a dead
                    // surface mapped.
                    let before = layers.len();
                    layers.cleanup();
                    before != layers.len()
                };
                if dropped_dead {
                    dead_layers = true;
                }
            }
        }
        // Every output off: clear the flag so the frame timer stops; powering one back
        // on asks for a render itself.
        if !attempted && all_off {
            self.needs_render = false;
        }
        // A failed draw left a scene change undrawn; keep it counted so the next frame
        // that draws moves `frame_serial` and captures see the change.
        if scene && !every_output_drew {
            self.scene_dirty = true;
        }
        if retry_render {
            self.request_render();
        }
        if lock_dropped {
            // A dropped lock surface may have held the keyboard, pointer or a grab. Pointer
            // focus must be re-derived, not just hit-tested: a grab outlives focus changes.
            self.lock_transition();
        }
        if dead_layers {
            self.refresh_layer_zone();
            // A dead layer surface may have held the keyboard, and `refresh_layer_zone`
            // returns early when no zone moved.
            self.refresh_keyboard_focus();
        }
        // Slides, open fades and swipe settles keep the dirty flag set while they run,
        // so the frame timer re-arms; the compositor idles once they land. While locked
        // nothing draws, so they snap.
        if self.gesture_tick(now) {
            self.needs_render = true;
        }
        if self.chrome_fade.is_some() {
            if self.session_lock.is_locked() {
                self.land_chrome_fade();
            } else {
                self.scene_dirty = true;
                self.needs_render = true;
            }
        }
        if self.session_lock.is_locked() {
            if !self.slides.is_empty() {
                self.slides.clear();
            }
            if !self.viewport_slides.is_empty() {
                self.viewport_slides.clear();
            }
            if !self.fades.is_empty() {
                self.fades.clear();
            }
        } else if !self.slides.is_empty()
            || !self.viewport_slides.is_empty()
            || !self.fades.is_empty()
        {
            self.prune_slides(now);
            if self.animation_in_flight(now) {
                self.needs_render = true;
            }
        }
        self.space.refresh();
        // `refresh` just sent `wl_surface.enter` for every output a window overhangs;
        // correct that by placement before any client is flushed to.
        self.reconcile_surface_membership();
        self.popups.cleanup();
        let _ = self.display_handle.flush_clients();
    }

    /// Recreates the render target at a new size. Returns whether it
    /// actually got there.
    ///
    /// Two callers: `--nested`, whenever the host configures scoot's window
    /// to a size it is not already at (its first configure, and every resize
    /// after -- see `nested::Host`), and `--tty`, when a DRM hotplug changes
    /// the connector's mode (see `tty/hotplug.rs`). This function doesn't
    /// know `Host` or `Tty` exists -- it only touches the render target and
    /// the core's notion of output geometry; the caller is responsible for
    /// resizing its own scanout buffers to match, separately.
    ///
    /// `false` means the render target could not be rebuilt and is still at
    /// the *old* size. The callers differ on what to do about that, and each
    /// says why at its own site: `--nested` stops the loop on a first
    /// configure and keeps the session at the old size on a resize (see
    /// `Host::apply_first_configure` and `Host::apply_resize`), `--tty` logs
    /// an error saying the screen stays as it is until the next hotplug or a
    /// restart. What this function owes all of them is that `false` means
    /// *nothing changed*: the render target is untouched, and the mode this
    /// had already advertised is put back, so no client is left believing a
    /// size nothing renders at. The render target is not rebuilt at the old
    /// size to get there -- it was never torn down -- which is why the
    /// restore cannot itself fail.
    ///
    /// Under `--renderer gpu` the target is reallocated in place, on the
    /// renderer it already has ([`Backend::resize_in_place`]): the EGL
    /// context, its shaders, every imported client texture and the EGL
    /// device all stay. The CPU renderer rebuilds its whole backend, which costs
    /// microseconds. Either way the renderer is the one the session started
    /// with (`State::renderer`), never a different one: a resize that
    /// silently changed renderers would be a session quietly different from
    /// the one that was asked for. What bounds the rate is the callers:
    /// `--tty`'s hotplug handler does not reach here unless the connector's
    /// mode actually changed, and `--nested` queues a configure's size and
    /// drains at most one per frame tick (see `Host::drain_pending_resize`)
    /// -- so this runs once per *drained* size, not once per event.
    ///
    /// A size over what the GLES context can render into is refused as
    /// above straight away. A GLES target that cannot be reallocated in
    /// place for any other reason falls back to a whole new backend, pinned
    /// to the session's EGL device like every rebuild (`State::gles_device`)
    /// -- read while the old backend is still in `backends`, which is what
    /// the pin is read off. Only if that fails too is the resize refused.
    pub fn resize_output(&mut self, width: i32, height: i32) -> bool {
        // The primary; `--tty` resizes a specific output through `resize_output_of`.
        let Some(id) = self.outputs.primary_id() else {
            tracing::warn!(width, height, "could not resize: there is no output yet");
            return false;
        };
        self.resize_output_of(id, width, height)
    }

    /// [`State::resize_output`] for a named output: `--tty`'s per-connector
    /// hotplug path (a monitor re-probing to a new mode), where the output
    /// that changed need not be the first. Everything the primary-only
    /// version did, scoped to `id`, plus one step only more than one output
    /// needs: the outputs are repacked side by side afterwards
    /// (`rescale_outputs` at the unchanged scale), because a screen that grew
    /// or shrank moves every screen to its right.
    pub(super) fn resize_output_of(&mut self, id: OutputId, width: i32, height: i32) -> bool {
        let Some(output) = self.outputs.get(id).cloned() else {
            // Logged so callers can rely on "`resize_output` has already logged what
            // failed".
            tracing::warn!(width, height, "could not resize: there is no output yet");
            return false;
        };
        // Kept so a failed `Backend::new` can put back the advertised mode: `set_mode`
        // tells bound clients synchronously and nothing would ever resend it.
        let previous = output.current_mode();
        // A mode change only: the output keeps its own scale, not the session default.
        let scale = super::output_scale::scale_of(&output);
        set_mode(&output, width, height, None, scale);
        // The GPU scanout tier is resized, never rebuilt: `set_mode` and
        // `Tty::reconfigure` already moved its damage tracker and swapchain, and a
        // rebuild would throw away a live EGL context for the same pipeline. Only the
        // recorded framebuffer size is left to update.
        if self
            .backends
            .get(&id)
            .is_some_and(super::render::Backend::is_scanout)
        {
            if let Some(backend) = self.backends.get_mut(&id) {
                backend.note_resized(width, height);
            }
        } else {
            let in_place = match self.backends.get_mut(&id) {
                Some(backend) => backend.resize_in_place(&output, width, height),
                // Only a test's backend-less output has no target: build one.
                None => InPlace::Unsupported,
            };
            let resized = match in_place {
                InPlace::Resized => {
                    tracing::debug!(width, height, "resized the render target in place");
                    Ok(())
                }
                // Refused without the rebuild: the limit is the device's and the rebuild uses
                // the same device, so it would fail the same way.
                InPlace::TooLarge((max_width, max_height)) => Err(format!(
                    "{width}x{height} is larger than the GPU can render into \
                     ({max_width}x{max_height})"
                )
                .into()),
                InPlace::Unsupported | InPlace::Failed(_) => {
                    if let InPlace::Failed(error) = in_place {
                        tracing::warn!(
                            %error,
                            width,
                            height,
                            "could not resize the render target in place; rebuilding it"
                        );
                    }
                    // Pinned to the session's GLES device: another device's driver may refuse the
                    // dma-buf layouts already advertised to clients.
                    Backend::new(
                        &output,
                        width,
                        height,
                        self.renderer,
                        ScanoutHandoff::default(),
                        self.gles_device(),
                    )
                    .map(|backend| {
                        self.backends.insert(id, backend);
                    })
                }
            };
            if let Err(error) = resized {
                tracing::warn!(%error, "could not resize the render target");
                // Back to the mode actually being rendered, so the current mode never disagrees
                // with the frames clients are sent.
                if let Some(previous) = previous {
                    set_mode(&output, previous.size.w, previous.size.h, None, scale);
                    // Take the failed size back out of `Output::modes`, which never prunes itself,
                    // so later clients and `refresh_output_heads` never see it. Guarded on differing:
                    // `delete_mode` would clear a mode that is still current and preferred.
                    // Already-bound `wl_output` clients still saw it; the protocol cannot withdraw it.
                    let failed = Mode {
                        size: (width, height).into(),
                        refresh: 60_000,
                    };
                    if failed != previous {
                        output.delete_mode(failed);
                    }
                }
                return false;
            }
        }
        // Repack outputs side by side before anything reads or announces a geometry, so
        // output-management clients get the new mode and positions in one batch.
        self.repack_outputs();
        // After the layout is final and before anything below configures an X window.
        #[cfg(feature = "xwayland")]
        self.refit_xwayland();
        // Logical, never physical: the core and the `Space` work in logical pixels (see
        // `output_scale.rs`'s `logical_size`).
        let (origin, logical) = self
            .space
            .output_geometry(&output)
            .map(|geometry| {
                (
                    (geometry.loc.x, geometry.loc.y),
                    (geometry.size.w, geometry.size.h),
                )
            })
            .unwrap_or(((0, 0), (width, height)));
        // A lock surface's configured size is exact: a mismatched buffer is a protocol
        // error that kills the lock client. In logical pixels, scoped to this output.
        self.resize_lock_surfaces(&output, logical);
        // Layer surfaces are anchored to the output's edges. Arranged before the core
        // hears about the resize, so `refresh_layer_zone` measures against this mode.
        layer_map_for_output(&output).arrange();
        self.refresh_output_heads();
        // Capture clients hold buffers sized for the old framebuffer; re-advertise after
        // the new backend is in place, since the size is read from it.
        self.refresh_capture_constraints();
        // A floating window being dragged was measured against the old size
        // (see `floating/grab.rs`); the drag ends here.
        self.end_floating_grab();
        self.world.handle_event(CoreEvent::OutputChanged {
            id,
            area: Rect::new(origin.0, origin.1, logical.0, logical.1),
        });

        // Re-reports the reserved zone the core just re-clamped on `OutputChanged`;
        // returns early when nothing reserves space.
        self.refresh_layer_zone();
        // `apply()`, not `request_render()`: `refresh_layer_zone` applies only when the
        // zone moved, and without this windows keep their pre-resize size. `apply()`
        // still ends in `request_render()`.
        self.apply();
        // After `apply()`, so the layout the event describes is already live.
        self.emit_output_changed(scoot_ipc::OutputChanged {
            output: id.0,
            name: output.name(),
            width,
            height,
            scale,
        });
        true
    }

    /// Re-applies each output's configured scale (see
    /// [`State::configured_scale`](super::State::configured_scale)), after
    /// [`State::default_scale`](super::State::default_scale) and
    /// [`State::output_entries`](super::State::output_entries) have already
    /// been updated -- each output to its own, which need not be the same
    /// scale as its neighbour's.
    ///
    /// Each output keeps its physical mode -- only the advertised scale
    /// moves, through the same `set_mode` startup uses, so bound `wl_output`
    /// clients hear the new integer -- and the outputs are re-laid-out with
    /// placed outputs staying exactly on their entries and unplaced ones
    /// repacking behind them (see [`place_in_layout`]), so a rescaled
    /// session ends up laid out like a session started at the new scale
    /// rather than preserving stale positions into a gap or an overlap
    /// (beyond the ones the file places on purpose). The new logical
    /// geometry (see `output_scale.rs`'s `logical_size`) is filed with the
    /// core per output, position included (unlike `resize_output`'s
    /// origin-only rectangle, which is correct only for its single-output
    /// backends). Lock surfaces are reconfigured to their output's new
    /// logical size and layer surfaces re-arranged against it, the same two
    /// steps a resize runs; output-management heads and capture constraints
    /// are refreshed from the same sites, and the X scale re-chosen for the
    /// new layout (`State::refit_xwayland`). The caller runs `apply()` after,
    /// which pushes the re-derived arrangement onto the windows and renders.
    ///
    /// A move crosses two stores that must agree: the Space-side location
    /// `output_geometry` (and with it the input clamp, the render elements
    /// and the core areas) reads, rewritten by re-mapping the already-mapped
    /// output, and the Output-side location the wire (`wl_output.geometry`,
    /// `xdg_output.logical_position`, the output-management heads)
    /// advertises, re-sent through a second `change_current_state` carrying
    /// only the location. The scale goes first through `set_mode` without a
    /// location (so the new logical width the layout needs is already what
    /// `logical_size` reads), then the position follows for the outputs
    /// that moved -- two announcements on a cold path rather than one, and
    /// the two stores still agree at the end, which is the invariant (see
    /// the paragraph above) rather than the call count.
    ///
    /// Deliberately *not* rebuilding any render target: the framebuffer is
    /// physical pixels, and a pure scale change leaves every output's
    /// physical mode exactly the size it was (stated as a `debug_assert`
    /// below). The damage tracker needs no reset either: it reads the
    /// output's mode live (`OutputModeSource::Auto`) and evaluates every
    /// element's geometry at the current scale, so each moved element
    /// damages both its old and its new region on the first post-rescale
    /// frame by construction.
    ///
    /// Deliberately *not* emitting `OutputChanged` either: the mode did not
    /// move, only the scale, and a scale change firing the event a
    /// density-watching script answers with a scale-setting reload would
    /// feedback-loop (`changed` → reload → rescale → `changed`).
    pub(super) fn rescale_outputs(&mut self) {
        // Walked by index with cloned outputs: the steps below take `&mut State`.
        let count = self.outputs.len();
        let mut moved: Vec<(OutputId, Output, Rect)> = Vec::new();
        // Running origin in the new logical pixels: placed outputs go to their entries,
        // unplaced ones pack behind them (see `place_in_layout`).
        let mut cursor = 0i32;
        for index in 0..count {
            let Some((id, output)) = self.outputs.at(index) else {
                continue;
            };
            let Some(mode) = output.current_mode() else {
                tracing::warn!("could not rescale: the output has no mode yet");
                continue;
            };
            let scale = self.configured_scale(&output.name());
            // The scale first, without a location, so bound clients hear it through
            // `set_mode` and `logical_size` reads the new width. The position follows after
            // the re-map.
            set_mode(&output, mode.size.w, mode.size.h, None, scale);
            let (width, _) = super::output_scale::logical_size(&output);
            let (origin, stepped) =
                place_in_layout(cursor, &output.name(), width, &self.output_entries);
            cursor = stepped;
            let position = Point::<i32, Logical>::from(origin);
            // `None` where the output already sits there, so an identical geometry is not
            // re-announced.
            let location = self
                .space
                .output_geometry(&output)
                .map(|geometry| geometry.loc != position)
                .unwrap_or(true)
                .then_some(position);
            self.space.map_output(&output, position);
            if let Some(location) = location {
                output.change_current_state(None, None, None, Some(location));
            }
            let Some(geometry) = self.space.output_geometry(&output) else {
                tracing::warn!("could not rescale: the output has no geometry to file");
                continue;
            };
            debug_assert!(
                self.backends
                    .get(&id)
                    .is_none_or(|backend| backend.size() == (mode.size.w, mode.size.h)),
                "a pure scale change must leave the physical render target alone"
            );
            debug_assert_eq!(
                geometry.size.w, width,
                "the Space must re-derive the logical width `logical_size` reads"
            );
            moved.push((
                id,
                output,
                Rect::new(
                    geometry.loc.x,
                    geometry.loc.y,
                    geometry.size.w,
                    geometry.size.h,
                ),
            ));
        }
        if !moved.is_empty() {
            // As on a resize: a drag measured against the old geometry ends.
            self.end_floating_grab();
        }
        self.note_primary_origin();
        for (id, output, area) in &moved {
            // Lock surfaces must match their output's size exactly (see `resize_output`).
            self.resize_lock_surfaces(output, (area.w, area.h));
            layer_map_for_output(output).arrange();
            self.world.handle_event(CoreEvent::OutputChanged {
                id: *id,
                area: *area,
            });
        }
        // After the outputs are laid out (the layout's extent bounds the X scale) and
        // before `refresh_layer_zone` can `apply()`.
        #[cfg(feature = "xwayland")]
        self.refit_xwayland();
        self.refresh_output_heads();
        self.refresh_capture_constraints();
        self.refresh_layer_zone();
        self.settle_floating_grab();
        self.note_output_scales();
        // Cursor bitmaps are built now, never on the frame path.
        sync_cursor_scales(self);
    }

    /// Takes output `id` away while the session runs -- a `--tty` connector
    /// that was unplugged -- and everything that output was part of. Answers
    /// whether it did.
    ///
    /// Refuses to remove the last output: with none left the core would park
    /// every window as unplaced, and nothing could render, capture or take
    /// the pointer. `--tty` never asks for that (it holds the last frame on
    /// the last screen instead -- see `tty/hotplug.rs`), and the refusal
    /// makes it impossible rather than merely avoided.
    ///
    /// In order, each step before the output leaves `State::outputs` so no
    /// frame, capture or event in between can resolve it:
    ///
    /// - layer surfaces on it are unmapped (which sends their
    ///   `wl_surface.leave`, popups included) and sent `closed` (the
    ///   protocol's answer for an output going away);
    /// - capture sessions on it are stopped, and a parked frame failed;
    /// - its gamma control is failed and its size forgotten;
    /// - its `ext-workspace-v1` group is removed from every manager;
    /// - every foreign-toplevel handle announced on it is told
    ///   `output_leave` (the matching `output_enter` for the adopting output
    ///   comes from the final `apply()`);
    /// - on the scanout tier, a surface its feedback was steering is
    ///   reverted to the default tranche;
    ///
    /// then the output itself goes: out of the `Space`, whose immediate
    /// refresh sends each window's `wl_surface.leave` *before* the global
    /// is withdrawn (a leave naming an output the client has already seen
    /// removed is unresolvable to it), its render target dropped, its
    /// `wl_output` global
    /// retired (withdrawn now, destroyed later -- see [`retire_global`]), and
    /// the core evicted (`evict_output`, the `OutputRemoved` event's
    /// reporting half), which hands its workspaces and
    /// windows to the focused output. What left is filed keyed by this
    /// monitor's identity, so a later add under a matching identity brings
    /// the still-open ones back (see `reconnect.rs`). The remaining outputs are repacked side
    /// by side, the session-lock wait forgets it (and confirms if it was the
    /// only screen still owing a blank), the pointer is brought back inside
    /// the desktop, and one refresh of heads, capture constraints, layer
    /// zones, keyboard focus and the X scale plus an `apply()` tells
    /// everyone the rest.
    /// The `wlr-output-management` head is retired by that refresh.
    ///
    /// Cold: a hotplug path. A few small `Vec`s.
    pub(super) fn remove_output(&mut self, id: OutputId) -> bool {
        if self.outputs.len() <= 1 {
            tracing::warn!(
                output = id.0,
                "refusing to remove the last output; a session always keeps one"
            );
            return false;
        }
        let Some(output) = self.outputs.get(id).cloned() else {
            return false;
        };
        // The removal may retire the context a held bind repeat was pressed in.
        self.cancel_bind_repeat();
        if self.switcher.cycle.output() == Some(id) {
            self.switcher_cancel();
        }
        let layers: Vec<smithay::desktop::LayerSurface> =
            layer_map_for_output(&output).layers().cloned().collect();
        {
            let mut map = layer_map_for_output(&output);
            for layer in &layers {
                map.unmap_layer(layer);
            }
        }
        for layer in &layers {
            if self.clicked_layer.as_ref() == Some(layer) {
                self.clicked_layer = None;
            }
            self.mapped_layers.remove(layer.wl_surface());
            layer.layer_surface().send_close();
        }
        self.stop_captures_on(id);
        self.gamma_control.forget_output(id);
        self.output_power.forget_output(id);
        self.retire_workspace_group(id);
        self.forget_workspace_output(id);
        self.forget_column_output(id);
        self.leave_removed_output(id);
        #[cfg(feature = "gpu-scanout")]
        {
            self.steer_scanout_feedback(id, false, Instant::now);
            self.scanout_feedback.forget(id);
            self.overlay_feedback.revert_output(
                id,
                self.dmabuf_default
                    .as_ref()
                    .map(super::dmabuf::DefaultFeedback::feedback),
            );
            self.overlay_feedback.forget(id);
        }
        self.end_floating_grab();

        self.space.unmap_output(&output);
        // Refresh now so `wl_surface.leave` is queued before the `global_remove` below;
        // otherwise clients are told they left an output they no longer know (foot logs
        // "unmapped from unknown output").
        self.space.refresh();
        self.reconcile_surface_membership();
        // Before `outputs.remove`: the name-only fallback reads the output's `wl_output`
        // name.
        let identity = self.take_output_identity(id);
        self.backends.remove(&id);
        self.outputs.remove(id);
        // If the remaining outputs no longer disagree on a scale, `apply()` stops
        // re-telling windows, so the windows left behind are re-told below.
        let was_mixed = self.note_output_scales();
        retire_global(self, &output);
        // Filed under this monitor's identity so a later add under a matching identity
        // gets its windows back (`State::restore_displaced`); an empty snapshot files
        // nothing, and the latest removal wins.
        //
        // The adopter's active workspace is read before the evict, for the removed event.
        let prev_active: Vec<(OutputId, usize)> = self
            .world
            .outputs()
            .into_iter()
            .filter_map(|(known, _)| {
                self.world
                    .workspaces(known)
                    .map(|work| (known, work.active))
            })
            .collect();
        let name = identity.name.clone();
        let mut removed: Option<scoot_ipc::OutputRemoved> = None;
        if let Some(evicted) = self.world.evict_output(id) {
            let adopted_by = evicted.adopted_by;
            let adopted_at = evicted.adopted_at;
            let adopted_count = evicted.snapshot.workspaces.len();
            let origin = evicted.origin;
            if !evicted.snapshot.workspaces.is_empty() {
                if let Some(origin) = evicted.origin {
                    // The name bars show ("2 DP-1") and IPC reports, until a restore clears it.
                    self.origin_names.insert(origin, identity.name.clone());
                }
                self.displaced.insert(identity, DisplacedOutput { evicted });
            }
            // Fires on every removal with an adopter, even an empty one. Emitted after the
            // `apply()` below, so a client sees the layout it describes.
            removed = adopted_by.map(|adopter| scoot_ipc::OutputRemoved {
                output: id.0,
                name: name.clone(),
                adopter: Some(adopter.0),
                adopted_start: adopted_at,
                adopted_count,
                adopter_prev_active: prev_active
                    .iter()
                    .find(|(known, _)| *known == adopter)
                    .map(|(_, active)| *active),
                adopter_active: self.world.workspaces(adopter).map(|work| work.active),
                origin: origin.and_then(|origin| self.origin_names.get(&origin).cloned()),
            });
        } else {
            // error!, not debug!: dropping the record strands the monitor's workspaces on
            // the adopter with no restore.
            tracing::error!(
                output = id.0,
                "drm: the removed output was unknown to the layout; its windows stay adopted"
            );
        }
        self.repack_outputs();
        // A narrower layout may allow a higher X scale again; re-chosen before anything
        // below configures an X window.
        #[cfg(feature = "xwayland")]
        self.refit_xwayland();
        if self.session_lock.forget_output(id, self.outputs.len()) {
            tracing::debug!(
                "session lock confirmed: the only output still owing a blank went away"
            );
            self.confirm_lock();
        }
        self.rehome_pointer();
        self.refresh_output_heads();
        self.refresh_capture_constraints();
        self.refresh_layer_zone();
        self.refresh_keyboard_focus();
        self.settle_floating_grab();
        self.apply();
        // With one scale left, `apply()` no longer tells windows their output's scale,
        // so every surface is re-told here.
        if was_mixed && !self.mixed_scales {
            self.resend_output_scale();
        }
        if let Some(event) = removed {
            self.emit_output_removed(event);
        }
        // Drop bitmaps for scales no output uses anymore, keeping memory bounded.
        sync_cursor_scales(self);
        true
    }

    /// Where a newly added output `name` goes: its `[[outputs]]` position
    /// when the file places it, else immediately past the right edge of
    /// every output there is (the union's right edge, `0` when there is
    /// nothing to measure -- which `add_output_with` rules out before
    /// calling) at y `0`.
    ///
    /// Measured off the union, not off the previous output: at
    /// `[output] scale = 2` a 1600px mode is 800 logical pixels wide, and
    /// stepping by the physical width would leave a gap no pointer
    /// coordinate belongs to. `Space` and the core both work in logical
    /// coordinates, so the union's logical right edge is the one that makes
    /// a new output adjacent. Saturating, for the same config-scale
    /// overflow rationale as [`place_in_layout`].
    fn origin_for_new_output(&self, name: &str) -> (i32, i32) {
        if let Some(position) = self.output_entries.position_for(name) {
            return position;
        }
        let mut right = 0i32;
        for output in self.outputs.iter() {
            if let Some(geometry) = self.space.output_geometry(output) {
                right = right.max(geometry.loc.x.saturating_add(geometry.size.w));
            }
        }
        (right, 0)
    }

    /// Remembers where the primary output sits for the single-output
    /// pointer paths (`clamp_to_output_union`'s fast path and the cursor's
    /// startup centre both assume they know it without a `Space` lookup).
    /// The primary's origin with exactly one output, `(0, 0)` otherwise --
    /// always recomputed, never carried, so no layout pass can leave it
    /// stale. Called wherever outputs appear, move or go away.
    fn note_primary_origin(&mut self) {
        self.primary_origin = match self.outputs.len() {
            1 => self
                .outputs
                .primary()
                .and_then(|output| self.space.output_geometry(output))
                .map(|geometry| (geometry.loc.x, geometry.loc.y))
                .unwrap_or((0, 0)),
            _ => (0, 0),
        };
    }

    /// Re-tiles the outputs after something changed an output's width or
    /// took one away: placed outputs stay exactly on their `[[outputs]]`
    /// positions, unplaced ones pack left to right in creation order from
    /// the origin, stepping over the placed ones (see [`place_in_layout`]).
    /// Returns whether any output moved.
    ///
    /// Only outputs whose origin actually changes are touched: re-mapped
    /// in the `Space`, their new position announced on the wire
    /// (`wl_output.geometry`, `xdg_output.logical_position`) through
    /// `change_current_state` with nothing but the location, and an
    /// `OutputChanged` filed with the core at the new rectangle. Mode, scale
    /// and size are left alone -- a move is not a resize -- so lock surfaces
    /// (sized, not placed) need no reconfigure, and layer surfaces (placed
    /// relative to their output) are only re-arranged. The caller refreshes
    /// the output-management heads, capture constraints and layer zones
    /// alongside whatever else it changed, so a client hears one batch.
    ///
    /// Cold: runs on a hotplug or a mode change, never per frame. One small
    /// `Vec` of moved outputs.
    pub(super) fn repack_outputs(&mut self) -> bool {
        let count = self.outputs.len();
        let mut moved: Vec<(OutputId, Output, Rect)> = Vec::new();
        let mut cursor = 0i32;
        for index in 0..count {
            let Some((id, output)) = self.outputs.at(index) else {
                continue;
            };
            let Some(geometry) = self.space.output_geometry(&output) else {
                continue;
            };
            let (origin, stepped) = place_in_layout(
                cursor,
                &output.name(),
                geometry.size.w,
                &self.output_entries,
            );
            cursor = stepped;
            let position = Point::<i32, Logical>::from(origin);
            if geometry.loc == position {
                continue;
            }
            self.space.map_output(&output, position);
            output.change_current_state(None, None, None, Some(position));
            moved.push((
                id,
                output,
                Rect::new(position.x, position.y, geometry.size.w, geometry.size.h),
            ));
        }
        self.note_primary_origin();
        if moved.is_empty() {
            return false;
        }
        // As on a resize: a drag measured against the old geometry ends.
        self.end_floating_grab();
        for (id, output, area) in &moved {
            layer_map_for_output(output).arrange();
            self.world.handle_event(CoreEvent::OutputChanged {
                id: *id,
                area: *area,
            });
        }
        true
    }

    /// Marks the screen dirty and makes sure the frame ticker is running to
    /// actually redraw it.
    pub fn request_render(&mut self) {
        self.scene_dirty = true;
        self.needs_render = true;
        self.ensure_ticking();
    }

    /// [`State::request_render`] for a change to the cursor alone (see
    /// `State::cursor_changed`, its one caller): the frame is redrawn the
    /// same way, but its damage does not count as a scene change
    /// ([`State::frame_serial`]).
    pub(super) fn request_cursor_render(&mut self) {
        self.needs_render = true;
        self.ensure_ticking();
    }

    /// Arms the frame timer if it isn't already running.
    ///
    /// At idle -- nothing to redraw, no `wait-idle` outstanding -- the timer
    /// drops itself (see `frame_tick`) instead of polling 60-odd times a
    /// second forever, which is what this compositor did before: every tick
    /// woke the process just to find `needs_render` false and go back to
    /// sleep. This is the other half of that: whatever sets `needs_render` or
    /// registers a `PendingIdle` calls this to wake it back up.
    pub fn ensure_ticking(&mut self) {
        if self.timer_armed {
            return;
        }
        self.timer_armed = true;
        // On the grid the first frame waits for the next boundary, not a
        // fixed 16 ms, so every frame of a burst stays on the grid.
        let first = super::frame_grid::first_deadline(self.frame_grid.as_ref(), Instant::now());
        if let Err(error) = self
            .loop_handle
            .insert_source(Timer::from_deadline(first), frame_tick)
        {
            // Rendering and wait-idle both depend on this timer, so a failure is logged
            // loudly even with no Result to return.
            tracing::error!(%error, "could not arm the frame timer");
            self.timer_armed = false;
        }
    }
}

pub(super) fn frame_tick(
    _now: std::time::Instant,
    _metadata: &mut (),
    state: &mut State,
) -> TimeoutAction {
    if let Some(grid) = &mut state.frame_grid {
        grid.begin_tick(Instant::now());
    }
    state.render();
    // Right after the render, so a capture gets the frame just drawn. Not part of
    // the re-arm decision: keeping the timer alive for a waiting capture would
    // defeat `ensure_ticking`'s idling.
    state.service_captures();
    state.settle_idle_waiters();
    state.settle_shots();
    // Completion comes from the SIGCHLD drain; the tick only bounds a hung child
    // and drains replies queued for a slow client.
    let look_settling = state.settle_look();
    // Completion comes from the wallpaper reaper; the tick only bounds hung runs and
    // drains replies queued for slow clients.
    let reload_wait_settling = state.settle_reload_wait();
    // Before the subscriber tails drain, so a part-written occupancy event retries
    // on this same tick.
    state.flush_workspace_events();
    state.flush_column_events();
    state.flush_switcher_baseline();
    state.flush_accessibility_events();
    state.settle_subscribers();
    if state.needs_render
        || !state.pending_idle.is_empty()
        || state.shots_draining()
        || state.subscribers_draining()
        || state.workspace_events_pending()
        || state.column_events_pending()
        || state.accessibility_events_pending()
        || look_settling
        || reload_wait_settling
    {
        super::frame_grid::rearm(state.frame_grid.as_ref(), Instant::now())
    } else {
        state.timer_armed = false;
        TimeoutAction::Drop
    }
}

/// Fires [`LOCK_VBLANK_TIMEOUT`] after a blanked frame rendered under `--tty`
/// without its vblank confirming the lock, or under `--nested` without the
/// host's commit confirming it: the fallback half of the wait (see
/// `SessionLock::await_vblank`). One shot, always dropped -- only
/// the frame that armed the deadline has a timer (re-presents while one is
/// live arm nothing; a frame drawn after the fallback took an incomplete
/// wait arms a fresh pair), so a timer only ever fires for a confirmation
/// that never came, and a stale one finds no live deadline and drops.
/// `Instant::now()` rather than the timer's own timestamp, so the bound is
/// measured against the same clock the wait was armed with.
fn blank_timeout(_now: std::time::Instant, _metadata: &mut (), state: &mut State) -> TimeoutAction {
    state.note_blank_timeout(Instant::now());
    TimeoutAction::Drop
}

impl State {
    /// Inserts the one-shot timer watching the session-lock wait's fallback
    /// deadline: the `--tty` vblank wait's and the `--nested` host-commit
    /// wait's shared timer (see `SessionLock::await_vblank`, which arms the
    /// deadline once per wait and never extends it, so exactly the frame
    /// that armed it calls this). One shot, dropped when it fires: the
    /// confirming path takes the wait first in the ordinary case, so a timer
    /// only ever fires for a confirmation that never came -- and a stale one
    /// finds no wait and drops.
    fn arm_blank_fallback(&mut self) {
        if let Err(error) = self
            .loop_handle
            .insert_source(Timer::from_duration(LOCK_VBLANK_TIMEOUT), blank_timeout)
        {
            // error!: without this timer a lock whose confirmation never arrives hangs its
            // locker forever.
            tracing::error!(
                %error,
                "could not arm the session-lock fallback timer; \
                 a lock whose confirmation never arrives will hang its locker"
            );
        }
    }
}

/// Whether `render()` must skip this frame because no presenter can show
/// it: `Some(false)` is a `--tty` session holding no DRM master (paused or a
/// failed reactivation -- see `Tty::active`), `Some(true)` is one holding it,
/// `None` is every other backend (headless, nested, and every test harness,
/// none of which has a `Tty` at all).
///
/// A free function over the flag rather than a method on `Tty` so the truth
/// table is unit-testable: no test harness can construct a `Tty` (it needs a
/// live DRM device), so a method could only ever be pinned live on `--tty`
/// hardware. The `map(Tty::is_active)` call at the `render()` gate is the
/// only caller.
fn tty_blocks_render(tty_active: Option<bool>) -> bool {
    tty_active.is_some_and(|active| !active)
}

#[cfg(test)]
mod tests {
    use scoot_core::Config;
    use smithay::reexports::calloop::EventLoop;
    use smithay::reexports::wayland_server::Display;

    use super::*;
    use crate::compositor::decorations::Appearance;
    use crate::compositor::keybindings::Keybindings;

    #[test]
    fn no_tty_never_blocks_a_render() {
        assert!(!tty_blocks_render(None));
    }

    #[test]
    fn an_active_tty_never_blocks_a_render() {
        assert!(!tty_blocks_render(Some(true)));
    }

    /// A size no renderer can build a target for. pixman refuses it without
    /// allocating anything (`_pixman_multiply_overflows_int(width, 32)` in
    /// its own `create_bits`), and GLES refuses it past
    /// `GL_MAX_RENDERBUFFER_SIZE` -- so this drives `resize_output`'s failure
    /// path under either renderer the suite runs with.
    const UNBUILDABLE: (i32, i32) = (i32::MAX, 1);

    /// A failed resize must not leave clients believing a mode nothing
    /// renders at.
    ///
    /// `set_mode` tells every bound `wl_output` client synchronously, before
    /// the render target is rebuilt, and nothing resends it afterwards -- so
    /// a `Backend::new` failure after that point used to publish a size the
    /// compositor would never draw. It mattered less while every caller
    /// treated `false` as fatal; `--nested` now keeps the session running
    /// after a failed resize (see `Host::apply_resize`), which is exactly
    /// the case that would have to live with it. Fail-first: drop the
    /// restore in `resize_output` and this reports `2147483647x1`.
    #[test]
    fn a_failed_resize_leaves_the_advertised_mode_where_it_was() {
        const CANVAS: i32 = 200;
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            1.0,
            super::super::test_support::test_renderer(),
        )
        .expect("a compositor state with a wayland socket");
        init(&mut state, CANVAS, CANVAS).expect("a headless backend");

        assert!(
            !state.resize_output(UNBUILDABLE.0, UNBUILDABLE.1),
            "a render target was somehow built at {UNBUILDABLE:?}"
        );

        let mode = state
            .outputs
            .primary()
            .expect("an output")
            .current_mode()
            .expect("a current mode");
        assert_eq!(
            (mode.size.w, mode.size.h),
            (CANVAS, CANVAS),
            "a failed resize left the output advertising a mode nothing renders at"
        );
    }

    /// The other half of the same guarantee: the render target itself is
    /// untouched, so the session keeps drawing at the size it was already at
    /// rather than at neither size.
    #[test]
    fn a_failed_resize_leaves_the_render_target_where_it_was() {
        const CANVAS: i32 = 200;
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            1.0,
            super::super::test_support::test_renderer(),
        )
        .expect("a compositor state with a wayland socket");
        init(&mut state, CANVAS, CANVAS).expect("a headless backend");

        assert!(!state.resize_output(UNBUILDABLE.0, UNBUILDABLE.1));

        let output = state.outputs.primary_id().expect("an output");
        assert_eq!(
            state.backends.get(&output).expect("a backend").size(),
            (CANVAS, CANVAS),
            "a failed resize replaced the render target with one at another size"
        );
    }

    /// The third half: the size that never rendered is taken back out of
    /// `Output::modes`, so a client binding later never learns it and the
    /// next refresh mints no `zwlr_output_mode_v1` for it. Fail-first: drop
    /// the `delete_mode` on the failure path and this reports two modes.
    #[test]
    fn a_failed_resize_leaves_no_mode_behind() {
        const CANVAS: i32 = 200;
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            1.0,
            super::super::test_support::test_renderer(),
        )
        .expect("a compositor state with a wayland socket");
        init(&mut state, CANVAS, CANVAS).expect("a headless backend");

        assert!(!state.resize_output(UNBUILDABLE.0, UNBUILDABLE.1));

        let modes = state.outputs.primary().expect("an output").modes();
        assert_eq!(
            modes
                .iter()
                .map(|mode| (mode.size.w, mode.size.h))
                .collect::<Vec<_>>(),
            vec![(CANVAS, CANVAS)],
            "a failed resize left a mode behind that nothing renders at"
        );
    }

    /// A GLES session's device is fixed at its first build: a resize and an
    /// added output both rebuild on it. What makes this more than tidiness is
    /// that the dma-buf feedback is built once, from that device's driver, and
    /// never re-sent (see `render::gles::GlesDevice`). Under pixman there is
    /// no GLES device at all, and the test says so and stops; the
    /// `SCOOT_TEST_RENDERER=gpu` run is the one that pins it. Which device a
    /// pinned build lands on when it is *not* the preferred one is pinned in
    /// `render/gles.rs`'s own tests, on real devices.
    #[test]
    fn a_gles_session_rebuilds_on_the_device_it_started_on() {
        const CANVAS: i32 = 64;
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let renderer = super::super::test_support::test_renderer();
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            1.0,
            renderer,
        )
        .expect("a compositor state with a wayland socket");
        init(&mut state, CANVAS, CANVAS).expect("a headless backend");

        let Some(first) = state.gles_device() else {
            assert_eq!(renderer, crate::cli::RendererKind::Pixman);
            return;
        };
        assert!(state.resize_output(CANVAS + 16, CANVAS), "a resize");
        add_output(&mut state, "headless-2", CANVAS, CANVAS).expect("a second output");
        assert_eq!(state.backends.len(), 2);
        for backend in state.backends.values() {
            assert_eq!(
                backend.gles_device(),
                Some(first),
                "a rebuilt GLES backend moved off the session's device"
            );
        }
    }

    /// `add_output`'s failure path leaves nothing behind: no output in
    /// `State::outputs` or the core, nothing mapped in the `Space`, and the
    /// `wl_output` global `create_output` made is gone again. Driven with a
    /// size no renderer builds, under either renderer.
    #[test]
    fn a_failed_add_output_takes_back_its_global_and_mapping() {
        const CANVAS: i32 = 64;
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            1.0,
            super::super::test_support::test_renderer(),
        )
        .expect("a compositor state with a wayland socket");
        init(&mut state, CANVAS, CANVAS).expect("a headless backend");

        assert!(add_output(&mut state, "headless-2", UNBUILDABLE.0, UNBUILDABLE.1).is_err());
        assert_eq!(state.outputs.iter().count(), 1, "nothing registered");
        assert_eq!(state.backends.len(), 1, "no backend");
        assert_eq!(state.space.outputs().count(), 1, "nothing left mapped");

        let output = create_output(&mut state, "headless-3", CANVAS, CANVAS, (CANVAS, 0));
        let global = output
            .user_data()
            .get::<OutputGlobal>()
            .expect("create_output records its global")
            .0
            .clone();
        let backend = state.display_handle.backend_handle();
        assert!(backend.global_info(global.clone()).is_ok());
        discard_output(&mut state, &output);
        // Withdrawn at once, but kept for a bind already in flight (see `retire_global`).
        let info = backend
            .global_info(global.clone())
            .expect("the global survives its grace period");
        assert!(info.disabled, "the global is withdrawn at once");
        let deadline = Instant::now() + Duration::from_secs(5);
        while backend.global_info(global.clone()).is_ok() && Instant::now() < deadline {
            event_loop
                .dispatch(Some(Duration::from_millis(10)), &mut state)
                .expect("the event loop dispatches");
        }
        assert!(
            backend.global_info(global).is_err(),
            "the wl_output global outlived its discarded output"
        );
        assert_eq!(state.space.outputs().count(), 1);
    }

    #[test]
    fn a_masterless_tty_blocks_a_render() {
        assert!(tty_blocks_render(Some(false)));
    }
}
