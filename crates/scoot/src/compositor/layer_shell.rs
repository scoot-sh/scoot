//! `wlr-layer-shell-unstable-v1`: the surfaces that aren't windows.
//!
//! A bar, a dock, a wallpaper, a launcher or a notification popup is not an
//! `xdg_toplevel` -- it doesn't belong in the scrolling layout, it anchors
//! itself to screen edges, and it decides whether it sits above or below
//! ordinary windows. This module is everything scoot needs for those:
//! creating them, keeping them arranged, letting the pointer reach them, and
//! taking whatever they reserve off the area [`scoot_core`] arranges windows
//! within.
//!
//! ## What does the arranging
//!
//! Smithay's [`LayerMap`] (one per [`Output`], reached with
//! [`layer_map_for_output`]) already implements the protocol's geometry
//! rules -- anchors, margins, the `-1` "don't push me around" exclusive zone,
//! the implied exclusive edge when a surface is anchored to three sides -- and
//! hands back both each surface's rectangle and
//! [`LayerMap::non_exclusive_zone`], the part of the output nothing reserved.
//! scoot does not reimplement any of that; what it owns is *when* to
//! re-arrange, where the results sit in the render stack, and how that zone
//! reaches the core.
//!
//! ## The zone, and why it can't just be `OutputChanged`
//!
//! `scoot_core` keeps two rectangles per output now: `area` (the whole
//! screen, which is what `scoot msg outputs` reports and what a client sees
//! through `wl_output`) and `usable` (what windows are arranged within). A
//! bar shrinks the second, never the first -- pushing the shrunken rectangle
//! through `OutputChanged` instead would have made the compositor report a
//! 1600x970 screen to an agent that asked how big the display is. See
//! [`scoot_core::Event::OutputUsableAreaChanged`].
//!
//! ## Keyboard focus
//!
//! The protocol's `keyboard_interactivity` is honoured here, and
//! [`LayerFocus`] is the whole policy: `none` never takes the keyboard,
//! `exclusive` on `top`/`overlay` takes it the moment the surface maps and
//! keeps it until it unmaps (a launcher, a lock screen), and everything else
//! that wants keys at all is click-to-focus like a window. That last bucket
//! deliberately includes `exclusive` on `bottom`/`background`, which the
//! spec explicitly allows ("for the bottom and background layers, the
//! compositor is allowed to use normal focus semantics") and which is the
//! only sane answer to a wallpaper asking to swallow every keystroke.
//!
//! Two things about *where* that decision is applied, both load-bearing:
//!
//! - It is **derived, not stored**. [`State::layer_keyboard_focus`] re-reads
//!   the layer map every time keyboard focus is refreshed, so "top-most
//!   exclusive surface wins", "focus comes back when it unmaps", and "focus
//!   falls to the next exclusive surface when this one dies" all fall out
//!   rather than needing their own bookkeeping. The one thing stored is
//!   which surface a *click* focused, because nothing else records that --
//!   and it is forgotten again the moment that surface stops wanting the
//!   keyboard, so a click focuses a surface exactly once rather than
//!   outliving the state it was made against.
//! - It overrides **only the keyboard**. `arrangement.focused`, the focus
//!   ring, `set_activated` and `scoot msg windows`' `focused` flag all keep
//!   tracking the window -- which is the one focus will return to, and is
//!   what an agent driving this compositor is asking about. A layer surface
//!   holding the keyboard is deliberately not a window and does not pretend
//!   to be one.
//!
//! One exception to "mine until I unmap", from the pointer side: a press that
//! lands anywhere but on a mapped `exclusive` surface whose namespace is
//! one of [`TRANSIENT_NAMESPACES`] sends it `closed` (see
//! [`State::dismiss_launcher_on_outside_press`]). The surface keeps the
//! keyboard until it does unmap, so this stores nothing and every other
//! `exclusive` surface -- a layer-shell locker, a password prompt -- is
//! untouched.
//!
//! Keybindings are matched in `input.rs`'s `key()` *before* anything is
//! forwarded to the focused client, so they keep working while an exclusive
//! layer surface holds the keyboard. That is what makes it safe to let a
//! full-screen client take every keystroke: the VT-switch bindings, and
//! `quit`, are still reachable if it wedges.
//!
//! ## Guard discipline
//!
//! [`layer_map_for_output`] hands out a `MutexGuard` over per-output state,
//! and its own documentation is explicit that holding two for the same output
//! deadlocks. Every function here therefore takes one, uses it, and drops it
//! before calling anything that could take another -- in particular before
//! [`State::apply`], which re-enters Smithay through configures and focus
//! changes.

use scoot_core::{Event as CoreEvent, Rect};
use smithay::desktop::{LayerSurface, WindowSurfaceType, layer_map_for_output};
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_output::WlOutput;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{IsAlive, Logical, Point};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::wlr_layer::{
    Anchor, ExclusiveZone, KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface,
    LayerSurfaceCachedState, WlrLayerShellHandler, WlrLayerShellState,
};
use smithay::wayland::shell::xdg::PopupSurface;

use super::State;
use super::output_clip::output_holds_point;

pub(super) mod occlusion;
#[cfg(test)]
mod tests;

/// The layer-shell namespace `scootlaunch` creates its panel with.
pub(super) const LAUNCHER_NAMESPACE: &str = "scootlaunch";

/// The layer-shell namespace scootnotify's notification center opens with.
pub(super) const NOTIFY_CENTER_NAMESPACE: &str = "scootnotify-center";

/// The transient panels a press outside an `exclusive` surface closes (see
/// [`State::dismiss_launcher_on_outside_press`]): the launcher and the
/// notification center, both opened for a moment and dismissed by a click
/// elsewhere. Every other `exclusive` surface (a locker, a password
/// prompt) is left alone.
pub(super) const TRANSIENT_NAMESPACES: [&str; 2] = [LAUNCHER_NAMESPACE, NOTIFY_CENTER_NAMESPACE];

