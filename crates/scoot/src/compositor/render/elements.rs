//! What a frame is made of, gathered without naming a renderer.
//!
//! This is the renderer-agnostic half of the seam: everything here is
//! generic over `R`, so the same code assembles a frame whichever
//! implementation [`Backend`](super::Backend) is carrying. The element
//! sources it draws from were already renderer-generic before the seam
//! existed -- `cursor.rs` returns `CursorElement<R>`, `session_lock.rs`'s
//! `lock_elements` returns `WaylandSurfaceRenderElement<R>`, and
//! `decorations.rs` returns plain `SolidColorRenderElement`s with no
//! renderer in the type at all -- so what this module adds is the one enum
//! that holds all three, and the gathering order between them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::surface::{
    WaylandSurfaceRenderElement, render_elements_from_surface_tree,
};
use smithay::backend::renderer::element::{AsRenderElements, Kind, render_elements};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::desktop::space::SpaceElement;
use smithay::desktop::{LayerMap, PopupManager, Space, Window, layer_map_for_output};
use smithay::output::Output;
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle, Scale};
use smithay::wayland::alpha_modifier::AlphaModifierSurfaceCachedState;
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::wlr_layer::Layer;

use super::client_surface::ClientSurface;
use crate::compositor::State;
use crate::compositor::animation::{
    Fade, Slide, ViewportSlide, fade_alpha, viewport_delta, visual_delta,
};
use crate::compositor::cursor::CursorElement;
use crate::compositor::decorations::{
    Appearance, Decorations, GLOW_TILES, GlowTile, RingElement, SHADOW_TILES, ShadowTile,
    WindowShadow,
};
use crate::compositor::drawn::{clamp_to_slot, drawn_rect};
use crate::compositor::layer_shell;
use crate::compositor::output_clip::to_output_local;
use crate::compositor::rounded::fringe::{Corner, Fringe};
use crate::compositor::rounded::mask::CornerProfile;
use crate::compositor::rounded::{Rounded, clip_rect, physical_radius};

// What a frame can draw. Which kind covers which is decided by the *order*
// they go into the list (see `gather` below on Smithay's back-to-front
// convention), not by this enum. The background isn't a variant here at all
// -- it's the `render_output` call's `clear_color`, always the bottom-most
// thing on screen by construction; see `decorations.rs`'s module doc for why
// that's simpler and safer than a full-output element.
//
// Windows and layer-shell surfaces (bars, wallpapers) share the one `Surface`
// variant because they produce the same element type: a variant each would
// need two `From<WaylandSurfaceRenderElement<R>>` impls on this enum, which
// cannot coexist. Nothing is lost by that -- what puts a bar in front of a
// window and a wallpaper behind one is where `gather` inserts it, and a
// variant could not have expressed that anyway.
//
// Generic over `R` rather than fixed to one renderer, which is the whole
// point of the seam: `Decoration` names no renderer at all, and the other
// two carry whichever one drew them.
render_elements! {
    pub(super) Elements<R> where R: ImportAll + ImportMem;
    Cursor = CursorElement<R>,
    Surface = ClientSurface<R>,
    Decoration = SolidColorRenderElement,
    PaintedRing = MemoryRenderBufferRenderElement<R>,
    RoundedSurface = Rounded<ClientSurface<R>>,
    Fringe = Fringe<R>,
    Glow = GlowTile<R>,
    Shadow = ShadowTile<R>,
}

/// A frame's focus rings, split by where they are drawn (see
/// [`ring_elements`]).
pub(super) struct Rings<R: Renderer> {
    /// The strip's rings: under every window, in the gap the layout leaves.
    /// The focused window's glow (`decorations/glow.rs`) follows when that
    /// window is tiled, so it is drawn under every ring too, and the tiled
    /// windows' shadows (`decorations/shadow.rs`) close the list, under
    /// the glow.
    tiled: Vec<Elements<R>>,
    /// The floating windows' rings, top of the floating stack first. Each
    /// is drawn directly under its own window and over everything below it
    /// -- a floating window sits over the strip, not beside it, so its ring
    /// would otherwise be hidden under the very windows it is drawn over.
    floating: Vec<Elements<R>>,
    /// Which window each run of `floating` belongs to, and how long the run
    /// is, in the same top-first order. A focused floating window's run
    /// ends with its glow, under its ring, and every floating window's with
    /// its shadow, under both. Empty (and unallocated) with no floating
    /// window on screen.
    spans: Vec<(WindowId, usize)>,
    /// The `Decorations` ring pass these rings came from: the window pass
    /// hands it back to `Decorations::corners`, which smooths a window's
    /// corners only when this very pass painted its ring. `None` when no
    /// rounded ring pass ran (a square or locked frame), so no window is
    /// smoothed.
    epoch: Option<u64>,
}

impl<R: Renderer> Rings<R> {
    /// No rings at all: a locked frame, or a caller that draws none.
    pub(super) fn none() -> Self {
        Self {
            tiled: Vec::new(),
            floating: Vec::new(),
            spans: Vec::new(),
            epoch: None,
        }
    }
}

/// What every element source needs to know about the frame being drawn, read
/// once from the output so no two of them can disagree about it.
pub(super) struct FrameContext {
    /// The *physical* render-target size: what the framebuffer is, in
    /// pixels.
    pub(super) size: (i32, i32),
    /// What every element's own coordinates are built at, read from the
    /// output rather than hardcoded so windows, layer surfaces, the ring and
    /// the cursor can never disagree about it. 1.0 unless `[output] scale`
    /// says otherwise (see `output_scale.rs`).
    pub(super) scale: f64,
    /// The output rectangle in *logical* coordinates -- the space the core
    /// arranges in and the space every element is built in. `None` only for
    /// an output that isn't in the `Space`, which `headless::init_named`
    /// cannot produce.
    pub(super) geometry: Option<Rectangle<i32, Logical>>,
    /// The core's id for this output: which windows and rings this frame
    /// draws. A window is drawn only on the output it is placed on (see
    /// `output_clip.rs`), so everything placed elsewhere is left out of the
    /// frame entirely. `None` only for an output `Outputs` does not know,
    /// which the render loop -- walking that very collection -- cannot
    /// produce; such a frame draws no window rather than every window.
    pub(super) output: Option<OutputId>,
    /// Whether the session is locked. Read once by the caller so elements,
    /// clear color and frame callbacks are all answering the same question
    /// about the same frame.
    pub(super) locked: bool,
    /// How far a touchpad swipe has pulled this output's tiled strip from
    /// its targets right now, in logical pixels (see `gesture.rs`). Zero
    /// unless a swipe or its settle is on this output. Added to the
    /// workspace-switch viewport offset wherever that is applied.
    pub(super) gesture_dx: i32,
}

