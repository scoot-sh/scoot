//! Whether a commit changed anything the pointer's hit test reads, so that a
//! repaint does not run it again.
//!
//! `State::flush_stale_pointer_focus` asks once per dispatch for each surface
//! tree a client committed. A video or a terminal repainting at its frame
//! rate answers no, which matters because with a popup open the hit test
//! allocates (Smithay collects a window's popups into a `Vec`).
//!
//! What is compared is what `State::surface_under` reads of a tree: which
//! surfaces it has and in what order, where each is drawn and how large
//! (`None` for one with no buffer), each input region, and, on the root, what
//! places the tree: the window geometry, a popup's position and a layer
//! surface's anchors, size, margins and layer. Positions scoot itself decides
//! (the layout, an X window's) are not here: `State::apply` and the X window
//! paths ask for the hit test themselves.
//!
//! One walk of the tree per dispatch, as the window's bounding box is
//! recomputed (`window_commit.rs`). Nothing is allocated past a surface's
//! first time, when the number it is compared with is filed on it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use smithay::backend::renderer::utils::RendererSurfaceStateUserData;
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::compositor::{
    RectangleKind, SurfaceAttributes, SurfaceData, TraversalAction, get_role, with_states,
    with_surface_tree_downward,
};
use smithay::wayland::shell::wlr_layer::{LAYER_SURFACE_ROLE, LayerSurfaceCachedState};
use smithay::wayland::shell::xdg::{PopupCachedState, SurfaceCachedState, XDG_POPUP_ROLE};

/// The shape `root`'s tree had when it was last asked, as one number. A hash:
/// two shapes meeting in it would leave the pointer where it was until the
/// next change, as a commit that changes nothing does.
struct Shape(AtomicU64);

/// Whether `root`'s tree differs from the last time this was asked. True the
/// first time.
pub(super) fn changed(root: &WlSurface) -> bool {
    if !root.is_alive() {
        return true;
    }
    let mut hash = DefaultHasher::new();
    with_surface_tree_downward(
        root,
        (),
        |_, _, ()| TraversalAction::DoChildren(()),
        |surface, states, ()| hash_surface(&mut hash, surface, states),
        |_, _, ()| true,
    );
    let role = get_role(root);
    with_states(root, |states| {
        hash_placement(&mut hash, role, states);
        let now = hash.finish();
        // Zero is never filed, so a new entry differs from any shape.
        let now = now.max(1);
        states
            .data_map
            .insert_if_missing_threadsafe(|| Shape(AtomicU64::new(0)));
        states
            .data_map
            .get::<Shape>()
            .is_none_or(|last| last.0.swap(now, Ordering::Relaxed) != now)
    })
}

/// One surface of the tree: its place in the walk (order is stacking), where
/// it is drawn and how large, and what of it takes input.
fn hash_surface(hash: &mut DefaultHasher, surface: &WlSurface, states: &SurfaceData) {
    surface.id().protocol_id().hash(hash);
    let view = states
        .data_map
        .get::<RendererSurfaceStateUserData>()
        .and_then(|data| data.lock().ok().and_then(|data| data.view()));
    match view {
        // `offset` carries a subsurface's position and an attach offset.
        Some(view) => (view.offset.x, view.offset.y, view.dst.w, view.dst.h).hash(hash),
        None => false.hash(hash),
    }
    let mut attributes = states.cached_state.get::<SurfaceAttributes>();
    match &attributes.current().input_region {
        Some(region) => {
            region.rects.len().hash(hash);
            for (kind, rect) in &region.rects {
                matches!(kind, RectangleKind::Add).hash(hash);
                (rect.loc.x, rect.loc.y, rect.size.w, rect.size.h).hash(hash);
            }
        }
        // Everywhere, which is not the same as the empty region above.
        None => true.hash(hash),
    }
}

/// What places the whole tree, from the root's role state.
fn hash_placement(hash: &mut DefaultHasher, role: Option<&str>, states: &SurfaceData) {
    let geometry = states
        .cached_state
        .get::<SurfaceCachedState>()
        .current()
        .geometry;
    geometry
        .map(|rect| (rect.loc.x, rect.loc.y, rect.size.w, rect.size.h))
        .hash(hash);
    if role == Some(XDG_POPUP_ROLE) {
        states
            .cached_state
            .get::<PopupCachedState>()
            .current()
            .last_acked
            .as_ref()
            .map(|configure| {
                let at = configure.state.geometry.loc;
                (at.x, at.y)
            })
            .hash(hash);
    }
    if role == Some(LAYER_SURFACE_ROLE) {
        let mut layer = states.cached_state.get::<LayerSurfaceCachedState>();
        let layer = layer.current();
        (layer.size.w, layer.size.h, layer.anchor.bits()).hash(hash);
        let margin = layer.margin;
        (margin.top, margin.right, margin.bottom, margin.left).hash(hash);
        std::mem::discriminant(&layer.layer).hash(hash);
    }
}