/// The layers drawn in front of ordinary windows, front-most first -- the
/// order both the render stack and pointer hit-testing walk them in.
pub(super) const ABOVE_WINDOWS: [Layer; 2] = [Layer::Overlay, Layer::Top];
/// What stays above windows while a fullscreen window covers the output: the
/// overlay layer only (see [`above_windows`]).
const ABOVE_FULLSCREEN: [Layer; 1] = [Layer::Overlay];

/// The layers above windows on one output, front-most first:
/// [`ABOVE_WINDOWS`], or just the overlay while a fullscreen window covers
/// that output.
///
/// The one decision the three readers of "what is on top" share -- the
/// render stack (`render/elements.rs`), pointer hit-testing
/// ([`State::layer_surface_under`], and through it clicks) and exclusive
/// keyboard focus ([`State::layer_keyboard_focus`]) -- so a bar hidden under
/// a fullscreen video can neither be seen, nor clicked through the video's
/// top edge, nor hold the keyboard. The overlay layer stays in all three: a
/// notification or an OSD (volume, a lock screen built on layer-shell) is
/// exactly what should show over a video. The bottom and background layers
/// are below every window already and are not affected.
///
/// Consequences worth knowing: a launcher that maps on the *top* layer while
/// a fullscreen window covers its output is neither shown nor given the
/// keyboard until the fullscreen window stops covering; and one that already
/// held the keyboard loses it to the window the moment that window starts
/// covering (the focused window going fullscreen hides it -- `apply()`'s
/// keyboard refresh re-derives focus with the top layer excluded), getting
/// it back once the output is uncovered. Launchers that use the overlay
/// layer (fuzzel's default) are unaffected.
pub(super) fn above_windows(covered_by_fullscreen: bool) -> &'static [Layer] {
    if covered_by_fullscreen {
        &ABOVE_FULLSCREEN
    } else {
        &ABOVE_WINDOWS
    }
}
/// ...and the ones drawn behind them, again front-most first.
pub(super) const BELOW_WINDOWS: [Layer; 2] = [Layer::Bottom, Layer::Background];

/// What a layer surface may do with the keyboard right now: the protocol's
/// `keyboard_interactivity`, resolved against the layer it sits on and
/// whether it is actually mapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LayerFocus {
    /// Never takes keyboard focus: `none` (the protocol's default, and what
    /// every bar, wallpaper and notification daemon asks for), or a surface
    /// that isn't mapped yet -- or isn't any more.
    Never,
    /// Takes keyboard focus when clicked, and loses it when something else
    /// is clicked: `on_demand` anywhere, and `exclusive` on the two layers
    /// the spec lets a compositor apply normal focus semantics to.
    OnDemand,
    /// Takes keyboard focus as soon as it maps and holds it until it
    /// unmaps: `exclusive` on `top`/`overlay`.
    Exclusive,
}

/// Reads [`LayerFocus`] off a layer surface's committed state.
///
/// One `with_states` lock (Smithay's `cached_state()` returns a `Copy`
/// snapshot), and it reads the *current* state rather than the pending one:
/// `keyboard_interactivity` is double-buffered, so what the client asked for
/// only counts once it has committed.
///
/// `last_acked` is what says "mapped". Smithay's own `pre_commit_hook`
/// maintains it exactly that way (`wlr_layer/mod.rs`: it is set from the
/// acked configure when a buffer is attached and cleared again when one is
/// removed, with its doc comment "Reset to `None` when the surface
/// unmaps"), which is stronger than "is in the layer map": a surface that
/// committed but never attached a buffer, or that unmapped itself by
/// attaching a null buffer, is still in the map. Neither should be able to
/// hold the keyboard while nothing of it is on screen.
fn layer_focus(layer: &LayerSurface) -> LayerFocus {
    let state = layer.cached_state();
    if state.last_acked.is_none() {
        return LayerFocus::Never;
    }
    match state.keyboard_interactivity {
        KeyboardInteractivity::None => LayerFocus::Never,
        KeyboardInteractivity::OnDemand => LayerFocus::OnDemand,
        KeyboardInteractivity::Exclusive => match state.layer {
            Layer::Overlay | Layer::Top => LayerFocus::Exclusive,
            Layer::Bottom | Layer::Background => LayerFocus::OnDemand,
        },
    }
}

/// The `exclusive` surface on `output`'s map that should hold the keyboard,
/// if one should at all -- one output's share of
/// [`State::layer_keyboard_focus`]'s derivation.
///
/// Walks `overlay` then `top`, most recently mapped first, which is the same
/// front-to-back order the render stack and pointer hit-testing use: the
/// spec leaves "top-most" within one layer implementation-defined, and
/// answering it the same way everywhere means the surface that takes the
/// keyboard is the one actually drawn in front.
///
/// Takes one layer-map guard and drops it before returning, per this
/// module's guard discipline.
///
/// `covered_by_fullscreen` narrows the walk to the overlay layer, as
/// [`above_windows`] describes: a top-layer surface hidden under a fullscreen
/// window must not hold the keyboard.
fn exclusive_on(output: &Output, covered_by_fullscreen: bool) -> Option<LayerKeyboardFocus> {
    let map = layer_map_for_output(output);
    for &layer in above_windows(covered_by_fullscreen) {
        let exclusive = map
            .layers_on(layer)
            .rev()
            .find(|found| layer_focus(found) == LayerFocus::Exclusive);
        if let Some(found) = exclusive {
            return Some(LayerKeyboardFocus {
                surface: found.wl_surface().clone(),
                exclusive: true,
            });
        }
    }
    None
}