impl FrameContext {
    /// The output rectangle in logical coordinates, falling back to the
    /// framebuffer's own size for an output with no geometry.
    ///
    /// This is the whole coordinate-space split in one place: what this
    /// returns is logical, while [`FrameContext::size`] is the physical
    /// render target.
    pub(super) fn bounds(&self) -> Rect {
        let (width, height) = self.size;
        self.geometry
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
}

impl State {
    /// Whether the frames this session draws carry the cursor.
    ///
    /// Only `--tty` puts one on screen (see `cursor.rs`'s module doc):
    /// headless has no display and `--nested` shows the host's own. The
    /// frame paths ask this whether to gather the cursor, and every cursor
    /// change reaches one decision about redrawing it --
    /// `State::cursor_changed`, which asks this too -- so the frame and its
    /// redraw triggers cannot disagree. (`grep` for `tty.is_some()` beside
    /// a cursor change should find nothing.)
    ///
    /// The test seam: a harness has no `Tty`, so the suites that need a
    /// frame with the cursor composited into it (the shape every `--tty`
    /// frame on the dumb tier has) set `frame_cursor_for_test` instead.
    pub(crate) fn frame_draws_cursor(&self) -> bool {
        #[cfg(test)]
        if let Some(forced) = self.frame_cursor_for_test {
            return forced;
        }
        self.tty.is_some()
    }

    /// The cursor's render elements for one frame of one output, at the
    /// pointer's position *on that output*: the pointer's global logical
    /// location minus the output's logical origin, which is what every
    /// other element in the frame is placed against. With one output at the
    /// origin (every `--tty` session today) that is the identity; with more
    /// than one it is what keeps a pointer on one output off every other
    /// output's frame (its elements land outside that framebuffer).
    ///
    /// Empty without a pointer, for a hidden cursor, and for a client
    /// cursor surface with nothing committed yet.
    pub(super) fn cursor_elements<R>(
        &self,
        renderer: &mut R,
        frame: &FrameContext,
    ) -> Vec<CursorElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        match self.cursor_location(frame) {
            Some(location) => self.cursor.element(renderer, location, frame.scale),
            None => Vec::new(),
        }
    }

    /// [`State::cursor_elements`], appended to `out` -- the capture path's
    /// pooled list.
    pub(super) fn cursor_elements_into<R>(
        &self,
        renderer: &mut R,
        frame: &FrameContext,
        out: &mut Vec<CursorElement<R>>,
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        if let Some(location) = self.cursor_location(frame) {
            self.cursor
                .element_into(renderer, location, frame.scale, out);
        }
    }

    /// The pointer's position on `frame`'s output, in that output's logical
    /// coordinates, or `None` without a pointer -- or with one hidden for
    /// inactivity (`cursor_hide.rs`): hiding suppresses the gathering here,
    /// so both the frame's cursor elements and the capture path's "where
    /// the cursor sits now" (which reads through `cursor_elements_into`
    /// below) see the same hidden pointer, while `Cursor::status` -- the
    /// client's own image choice -- is untouched.
    fn cursor_location(&self, frame: &FrameContext) -> Option<Point<f64, Logical>> {
        if self.cursor_idle_hidden {
            return None;
        }
        let mut location = self.seat.get_pointer()?.current_location();
        if let Some(geometry) = frame.geometry {
            location -= geometry.loc.to_f64();
        }
        Some(location)
    }