impl WlrLayerShellHandler for State {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    /// A client asked for a layer surface. It has no size, no buffer and no
    /// committed state yet: everything that decides where it goes arrives
    /// with its first commit, which is also when it gets its first configure
    /// (see [`State::commit_layer_surface`]).
    ///
    /// `output` is the client's request for which screen to appear on. It is
    /// allowed to be `None`, which the protocol defines as "the compositor
    /// chooses" (generally the one the user most recently interacted with);
    /// scoot chooses the output under the pointer, falling back to the
    /// primary when the pointer names no output -- the same rule new windows
    /// use (see `State::pointer_output`).
    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        output: Option<WlOutput>,
        layer: Layer,
        namespace: String,
    ) {
        let requested = output.as_ref().and_then(Output::from_resource);
        // Cold path (once per layer surface), so the geometry scan costs
        // nothing beside the map and configure beside it. No allocation:
        // each leg hands back an `Output` (`Arc` bump) or nothing.
        let Some(output) = requested
            .or_else(|| self.pointer_output())
            .or_else(|| self.outputs.primary().cloned())
        else {
            // No output at all. Unreachable in this compositor (`headless::init`
            // creates one before the event loop starts and nothing removes
            // it), but it is a client-facing path, so it closes the surface
            // rather than panicking or leaving it mapped nowhere: `closed` is
            // exactly what the protocol says a compositor sends when a layer
            // surface can no longer be shown, and every layer-shell client
            // already handles it (that is how they survive an unplugged
            // monitor).
            tracing::warn!(%namespace, "no output for a layer surface; closing it");
            surface.send_close();
            return;
        };
        tracing::debug!(%namespace, ?layer, "layer surface created");
        let layer_surface = LayerSurface::new(surface, namespace);
        if let Err(error) = layer_map_for_output(&output).map_layer(&layer_surface) {
            // `AlreadyMapped` is the only variant, and it cannot happen for a
            // surface this handler just created: Smithay refuses a second
            // role on the same `wl_surface` before ever reaching here. Logged
            // rather than unwrapped (anvil unwraps) because a panic in a
            // compositor takes every client's session with it.
            tracing::warn!(%error, "could not map a layer surface");
        }
        // Its own output's scale, now that its output is known: until here
        // it had only `new_surface`'s guess, the pointer's output -- and a
        // bar started per output at login is exactly the surface whose
        // output the pointer is not on. Before the first configure, so the
        // first buffer is drawn at the right scale.
        super::output_scale::tell_scale(
            layer_surface.wl_surface(),
            super::output_scale::scale_of(&output),
        );
        // Nothing is drawn yet -- there is no buffer -- but `map_layer` has
        // already arranged, and an arrangement is what the first configure
        // will be built from.
        self.refresh_layer_zone();
    }

    /// A layer surface adopted a popup (`zwlr_layer_surface_v1.get_popup`):
    /// checked, never tracked -- `XdgShellHandler::new_popup` already
    /// tracked it, and a second `track_popup` would put a second node for it
    /// in the layer's tree. A popup that already had a parent, or was
    /// already configured, is refused: see `popup_parent::check_adoption`.
    ///
    /// An adopted popup takes the layer surface's scale (see
    /// `output_scale.rs`): created parentless, it had only `new_surface`'s
    /// guess until now.
    fn new_popup(&mut self, parent: WlrLayerSurface, popup: PopupSurface) {
        super::popup_parent::check_adoption(&popup);
        super::output_scale::inherit_scale(popup.wl_surface(), parent.wl_surface());
    }

    /// The client destroyed its layer surface, or disconnected.
    ///
    /// Smithay calls this from the object's own destructor, so it runs for an
    /// implicit disconnect too. `LayerMap::cleanup` in the render loop is the
    /// second line of defence for the one case this cannot cover: an
    /// implicit destruction whose callback order leaves the `wl_surface`
    /// already dead.
    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        // First, before anything that can return early: the surface outlives
        // its role (the client keeps the `wl_surface` -- it may even commit
        // to it again), and Smithay answers that later commit from the reset
        // state its own destruction handler leaves behind. See
        // [`State::neutralize_destroyed_layers`].
        self.layers_awaiting_neutralize
            .push(surface.wl_surface().clone());
        self.mapped_layers.remove(surface.wl_surface());
        // The output whose map actually holds it, not the primary one: a
        // client may name any output in `get_layer_surface`, and unmapping
        // from the wrong map would leave the dead surface arranged forever --
        // holding an `Arc` to it, and leaving `clicked_layer` pointing at a
        // surface nobody can reach. `render()`'s per-output `cleanup()` is no
        // safety net for that: it sweeps every output's own map, so a surface
        // arranged on the wrong one is never even visited.
        let Some(output) = self.output_of_layer_role(&surface) else {
            return;
        };
        {
            let mut map = layer_map_for_output(&output);
            let Some(layer) = map
                .layers()
                .find(|layer| layer.layer_surface() == &surface)
                .cloned()
            else {
                return;
            };
            map.unmap_layer(&layer);
            if self.clicked_layer.as_ref() == Some(&layer) {
                self.clicked_layer = None;
            }
        }
        // Whatever it was reserving is free again, and the screen still shows
        // it until something redraws.
        self.refresh_layer_zone();
        // Explicitly, not via `refresh_layer_zone`: that one returns early
        // when the zone did not move, which is exactly what a launcher
        // reserving nothing does on its way out -- and it is the surface
        // most likely to have been holding the keyboard.
        self.refresh_keyboard_focus();
        self.request_render();
    }
}

impl State {
    /// Handles a commit on `surface` if it is a layer surface, and reports
    /// whether it was one.
    ///
    /// Three things happen here, in this order, and the order is the
    /// protocol's rather than a preference: re-arrange (the commit may have
    /// changed anchors, margins, size or exclusive zone), *then* send the
    /// initial configure if this is the first commit -- the spec requires the
    /// initial configure to answer the initial commit, and arranging first is
    /// what makes it carry a size that respects what the client just asked
    /// for -- and only then tell the core what is left over.
    pub(super) fn commit_layer_surface(&mut self, surface: &WlSurface) -> bool {
        // Which output's map this surface is in, not the primary one: a
        // client may name any output in `get_layer_surface`, and a commit on
        // a surface the primary's map does not hold would otherwise be read
        // as "not a layer surface at all" -- so its initial configure would
        // never be sent and the client would wait for one forever.
        let Some(output) = self.output_of_layer(surface) else {
            return false;
        };
        let (found, touches_keyboard, mapped) = {
            let mut map = layer_map_for_output(&output);
            let Some(layer) = map
                .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                .cloned()
            else {
                return false;
            };
            map.arrange();
            if layer.layer_surface().has_pending_changes() {
                // Covers both the initial configure (which
                // `has_pending_changes` reports until it has been sent) and
                // any size `arrange` just changed. `send_pending_configure`
                // is a no-op otherwise, so a bar redrawing at its own frame
                // rate does not get configured on every frame.
                layer.layer_surface().send_pending_configure();
            }
            let focus = layer_focus(&layer);
            // A click is spent the moment the surface it landed on stops
            // wanting the keyboard -- it committed `none`, or attached a
            // null buffer to unmap itself. Forgotten here rather than left
            // for [`State::layer_keyboard_focus`] to keep ignoring, because
            // that check is re-derived on every refresh while this field is
            // remembered: a surface going `on_demand` -> `none` ->
            // `on_demand` (a bar collapsing and re-opening a search field, a
            // notification daemon closing and re-opening an inline reply)
            // would otherwise take the keyboard straight back on the second
            // transition, with no new click, while the focus ring and
            // `scoot msg windows` still name the window.
            //
            // This commit is the only place that transition can be seen:
            // `layer_focus` reads committed state, so it changes only when
            // this surface commits -- destruction is `layer_destroyed`'s job
            // and a dead client is `forget_dead_clicked_layer`'s. The
            // `Exclusive` -> `OnDemand` relaxation deliberately *keeps* the
            // click (see [`State::click_layer`]); it never passes through
            // `Never`, so it does not come through here.
            if focus == LayerFocus::Never && self.clicked_layer.as_ref() == Some(&layer) {
                self.clicked_layer = None;
            }
            // Both halves are needed, and the second is the easy one to
            // miss: a surface that *stops* wanting the keyboard reads as
            // `Never` here, and without `keyboard_on_layer` nothing would
            // ever take the focus back off it. That second half is also what
            // makes the clear above reach a refresh: whenever
            // `clicked_layer` is set, the last refresh found *something* on
            // a layer (that surface, or an exclusive one in front of it), so
            // `keyboard_on_layer` is true.
            let mapped = layer.cached_state().last_acked.is_some();
            (
                true,
                focus != LayerFocus::Never || self.keyboard_on_layer,
                mapped,
            )
        };
        if mapped {
            self.mapped_layers.insert(surface.clone());
        } else if self.mapped_layers.remove(surface) {
            // Was mapped, now isn't: Smithay's unmap reset has just put the
            // default back into pending, and whatever commits next -- a
            // second null commit on an already-hidden surface, which wlroots
            // treats as a no-op -- would trip the size validation on it.
            // Neutralized now, while this commit's own validation already
            // passed on the real description. Never fires for a surface that
            // was never mapped, so an initial commit with no description at
            // all still fails loudly with `invalid_size`.
            neutralize_pending_anchor(surface);
        }
        self.refresh_layer_zone();
        if touches_keyboard {
            // Gated so the overwhelmingly common commit -- a bar with
            // `keyboard_interactivity: none` redrawing its clock -- costs
            // one already-loaded `Copy` snapshot and a bool, not a second
            // walk of the layer map.
            self.refresh_keyboard_focus();
        }
        found
    }

    /// Neutralizes every surface whose layer role has just been destroyed.
    ///
    /// Runs from `dispatch.rs`'s post-destruction hook, which is the only
    /// thing that runs *after* Smithay's own destruction handler -- and the
    /// neutralize has to run after it, because that handler resets the
    /// surface's layer state to its default (no anchors, zero size) once
    /// [`WlrLayerShellHandler::layer_destroyed`] has already returned.
    ///
    /// Without this, the client's next commit on the surviving `wl_surface`
    /// trips the role's commit-time size validation on that default ("width
    /// 0 requested without setting left and right anchors") and the client
    /// is killed with `invalid_size`. That is exactly what a launcher does
    /// when it is dismissed -- destroy the role, attach a null buffer,
    /// commit -- so every overlay dismissal killed its whole client
    /// (measured 4/4 with DankMaterialShell; see
    /// `https://linear.app/yackey-labs/issue/YAC-613`, gap 1).
    ///
    /// Anchoring everything is the neutral choice, not a lie about geometry:
    /// a zero size with both anchors set is the protocol's own "the
    /// compositor chooses" shape, so validation passes, and nothing reads
    /// this state again afterwards -- the surface is in no layer map, so no
    /// `arrange` and no configure ever consults it. Dead surfaces (a client
    /// that died with its role) are skipped: there is no one left to commit.
    pub(super) fn neutralize_destroyed_layers(&mut self) {
        for surface in std::mem::take(&mut self.layers_awaiting_neutralize) {
            neutralize_pending_anchor(&surface);
        }
    }

    /// The output whose [`LayerMap`](smithay::desktop::LayerMap) holds the
    /// layer surface rooted at `surface`, if any.
    ///
    /// The lookup that replaces "the one output there is" wherever a layer
    /// surface's *own* output is what is wanted -- a commit on it, its
    /// destruction, or the geometry an IME popup is placed against.
    ///
    /// Costs one map lock and one layer scan per output until it hits. That
    /// is one *extra* lock and scan on the per-commit path even with a single
    /// output, since the caller then re-takes the map for `arrange()`: an
    /// uncontended `Mutex` and a walk of a list with a handful of entries,
    /// against a commit that already locks that same map and walks it. The
    /// alternative -- handing the found `LayerSurface` back so the caller
    /// need not re-search -- would mean holding the guard across the caller's
    /// own `layer_map_for_output`, which is exactly the double-take this
    /// module's guard discipline forbids.
    pub(super) fn output_of_layer(&self, surface: &WlSurface) -> Option<Output> {
        self.outputs
            .iter()
            .find(|output| {
                layer_map_for_output(output)
                    .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                    .is_some()
            })
            .cloned()
    }