    /// Everything this frame draws, front-most first, plus the client cursor
    /// surface it drew from if there was one.
    ///
    /// `ring_elements` is built by the caller rather than here, because the
    /// painted ring needs the renderer and is deliberately computed *before*
    /// the framebuffer is bound -- see `super::draw_frame_with`. It arrives
    /// already mapped into frame elements for the same reason the window
    /// split below maps its own: one `Vec<Elements<R>>` in, extended, done.
    ///
    /// The returned surface is set only on the frames that actually went
    /// looking for one (`cursor`, with a pointer); it is what the frame
    /// callback pass at the end of `render()` wakes.
    ///
    /// `cursor` is whether the list carries the cursor at all: the frame
    /// paths pass [`State::frame_draws_cursor`] (only `--tty` draws one on
    /// screen), and the capture path (`render::capture_cursor`) passes
    /// `true`, because a capture may ask for the pointer on any backend.
    ///
    /// `candidate` is the overlay-candidate window this frame may mark
    /// (`render::overlay_candidate`): its surface elements are built
    /// `Kind::ScanoutCandidate` instead of `Kind::Unspecified`, so Smithay
    /// may assign them to an overlay plane. Only the scanout tier passes one
    /// (the only tier with overlay planes); every other frame path, and the
    /// capture path's re-render, pass `None`, and a forced composite frame
    /// never marks (see `overlay_candidate`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gather_elements<R>(
        &mut self,
        renderer: &mut R,
        output: &Output,
        frame: &FrameContext,
        ring_elements: Rings<R>,
        arrangement: Option<&Arrangement>,
        cursor: bool,
        candidate: Option<WindowId>,
        now: std::time::Instant,
    ) -> (Vec<Elements<R>>, Option<WlSurface>)
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        let mut elements = Vec::new();
        let cursor_surface = self.gather_elements_into(
            renderer,
            output,
            frame,
            ring_elements,
            arrangement,
            cursor,
            candidate,
            &mut elements,
            now,
        );
        (elements, cursor_surface)
    }

    /// [`State::gather_elements`], appended to `out` -- the capture path's
    /// pooled list (`render/capture_cursor.rs`). `out` is expected empty.
    /// `candidate` is the overlay-candidate window to mark, or `None` (see
    /// [`State::gather_elements`]); the capture path always passes `None`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gather_elements_into<R>(
        &mut self,
        renderer: &mut R,
        output: &Output,
        frame: &FrameContext,
        ring_elements: Rings<R>,
        arrangement: Option<&Arrangement>,
        cursor: bool,
        candidate: Option<WindowId>,
        out: &mut Vec<Elements<R>>,
        now: std::time::Instant,
    ) -> Option<WlSurface>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        let FrameContext {
            size: (width, height),
            scale,
            geometry,
            output: output_id,
            locked,
            gesture_dx,
        } = *frame;
        let mut cursor_surface: Option<WlSurface> = None;
        // The list is empty when there's nothing to draw (no pointer,
        // hidden, or a client cursor surface with no content yet) and can
        // hold more than one element when a client's cursor surface has
        // subsurfaces of its own.
        let cursor_elements = if cursor && self.seat.get_pointer().is_some() {
            cursor_surface = self.cursor.surface().cloned();
            self.cursor_elements(renderer, frame)
        } else {
            Vec::new()
        };
        // Smithay's damage tracker draws a `&[E]` back-to-front by walking it
        // in reverse (confirmed in
        // `OutputDamageTracker::render_output_internal`, which iterates
        // `render_elements.iter().rev()`), so the *first* entry here ends up
        // drawn *last*, i.e. on top. Read this list as "front to back":
        //
        // 1. the cursor -- meaningless hidden behind anything;
        // 2. the overlay and top layer-shell layers, which the protocol
        //    defines as being above ordinary windows (a bar, a launcher, a
        //    notification) -- just the overlay while a fullscreen window
        //    covers the output;
        // 3. windows -- floating ones first, each followed by its own ring,
        //    since a floating window is drawn over the strip and its ring
        //    must be too (see `Rings`) -- which must still win over the
        //    ring: `shell.rs::apply()`
        //    positions a window from the layout's rect but sizes it from
        //    whatever the client actually committed, and a client that's slow
        //    to shrink (or a `--nested` resize still in flight) can briefly
        //    have a surface larger than its placement rect, reaching into the
        //    gap the ring is drawn in. Ring-on-top would paint over that live
        //    content every such frame; windows-on-top instead means the
        //    stale/oversized content can only ever cover the ring, never the
        //    reverse -- the same direction niri itself picks, and the only one
        //    of the two that can't corrupt what a client is showing;
        // 4. the strip's focus rings, drawn in the layout's own gap;
        // 5. the bottom and background layers (a wallpaper), which the
        //    protocol defines as being below windows.
        //
        // The ring sits *between* windows and the background layer rather
        // than below both, which is the one thing
        // `space::space_render_elements` -- which gathers layer surfaces
        // itself, in one fixed order -- cannot express: it would put a
        // full-screen wallpaper on top of the ring, i.e. hide the ring
        // completely for anyone running `swaybg`. So windows come from
        // `window_elements` below (this output's windows only -- see
        // `output_clip.rs`) and the layers are gathered here, around the
        // ring.
        //
        // ...unless the session is locked, in which case this whole list is
        // replaced -- not reordered -- by the lock screen's own (see
        // `session_lock.rs`). Everything above is skipped outright rather
        // than pushed behind an opaque backdrop, because "drawn behind
        // something opaque" is a weaker guarantee than "never gathered": it
        // would rest on element ordering, on no client surface ever being
        // larger than the rect it was placed at, and on the damage tracker
        // never surprising us. The cursor is the one thing still drawn in
        // front, and it is this compositor's own shape
        // (`SessionLockHandler::lock` resets it at lock time) -- a lock screen
        // with a password field needs a pointer.
        if locked {
            let (lock_surfaces, backdrop) =
                self.lock_elements(renderer, output, scale, (width, height));
            out.reserve(cursor_elements.len() + lock_surfaces.len() + 1);
            out.extend(cursor_elements.into_iter().map(Elements::Cursor));
            out.extend(
                lock_surfaces
                    .into_iter()
                    .map(|surface: WaylandSurfaceRenderElement<R>| {
                        Elements::Surface(surface.into())
                    }),
            );
            out.push(Elements::Decoration(backdrop));
        } else {
            let Rings {
                tiled: ring_elements,
                floating: floating_rings,
                spans,
                epoch,
            } = ring_elements;
            // The workspace-switch viewport offset for this output, read once
            // per frame: zero when idle. One branch covers disabled/idle.
            let viewport_dx = output_id
                .map(|id| viewport_delta(&self.viewport_slides, id, now))
                .unwrap_or(0);
            let window_elements: Vec<Elements<R>> = match (geometry, arrangement, output_id) {
                (Some(region), Some(arranged), Some(output_id)) => window_elements(
                    &self.space,
                    &self.windows,
                    arranged,
                    output_id,
                    renderer,
                    region,
                    scale,
                    self.appearance.corner_radius,
                    self.appearance.corner_profile,
                    candidate,
                    FloatingRings {
                        elements: floating_rings,
                        spans,
                        epoch,
                    },
                    &mut self.decorations,
                    &self.slides,
                    viewport_dx,
                    gesture_dx,
                    &self.fades,
                    now,
                ),
                // Unreachable: every output the render loop walks is in the
                // space and in `Outputs`, and the arrangement is only `None`
                // while locked, which is the other branch. An output that
                // isn't in the space has no region to render.
                _ => Vec::new(),
            };
            // While a fullscreen window covers this output, only the
            // overlay layer (notifications, OSDs) stays above it: the top
            // layer (bars) is not drawn at all, rather than drawn behind an
            // opaque window. See `layer_shell::above_windows`, which the
            // pointer and keyboard paths read too, so a hidden bar is never
            // clicked or typed into either.
            let above = layer_shell::above_windows(self.covered_by_fullscreen(output));
            let layers = layer_map_for_output(output);
            out.reserve(
                cursor_elements.len() + window_elements.len() + ring_elements.len() + layers.len(),
            );
            out.extend(cursor_elements.into_iter().map(Elements::Cursor));
            layer_elements(&layers, above, renderer, scale, out);
            // Override-redirect X windows (menus, tooltips): above every
            // window, below the top and overlay layers -- where an xdg
            // popup, drawn with its window, is too. See
            // `xwayland/unmanaged.rs`.
            #[cfg(feature = "xwayland")]
            if let Some(region) = geometry {
                x11_unmanaged_elements(&self.x11_unmanaged, renderer, region, scale, out);
            }
            out.extend(window_elements);
            out.extend(ring_elements);
            layer_elements(&layers, &layer_shell::BELOW_WINDOWS, renderer, scale, out);
            // Nothing below this point needs the layer map, and the
            // frame-callback pass at the end of `render()` takes the same
            // per-output lock again -- holding this one across the render
            // would deadlock the compositor against itself.
            drop(layers);
        }
        cursor_surface
    }
}