    /// [`State::output_of_layer`] by role object rather than by `wl_surface`.
    ///
    /// `layer_destroyed` needs this one: it runs from the role object's own
    /// destructor, where the `wl_surface` may already be dead -- and
    /// `LayerMap::layer_for_surface` answers `None` for a dead surface, which
    /// would leave the unmap this lookup exists to perform undone.
    fn output_of_layer_role(&self, role: &WlrLayerSurface) -> Option<Output> {
        self.outputs
            .iter()
            .find(|output| {
                layer_map_for_output(output)
                    .layers()
                    .any(|layer| layer.layer_surface() == role)
            })
            .cloned()
    }

    /// Recomputes what layer surfaces have left for windows and tells the
    /// core, if it changed.
    ///
    /// Cheap to call often, which is why every mutation above just calls it:
    /// the comparison against what the core already has means a bar that
    /// repeats the same exclusive zone on every frame costs one rectangle
    /// comparison per output, not a re-layout.
    ///
    /// One zone per output: a bar's exclusive zone shrinks the usable area
    /// of the output the bar is mapped on, and no other's (see
    /// `outputs.rs`'s "one scrolling strip per output"). Each output's map
    /// already arranges in that output's local coordinates; the translation
    /// by the output's origin is what files it in the global coordinates the
    /// core lays out in. A single `apply()` at the end covers every output
    /// whose zone moved, so two bars committing in one dispatch still lay
    /// out once.
    ///
    /// No allocation on this per-commit path: each step clones its `(id,
    /// output)` -- an `Arc` bump -- and `usable_area` answers by value.
    pub(super) fn refresh_layer_zone(&mut self) {
        let count = self.outputs.len();
        let mut changed = false;
        for index in 0..count {
            let Some((id, output)) = self.outputs.at(index) else {
                continue;
            };
            let geometry = self.space.output_geometry(&output);
            // The zone is output-local; the core's rectangles are global. The
            // translation is what makes "one output at (0, 0)" a fact about
            // the setup rather than an assumption baked into the arithmetic.
            let origin = geometry.map(|geometry| geometry.loc).unwrap_or_default();
            // The guard is gone by the end of the statement (both answer by
            // value), so the `handle_event` below never runs under a
            // layer-map lock.
            let map = layer_map_for_output(&output);
            let zone = map.non_exclusive_zone();
            let reserved = map.layers().any(Self::reserves_space);
            drop(map);
            // With nothing reserved, the usable area is the whole output --
            // the `Space` geometry, not the layer map's zone. The two round
            // `physical / scale` differently at fractional scales (the
            // `Space` takes `ceil`, the layer map `round`, both verified
            // against the pinned Smithay's `desktop/space/mod.rs` and
            // `desktop/wayland/layer.rs`): at 1.5 a 1280-wide output is 854
            // logical pixels to one and 853 to the other. Filing the zone
            // made every reload onto such a scale (and every map or commit
            // of a reservation-free layer surface) shrink `usable` one pixel
            // below `rect`, while a session started at that scale -- which
            // files the geometry through `OutputAdded` before any zone
            // exists -- reported the two equal. With a bar mapped the zone
            // stands: it is the reservation, legitimately smaller.
            let area = if reserved {
                Rect::new(
                    origin.x.saturating_add(zone.loc.x),
                    origin.y.saturating_add(zone.loc.y),
                    zone.size.w,
                    zone.size.h,
                )
            } else {
                geometry.map_or(
                    Rect::new(origin.x, origin.y, zone.size.w, zone.size.h),
                    |geometry| {
                        Rect::new(
                            geometry.loc.x,
                            geometry.loc.y,
                            geometry.size.w,
                            geometry.size.h,
                        )
                    },
                )
            };
            // Nothing to do when it hasn't moved -- and this is the common
            // case, since every commit a bar makes comes through here while
            // its exclusive zone stays exactly the same.
            if self.world.usable_area(id) == Some(area) {
                continue;
            }
            self.world
                .handle_event(CoreEvent::OutputUsableAreaChanged { id, area });
            changed = true;
        }
        if changed {
            self.apply();
        }
    }

    /// Whether `layer` reserves output space: an explicit exclusive zone on
    /// an edge Smithay's `arrange` narrows the non-exclusive zone for.
    ///
    /// This mirrors the pinned Smithay's shrink decision
    /// (`LayerMap::arrange` with `effective_exclusive_edge`,
    /// `src/desktop/wayland/layer.rs`): only `ExclusiveZone::Exclusive` with
    /// an edge -- the explicit one, or the one the anchor implies (one
    /// anchored side, or three, whose complement takes the edge) -- narrows
    /// the zone. Anything else (`0`, `-1`, or an exclusive zone with no
    /// usable edge, which Smithay demotes to `Neutral`) leaves the zone the
    /// whole output, so [`State::refresh_layer_zone`] files the output
    /// geometry instead. The catch-all is deliberately non-panicking, unlike
    /// Smithay's `unreachable!`: no client-set anchor may take the compositor
    /// down, whatever Smithay does with it.
    fn reserves_space(layer: &LayerSurface) -> bool {
        Self::reserves_space_state(&layer.cached_state())
    }

    /// The [`reserves_space`](Self::reserves_space) decision as a pure
    /// function of the committed protocol state, so the anchor/edge matrix
    /// is unit-testable without a live surface.
    fn reserves_space_state(data: &LayerSurfaceCachedState) -> bool {
        if !matches!(data.exclusive_zone, ExclusiveZone::Exclusive(_)) {
            return false;
        }
        if data.exclusive_edge.is_some() {
            return true;
        }
        // The anchor-implied edge (`implied_exclusive_edge_for_anchor` at
        // the pinned rev): one anchored side names its own edge, three name
        // the missing side's, and anything else names none.
        matches!(data.anchor.bits().count_ones(), 1 | 3)
    }

    /// The output containing `position`, in the same global logical
    /// coordinates the pointer moves in, and where that output sits in them
    /// -- the one a hit test at that point, or a focus derivation for the
    /// pointer sitting there, belongs to, and the origin its map's local
    /// coordinates are translated by.
    ///
    /// The first output in creation order whose geometry holds the point, so
    /// the answer is deterministic where two geometries touch. `None` over
    /// no output at all: the pointer starts at the origin before any output
    /// exists, and a client-driven absolute move can name any coordinate, so
    /// "nowhere" is a real answer and it misses rather than hitting another
    /// screen's surface.
    ///
    /// The output under `position`, if any, plus its logical origin -- shared
    /// with the session-lock focus and hit-testing, which resolve the same
    /// question over lock surfaces rather than layer maps.
    ///
    /// Costs one geometry lookup per output until it hits -- on the
    /// per-motion hot path, but a linear scan over a handful of outputs
    /// against a hit test that already locks a map and walks a surface tree.
    /// The geometry is answered once and handed back with the output, so the
    /// hit test does not look it up a second time for the origin.
    pub(super) fn output_under(
        &self,
        position: Point<f64, Logical>,
    ) -> Option<(Output, Point<i32, Logical>)> {
        self.outputs.iter().find_map(|output| {
            // The shared-edge rule the window hit test uses too (see
            // `output_clip::output_holds_point`).
            self.space.output_geometry(output).and_then(|geometry| {
                output_holds_point(geometry, position).then(|| (output.clone(), geometry.loc))
            })
        })
    }

    /// The output under the pointer right now, if the pointer is over one.
    ///
    /// What new windows open on (`shell.rs` files `WindowOpened` under this
    /// output's id, falling back to the primary when the pointer names no
    /// output) and what `output_of_window` reports for a window with no
    /// bounding box yet -- the milestone-19 focus decision in both cases: the
    /// pointer position picks the output, then the existing derivation
    /// applies unchanged. `None` when the seat has no pointer (unreachable
    /// past startup) or the pointer rests over no output (absolute motion is
    /// never clamped, and uneven outputs leave dead zones), in which case
    /// both callers fall back to the primary.
    ///
    /// Cold path (once per window-open, per announce, per `wl_output` bind),
    /// so the geometry scan costs nothing beside the hit tests beside it.
    pub(super) fn pointer_output(&self) -> Option<Output> {
        let pointer = self.seat.get_pointer()?;
        let (output, _) = self.output_under(pointer.current_location())?;
        Some(output)
    }

    /// The layer surface under `position` on one of `layers`, if any, plus
    /// the specific (sub)surface within it and where that sits globally --
    /// the same shape [`State::surface_under`] returns for a window.
    ///
    /// Split by layer group rather than searched all at once because the two
    /// groups sit on opposite sides of the window stack: overlay and top win
    /// over any window, background and bottom lose to every one of them.
    pub(super) fn layer_surface_under(
        &self,
        layers: &[Layer],
        position: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        self.layer_hit(layers, position)
            .map(|hit| (hit.surface, hit.location))
    }

    /// The layer surface itself under `position`, for deciding what a click
    /// focuses. Same hit test as [`State::layer_surface_under`] -- the
    /// client's input region, not the bounding box.
    pub(super) fn layer_under(
        &self,
        layers: &[Layer],
        position: Point<f64, Logical>,
    ) -> Option<LayerSurface> {
        self.layer_hit(layers, position).map(|hit| hit.layer)
    }

    /// The one hit test behind both of the above.
    ///
    /// Returns the owning layer surface as well as the (sub)surface actually
    /// under the pointer, because a click needs the former (what takes
    /// keyboard focus is the layer surface, not whichever subsurface of it
    /// was clicked) and pointer motion needs the latter. The extra
    /// [`LayerSurface`] is an `Arc` clone -- two atomics -- against a surface
    /// tree walk that already takes a lock per node, which is why this is one
    /// function rather than two loops: pointer motion runs this at libinput's
    /// rate, and a second walk would have cost far more than the clone.
    ///
    /// The output under the pointer, not the primary one: each output has a
    /// layer map of its own, arranged in that output's local coordinates, so
    /// hit-testing the wrong map is both a miss (a position over another
    /// output falls outside this map's extent) and, where two outputs'
    /// extents overlap the same local point, a hit on the wrong screen's
    /// surface. A position over no output misses -- see
    /// [`State::output_under`].
    ///
    /// The top layer is skipped on an output a fullscreen window covers (see
    /// [`above_windows`]): a bar that is not drawn must not take the click
    /// meant for the video under it. Checked here, per hit, rather than by
    /// every caller passing a narrowed list, because only here is the output
    /// under the pointer known.
    fn layer_hit(&self, layers: &[Layer], position: Point<f64, Logical>) -> Option<LayerHit> {
        let (output, origin) = self.output_under(position)?;
        let local = position - origin.to_f64();
        let hide_top = layers.contains(&Layer::Top) && self.covered_by_fullscreen(&output);
        let map = layer_map_for_output(&output);
        for &layer in layers {
            if hide_top && layer == Layer::Top {
                continue;
            }
            let Some(found) = map.layer_under(layer, local) else {
                continue;
            };
            // A layer surface the map holds always has a geometry; the
            // `Option` is `layer_geometry`'s answer for one that was never
            // mapped here, which `layer_under` cannot return.
            let Some(geometry) = map.layer_geometry(found) else {
                continue;
            };
            if let Some((surface, surface_location)) =
                found.surface_under(local - geometry.loc.to_f64(), WindowSurfaceType::ALL)
            {
                return Some(LayerHit {
                    layer: found.clone(),
                    surface,
                    location: (surface_location + geometry.loc + origin).to_f64(),
                });
            }
        }
        None
    }