/// One ring element into the frame list. The square path's bars keep their
/// `Decoration` variant; the painted ring has its own.
pub(super) fn map_ring<R: Renderer>(element: RingElement<R>) -> Elements<R> {
    match element {
        RingElement::Rect(bar) => Elements::Decoration(bar),
        RingElement::Painted(ring) => Elements::PaintedRing(*ring),
    }
}

/// This frame's rings, already mapped into frame elements: the painted
/// rounded ring when the session rounds, the four solid bars otherwise,
/// nothing while locked (`arrangement` is `None` then). Only the rings of
/// windows placed on this frame's output, in that output's coordinates --
/// see `output_clip.rs`. The strip's and the floating layer's come back
/// apart ([`Rings`]), because they are drawn at different depths.
///
/// Shared by both frame bodies (`draw_frame_with` and the scanout tier) and
/// the capture path's cursor re-render, so the radius branch cannot drift
/// between them. Built before the framebuffer is bound, like the arrangement
/// it comes from.
///
/// Each ring surrounds what its window drew (`drawn.rs`), looked up in
/// `windows` -- the same rect `window_elements` clips to, so the ring's inner
/// edge and the content's edge are one rect on every path that draws them.
///
/// `decoration_bound` is the session's record of which windows negotiated
/// server-side decorations (see `State::decoration_bound`): it feeds the CSD
/// backdrop rule below.
#[allow(clippy::too_many_arguments)]
pub(super) fn ring_elements<R>(
    decorations: &mut Decorations,
    appearance: &Appearance,
    windows: &HashMap<WindowId, Window>,
    decoration_bound: &HashSet<WindowId>,
    arrangement: Option<&Arrangement>,
    frame: &FrameContext,
    renderer: &mut R,
    slides: &[Slide],
    viewport: &[ViewportSlide],
    fades: &[Fade],
    now: std::time::Instant,
) -> Rings<R>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Texture + Send + Clone + 'static,
{
    // The workspace-switch viewport offset for this output, read once per
    // frame (not per window): zero when idle. One branch covers disabled/idle.
    let viewport_dx = frame
        .output
        .map(|id| viewport_delta(viewport, id, now))
        .unwrap_or(0);
    // A swipe scrolls the strip only: floating windows stay where they are.
    let gesture_dx = frame.gesture_dx;
    let drawn = |placement: &Placement| {
        let mut rect = drawn_rect(placement.rect, windows.get(&placement.id));
        // One branch on empty covers the disabled and idle cases; the
        // slide moves the ring with its window (see `window_elements`).
        // The viewport offset rides along so the ring tracks the strip.
        let (dx, dy) = visual_delta(
            slides,
            placement.id,
            placement.rect.x,
            placement.rect.y,
            now,
        );
        let dx = dx.saturating_add(viewport_dx);
        let dx = if placement.floating {
            dx
        } else {
            dx.saturating_add(gesture_dx)
        };
        if dx != 0 {
            rect.x = rect.x.saturating_add(dx);
        }
        if dy != 0 {
            rect.y = rect.y.saturating_add(dy);
        }
        rect
    };
    // The CSD backdrop rule (see `decorations.rs`'s CSD section): a window
    // gets a ring-colored backdrop under its four corners when it decorates
    // itself, so its own rounded corners read as the ring. That is exactly
    // the windows that did not negotiate server-side decorations: GTK never
    // creates a `zxdg_toplevel_decoration_v1` object, while an SSD client
    // (foot, mpv) does. Under `prefer_no_csd` a bound window is always told
    // `ServerSide`, so bound-ness alone decides and this costs one set
    // lookup per placement with no state lock; otherwise the mode last sent
    // is read back. X windows have no toplevel and keep the plain ring and
    // clip, as do windows with nothing committed yet (a backdrop under no
    // content would be a solid fill, not corner crescents), windows with a
    // window-wide `wp_alpha_modifier_v1` translucency (an opaque backdrop
    // would tint every pixel, not just the corners) and windows still in
    // their open fade (the fade shows what is under the window, so the
    // backdrop would show as a ring-colored square at each corner until it
    // lands; the strip key holds the backdrop flag, so the fade costs one
    // repaint as it starts and one as it lands). Per-pixel-alpha content
    // needs no exemption: the backdrop covers only the corners (see
    // `decorations::backdrop_corners`), so a translucent window's middle
    // blends with what is behind it.
    // Whether a window decorates itself: it has a toplevel and did not
    // negotiate server-side decorations (see the CSD backdrop rule below).
    let self_decorated = |placement: &Placement| -> bool {
        let Some(toplevel) = windows.get(&placement.id).and_then(Window::toplevel) else {
            return false;
        };
        if !decoration_bound.contains(&placement.id) {
            return true;
        }
        !appearance.prefer_no_csd
            && toplevel.with_pending_state(|state| state.decoration_mode) != Some(Mode::ServerSide)
    };
    let backdrop = |placement: &Placement| -> Option<Rect> {
        // Only "is there any ring": `Decorations` re-gates per window on
        // that window's own painted width (active or inactive; 0 for a
        // fully transparent ring color).
        if appearance.max_painted_ring_width() <= 0 {
            return None;
        }
        // `1.0` at once when no fade runs (animation off, or idle).
        if fade_alpha(fades, placement.id, now) < 1.0 {
            return None;
        }
        let window = windows.get(&placement.id)?;
        let toplevel = window.toplevel()?;
        if !self_decorated(placement) {
            return None;
        }
        // A window-wide translucency (`wp_alpha_modifier_v1`) blends the whole
        // window with whatever is beneath it: an opaque backdrop would tint every
        // pixel, not just the corners, so translucent roots keep the background
        // corners. Read the root's own multiplier the way the occlusion pass does
        // (`layer_shell/occlusion.rs`); a translucent subsurface under an opaque
        // root still tints its own pixels against the backdrop rather than the
        // background, which no signal distinguishes.
        let alpha = with_states(toplevel.wl_surface(), |states| {
            states
                .cached_state
                .get::<AlphaModifierSurfaceCachedState>()
                .current()
                .multiplier_f32()
                .unwrap_or(1.0)
        });
        if alpha < 1.0 {
            return None;
        }
        let committed = window.geometry().size;
        if committed.w <= 0 || committed.h <= 0 {
            return None;
        }
        Some(drawn(placement))
    };
    let mut rings = Rings::none();
    // Room for the glow in whichever list it joins (see `push_glow`), so
    // pushing it never reallocates the frame's ring list.
    let glow_room = if appearance.focus_ring_glow > 0.0 {
        GLOW_TILES
    } else {
        0
    };
    // And for the shadows: eight tiles for every window that could cast
    // one, in whichever list it joins (an upper bound: still one
    // allocation per list).
    let shadow_room = |floating: bool| match (appearance.window_shadow, arrangement) {
        (WindowShadow::None, _) | (_, None) => 0,
        (_, Some(arranged)) => {
            SHADOW_TILES
                * arranged
                    .placements
                    .iter()
                    .filter(|p| p.floating == floating)
                    .count()
        }
    };
    // The floating pass only when something floats: the common frame pays
    // one flag read per placement for it, not a second ring walk.
    let floats = arrangement.is_some_and(|arranged| arranged.placements.iter().any(|p| p.floating));
    match (arrangement, frame.output) {
        (Some(arranged), Some(output)) if appearance.corner_radius > 0 => {
            // Read after the strip pass below has bumped it (the floating
            // pass shares the same epoch).
            let strip = decorations.elements_rounded(
                arranged,
                appearance,
                output,
                frame.bounds(),
                frame.scale,
                drawn,
                renderer,
                backdrop,
            );
            rings.tiled = frame_list(strip, map_ring, glow_room + shadow_room(false));
            rings.epoch = Some(decorations.epoch());
            if floats {
                let floating = decorations.floating_elements_rounded(
                    arranged,
                    appearance,
                    output,
                    frame.bounds(),
                    frame.scale,
                    drawn,
                    renderer,
                    &mut rings.spans,
                    backdrop,
                );
                rings.floating = frame_list(floating, map_ring, glow_room + shadow_room(true));
            }
        }
        (Some(arranged), Some(output)) => {
            let strip = decorations.elements(
                arranged,
                appearance,
                output,
                frame.bounds(),
                frame.scale,
                drawn,
                backdrop,
            );
            rings.tiled = frame_list(strip, Elements::Decoration, glow_room + shadow_room(false));
            if floats {
                let floating = decorations.floating_elements(
                    arranged,
                    appearance,
                    output,
                    frame.bounds(),
                    frame.scale,
                    drawn,
                    &mut rings.spans,
                    backdrop,
                );
                rings.floating = frame_list(
                    floating,
                    Elements::Decoration,
                    glow_room + shadow_room(true),
                );
            }
        }
        _ => {}
    }
    if let (Some(arranged), Some(output)) = (arrangement, frame.output) {
        push_glow(
            &mut rings,
            decorations,
            arranged,
            appearance,
            output,
            frame,
            &drawn,
            renderer,
        );
        push_shadows(
            &mut rings,
            decorations,
            arranged,
            appearance,
            output,
            frame,
            &drawn,
            // A self-decorated window drawn unclipped (square corners)
            // shows its own shadow in its geometry margin; rounded, scoot
            // clips that margin away (`rounded.rs`), so it casts this one.
            &|placement: &Placement| appearance.corner_radius == 0 && self_decorated(placement),
            renderer,
        );
    }
    rings
}