    /// The layer surface that should hold the keyboard right now, if one
    /// should at all -- the whole of the focus policy, re-derived rather than
    /// remembered (see this module's doc).
    ///
    /// Walks `overlay` then `top` for an `exclusive` surface, most recently
    /// mapped first, which is the same front-to-back order the render stack
    /// and pointer hit-testing use: the spec leaves "top-most" within one
    /// layer implementation-defined, and answering it the same way everywhere
    /// means the surface that takes the keyboard is the one actually drawn in
    /// front. Failing that, whatever a click focused, if it is still there
    /// and still wants keys.
    ///
    /// *Why* the surface won, not just which one, because the two answers
    /// outrank an `xdg_popup` grab differently: `exclusive` is the
    /// protocol's own "mine until I unmap" and pre-empts a menu, while a
    /// click-focused `on_demand` surface does not -- a bar's own menu is
    /// exactly the case that would otherwise fight itself. See `popup.rs`.
    ///
    /// Per output, with the pointer's output first: the pointer position
    /// picks the output (the milestone-19 focus decision -- no new
    /// focus-follows-pointer doctrine, the existing derivation applies
    /// unchanged within the picked output), and the other outputs follow in
    /// creation order. That order is the tie-break two `exclusive` surfaces
    /// on two screens need, and it is also what keeps a mapped launcher
    /// usable when the pointer sits on the other screen: any output's
    /// `exclusive` surface still outranks every window, exactly as one
    /// screen's did. A derivation with no pointer at all (unreachable past
    /// startup -- the pointer is centred on the primary there) walks every
    /// map in creation order, which is what the single-output session reads
    /// as the primary's map.
    pub(super) fn layer_keyboard_focus(&self) -> Option<LayerKeyboardFocus> {
        // Owned, so no borrow of `self.outputs` outlives the pointer read --
        // and an `Output` clone is an `Arc` bump, not a copy of anything
        // drawn. `None` where the pointer is over no output (see
        // `output_under`), which simply skips the preferred-output pass.
        let preferred = self.seat.get_pointer().and_then(|pointer| {
            self.output_under(pointer.current_location())
                .map(|(output, _)| output)
        });
        if let Some(ref output) = preferred
            && let Some(found) = exclusive_on(output, self.covered_by_fullscreen(output))
        {
            return Some(found);
        }
        for output in self.outputs.iter() {
            if preferred.as_ref() == Some(output) {
                continue;
            }
            if let Some(found) = exclusive_on(output, self.covered_by_fullscreen(output)) {
                return Some(found);
            }
        }
        let clicked = self.clicked_layer.as_ref()?;
        // Membership in a map, not just liveness: `layer_destroyed`
        // unmaps, and a surface that is no longer arranged is no longer on
        // screen to be typed into. Any output's map, since a click is a
        // click wherever the pointer has since moved.
        //
        // The `Never` half is the derived safety net, not the mechanism:
        // `commit_layer_surface` forgets the click on the commit that stops
        // wanting the keyboard, so this only has to answer for the window
        // between that commit and this call. Keeping it means this function
        // still states the whole policy on its own rather than depending on
        // that clear having run first.
        //
        // And not hidden: a clicked top-layer surface on an output a
        // fullscreen window now covers is no longer drawn (see
        // `above_windows`), so it gives the keyboard back to the window
        // rather than taking keys nobody can see go in. The guard is dropped
        // before `covered_by_fullscreen`, which takes no layer-map lock but
        // need not run under one either.
        let still_mapped = self.outputs.iter().any(|output| {
            let on_output = layer_map_for_output(output)
                .layers()
                .any(|found| found == clicked);
            on_output && !(clicked.layer() == Layer::Top && self.covered_by_fullscreen(output))
        });
        (still_mapped && layer_focus(clicked) != LayerFocus::Never).then(|| LayerKeyboardFocus {
            surface: clicked.wl_surface().clone(),
            exclusive: false,
        })
    }

    /// A press outside the launcher panel (or the notification center) that
    /// holds the keyboard closes it.
    ///
    /// `exclusive` keeps the keyboard until the surface unmaps, so a click
    /// on the desktop can never take it away (`focus_under_pointer` says so)
    /// and a launcher panel would sit there until Escape. The protocol's own
    /// answer is `zwlr_layer_surface_v1.closed`: the compositor asking the
    /// client to remove the surface. Sent here, it needs no stored state:
    /// the surface keeps `exclusive` for as long as it exists, and its
    /// unmap hands the keyboard back through the usual derivation.
    ///
    /// Only for a surface whose namespace is one of [`TRANSIENT_NAMESPACES`].
    /// Nothing in the protocol says "this is a launcher", and an `exclusive` surface
    /// in general may be a locker or a password prompt that a stray click
    /// must not remove. A surface the press lands on, subsurfaces included,
    /// is left alone; a press anywhere else is outside (the bare desktop, a
    /// window, a bar, another output). A locked session is never touched.
    ///
    /// Runs once per button press, ahead of the focus change so the press is
    /// judged against the state it found. No allocation: an `Output` and a
    /// `LayerSurface` clone are `Arc` bumps, and the namespace is compared
    /// as a `&str`.
    pub(super) fn dismiss_launcher_on_outside_press(&mut self) {
        if self.session_lock.is_locked() {
            return;
        }
        let Some(launcher) = self.launcher_holding_keyboard() else {
            return;
        };
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let inside = self
            .layer_under(&ABOVE_WINDOWS, pointer.current_location())
            .is_some_and(|hit| hit == launcher);
        if !inside {
            launcher.layer_surface().send_close();
        }
    }