/// `ring` mapped into frame elements, with room for `extra` more (the glow)
/// so pushing those never reallocates: one allocation, as a plain `collect`
/// makes, rather than one plus a regrow.
fn frame_list<R, T>(
    ring: Vec<T>,
    map: impl FnMut(T) -> Elements<R>,
    extra: usize,
) -> Vec<Elements<R>>
where
    R: Renderer + ImportAll + ImportMem,
{
    let mut list = Vec::with_capacity(ring.len() + extra);
    list.extend(ring.into_iter().map(map));
    list
}

/// The focused window's glow into this frame's rings (see
/// `decorations/glow.rs`): at the end of the strip's rings, under all of
/// them, for a tiled window; at the end of its own run in `floating`, under
/// its own ring, for a floating one. A floating window whose run is missing
/// (it has none only when it is not ringed, which the glow's own gate
/// already excludes) drops the tiles rather than misplace them.
#[allow(clippy::too_many_arguments)]
fn push_glow<R>(
    rings: &mut Rings<R>,
    decorations: &mut Decorations,
    arranged: &Arrangement,
    appearance: &Appearance,
    output: OutputId,
    frame: &FrameContext,
    drawn: &impl Fn(&Placement) -> Rect,
    renderer: &mut R,
) where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Texture + Send + Clone + 'static,
{
    let start = rings.tiled.len();
    let glowed = decorations.glow_elements(
        arranged,
        appearance,
        output,
        frame.bounds(),
        frame.scale,
        drawn,
        renderer,
        |tile| rings.tiled.push(Elements::Glow(tile)),
    );
    let Some((id, true)) = glowed else {
        return;
    };
    let mut at = 0;
    let Some(span) = rings.spans.iter_mut().find_map(|(window, len)| {
        at += *len;
        (*window == id).then_some(len)
    }) else {
        rings.tiled.truncate(start);
        return;
    };
    *span += rings.tiled.len() - start;
    rings.floating.splice(at..at, rings.tiled.drain(start..));
}

/// Every window's shadow into this frame's rings (see
/// `decorations/shadow.rs`): a tiled window's at the end of the strip's
/// rings, under every ring and the glow; a floating window's at the end of
/// its own run in `floating`, under its own ring and glow. A floating
/// window whose run is missing (it has none only when it is not ringed,
/// which the shadow's own gate already excludes) drops its tiles rather
/// than misplace them. Allocates nothing once the tiles are cached: the
/// lists were sized for them (`ring_elements`).
#[allow(clippy::too_many_arguments)]
fn push_shadows<R>(
    rings: &mut Rings<R>,
    decorations: &mut Decorations,
    arranged: &Arrangement,
    appearance: &Appearance,
    output: OutputId,
    frame: &FrameContext,
    drawn: &impl Fn(&Placement) -> Rect,
    self_decorated: &impl Fn(&Placement) -> bool,
    renderer: &mut R,
) where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Texture + Send + Clone + 'static,
{
    if !decorations.prepare_shadows(arranged, appearance) {
        return;
    }
    for placement in &arranged.placements {
        if !placement.floating {
            decorations.window_shadow(
                placement,
                appearance,
                output,
                frame.bounds(),
                frame.scale,
                drawn(placement),
                self_decorated(placement),
                renderer,
                |tile| rings.tiled.push(Elements::Shadow(tile)),
            );
            continue;
        }
        // A floating window's tiles end its own run in `rings.floating`:
        // pushed at the list's end (its reserved room), then rotated into
        // place, so neither list grows past what `shadow_room` reserved.
        let mut at = 0;
        let Some(index) = rings.spans.iter().position(|(window, len)| {
            at += *len;
            *window == placement.id
        }) else {
            continue;
        };
        let start = rings.floating.len();
        decorations.window_shadow(
            placement,
            appearance,
            output,
            frame.bounds(),
            frame.scale,
            drawn(placement),
            self_decorated(placement),
            renderer,
            |tile| rings.floating.push(Elements::Shadow(tile)),
        );
        let added = rings.floating.len() - start;
        rings.floating[at..].rotate_right(added);
        rings.spans[index].1 += added;
    }
}

/// The floating windows' rings on their way into [`window_elements`], which
/// puts each directly after (under) its own window's elements.
struct FloatingRings<R: Renderer> {
    elements: Vec<Elements<R>>,
    spans: Vec<(WindowId, usize)>,
    /// The ring pass's epoch ([`Rings::epoch`]), riding along to the
    /// window pass that needs it.
    epoch: Option<u64>,
}