    /// The `exclusive` surface holding the keyboard, if it is a transient
    /// panel (see [`TRANSIENT_NAMESPACES`]).
    fn launcher_holding_keyboard(&self) -> Option<LayerSurface> {
        let held = self.layer_keyboard_focus().filter(|held| held.exclusive)?;
        self.outputs.iter().find_map(|output| {
            layer_map_for_output(output)
                .layer_for_surface(&held.surface, WindowSurfaceType::TOPLEVEL)
                .filter(|found| TRANSIENT_NAMESPACES.contains(&found.namespace()))
                .cloned()
        })
    }

    /// Applies a click that landed on `layer`.
    ///
    /// A surface that wants the keyboard takes it; one that does not -- a
    /// plain bar -- takes it away from whatever had it, which is the
    /// protocol's "the user should be able to unfocus this surface" read the
    /// other way round. Neither case touches *window* focus: see
    /// `input.rs`'s `focus_under_pointer`.
    pub(super) fn click_layer(&mut self, layer: &LayerSurface) {
        self.clicked_layer = match layer_focus(layer) {
            LayerFocus::Never => None,
            // Recorded for `exclusive` too, harmlessly: that case is already
            // answered before `clicked_layer` is consulted, but a surface
            // that later relaxes to `on_demand` then keeps the focus its
            // click earned rather than silently dropping it.
            LayerFocus::OnDemand | LayerFocus::Exclusive => Some(layer.clone()),
        };
        self.refresh_keyboard_focus();
    }

    /// Drops a remembered click target whose client has gone.
    ///
    /// Cheap enough to call on every focus refresh (one atomic read), and it
    /// is what keeps a dead client's surface from being held alive by this
    /// field after the compositor has forgotten it everywhere else.
    pub(super) fn forget_dead_clicked_layer(&mut self) {
        if self.clicked_layer.as_ref().is_some_and(|l| !l.alive()) {
            self.clicked_layer = None;
        }
    }
}

/// What [`State::layer_keyboard_focus`] found: the surface that should hold
/// the keyboard, and whether it holds it by the protocol's `exclusive` rule
/// (which outranks a popup grab) rather than because a click gave it to it
/// (which does not).
pub(super) struct LayerKeyboardFocus {
    pub surface: WlSurface,
    pub exclusive: bool,
}

/// What [`State::layer_hit`] found: the layer surface, the (sub)surface
/// within it under the pointer, and where that surface sits in the same
/// global coordinates the pointer moves in.
struct LayerHit {
    layer: LayerSurface,
    surface: WlSurface,
    location: Point<f64, Logical>,
}

/// Rewrites a surface's pending layer anchors to all four edges, so a later
/// commit with no new role requests passes the role's commit-time size
/// validation instead of tripping it on the anchorless default Smithay
/// leaves behind (on role destruction, and on unmapping).
///
/// A zero size with both anchors set is the protocol's own "the compositor
/// chooses" shape, so validation passes, and the write is neutral: the
/// surface is unmapped or role-less, in no arrange or configure path, so
/// nothing reads these anchors again until the client describes the surface
/// afresh (which overwrites them) or destroys it. Skips dead surfaces, for
/// the teardown orders where the `wl_surface` is already gone too.
fn neutralize_pending_anchor(surface: &WlSurface) {
    if !surface.alive() {
        return;
    }
    with_states(surface, |states| {
        states
            .cached_state
            .get::<LayerSurfaceCachedState>()
            .pending()
            .anchor = Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT;
    });
}

#[cfg(test)]
mod reserves_space_tests {
    //! The [`super::State::reserves_space_state`] matrix: which committed
    //! protocol states narrow Smithay's non-exclusive zone (and so keep
    //! filing that zone) and which leave it the whole output (and so file
    //! the output geometry instead). Pure states, no live surface.

    use super::*;

    fn state(zone: ExclusiveZone, anchor: Anchor, edge: Option<Anchor>) -> LayerSurfaceCachedState {
        LayerSurfaceCachedState {
            exclusive_zone: zone,
            anchor,
            exclusive_edge: edge,
            ..LayerSurfaceCachedState::default()
        }
    }

    #[test]
    fn only_an_edged_exclusive_zone_reserves_space() {
        use ExclusiveZone::{DontCare, Exclusive, Neutral};
        // The bar: three anchored sides imply the fourth as the edge.
        let bar = Anchor::TOP | Anchor::LEFT | Anchor::RIGHT;
        assert!(State::reserves_space_state(&state(
            Exclusive(30),
            bar,
            None
        )));
        // One anchored side names its own edge.
        assert!(State::reserves_space_state(&state(
            Exclusive(30),
            Anchor::LEFT,
            None
        )));
        // An explicit edge wins over an anchor that implies none ...
        assert!(State::reserves_space_state(&state(
            Exclusive(30),
            Anchor::empty(),
            Some(Anchor::TOP)
        )));
        // ... and over one that implies another.
        assert!(State::reserves_space_state(&state(
            Exclusive(30),
            bar,
            Some(Anchor::BOTTOM)
        )));
        // No exclusive zone, no reservation.
        assert!(!State::reserves_space_state(&state(Neutral, bar, None)));
        assert!(!State::reserves_space_state(&state(DontCare, bar, None)));
        // An exclusive zone Smithay demotes to `Neutral` -- no edge, and
        // none implied by zero, two or four anchored sides -- reserves
        // nothing either.
        for anchor in [
            Anchor::empty(),
            Anchor::TOP | Anchor::LEFT,
            Anchor::TOP | Anchor::BOTTOM,
            Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
        ] {
            assert!(
                !State::reserves_space_state(&state(Exclusive(30), anchor, None)),
                "anchor {anchor:?} implies no edge"
            );
        }
    }
}