/// The windows this frame draws, front-most first: every window placed on
/// `output`, and no other (see `output_clip.rs`).
///
/// Walks the arrangement rather than asking `Space::render_elements_for_region`
/// for everything overlapping the region, because the region test is the
/// bleed: a column scrolled half off the neighbouring output, or a
/// fullscreen window focused away from, overlaps this output without being
/// on it. The output filter is the only difference in *which* windows are
/// drawn; order, the bbox-overlap filter, positioning and alpha replicate
/// `render_elements_for_region` exactly (storage order reversed -- `apply()`
/// maps the visible placements in arrangement order, re-inserting each at
/// the top, so the two orders agree; render location minus the region;
/// `1.0` alpha). The `element_location` lookup is also what skips a
/// placement `apply()` has not mapped (an invisible one).
///
/// Square (`configured_radius == 0`, the default), each window's elements
/// are its own `AsRenderElements` output -- popups first, then its surface
/// tree -- so a single-output session draws exactly what it drew through
/// `render_elements_for_region`.
///
/// Rounded, each window's toplevel tree is clipped to its own rounded rect
/// while its popups stay square: the same split `Window`'s own impl makes at
/// the pinned rev (`desktop/space/wayland/window.rs`), popups first, with a
/// [`Rounded`] wrap on the toplevel half. A window whose effective radius is
/// zero pushes its elements plain, so tiny windows cost nothing. The clip is
/// the placement clamped to what the client last committed (see
/// `drawn.rs`), the same rect the ring is painted from: both edges coincide
/// by construction, and a client that draws short of its slot has its own
/// corners rounded rather than a corner of empty slot. Only the corners are
/// cut, so a surface temporarily larger than its placement (a
/// shrink still in flight) still draws past it -- over the ring, never under
/// it -- until its smaller frame lands, or for as long as it keeps drawing
/// past its slot (some clients do for good). A fullscreen window is pushed plain,
/// never wrapped: its corners are the output's corners.
///
/// A rounded window whose ring this frame's ring pass painted (`epoch` in
/// `floating_rings`, read back through `Decorations::corners`) is cut on its
/// smooth edge and gets four fringe elements between its popups and its
/// surface tree, blending the ring into its edge pixels; any other rounded
/// window keeps the staircase (see `rounded/fringe.rs`).
///
/// `candidate` is the overlay-candidate window (`render::overlay_candidate`,
/// `None` on every tier but the scanout one): when it names this placement,
/// its elements are built `Kind::ScanoutCandidate` instead of
/// `Kind::Unspecified`. The `Rounded` wrap never carries the mark -- it
/// forwards its inner buffer unscissored, so a rounded window reaching a
/// plane would lose its corners; only the plain paths mark.
///
/// Both clip and location are in *this output's* coordinates (the placement
/// minus the region's origin), which is what the framebuffer and the damage
/// tracker are in. The first output sits at the origin, so for it this is
/// the identity.
#[allow(clippy::too_many_arguments)]
fn window_elements<R>(
    space: &Space<Window>,
    windows: &HashMap<WindowId, Window>,
    arrangement: &Arrangement,
    output: OutputId,
    renderer: &mut R,
    region: Rectangle<i32, Logical>,
    scale: f64,
    configured_radius: i32,
    profile: CornerProfile,
    candidate: Option<WindowId>,
    floating_rings: FloatingRings<R>,
    decorations: &mut Decorations,
    slides: &[Slide],
    viewport_dx: i32,
    gesture_dx: i32,
    fades: &[Fade],
    now: std::time::Instant,
) -> Vec<Elements<R>>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Texture + Send + Clone + 'static,
{
    let mut out = Vec::new();
    let origin = Rect::new(region.loc.x, region.loc.y, region.size.w, region.size.h);
    let mut rings = floating_rings.elements.into_iter();
    let mut spans = floating_rings.spans.into_iter().peekable();
    let epoch = floating_rings.epoch;
    // Back to front in storage, so reversed here: the same order
    // `render_elements_for_region` gathers in. Floating placements come
    // after their workspace's tiled ones in the arrangement, so this meets
    // them first, top of the stack first -- the order their rings were
    // built in, so each window's run is the next one in `spans`.
    for placement in arrangement.placements.iter().rev() {
        if placement.output != output {
            continue;
        }
        // One window's elements, popups first. A labelled block rather than
        // a helper so this per-placement, per-frame body stays inline; each
        // `break` skips drawing the window but never its ring below.
        'draw: {
            let Some(window) = windows.get(&placement.id) else {
                break 'draw;
            };
            // The mapped location, and from it the render location and the bbox
            // (popups included) exactly as `InnerElement::render_location` and
            // `InnerElement::bbox` compute them -- one space lookup rather than
            // the two `element_location` + `element_bbox` would cost.
            let Some(mapped) = space.element_location(window) else {
                break 'draw;
            };
            let geometry = window.geometry();
            // The slide moves already-committed buffers: the space stays
            // mapped at the target (hit-testing and IPC read it), and only
            // the drawn location shifts. One branch on empty covers the
            // disabled and idle cases. The workspace-switch viewport offset
            // rides along so the whole incoming strip moves as one unit.
            // The open fade (if any) multiplies the window's own alpha: the
            // same committed buffers, drawn transparently. One `fade_alpha`
            // lookup per window per frame; `1.0` (no fade) costs nothing
            // beyond the empty-branch check inside.
            let fade = fade_alpha(fades, placement.id, now);
            if fade <= 0.0 {
                break 'draw;
            }
            let (dx, dy) = visual_delta(
                slides,
                placement.id,
                placement.rect.x,
                placement.rect.y,
                now,
            );
            let dx = dx.saturating_add(viewport_dx);
            // The strip only: a swipe does not carry floating windows.
            let dx = if placement.floating {
                dx
            } else {
                dx.saturating_add(gesture_dx)
            };
            let mapped = if dx != 0 || dy != 0 {
                Point::from((mapped.x.saturating_add(dx), mapped.y.saturating_add(dy)))
            } else {
                mapped
            };
            let render_location = mapped - geometry.loc;
            // `SpaceElement::bbox` (popups included), not the inherent
            // `Window::bbox` (the toplevel tree only), which is the one
            // `InnerElement::bbox` reads.
            let mut bbox = SpaceElement::bbox(window);
            bbox.loc += render_location;
            if !region.overlaps(bbox) {
                break 'draw;
            }
            let location = (render_location - region.loc).to_physical_precise_round(scale);
            // Whether this placement carries the overlay-candidate mark
            // (`render::overlay_candidate`): the picked window, still
            // non-fullscreen (the primary plane owns fullscreen). Only the
            // plain paths below carry it -- never the `Rounded` wrap, which
            // forwards its inner buffer unscissored and would hand the plane
            // the unclipped corners.
            let marked = candidate.is_some_and(|id| id == placement.id && !placement.fullscreen);
            // The square fast path hardcodes alpha `1.0`: a fading window
            // takes the surface-tree path below with its fade multiplied in.
            if fade >= 1.0 && !marked && configured_radius <= 0 {
                out.extend(
                    AsRenderElements::<R>::render_elements::<WaylandSurfaceRenderElement<R>>(
                        window,
                        renderer,
                        location,
                        Scale::from(scale),
                        1.0,
                    )
                    .into_iter()
                    .map(|surface: WaylandSurfaceRenderElement<R>| {
                        Elements::Surface(surface.into())
                    }),
                );
                break 'draw;
            }
            // Either kind of window: an xdg toplevel's own surface (borrowed),
            // or the one XWayland associated with a managed X window (a
            // reference-count bump, no allocation). An X window XWayland has
            // not paired yet has nothing to draw -- and no ring below is
            // skipped for it. An X window has no xdg popups; its menus are
            // override-redirect windows, drawn above every window instead
            // (see `xwayland/unmanaged.rs`), so the popup walk finds nothing.
            //
            // A marked window is gathered surface by surface here rather than
            // through `AsRenderElements` above, which hardcodes
            // `Kind::Unspecified`: the mark is the kind.
            let Some(surface) = window.wl_surface() else {
                break 'draw;
            };
            let surface: &WlSurface = &surface;
            let kind = if marked {
                Kind::ScanoutCandidate
            } else {
                Kind::Unspecified
            };
            for (popup, popup_offset) in PopupManager::popups_for_surface(surface) {
                let offset = (geometry.loc + popup_offset - popup.geometry().loc)
                    .to_physical_precise_round(scale);
                out.extend(
                    render_elements_from_surface_tree(
                        renderer,
                        popup.wl_surface(),
                        location + offset,
                        scale,
                        fade,
                        kind,
                    )
                    .into_iter()
                    .map(|surface: WaylandSurfaceRenderElement<R>| {
                        Elements::Surface(surface.into())
                    }),
                );
            }
            // An X window's `_NET_WM_WINDOW_OPACITY`, as Smithay's own
            // square-path impl for `X11Surface` applies it; 1.0 for an xdg
            // window (its opacity is `wp_alpha_modifier_v1`'s, applied inside
            // the surface tree either way). Multiplied by the open fade, if
            // any: a fading X window honors both.
            #[cfg(feature = "xwayland")]
            let alpha = window
                .x11_surface()
                .and_then(smithay::xwayland::X11Surface::opacity)
                .map_or(1.0, |opacity| opacity as f32 / u32::MAX as f32)
                * fade;
            #[cfg(not(feature = "xwayland"))]
            let alpha = fade;
            // What the client drew, not the slot: a short client's corners are
            // its own, and they are where the ring rounds too (`drawn.rs`).
            // Hoisted above the main surface tree (it is pure geometry): the
            // radius decides whether the mark reaches the main elements --
            // plain only, never rounded.
            let mut drawn = clamp_to_slot(placement.rect, geometry.size.w, geometry.size.h);
            if dx != 0 {
                drawn.x = drawn.x.saturating_add(dx);
            }
            if dy != 0 {
                drawn.y = drawn.y.saturating_add(dy);
            }
            let clip = clip_rect(to_output_local(drawn, origin), scale);
            // Never rounded while fullscreen: it covers the output edge to edge,
            // and a rounded clip would cut its corners back to the background.
            let radius = if placement.fullscreen {
                0
            } else {
                physical_radius(configured_radius, profile, clip, scale)
            };
            let main_kind = if marked && radius == 0 {
                Kind::ScanoutCandidate
            } else {
                Kind::Unspecified
            };
            let main: Vec<WaylandSurfaceRenderElement<R>> = render_elements_from_surface_tree(
                renderer, surface, location, scale, alpha, main_kind,
            );
            if radius > 0 {
                // Smooth with a fringe when this frame's ring pass painted
                // the window's ring (the color outside its corners), the
                // staircase otherwise -- see `Decorations::corners`. The
                // fringe goes in after the popups and before the surface
                // tree: above the window's own content, below its menus.
                let corners = decorations.corners(placement.id, epoch, radius, profile);
                if let Some(fringe) = &corners.fringe {
                    for ((corner, image), id) in Corner::ALL
                        .into_iter()
                        .zip(fringe.images.iter())
                        .zip(&fringe.ids)
                    {
                        match Fringe::new(
                            renderer,
                            image,
                            corner.square(clip, radius),
                            id.clone(),
                            fringe.commit,
                        ) {
                            Ok(element) => out.push(Elements::Fringe(element)),
                            // The ring strips import through the same path,
                            // so a refusal here is all but unreachable; the
                            // corner then shows its whole edge pixels, which
                            // is still gap-free (the cut is unchanged).
                            Err(error) => tracing::debug!(
                                %error,
                                "could not import a corner fringe; drawing the corner unblended"
                            ),
                        }
                    }
                }
                // The client's window geometry, in the same output-physical
                // space as `clip`: what its toplevel tree may paint inside.
                // An xdg toplevel only (an X window has no CSD margin), and
                // not an empty geometry (nothing committed yet).
                let bounds =
                    (window.toplevel().is_some() && geometry.size.w > 0 && geometry.size.h > 0)
                        .then(|| {
                            clip_rect(
                                to_output_local(
                                    Rect::new(mapped.x, mapped.y, geometry.size.w, geometry.size.h),
                                    origin,
                                ),
                                scale,
                            )
                        });
                out.extend(main.into_iter().map(|element| {
                    let rounded = Rounded::with_mask(
                        ClientSurface::from(element),
                        clip,
                        Arc::clone(&corners.mask),
                        corners.smooth,
                    )
                    .blending(corners.blend);
                    Elements::RoundedSurface(match bounds {
                        Some(bounds) => rounded.clipped_to(bounds),
                        None => rounded,
                    })
                }));
            } else {
                out.extend(
                    main.into_iter()
                        .map(|surface: WaylandSurfaceRenderElement<R>| {
                            Elements::Surface(surface.into())
                        }),
                );
            }
        }
        if placement.floating
            && let Some(&(id, count)) = spans.peek()
            && id == placement.id
        {
            out.extend(rings.by_ref().take(count));
            spans.next();
        }
    }
    out
}

/// Appends this output's override-redirect X windows, front-most first:
/// every one overlapping `region` (the output's logical rectangle), at the
/// position it gave itself -- so one drawn across two outputs appears on
/// both. Nothing is allocated when there are none, which is nearly always.
#[cfg(feature = "xwayland")]
fn x11_unmanaged_elements<R>(
    windows: &[std::sync::Arc<smithay::xwayland::X11Surface>],
    renderer: &mut R,
    region: Rectangle<i32, Logical>,
    scale: f64,
    out: &mut Vec<Elements<R>>,
) where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Texture + Send + Clone + 'static,
{
    for window in windows.iter().rev() {
        let rect = crate::compositor::xwayland::unmanaged::rect_of(window);
        if !region.overlaps(rect) {
            continue;
        }
        let location = (rect.loc - region.loc).to_physical_precise_round(scale);
        out.extend(
            AsRenderElements::<R>::render_elements::<WaylandSurfaceRenderElement<R>>(
                &**window,
                renderer,
                location,
                Scale::from(scale),
                1.0,
            )
            .into_iter()
            .map(|surface: WaylandSurfaceRenderElement<R>| Elements::Surface(surface.into())),
        );
    }
}

/// Appends the render elements of every mapped layer surface on `layers`,
/// front-most first, to `elements`.
///
/// Within one layer the most recently mapped surface wins, which is what
/// `layers_on(..).rev()` gives (the map keeps insertion order) and what
/// Smithay's own `space_render_elements` does with the same list. The
/// protocol itself leaves ordering *within* a layer undefined, so this is a
/// choice, not a rule -- but it is the same choice every wlroots-derived
/// compositor makes, and the one a client expects when it maps a second
/// surface on the same layer.
///
/// Allocates only when there is something to draw: `render_elements` returns
/// a `Vec` per surface (Smithay's own signature), so a session with no bars
/// or wallpaper -- the default -- adds no allocation to the frame at all.
fn layer_elements<R>(
    layers: &LayerMap,
    which: &[Layer],
    renderer: &mut R,
    scale: f64,
    elements: &mut Vec<Elements<R>>,
) where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Texture + Send + Clone + 'static,
{
    for &layer in which {
        for surface in layers.layers_on(layer).rev() {
            // `layer_geometry` is `None` only for a surface this map never
            // mapped, which `layers_on` cannot produce.
            let Some(geometry) = layers.layer_geometry(surface) else {
                continue;
            };
            elements.extend(
                AsRenderElements::<R>::render_elements::<WaylandSurfaceRenderElement<R>>(
                    surface,
                    renderer,
                    geometry.loc.to_physical_precise_round(scale),
                    Scale::from(scale),
                    1.0,
                )
                .into_iter()
                .map(|surface: WaylandSurfaceRenderElement<R>| Elements::Surface(surface.into())),
            );
        }
    }
}

#[cfg(test)]
mod tests;
