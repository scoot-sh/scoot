//! Window decorations: a niri-style focus ring plus a solid background.
//!
//! This project draws no titlebars -- see the design note in the roadmap
//! this module implements. Instead, the compositor draws a colored ring
//! *around* the focused window, outside its own rect, in the gap the layout
//! already leaves between windows, plus a solid background behind
//! everything. It also negotiates `zxdg_decoration_manager_v1` (see
//! `handlers.rs`'s `XdgDecorationHandler` impl) so well-behaved clients stop
//! drawing their own titlebar in the first place, rather than leaving a
//! server-drawn ring floating next to a client-drawn one.
//!
//! Explicitly out of scope, matching niri's own take on the same tradeoff:
//! real titlebar text or buttons, per-window/per-app-id overrides, and any
//! animation on focus change. (Drop shadows used to be on this list;
//! `[appearance] window_shadow` casts the look's shared preset under every
//! window -- see `shadow.rs`.) A client told `ServerSide`
//! that expects the compositor to draw a close button or a drag area gets
//! neither -- just the ring. That's an accepted rough edge, not a bug to fix
//! here. (Rounded corners used to be on this list; `[appearance]
//! corner_radius` implements them -- see `rounded.rs`.)
//!
//! # Where the background lives (it isn't a render element)
//!
//! The natural-looking design -- a `SolidColorRenderElement` the size of the
//! output, drawn behind everything -- isn't what this module does. Every
//! `render_output`/`render_output` call already takes a `clear_color` that
//! `OutputDamageTracker` uses to clear whatever's damaged before drawing
//! elements on top; that *is* a background, for free, already guaranteed to
//! be the bottom-most thing on screen by construction (nothing draws before
//! the clear). Passing `Appearance::background_color` as that clear color
//! (see `render.rs::draw_frame_with`) is simpler than a full-output element, needs
//! no persistent buffer, and structurally cannot end up on the wrong side of
//! the window content the way a stray ordering bug in an element list could
//! -- see pitfall #3 in this feature's task notes. Only the ring is built as
//! real render elements here.
//!
//! # Client-side decorations round their own corners
//!
//! A client that never creates a `zxdg_toplevel_decoration_v1` object (GTK,
//! which ignores the protocol) draws client-side decorations and rounds its
//! own corners at its own radius, which nothing on the wire reports. scoot's
//! ring and rounded clip use the configured radius, so between the client's
//! wider curve and the ring's tighter inner edge there is a crescent of
//! background at every corner (see
//! `https://linear.app/yackey-labs/issue/YAC-571`).
//!
//! Matching the client's radius would need per-commit alpha measurement
//! (costly and fragile) or per-toolkit guessing (guessing), so this module
//! does neither. Instead, every window the CSD rule in `render/elements.rs`
//! calls self-decorated gets a solid backdrop in its own ring color, painted
//! into the rounded ring's own strip buffers under its four corners (see
//! `paint_backdrop_corners`): the client's own alpha shapes the visible
//! part, so the corners read as the ring hugging the client's curve with no
//! radius knowledge anywhere. The fill is clipped to the ring's outer arc by
//! construction -- a solid square would stick out past it as a filled wedge
//! -- so it never leaves the ring. Only the corners are backed -- a
//! full-rect backdrop would tint translucent client content (a
//! per-pixel-alpha window like Ghostty at `background-opacity < 1`) against
//! the ring color instead of what is behind it. Square CSD content covers
//! the corner squares completely except at its own curve, so the backdrop
//! changes nothing there; server-side windows get none at all, nor do
//! windows with a window-wide translucency (`wp_alpha_modifier_v1` -- an
//! opaque backdrop would tint every pixel, not just the corners; see the
//! rule in `render/elements.rs`), nor a window still in its open fade (the
//! squares would show through it until the fade lands). The square fallback
//! path (a strip import that failed) keeps the old separate corner squares:
//! its square outer edge cannot wedge.
//!
//! # Persistent buffers, not fresh ones (the damage-tracking pitfall)
//!
//! [`Decorations`] keeps one [`SolidColorBuffer`] per ring segment (top,
//! bottom, left, right) per window, reused and `.update()`-d in place across
//! frames rather than rebuilt from scratch, so each keeps the same Smithay
//! element `Id` for as long as its window exists. That matters for
//! `OutputDamageTracker` in general: a fresh `Id` every frame reads as "new
//! content" and forces a full redraw of that element's area even when
//! nothing changed.
//!
//! It happens not to matter *today*, in this specific codebase: every call
//! to `render.rs::draw_frame_with` passes `age: 0` to `render_output`, which
//! (see `damage_output_internal` in Smithay's `backend::renderer::damage`)
//! unconditionally damages the *entire* output on every call, regardless of
//! any element's identity or commit counter -- the fine-grained per-element
//! damage this project's `OutputDamageTracker` computes is calculated and
//! then thrown away by that always-full-redraw fallback. This project's
//! actual idle-CPU win is entirely upstream of that: `State::request_render`
//! sets `needs_render`, and the frame timer (`headless::frame_tick`) simply
//! doesn't call `render()` at all -- doesn't bind, doesn't damage, doesn't
//! draw -- when nothing is dirty, rather than polling and finding no damage
//! every tick the way the pre-idle-fix version of this compositor did. So a
//! render call that *does* run was already a full-output redraw before this
//! module existed.
//!
//! Persistent buffers are still the right thing to build: it's the correct
//! architecture regardless of `age`'s current value, it's what the rest of
//! this codebase already does for any other per-window Smithay state, and it
//! means nothing here needs to be revisited if `age` is ever wired up to do
//! real partial redraws as a separate, later optimization.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::Color32F;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::memory::{
    MemoryRenderBuffer, MemoryRenderBufferRenderElement,
};
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};

use super::output_clip::to_output_local;

mod focus_tint;
#[cfg(test)]
mod fringe_fade;
mod glow;
#[cfg(test)]
mod glow_damage;
#[cfg(test)]
mod glow_fade;
#[cfg(test)]
mod recolor_tests;
#[cfg(test)]
mod ring_damage;
mod shadow;
#[cfg(test)]
mod shadow_damage;
#[cfg(test)]
mod translucent_damage;
use super::rounded::blend::blends_edge;
use super::rounded::fringe::{FringeCache, FringeIds, FringeImages, FringeKey, OwnFringe};
use super::rounded::mask::{CornerMask, CornerMasks, CornerProfile};
use super::rounded::{
    RingPaint, clip_rect, element_canvas, paint_backdrop_corners, paint_ring, physical_radius,
    ring_layout,
};
use focus_tint::{FocusTint, FocusTintKey, clamp_tint};
pub(crate) use focus_tint::{tint_toward_app, tinted_ring_color};
pub use glow::{GLOW_TILES, GlowTile};
use glow::{Glow, clamp_glow};
use shadow::Shadows;
pub use shadow::{SHADOW_TILES, ShadowTile, WindowShadow};

/// A straight (non-premultiplied) RGBA color in `0.0..=1.0`, the form a
/// `"#rrggbb"`/`"#rrggbbaa"` config string parses into. Kept distinct from
/// Smithay's [`Color32F`] -- which wants *premultiplied* alpha -- so the one
/// conversion that matters (see [`From<Color> for Color32F`]) happens at a
/// single, tested boundary instead of wherever a color happens to get used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Parses `"#rrggbb"` (opaque) or `"#rrggbbaa"`, case-insensitive hex.
    /// `None` for anything else -- the caller (`config.rs`) is responsible
    /// for logging and falling back to a default on `None`, the same
    /// "isolate the damage to one field" rule the rest of that module's
    /// parsing already follows.
    pub fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        let channel = |i: usize| -> Option<f32> {
            let byte = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
            Some(f32::from(byte) / 255.0)
        };
        match hex.len() {
            6 => Some(Self::new(channel(0)?, channel(1)?, channel(2)?, 1.0)),
            8 => Some(Self::new(
                channel(0)?,
                channel(1)?,
                channel(2)?,
                channel(3)?,
            )),
            _ => None,
        }
    }

    /// This color as one `Fourcc::Argb8888` pixel, in the byte order that
    /// format has in memory on a little-endian machine: `[B, G, R, A]`, with
    /// R/G/B premultiplied by A.
    ///
    /// Both halves of that matter and neither is guesswork:
    ///
    /// - **Byte order.** `Argb8888` names the channels from the *most*
    ///   significant bit of a 32-bit little-endian word down, so the lowest
    ///   address holds B -- the same layout `cursor/shapes.rs` writes,
    ///   `render/pixman.rs` renders into and `tty/buffers.rs` scans out
    ///   (see their module docs on the same fact), which is why nothing
    ///   downstream converts.
    /// - **Premultiplied.** The pinned Smithay rev hands an `Argb8888` memory
    ///   buffer to pixman as `a8r8g8b8` and composites it with
    ///   `Operation::Over` (`backend/renderer/pixman/mod.rs`, lines 389 and
    ///   605) -- Porter-Duff source-over, which is defined over premultiplied
    ///   components. That is the same assumption Smithay states for the
    ///   solid-color path in `backend::renderer::color`, and the reason
    ///   [`From<Color> for Color32F`] exists right below; this is the
    ///   byte-per-channel equivalent of it for an image buffer.
    ///
    /// For `a == 1.0` -- every color default this project ships, including
    /// the cursor's -- premultiplying changes nothing; it only matters once a
    /// translucent color is configured. See the unit tests below for both.
    ///
    /// Assumes `r`/`g`/`b`/`a` are each in `0.0..=1.0`, which every value
    /// `Color::parse` can produce is -- a `"#rrggbbaa"` string can't encode
    /// anything outside that range. A `Color` built directly (in-process,
    /// bypassing `parse`) with a channel `> 1.0` and `a < 1.0` can produce a
    /// channel byte greater than the alpha byte, which is not a valid
    /// premultiplied pixel and would over-brighten under `Operation::Over`
    /// rather than saturate -- `Color`'s fields are `pub`, so this is
    /// reachable in Rust, just not from any config a user can write.
    pub fn to_argb8888(self) -> [u8; 4] {
        let channel = |v: f32| (v * self.a * 255.0).round().clamp(0.0, 255.0) as u8;
        [
            channel(self.b),
            channel(self.g),
            channel(self.r),
            (self.a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    }
}

impl From<Color> for Color32F {
    /// Smithay's solid-color renderer elements are documented (and, per
    /// `backend::renderer::color`'s doc comment, actually implemented) to
    /// want premultiplied alpha: R/G/B already scaled by A. This project's
    /// config stores what a user types in a `"#rrggbbaa"` string -- straight
    /// alpha -- so this is the one place that conversion has to happen. For
    /// `a == 1.0` (opaque, the overwhelmingly common case for every default
    /// this project ships) the two representations are numerically
    /// identical; it only changes anything once a translucent color is
    /// configured. See the unit tests below for both cases.
    fn from(c: Color) -> Self {
        Color32F::new(c.r * c.a, c.g * c.a, c.b * c.a, c.a)
    }
}

/// The validated, ready-to-render form of `config::AppearanceConfig` --
/// same relationship [`scoot_core::Config`] has to that module's
/// `LayoutConfig`. Colors are already parsed and clamps already applied by
/// the time one of these exists; nothing downstream needs to re-check either.
///
/// It mirrors the `[appearance]` *table*, not this module's own scope, so two
/// of its fields (`cursor_size`/`cursor_color`) are consumed by `cursor.rs`
/// rather than by anything here -- the alternative, a second config struct
/// for one pair of fields, would split one TOML table across two types for no
/// benefit. Everything this module's [`Color`] knows about pixel
/// formats is shared by both consumers anyway (see [`Color::to_argb8888`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    /// The focus ring's thickness around the focused window, in logical
    /// pixels. Every other window's ring is [`Appearance::ring_width`]'s
    /// business: `focus_ring_inactive_width` when set, this one otherwise.
    pub focus_ring_width: i32,
    /// `[appearance] focus_ring_inactive_width`: the ring thickness around
    /// every window that is not focused, or `None` (unset) for the same
    /// thickness as `focus_ring_width`. An `Option` rather than a value
    /// resolved at load time so "unset" keeps following the active width
    /// for any struct built from `..Appearance::default()` with only
    /// `focus_ring_width` changed. Read through [`Appearance::ring_width`],
    /// never directly, so no site can pick the wrong one for a window.
    pub focus_ring_inactive_width: Option<i32>,
    pub focus_ring_active_color: Color,
    pub focus_ring_inactive_color: Color,
    /// `[appearance] focus_ring_app_tint`: how far the active ring's OKLCH
    /// hue turns toward the focused window's app hue (`scoot_look::app_color`,
    /// the hue its notification cards and launcher tile carry), at the active
    /// color's own lightness and chroma: `0.0` (the default: the plain
    /// active color) to `1.0` (the app's hue). Always
    /// finite and in range once [`Appearance::clamped`] has run. Read only
    /// through [`Decorations::refresh_focus_tint`].
    pub focus_ring_app_tint: f32,
    /// `[appearance] focus_ring_glow`: how strong the soft bloom of the ring
    /// color around the focused window is, `0.0` (the default: none, and no
    /// element or table at all) to `1.0`. Drawn only around a focused window
    /// that has a ring (see `glow.rs`). Always finite and in range once
    /// [`Appearance::clamped`] has run.
    pub focus_ring_glow: f32,
    /// `[appearance] window_shadow`: which of the look's shadow presets
    /// every window casts (see `shadow.rs`); [`WindowShadow::None`], the
    /// default, draws nothing and builds no table.
    pub window_shadow: WindowShadow,
    pub background_color: Color,
    /// Window corner radius in logical pixels (`[appearance] corner_radius`,
    /// default 0 = square). Rounds the window content (see `rounded.rs`) and
    /// the focus ring below together: a square ring around a rounded window
    /// is worse than none, so the ring follows the radius rather than
    /// staying rectangular.
    ///
    /// Always within `0..=` once [`Appearance::clamped`] has run (negatives
    /// become 0); the upper bound lives per window at render time
    /// ([`rounded::effective_radius`]: half the window's smaller dimension),
    /// because windows differ in size and no one config value fits all.
    pub corner_radius: i32,
    /// `[appearance] corner_profile`: the curve every rounded corner follows
    /// -- the window clip, the ring's arcs and the anti-aliasing fringe
    /// alike (see `rounded/mask.rs`). Only matters when `corner_radius` is
    /// non-zero.
    pub corner_profile: CornerProfile,
    /// Both dimensions of the square fallback cursor bitmap, in pixels --
    /// always within [`Appearance::MIN_CURSOR_SIZE`]`..=`[`Appearance::MAX_CURSOR_SIZE`]
    /// once [`Appearance::clamped`] has run. Only the *fallback* shape
    /// `cursor.rs` draws procedurally; a client that supplies its own cursor
    /// surface sizes that itself.
    pub cursor_size: i32,
    /// The fallback cursor shapes' fill color (`cursor/shapes.rs` draws
    /// Mocu). The stroke around it is Mocu's pairing -- `#222222` around a
    /// light fill, `#f9f9f9` around a dark one, both at this color's own
    /// alpha -- so the default `#fcfcfc` is Mocu's white theme and
    /// `#111111` its black one, and a translucent value genuinely composites.
    /// See `cursor.rs`'s `contrast_rim`.
    pub cursor_color: Color,
    /// Which installed xcursor theme to draw named cursor shapes from, or
    /// `None` to take `$XCURSOR_THEME` (and `"default"` if that is unset too)
    /// -- see `cursor/theme.rs` for the resolution order and for why reading
    /// the machine's own theme is not the license problem *shipping* one
    /// would be.
    ///
    /// Only names a theme; it never makes scoot carry one. A name that
    /// matches nothing installed is not an error: named shapes then come from
    /// `cursor/shapes.rs`, exactly as they do on a machine with no themes at
    /// all.
    pub cursor_theme: Option<String>,
    /// How long the pointer sits still over a covering fullscreen window
    /// before the compositor hides it, in milliseconds
    /// (`[appearance] cursor_hide_after_ms`, default 0 = never: opt-in, so
    /// no session hides its pointer unasked). What lets a fullscreen window
    /// go primary-direct on a CRTC with no cursor plane -- see
    /// `cursor_hide.rs`. Re-applied live by `scoot msg reload`.
    pub cursor_hide_after_ms: u64,
    /// Whether to answer a client's `zxdg_toplevel_decoration_v1` request
    /// with `ServerSide` -- see `handlers.rs`'s `XdgDecorationHandler` impl.
    /// niri's own default is `true`; this project uses the same default for
    /// the same reason (this project draws no titlebar, so a client left to
    /// draw its own would double up with the compositor's ring).
    pub prefer_no_csd: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            focus_ring_width: 3,
            focus_ring_inactive_width: None,
            focus_ring_active_color: Color::new(0.42, 0.65, 0.98, 1.0),
            // Close in spirit to niri's default palette without copying its hex values.
            focus_ring_inactive_color: Color::new(0.35, 0.35, 0.38, 1.0),
            // The plain active color: a tint is a look's (or the user's)
            // choice.
            focus_ring_app_tint: 0.0,
            // No glow: like the tint, a look's (or the user's) choice.
            focus_ring_glow: 0.0,
            // No shadow: a look's (or the user's) choice, as the glow.
            window_shadow: WindowShadow::None,
            background_color: Color::new(0.08, 0.08, 0.1, 1.0),
            // Square until configured: any non-zero radius opts the session
            // into the rounded window + ring path (see `rounded.rs`); the
            // default session never takes it.
            corner_radius: 0,
            corner_profile: CornerProfile::Circular,
            // The fallback cursor: Mocu's white theme, downscaled to 16px
            // (`cursor/shapes.rs`).
            cursor_size: 16,
            cursor_color: Color::new(252.0 / 255.0, 252.0 / 255.0, 252.0 / 255.0, 1.0),
            // Unset, i.e. follow `$XCURSOR_THEME` like every other client on
            // the machine does, rather than overriding the user's desktop
            // from a compositor default.
            cursor_theme: None,
            cursor_hide_after_ms: 0,
            prefer_no_csd: true,
        }
    }
}

impl Appearance {
    /// The largest [`cursor_hide_after_ms`](Self::cursor_hide_after_ms) a
    /// config may ask for: one day.
    ///
    /// A hide delay past a day is a typo or a probe, not a preference -- and
    /// without a cap the deadline arithmetic (`Instant + Duration`) can
    /// overflow `Instant`'s range outright (already at ~292 million years
    /// for the `u64` milliseconds this field carries, long before anything a
    /// config could plausibly spell), which panics and takes every client's
    /// unsaved state down with the compositor. A day still hides eventually
    /// rather than never, so the clamp changes no sane session's behavior.
    pub const MAX_CURSOR_HIDE_AFTER_MS: u64 = 86_400_000;

    /// The smallest [`cursor_size`](Self::cursor_size) a config may ask for.
    ///
    /// Below 8px every fallback shape degrades to a soft dot (see
    /// `cursor/shapes.rs`), and 4 is the smallest size that still draws that
    /// dot with a rim. A pointer that small
    /// is indistinguishable from a dead pixel on any real display, which on
    /// `--tty` (where scoot *is* the session) leaves a user with no visible
    /// pointer and no other window manager to fix it from.
    pub const MIN_CURSOR_SIZE: i32 = 4;

    /// The largest [`cursor_size`](Self::cursor_size) a config may ask for.
    ///
    /// Two reasons for this exact number, both arithmetic rather than taste,
    /// in the same spirit as [`scoot_core::Config::MAX_GAP`]:
    ///
    /// - **Nothing real can use more.** 256px is a quarter of a 1080p
    ///   display's height; a pointer that size covers 3.2% of such a screen
    ///   and hides whatever it is pointing at. A config asking past it is a
    ///   typo or a probe, not a preference.
    /// - **It keeps the one allocation this value drives small and far from
    ///   overflow.** The bitmap is `size * size * 4` bytes, built once at
    ///   startup and copied once more by `MemoryRenderBuffer::from_slice`:
    ///   256 KiB at this cap. Without a cap that product is not merely an
    ///   absurd allocation but **overflows `i32` outright** -- it already does
    ///   at `size = 23171` (`23171 * 23171 * 4` is past `i32::MAX`), long
    ///   before anything a config could plausibly spell -- which is a debug
    ///   panic and a wrapped, therefore wrong, length in release, both inside
    ///   `shapes::generate` and inside Smithay's own `stride * size.h` length
    ///   assertion.
    pub const MAX_CURSOR_SIZE: i32 = 256;

    /// Brings a configured cursor size into the range the bitmap path is safe
    /// for -- see the two constants above. Pure and separately tested, like
    /// [`scoot_core::Config::clamp_gap`]; [`Self::clamped`] is what applies
    /// it (and warns) for a real config file, and `cursor::Cursor::new`
    /// applies it again at the allocation itself.
    pub fn clamp_cursor_size(size: i32) -> i32 {
        size.clamp(Self::MIN_CURSOR_SIZE, Self::MAX_CURSOR_SIZE)
    }

    /// The configured ring thickness for a window in the given focus
    /// state: unset `focus_ring_inactive_width` means the active width.
    /// What a window paints is [`Self::painted_ring_width`] -- this, unless
    /// the state's color is fully transparent -- which every per-window ring
    /// site reads (the bar rects, the painted arcs and their outer radius,
    /// the gates), as they read [`ring_color`] for the color.
    pub fn ring_width(&self, focused: bool) -> i32 {
        if focused {
            self.focus_ring_width
        } else {
            self.focus_ring_inactive_width
                .unwrap_or(self.focus_ring_width)
        }
    }

    /// The ring a window in the given focus state actually paints: its
    /// [`Self::ring_width`], or 0 when that state's ring color is fully
    /// transparent (its alpha byte is 0, so not one pixel of it would
    /// show). Every site that asks whether a window has a ring -- the bar
    /// rects, the painted strips, the CSD backdrop, the smooth corner cut
    /// and fringe that follow from a painted ring -- reads this, so an
    /// invisible ring costs nothing and cuts the corner exactly as no ring
    /// does. The focused window's app tint keeps the active color's alpha
    /// (`focus_tint.rs`), so the plain active color decides for it too.
    ///
    /// [`Self::ring_width`] stays the configured value (what `config.rs`
    /// prints as the default and reload compares).
    pub fn painted_ring_width(&self, focused: bool) -> i32 {
        let color = if focused {
            self.focus_ring_active_color
        } else {
            self.focus_ring_inactive_color
        };
        if color.to_argb8888()[3] == 0 {
            0
        } else {
            self.ring_width(focused)
        }
    }

    /// The wider of the two painted ring thicknesses: what a site that has
    /// no window to ask about (only "is there any ring at all") must test
    /// against.
    pub fn max_painted_ring_width(&self) -> i32 {
        self.painted_ring_width(true)
            .max(self.painted_ring_width(false))
    }

    /// The load-time clamp every config-derived [`Appearance`] goes through:
    ///
    /// - `focus_ring_width` (and `focus_ring_inactive_width`, when set) to at
    ///   most half the layout's gap. A ring wider
    ///   than half the gap could reach past the midpoint between two adjacent
    ///   windows and visually collide with the neighbor's own ring or window
    ///   content -- a real visual bug, not a preference, so this clamps
    ///   rather than trusting a config value. Takes `gap` rather than reading
    ///   `scoot_core::Config` directly to keep this module independent of
    ///   that crate's config type -- see the module doc's broader point about
    ///   this crate, not `scoot_core`, owning decorations.
    /// - `cursor_size` into [`Self::MIN_CURSOR_SIZE`]`..=`[`Self::MAX_CURSOR_SIZE`],
    ///   which is about the bitmap allocation it drives, not just how it
    ///   looks -- see those constants.
    ///
    /// Each warns if it had to, naming the one field it changed: a clamped
    /// value is a config the user wrote that is not the config they are
    /// getting, and on `--tty` the log is the only place that can be said.
    pub fn clamped(mut self, gap: i32) -> Self {
        let max = (gap.max(0)) / 2;
        if self.focus_ring_width > max {
            tracing::warn!(
                configured = self.focus_ring_width,
                max,
                "focus_ring_width is wider than half the layout gap; clamping"
            );
            self.focus_ring_width = max;
        }
        // The same bound, for the same reason, on the width of every
        // unfocused window's ring. A negative value is left alone like the
        // active width's: it draws no ring (every site gates on `> 0`).
        if let Some(inactive) = self.focus_ring_inactive_width
            && inactive > max
        {
            tracing::warn!(
                configured = inactive,
                max,
                "focus_ring_inactive_width is wider than half the layout gap; clamping"
            );
            self.focus_ring_inactive_width = Some(max);
        }
        if self.corner_radius < 0 {
            tracing::warn!(
                configured = self.corner_radius,
                "corner_radius is negative; clamping to zero"
            );
            self.corner_radius = 0;
        }
        let tint = clamp_tint(self.focus_ring_app_tint);
        if tint != self.focus_ring_app_tint {
            tracing::warn!(
                configured = self.focus_ring_app_tint,
                resolved = tint,
                "focus_ring_app_tint is outside 0.0 to 1.0; clamping"
            );
            self.focus_ring_app_tint = tint;
        }
        let glow = clamp_glow(self.focus_ring_glow);
        if glow != self.focus_ring_glow {
            tracing::warn!(
                configured = self.focus_ring_glow,
                resolved = glow,
                "focus_ring_glow is outside 0.0 to 1.0; clamping"
            );
            self.focus_ring_glow = glow;
        }
        let cursor_size = Self::clamp_cursor_size(self.cursor_size);
        if cursor_size != self.cursor_size {
            tracing::warn!(
                configured = self.cursor_size,
                min = Self::MIN_CURSOR_SIZE,
                max = Self::MAX_CURSOR_SIZE,
                "cursor_size is out of range; clamping"
            );
            self.cursor_size = cursor_size;
        }
        if self.cursor_hide_after_ms > Self::MAX_CURSOR_HIDE_AFTER_MS {
            tracing::warn!(
                configured = self.cursor_hide_after_ms,
                max = Self::MAX_CURSOR_HIDE_AFTER_MS,
                "cursor_hide_after_ms is out of range; clamping"
            );
            self.cursor_hide_after_ms = Self::MAX_CURSOR_HIDE_AFTER_MS;
        }
        self
    }
}

/// The (up to 4) rectangles [`ring_rects`] decomposes a focus ring into,
/// named by which side of the window they're on. `None` means that segment
/// is entirely empty (a zero-width ring) or was clipped away entirely (fully
/// off the bounds passed to `ring_rects`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RingRects {
    pub top: Option<Rect>,
    pub bottom: Option<Rect>,
    pub left: Option<Rect>,
    pub right: Option<Rect>,
}

/// Computes the ring drawn *outside* `rect` (the part of a window's slot it
/// drew -- see `drawn.rs`), `width`
/// pixels wide, clipped to `bounds` (normally the output's own rect).
///
/// The frame is decomposed into 4 rectangles with the top and bottom strips
/// spanning the full outer width (so they cover the corners) and the left
/// and right strips spanning only `rect`'s own height (so the corners aren't
/// drawn twice) -- the standard decomposition for a solid-color "frame"
/// shape when the only drawing primitive available is a filled rectangle.
///
/// Pure and unit-tested (see below) without needing a live renderer or
/// display: everything here is plain `i32` arithmetic on
/// [`scoot_core::Rect`], not a Smithay type, so this module doesn't need
/// Smithay at all to know its geometry is right.
pub fn ring_rects(rect: Rect, width: i32, bounds: Rect) -> RingRects {
    if width <= 0 {
        return RingRects::default();
    }
    let top = Rect::new(rect.x - width, rect.y - width, rect.w + 2 * width, width);
    let bottom = Rect::new(rect.x - width, rect.y + rect.h, rect.w + 2 * width, width);
    let left = Rect::new(rect.x - width, rect.y, width, rect.h);
    let right = Rect::new(rect.x + rect.w, rect.y, width, rect.h);
    RingRects {
        top: clip(top, bounds),
        bottom: clip(bottom, bounds),
        left: clip(left, bounds),
        right: clip(right, bounds),
    }
}

/// The intersection of `rect` and `bounds`, or `None` if they don't overlap
/// at all (or only touch along an edge, leaving zero area).
fn clip(rect: Rect, bounds: Rect) -> Option<Rect> {
    let x0 = rect.x.max(bounds.x);
    let y0 = rect.y.max(bounds.y);
    let x1 = rect.right().min(bounds.right());
    let y1 = rect.bottom().min(bounds.bottom());
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// One window's persistent ring buffers -- see the module doc's section on
/// why these are kept and updated in place instead of rebuilt every frame.
#[derive(Debug, Default)]
struct WindowRing {
    top: SolidColorBuffer,
    bottom: SolidColorBuffer,
    left: SolidColorBuffer,
    right: SolidColorBuffer,
    /// The CSD backdrop (see the module doc's CSD section): one solid buffer
    /// per corner square (see [`backdrop_corners`]). Only pushed for
    /// self-decorated windows; other windows never touch them, so they stay
    /// empty and contribute no element.
    backdrop: [SolidColorBuffer; 4],
}

/// The smallest CSD backdrop corner square, in logical pixels.
///
/// The backdrop only exists for the corners -- a client's rounding lives
/// there -- so each square must cover the widest radius a client is likely
/// to round with: libadwaita uses about 12px for windows and a little more
/// for dialogs, and 24 leaves margin on top. A client rounding past 24 with
/// a small configured radius keeps a background sliver at its corners, the
/// same tradeoff the full-rect backdrop's corner sizing always had. A
/// translucent window still tints inside those squares, but its own curve
/// hides most of that.
const BACKDROP_CORNER_MIN: i32 = 24;

/// The CSD backdrop's four corner squares for a window whose drawn rect (in
/// the frame's coordinates, like the caller passes to [`push`]) is `rect`:
/// top-left, top-right, bottom-left, bottom-right, each `max(radius, 24)`
/// logical pixels a side. The middle of the window gets no backdrop, so
/// translucent client content blends with what is behind the window instead
/// of with the ring color.
///
/// The side is clamped to the rect itself, so a window smaller than two
/// squares still stays covered corner to corner (the squares overlap, which
/// draws once for an opaque ring color; a translucent `focus_ring_*` color
/// would double-blend the overlapped rows on such a tiny window); a
/// degenerate rect backs nothing.
fn backdrop_corners(rect: Rect, radius: i32) -> [Option<Rect>; 4] {
    let side = radius.max(BACKDROP_CORNER_MIN).min(rect.w).min(rect.h);
    if side <= 0 {
        return [None; 4];
    }
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    [
        Some(Rect::new(x, y, side, side)),
        Some(Rect::new(x + w - side, y, side, side)),
        Some(Rect::new(x, y + h - side, side, side)),
        Some(Rect::new(x + w - side, y + h - side, side, side)),
    ]
}

/// One window's ring element: either a solid bar (the square path, and the
/// fallback when a painted ring cannot be built) or one painted rounded
/// strip (top or bottom -- the rounded path paints two strips plus the two
/// solid side bars, so a frame holds the same four elements per window
/// either way).
///
/// The caller (`render/elements.rs`) maps each into the frame's element list;
/// nothing about the frame path changes, only which variant each window
/// contributes.
pub enum RingElement<R: Renderer> {
    /// One bar of the square ring (four per window), or a side bar / the
    /// whole fallback on the rounded path.
    Rect(SolidColorRenderElement),
    /// One painted rounded strip (top or bottom). Boxed: the element carries
    /// the imported texture and dwarfs the bar variant, and without the box
    /// every window's slot in the per-frame ring `Vec` pays the big
    /// variant's size.
    Painted(Box<MemoryRenderBufferRenderElement<R>>),
}

/// What decides whether a window's painted ring is still current. Every
/// input to the paint, so a stale buffer is impossible by construction: any
/// change repaints before the element is built.
///
/// Position is deliberately *not* an input: the key is independent of
/// position (a move alone must not repaint) -- only the strips' draw
/// origins go stale, and [`Decorations::push_painted`] refreshes those in
/// place on every cache hit (see `refresh_strip_origins`). Keying on
/// position instead would repaint every window on every scroll frame for
/// identical pixels.
/// (At fractional scales the *in-canvas* paint offsets still move with
/// absolute position through rounding phases even for one key -- the refresh
/// compares those separately and repaints exactly then, rather than widening
/// this key.)
/// `backdrop` is whether the CSD backdrop is painted into the strips'
/// corner squares (see `paint_backdrop_corners`): a CSD window and an SSD
/// window paint different pixels from the same geometry, so the flag is
/// part of the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PaintedKey {
    /// Logical window size (the paint's inputs, before scaling).
    w: i32,
    h: i32,
    /// Logical ring thickness.
    thickness: i32,
    /// Configured radius, logical pixels.
    radius: i32,
    /// The corner curve (the ring's arcs and the window cut it hugs).
    profile: CornerProfile,
    /// Ring color bytes (premultiplied `Argb8888`, little-endian).
    color: [u8; 4],
    /// Output scale bits (`f64` has no `Eq`; the bits do).
    scale_bits: u64,
    /// Whether the strips carry the CSD backdrop fill.
    backdrop: bool,
}

/// One window's painted ring: the two strip buffers the elements borrow,
/// where to draw them, the paint scratch reused across repaints, and the key
/// the buffers were painted for -- or `top: None` when the last build failed
/// and this window is on the square fallback until its key changes (a failed
/// build retried every frame would warn every frame).
///
/// Two strips rather than one full-window image: the middle of a full-canvas
/// ring is transparent, and compositing it costs a full-window blend every
/// frame for pixels that change nothing -- most of what an early benchmark
/// measured as the rounding cost. The strips cover only rows that hold ring
/// pixels (top band plus upper arcs, bottom band plus lower arcs); the
/// straight side runs between them are two solid rects (`left`/`right`, see
/// [`painted_side_bars`]).
#[derive(Default)]
struct PaintedRing {
    top: Option<MemoryRenderBuffer>,
    bottom: Option<MemoryRenderBuffer>,
    /// Where the strips draw, and at what logical size: computed at build
    /// alongside the buffers. Origins are refreshed per frame from the live
    /// rect (see `refresh_strip_origins`); canvases can move with position at
    /// fractional scales even when the key is unchanged, so they are part of
    /// the reuse decision, not assumed stable.
    top_at: Option<StripGeometry>,
    bottom_at: Option<StripGeometry>,
    /// The full-canvas paint inputs the buffers were painted from
    /// ([`StripPlan`]'s `inner`/`outer`): at fractional scales these move
    /// with absolute position through rounding phases even when the strip
    /// canvases match, so the refresh compares them too -- otherwise a
    /// canvas-matching move reuses a buffer whose ring hole sits up to 1px
    /// off the window clip (see `refresh_strip_origins`). `None` exactly when
    /// the strips are (never built, or a failed build): the poison contract
    /// below keys off `top_at`, and these follow it.
    inner_at: Option<Rectangle<i32, Physical>>,
    outer_at: Option<Rectangle<i32, Physical>>,
    /// The straight side runs between the strips, one persistent buffer
    /// each (stable element `Id`s, like every other ring segment). Sized in
    /// *physical* pixels and drawn at scale 1 -- unlike [`WindowRing`]'s
    /// bars, which are logical -- because their edges are the strips' own
    /// physical row boundaries, which no logical size lands on exactly at a
    /// fractional scale. Kept apart from `WindowRing` so no buffer ever
    /// holds a size in two different units.
    left: SolidColorBuffer,
    right: SolidColorBuffer,
    pixels: Vec<u8>,
    key: Option<PaintedKey>,
    /// The window's corner extent in physical pixels the strips were
    /// painted for ([`StripPlan::radius_inner`]): what its fringe is keyed
    /// on. Only meaningful while `top_at` is set.
    radius_inner: i32,
    /// The window's anti-aliasing fringe identity (see `rounded/fringe.rs`):
    /// stable `Id`s per corner, and a commit bumped when the image changes.
    fringe: FringeIds,
    /// The fringe images for `fringe.key`, shared with every window of the
    /// same corner and color. `None` past `MAX_FRINGE_RADIUS`, and while
    /// `fringe_suppressed`.
    images: Option<FringeImages>,
    /// Whether this window's fringe is withheld: a translucent ring, whose
    /// window blends its own edge instead (see `push_painted` and
    /// `rounded/blend.rs`). Part of the images' freshness check alongside
    /// `fringe.key`.
    fringe_suppressed: bool,
    /// The window's own fringe images, recolored in place while the chrome
    /// cross-fades ([`Decorations::chrome_fading`]); `images` points at them
    /// whenever this is set. Dropped on the first ring pass after the fade,
    /// which puts the window back on the shared cache.
    own_fringe: Option<OwnFringe>,
    /// The [`Decorations::epoch`] at which this window's painted ring last
    /// went into a frame. [`Decorations::corners`] arms the smooth cut and
    /// the fringe only for a ring painted in the same pass that is drawing
    /// the window, so a window whose ring vanished (a zero inactive width,
    /// a failed import) can never keep a smooth cut with nothing under it.
    armed: u64,
}

/// How one window's corners are cut this frame, from
/// [`Decorations::corners`]: the shared corner mask, which of its cuts
/// applies, and the fringe to draw above the window when it is smooth.
pub struct WindowCorners {
    pub mask: Arc<CornerMask>,
    /// The smooth (zero-coverage) cut when `true`, the staircase otherwise.
    pub smooth: bool,
    /// Whether the window blends its own edge pixels (under a translucent
    /// ring, see `rounded/blend.rs`): cut at the full cut, the partly
    /// covered pixels drawn at their coverage. Only ever with `smooth`.
    pub blend: bool,
    /// The fringe images and this window's identity for them; `None` on the
    /// staircase, on a blended corner, and on a smooth corner too large to
    /// fringe.
    pub fringe: Option<WindowFringe>,
}

/// One window's fringe for one frame (see `rounded/fringe.rs`).
pub struct WindowFringe {
    pub images: FringeImages,
    pub ids: [Id; 4],
    pub commit: CommitCounter,
}

/// Where one painted strip draws: its origin in exact physical pixels, its
/// size in logical pixels (what the element is built at), and its canvas in
/// physical pixels (what the cached buffer holds -- the refresh path
/// compares this, plus the full-canvas paint inputs `PaintedRing` stores
/// alongside, to decide whether the buffers still fit and still paint the
/// right rows).
#[derive(Debug, Clone, Copy)]
struct StripGeometry {
    loc: Point<f64, Physical>,
    logical: Size<i32, Logical>,
    canvas: Size<i32, Physical>,
}

/// The `src` rect for a painted strip element: the whole buffer, in texels.
///
/// `from_buffer`'s `src` is `Logical`-typed but converted to texels through
/// the buffer's own scale, which [`build_strips`] leaves at 1 -- so the
/// canvas dimensions name every painted pixel exactly. The default (the
/// element's logical size) is a different rect at any scale but 1.0; see the
/// call sites.
fn strip_src(canvas: Size<i32, Physical>) -> Rectangle<f64, Logical> {
    Rectangle::from_size(Size::<f64, Logical>::from((
        f64::from(canvas.w),
        f64::from(canvas.h),
    )))
}

/// Per-window decoration bookkeeping, owned by [`State`](super::State) for
/// as long as the compositor runs. `render.rs` calls [`Decorations::elements`]
/// once per render to get this frame's ring, and otherwise doesn't know this
/// type exists -- see the module doc's opening paragraph on keeping
/// decoration logic out of the render loop itself.
#[derive(Default)]
pub struct Decorations {
    /// The focused window's active ring color with its app tint, while
    /// `focus_ring_app_tint` is non-zero (see [`Decorations::refresh_focus_tint`]).
    focus_tint: Option<FocusTint>,
    rings: HashMap<WindowId, WindowRing>,
    painted: HashMap<WindowId, PaintedRing>,
    /// Scratch space for `elements`'s "which windows are still around"
    /// check, cleared and refilled in place every call instead of a fresh
    /// `HashSet` collected from scratch each time -- this runs on every
    /// actual render, so avoiding a per-call allocation here matters the
    /// same way it does everywhere else in this project's render path.
    live: HashSet<WindowId>,
    /// The shared corner tables (see `rounded/mask.rs`), read by the ring
    /// paint here and by the window clip through [`Decorations::corners`].
    masks: CornerMasks,
    /// The shared anti-aliasing fringe images (see `rounded/fringe.rs`).
    fringes: FringeCache,
    /// Which ring pass this is: bumped by every `elements_rounded` call, so
    /// [`Decorations::corners`] can tell a ring painted for the frame being
    /// drawn from one left over from an earlier frame or another output.
    /// The caller carries it from the ring pass to the window pass
    /// (`render/elements.rs`'s `Rings::epoch`).
    epoch: u64,
    /// Whether a look change's chrome cross-fade is stepping the ring colors
    /// this frame (`State::chrome_fade` is running), set before every ring
    /// pass by `render.rs::settle_focus_tint`. While it is, a fringe color
    /// change repaints the window's own images in place instead of caching
    /// a set per intermediate color (see [`FringeCache::recolor`]), and the
    /// glow repaints its scratch tiles likewise (`glow.rs`).
    chrome_fading: bool,
    /// The focused ring's glow: its shared tiles and their element
    /// identity (see `glow.rs`).
    glow: Glow,
    /// The windows' shadows: their shared tiles and each window's element
    /// identity (see `shadow.rs`).
    shadows: Shadows,
}

impl Decorations {
    /// Records whether the chrome cross-fade is stepping this frame (see
    /// [`Decorations::chrome_fading`]).
    pub fn set_chrome_fading(&mut self, fading: bool) {
        self.chrome_fading = fading;
        self.glow.fading = fading;
        self.shadows.fading = fading;
    }

    /// Settles the focused window's active ring color for this frame:
    /// `focus_ring_active_color` mixed with the app color of `focused`
    /// (its id and app id) by `focus_ring_app_tint`. Called once per frame
    /// before the ring pass. The app color search (`scoot_look::app_color`)
    /// runs only when the window, its app id, the active color, the
    /// background or the tint changed; every other frame compares and
    /// returns, allocating nothing. A tint of 0, no focused window or an
    /// empty app id clears it, and the ring takes the plain active color.
    pub fn refresh_focus_tint(
        &mut self,
        appearance: &Appearance,
        focused: Option<(WindowId, &str)>,
    ) {
        let Some((window, app_id)) = focused.filter(|_| appearance.focus_ring_app_tint > 0.0)
        else {
            self.focus_tint = None;
            return;
        };
        let key = FocusTintKey::new(window, app_id, appearance);
        if self
            .focus_tint
            .as_ref()
            .is_some_and(|cached| cached.key == key)
        {
            return;
        }
        let color = tinted_ring_color(appearance, app_id);
        self.focus_tint = Some(FocusTint { key, color });
    }

    /// The focused window's active ring color: the app-tinted one while a
    /// tint is settled for `id`, else `None` (the plain active color).
    fn focus_color(&self, id: WindowId) -> Option<Color> {
        self.focus_tint
            .as_ref()
            .filter(|tint| tint.key.window == id)
            .and_then(|tint| tint.color)
    }

    /// How one window's corners are cut this frame, at the window's own
    /// effective `radius` (physical pixels, from `physical_radius`) and
    /// `profile`: smooth, with the fringe above it, exactly when ring pass
    /// `epoch` (`None`: no rounded ring pass ran) painted this window's ring
    /// for that same corner -- the ring
    /// is then the color outside the corner, and its inner edge is the
    /// smooth cut the window gets. Under a translucent ring the window
    /// blends its own edge instead of carrying a fringe (`blend`).
    /// Otherwise the pixel-center staircase.
    ///
    /// Two cache lookups (an `Arc` bump each) per rounded window per frame;
    /// a miss builds the mask once.
    pub fn corners(
        &mut self,
        id: WindowId,
        epoch: Option<u64>,
        radius: i32,
        profile: CornerProfile,
    ) -> WindowCorners {
        let mask = self.masks.get(radius, profile);
        let armed = self.painted.get(&id).filter(|entry| {
            Some(entry.armed) == epoch
                && entry.top_at.is_some()
                && entry
                    .fringe
                    .key
                    .is_some_and(|key| key.radius == radius && key.profile == profile)
        });
        match armed {
            Some(entry) => WindowCorners {
                mask,
                smooth: true,
                blend: entry.fringe_suppressed,
                fringe: entry.images.as_ref().map(|images| WindowFringe {
                    images: Arc::clone(images),
                    ids: entry.fringe.ids.clone(),
                    commit: entry.fringe.commit,
                }),
            },
            None => WindowCorners {
                mask,
                smooth: false,
                blend: false,
                fringe: None,
            },
        }
    }

    /// The current ring pass (see [`Decorations::epoch`]).
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// This frame's glow around the focused window on `output`, each tile
    /// handed to `push` (see `glow.rs`): nothing when `focus_ring_glow` is
    /// 0, no window is focused, or the focused window has no ring on this
    /// output. Returns the glowing window and whether it floats, so the
    /// caller can put a floating window's glow under its own ring rather
    /// than under the strip. The same rect (`drawn`) and color as the ring.
    #[allow(clippy::too_many_arguments)]
    pub fn glow_elements<R>(
        &mut self,
        arrangement: &Arrangement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: impl Fn(&Placement) -> Rect,
        renderer: &mut R,
        push: impl FnMut(GlowTile<R>),
    ) -> Option<(WindowId, bool)>
    where
        R: Renderer + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let tinted = arrangement.focused.and_then(|id| self.focus_color(id));
        self.glow.elements(
            arrangement,
            appearance,
            output,
            bounds,
            scale,
            drawn,
            tinted,
            renderer,
            push,
        )
    }

    /// How many glow tile sets are cached. Test-only.
    #[cfg(test)]
    pub fn glow_cached(&self) -> usize {
        self.glow.cached()
    }

    /// Readies this frame's window shadows (see `shadow.rs`): drops every
    /// table when `window_shadow` is off, else forgets the windows no
    /// longer placed. True when shadows are on. Call once per frame before
    /// [`Decorations::window_shadow`].
    pub fn prepare_shadows(&mut self, arrangement: &Arrangement, appearance: &Appearance) -> bool {
        if appearance.window_shadow == WindowShadow::None {
            self.shadows.clear();
            return false;
        }
        self.shadows.retain(&arrangement.placements);
        true
    }

    /// One window's shadow on `output`'s frame, each tile handed to `push`:
    /// nothing unless the window gets a ring there ([`ringed`]: visible,
    /// not fullscreen, on that output) and `self_decorated` is false for
    /// it, or when `window_shadow` is off. `drawn` is the rect the ring
    /// surrounds.
    #[allow(clippy::too_many_arguments)]
    pub fn window_shadow<R>(
        &mut self,
        placement: &Placement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: Rect,
        self_decorated: bool,
        renderer: &mut R,
        push: impl FnMut(ShadowTile<R>),
    ) where
        R: Renderer + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        if appearance.window_shadow == WindowShadow::None
            || !ringed(placement, output)
            || self_decorated
        {
            return;
        }
        self.shadows.window(
            placement.id,
            drawn,
            appearance,
            bounds,
            scale,
            &mut self.masks,
            renderer,
            push,
        );
    }

    /// How many shadow tile sets are cached, and how many windows hold
    /// shadow element ids. Test-only.
    #[cfg(test)]
    pub fn shadow_state(&self) -> (usize, usize) {
        (self.shadows.cached(), self.shadows.tracked())
    }

    /// Builds this frame's focus-ring render elements from the current
    /// arrangement, updating each window's persistent buffers in place.
    /// Invisible windows (scrolled off-screen or on an inactive workspace --
    /// see `scoot_core::Placement::visible`) get no ring, and neither does a
    /// fullscreen one (`Placement::fullscreen`): it covers its output edge
    /// to edge, and a ring would be drawn in a gap it does not have. Its
    /// buffers stay while it is still placed, so leaving fullscreen reuses
    /// them. A window whose
    /// buffers shrink to nothing (a zero-width ring, or one fully clipped
    /// away at an output edge) still keeps its buffer entries -- just
    /// resized to empty and producing no element -- so its `Id`s stay
    /// stable in case it reappears next frame.
    ///
    /// Every window still present in `arrangement` keeps its buffers;
    /// windows no longer present (closed) have theirs dropped, so this
    /// map can't grow without bound over a long-running session.
    ///
    /// Only windows placed on `output` get a ring here, built relative to
    /// `bounds` -- that output's own rectangle in global logical coordinates
    /// -- because the frame it goes into starts at that output's origin (see
    /// `output_clip.rs`). A window on another output is skipped, not
    /// clipped: it is drawn on its own output's frame, ring and all, and on
    /// no other. Its buffers are left alone, so each window's `Id`s are only
    /// ever updated by the one output that draws it.
    ///
    /// Each ring surrounds `drawn(placement)` -- the part of its slot the
    /// window actually drew (see `drawn.rs`; the caller looks the window up),
    /// in the same global logical coordinates as `placement.rect`.
    ///
    /// `backdrop` is the CSD backdrop rect per placement, or `None` for no
    /// backdrop (see the module doc's CSD section): the caller's CSD rule,
    /// in global logical coordinates like `drawn`. Its corner squares (see
    /// [`backdrop_corners`]) are pushed directly under the window's ring run,
    /// so they travel with the window (the floating paths count them in
    /// `spans`).
    ///
    /// This is the square ring: the rounded session reaches
    /// [`Decorations::elements_rounded`] instead, so this path has no branch
    /// on the radius. Painted buffers from an earlier rounded stretch are
    /// dropped here, so toggling the radius back to square frees them
    /// instead of leaking them for the session.
    #[allow(clippy::too_many_arguments)]
    pub fn elements(
        &mut self,
        arrangement: &Arrangement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: impl Fn(&Placement) -> Rect,
        backdrop: impl Fn(&Placement) -> Option<Rect>,
    ) -> Vec<SolidColorRenderElement> {
        self.retain(arrangement);
        self.painted.clear();
        let mut elements = Vec::new();
        for placement in &arrangement.placements {
            if !placement.floating && ringed(placement, output) {
                // The CSD backdrop first (deeper than the ring run below);
                // `None` skips it without touching the persistent buffer. The width gate
                // mirrors the ring's own (`ring_rects` is all-`None` and `push_painted`
                // returns before painting at width 0): a backdrop with no ring would be
                // colored corners around nothing.
                if ring_width(arrangement, placement.id, appearance) > 0
                    && let Some(rect) = backdrop(placement)
                {
                    let color = ring_color(
                        arrangement,
                        placement.id,
                        appearance,
                        self.focus_color(placement.id),
                    );
                    let ring = self.rings.entry(placement.id).or_default();
                    let corners =
                        backdrop_corners(to_output_local(rect, bounds), appearance.corner_radius);
                    for (buffer, corner) in ring.backdrop.iter_mut().zip(corners) {
                        push(&mut elements, buffer, corner, color, scale);
                    }
                }
                self.push_square(
                    &mut elements,
                    arrangement,
                    placement,
                    appearance,
                    bounds,
                    scale,
                    &drawn,
                );
            }
        }
        elements
    }

    /// The floating windows' square rings, for the frame to draw each one
    /// directly under its own window rather than under every window (see
    /// `render/elements.rs`): top of the floating stack first, with how many
    /// elements each window's ring is appended to `spans`. Called after
    /// [`Decorations::elements`] for the same arrangement, whose `retain`
    /// already dropped closed windows' buffers. Each window's CSD backdrop
    /// corner squares (see `elements`'s `backdrop`) are pushed first and
    /// counted in its span, so they travel with the window, not with the
    /// strip's rings.
    #[allow(clippy::too_many_arguments)]
    pub fn floating_elements(
        &mut self,
        arrangement: &Arrangement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: impl Fn(&Placement) -> Rect,
        spans: &mut Vec<(WindowId, usize)>,
        backdrop: impl Fn(&Placement) -> Option<Rect>,
    ) -> Vec<SolidColorRenderElement> {
        let mut elements = Vec::new();
        for placement in arrangement.placements.iter().rev() {
            if placement.floating && ringed(placement, output) {
                let before = elements.len();
                // The width gate mirrors the ring's own (`ring_rects` is all-`None` and
                // `push_painted` returns before painting at width 0): a backdrop with no
                // ring would be colored corners around nothing.
                if ring_width(arrangement, placement.id, appearance) > 0
                    && let Some(rect) = backdrop(placement)
                {
                    let color = ring_color(
                        arrangement,
                        placement.id,
                        appearance,
                        self.focus_color(placement.id),
                    );
                    let ring = self.rings.entry(placement.id).or_default();
                    let corners =
                        backdrop_corners(to_output_local(rect, bounds), appearance.corner_radius);
                    for (buffer, corner) in ring.backdrop.iter_mut().zip(corners) {
                        push(&mut elements, buffer, corner, color, scale);
                    }
                }
                self.push_square(
                    &mut elements,
                    arrangement,
                    placement,
                    appearance,
                    bounds,
                    scale,
                    &drawn,
                );
                spans.push((placement.id, elements.len() - before));
            }
        }
        elements
    }

    /// One window's four square bars, through its persistent buffers.
    #[allow(clippy::too_many_arguments)]
    fn push_square(
        &mut self,
        elements: &mut Vec<SolidColorRenderElement>,
        arrangement: &Arrangement,
        placement: &Placement,
        appearance: &Appearance,
        bounds: Rect,
        scale: f64,
        drawn: &impl Fn(&Placement) -> Rect,
    ) {
        let local_bounds = Rect::new(0, 0, bounds.w, bounds.h);
        let color = ring_color(
            arrangement,
            placement.id,
            appearance,
            self.focus_color(placement.id),
        );
        let rect = to_output_local(drawn(placement), bounds);
        let width = ring_width(arrangement, placement.id, appearance);
        let rects = ring_rects(rect, width, local_bounds);
        let ring = self.rings.entry(placement.id).or_default();
        push(elements, &mut ring.top, rects.top, color, scale);
        push(elements, &mut ring.bottom, rects.bottom, color, scale);
        push(elements, &mut ring.left, rects.left, color, scale);
        push(elements, &mut ring.right, rects.right, color, scale);
    }

    /// The rounded session's ring: one painted rounded ring per window (see
    /// `rounded.rs`), falling back to the square bars for a window whose
    /// painted buffer cannot be built. `renderer` is only touched to import a
    /// freshly repainted buffer -- steady-state frames reuse the cached one
    /// and never touch it.
    ///
    /// Painted buffers are dropped when the session goes back to square
    /// (`corner_radius == 0` reaches [`Decorations::elements`] instead and
    /// never calls this), so toggling the radius does not leak them. The
    /// same windows get no ring here as there: invisible ones, fullscreen
    /// ones and other outputs' ones -- and the same output-local
    /// coordinates, around the same `drawn` rect. Each window's CSD backdrop
    /// (see `elements`'s `backdrop`) is painted into the strips' corner
    /// squares clipped to the outer arc (see `paint_backdrop_corners`), so it
    /// can never stick out past the ring; the separate corner squares survive
    /// only on the square fallback path, whose square outer edge cannot wedge.
    #[allow(clippy::too_many_arguments)]
    pub fn elements_rounded<R>(
        &mut self,
        arrangement: &Arrangement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: impl Fn(&Placement) -> Rect,
        renderer: &mut R,
        backdrop: impl Fn(&Placement) -> Option<Rect>,
    ) -> Vec<RingElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        self.retain(arrangement);
        // A new ring pass: windows painted below are armed for this epoch
        // only (see `Decorations::corners`). Wrapping takes 2^64 passes.
        self.epoch = self.epoch.wrapping_add(1);
        let local_bounds = Rect::new(0, 0, bounds.w, bounds.h);
        let mut elements = Vec::new();
        for placement in &arrangement.placements {
            if placement.floating || !ringed(placement, output) {
                continue;
            }
            let color = ring_color(
                arrangement,
                placement.id,
                appearance,
                self.focus_color(placement.id),
            );
            // The width gate mirrors the ring's own: a backdrop with no ring would be
            // colored corners around nothing.
            let has_backdrop = ring_width(arrangement, placement.id, appearance) > 0
                && backdrop(placement).is_some();
            self.push_painted(
                &mut elements,
                placement.id,
                to_output_local(drawn(placement), bounds),
                appearance,
                ring_width(arrangement, placement.id, appearance),
                color,
                local_bounds,
                scale,
                renderer,
                has_backdrop,
            );
        }
        elements
    }

    /// [`Decorations::floating_elements`] for the rounded session: the
    /// floating windows' painted rings, top of the stack first, each
    /// window's element count appended to `spans`. Each window's CSD backdrop
    /// rides inside its strips (see `elements_rounded`), counted in its span
    /// by the strips themselves.
    #[allow(clippy::too_many_arguments)]
    pub fn floating_elements_rounded<R>(
        &mut self,
        arrangement: &Arrangement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: impl Fn(&Placement) -> Rect,
        renderer: &mut R,
        spans: &mut Vec<(WindowId, usize)>,
        backdrop: impl Fn(&Placement) -> Option<Rect>,
    ) -> Vec<RingElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        let local_bounds = Rect::new(0, 0, bounds.w, bounds.h);
        let mut elements = Vec::new();
        for placement in arrangement.placements.iter().rev() {
            if !placement.floating || !ringed(placement, output) {
                continue;
            }
            let color = ring_color(
                arrangement,
                placement.id,
                appearance,
                self.focus_color(placement.id),
            );
            let before = elements.len();
            // The width gate mirrors the ring's own: a backdrop with no ring would be
            // colored corners around nothing.
            let has_backdrop = ring_width(arrangement, placement.id, appearance) > 0
                && backdrop(placement).is_some();
            self.push_painted(
                &mut elements,
                placement.id,
                to_output_local(drawn(placement), bounds),
                appearance,
                ring_width(arrangement, placement.id, appearance),
                color,
                local_bounds,
                scale,
                renderer,
                has_backdrop,
            );
            spans.push((placement.id, elements.len() - before));
        }
        elements
    }

    /// Drops every buffer -- rect and painted -- for windows no longer in the
    /// arrangement. Shared by both ring paths.
    fn retain(&mut self, arrangement: &Arrangement) {
        self.live.clear();
        self.live
            .extend(arrangement.placements.iter().map(|p| p.id));
        let live = &self.live;
        self.rings.retain(|id, _| live.contains(id));
        self.painted.retain(|id, _| live.contains(id));
    }

    /// One window's painted rounded ring -- two strips plus the two solid
    /// side bars -- or the square fallback when the painted buffers cannot
    /// be built. Repaints only when the key changed (resize, radius, width,
    /// color, scale or the CSD backdrop flag); steady-state frames reuse the
    /// cached buffers with no allocation and no renderer touch. A hit still
    /// re-derives the strips' origins from the live rect -- moves and scrolls
    /// change no key input -- repainting only when fractional-scale rounding
    /// changed a strip canvas or an in-canvas paint offset out from under the
    /// cached buffers. When `backdrop` is set the strips also carry the CSD
    /// corner fill clipped to the outer arc (never a wedge past it); the
    /// square fallback keeps the separate corner squares, whose square outer
    /// edge cannot wedge.
    #[allow(clippy::too_many_arguments)]
    fn push_painted<R>(
        &mut self,
        elements: &mut Vec<RingElement<R>>,
        id: WindowId,
        rect: Rect,
        appearance: &Appearance,
        thickness: i32,
        color: Color,
        bounds: Rect,
        scale: f64,
        renderer: &mut R,
        backdrop: bool,
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Texture + Send + Clone + 'static,
    {
        if thickness <= 0 {
            return;
        }
        let key = PaintedKey {
            w: rect.w,
            h: rect.h,
            thickness,
            radius: appearance.corner_radius,
            profile: appearance.corner_profile,
            color: color.to_argb8888(),
            scale_bits: scale.to_bits(),
            backdrop,
        };
        let entry = self.painted.entry(id).or_default();
        let masks = &mut self.masks;
        if entry.key != Some(key) {
            // A color-only change (focus moving, a look's chrome
            // cross-fade stepping) repaints the strips in their own
            // buffers: no new pixel buffer, no new texture, the same
            // element ids. Each strip is damaged whole -- a full-width band
            // of `radius + ring` rows, reaching into the window's top or
            // bottom rows behind the corners -- and the side bars are
            // damaged as themselves. Anything else -- or buffers that no
            // longer fit -- builds afresh.
            let recolor = entry.key.is_some_and(|old| {
                PaintedKey {
                    color: key.color,
                    ..old
                } == key
            }) && entry.top_at.is_some()
                && refresh_strip_origins(rect, appearance, thickness, scale, backdrop, entry)
                && recolor_strips(
                    rect, appearance, thickness, color, scale, backdrop, entry, masks,
                );
            entry.key = Some(key);
            if !recolor {
                build_strips(
                    rect, appearance, thickness, color, scale, backdrop, entry, masks,
                );
            }
        } else if entry.top_at.is_some()
            && !refresh_strip_origins(rect, appearance, thickness, scale, backdrop, entry)
        {
            // A fractional-scale rounding boundary moved under a cached ring
            // and a strip canvas -- or an in-canvas paint offset -- no longer
            // matches what the buffers were painted for: repaint this frame.
            // At integer scales neither can move without the key, so this
            // never fires and a move costs two origin stores, not a repaint.
            // The `top_at` guard keeps the poison contract below: a window whose
            // last build failed stays on the silent square fallback until
            // its key changes, rather than retrying (and warning) every
            // frame.
            build_strips(
                rect, appearance, thickness, color, scale, backdrop, entry, masks,
            );
        }
        let (Some(top), Some(bottom), Some(top_at), Some(bottom_at)) =
            (&entry.top, &entry.bottom, &entry.top_at, &entry.bottom_at)
        else {
            // The last build failed (already warned there): square fallback
            // through the persistent rect buffers, silently until the key
            // changes and a rebuild is attempted. A CSD window keeps its
            // corner squares here -- the square outer edge cannot wedge, and
            // the strips that now carry the backdrop never built.
            self.push_fallback(
                elements, id, rect, appearance, thickness, color, bounds, scale, backdrop,
            );
            return;
        };
        let top = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            top_at.loc,
            top,
            None,
            // The buffer holds physical pixels (the strip canvas) while the
            // element is built at the logical size: the default src (the logical
            // size) would sample only the top-left logical-sized sub-rect of the
            // buffer and stretch it over the whole canvas -- invisible at scale 1.0,
            // a misplaced corner arc everywhere else. Name the full buffer
            // explicitly; its scale is 1, so these numbers are texels.
            Some(strip_src(top_at.canvas)),
            Some(top_at.logical),
            Kind::Unspecified,
        );
        let bottom = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            bottom_at.loc,
            bottom,
            None,
            // Same full-buffer src as above.
            Some(strip_src(bottom_at.canvas)),
            Some(bottom_at.logical),
            Kind::Unspecified,
        );
        match (top, bottom) {
            (Ok(top), Ok(bottom)) => {
                elements.push(RingElement::Painted(Box::new(top)));
                elements.push(RingElement::Painted(Box::new(bottom)));
                // The side runs span only the rows between the two strips:
                // the strips carry both arcs, and a bar reaching into them
                // would square off the outer corner the strip leaves
                // transparent. `inner_at`/`outer_at` are set whenever the
                // strips are (see `build_strips`).
                let [left, right] = match (entry.inner_at, entry.outer_at) {
                    (Some(inner), Some(outer)) => {
                        painted_side_bars(top_at, bottom_at, inner, outer)
                    }
                    _ => [None, None],
                };
                push_physical_rect(elements, &mut entry.left, left, color);
                push_physical_rect(elements, &mut entry.right, right, color);
                // The ring is on screen this pass: arm the window's smooth
                // cut and fringe for it (see `Decorations::corners`). The
                // images are looked up only when the fringe's key changed.
                let fringe_key = FringeKey {
                    radius: entry.radius_inner,
                    profile: appearance.corner_profile,
                    color: key.color,
                };
                // A translucent ring gets no fringe: what shows outside the
                // corner is the ring over whatever is behind the window,
                // which no image painted here can know. The window blends
                // its own edge pixels over the ring instead, which the strip
                // paints under them (see `rounded/blend.rs`).
                let suppressed = blends_edge(key.color);
                // A fade steps the color every frame: the window repaints its
                // own images in place then, and the first pass after it
                // (whose color may round to the last step's, so the key alone
                // cannot tell) moves the window back onto the shared cache.
                let landed = !self.chrome_fading && entry.own_fringe.is_some();
                if entry.fringe.key != Some(fringe_key)
                    || entry.fringe_suppressed != suppressed
                    || landed
                {
                    entry.images = if suppressed {
                        None
                    } else {
                        let mask = self.masks.get(fringe_key.radius, fringe_key.profile);
                        if self.chrome_fading {
                            self.fringes
                                .recolor(&mut entry.own_fringe, fringe_key, &mask)
                        } else {
                            self.fringes.get(fringe_key, &mask)
                        }
                    };
                    if !self.chrome_fading {
                        entry.own_fringe = None;
                    }
                    entry.fringe_suppressed = suppressed;
                }
                entry.fringe.update(fringe_key);
                entry.armed = self.epoch;
            }
            (Err(error), _) | (_, Err(error)) => {
                // Import-time failure (the paint succeeded): poison the entry
                // so this window falls back silently until its key changes --
                // a renderer refusing one import will refuse the retry next
                // frame too, and warning every frame is log spam.
                tracing::warn!(
                    %error,
                    "could not import the painted focus ring; falling back to a square ring"
                );
                entry.top = None;
                entry.bottom = None;
                entry.top_at = None;
                entry.bottom_at = None;
                entry.inner_at = None;
                entry.outer_at = None;
                self.push_fallback(
                    elements, id, rect, appearance, thickness, color, bounds, scale, backdrop,
                );
            }
        }
    }

    /// The square fallback for one window on the rounded path: the same four
    /// bars [`Decorations::elements`] builds, through the same persistent
    /// buffers, so a window that cannot paint still gets a ring. A CSD window
    /// keeps its corner squares here (pushed first, like the square path):
    /// the fallback's square outer edge cannot wedge, and the strips that
    /// would otherwise carry the backdrop never built.
    #[allow(clippy::too_many_arguments)]
    fn push_fallback<R>(
        &mut self,
        elements: &mut Vec<RingElement<R>>,
        id: WindowId,
        rect: Rect,
        appearance: &Appearance,
        thickness: i32,
        color: Color,
        bounds: Rect,
        scale: f64,
        backdrop: bool,
    ) where
        R: Renderer,
    {
        if backdrop {
            let ring = self.rings.entry(id).or_default();
            let corners = backdrop_corners(rect, appearance.corner_radius);
            for (buffer, corner) in ring.backdrop.iter_mut().zip(corners) {
                push_painted_rect(elements, buffer, corner, color, scale);
            }
        }
        let rects = ring_rects(rect, thickness, bounds);
        let ring = self.rings.entry(id).or_default();
        push_painted_rect(elements, &mut ring.top, rects.top, color, scale);
        push_painted_rect(elements, &mut ring.bottom, rects.bottom, color, scale);
        push_painted_rect(elements, &mut ring.left, rects.left, color, scale);
        push_painted_rect(elements, &mut ring.right, rects.right, color, scale);
    }
}

/// Whether `placement` gets a ring on `output`'s frame: visible, not
/// fullscreen (it covers the output edge to edge -- there is no gap to draw
/// in), and placed on that output. The one filter every ring path shares.
fn ringed(placement: &Placement, output: OutputId) -> bool {
    placement.visible && !placement.fullscreen && placement.output == output
}

/// Active color for the focused window (its app-tinted one, `tinted`, when
/// [`Decorations::refresh_focus_tint`] settled one for it), inactive for the
/// rest: the one rule both ring paths share.
fn ring_color(
    arrangement: &Arrangement,
    id: WindowId,
    appearance: &Appearance,
    tinted: Option<Color>,
) -> Color {
    if arrangement.focused == Some(id) {
        tinted.unwrap_or(appearance.focus_ring_active_color)
    } else {
        appearance.focus_ring_inactive_color
    }
}

/// The window's painted ring thickness, chosen by the same focus test as
/// [`ring_color`]: every per-window use of the width goes through this, so
/// the two can never disagree about which state a window is in. 0 for a
/// ring whose color is fully transparent ([`Appearance::painted_ring_width`]).
fn ring_width(arrangement: &Arrangement, id: WindowId, appearance: &Appearance) -> i32 {
    appearance.painted_ring_width(arrangement.focused == Some(id))
}

/// Everything about one window's painted ring that follows from geometry
/// alone (no color): the two strip placements plus the full-canvas paint
/// inputs [`build_strips`] fills them from.
///
/// Pure -- the same inputs give the same plan -- which is what makes the
/// per-frame refresh sound: recomputing the plan for the live rect and
/// finding the same strip canvases *and* the same in-canvas paint inputs
/// means the cached buffers still fit and still paint the right rows, and
/// only their origins went stale.
struct StripPlan {
    top: StripGeometry,
    bottom: StripGeometry,
    /// The full-canvas size (what the shared paint rects live in).
    canvas: Size<i32, Physical>,
    /// The window's rect and the ring's outer rect in full-canvas
    /// coordinates: both strips paint sub-rects of this one band, so the
    /// strips and the solid side bars agree on every boundary by
    /// construction. At scale 1.0 the inner rect is exactly `(thickness,
    /// thickness, w, h)`; at fractional scales both roundings come from the
    /// same conversions, so the band still hugs the clip.
    inner: Rectangle<i32, Physical>,
    outer: Rectangle<i32, Physical>,
    radius_inner: i32,
    radius_outer: i32,
    /// The CSD backdrop square side in physical pixels, clamped to the clip:
    /// what `paint_backdrop_corners` fills inside `outer`. Derived from the
    /// same clip/scale as the radii, so the plan stays pure.
    side: i32,
    /// How many leading rows of the bottom strip lie inside the top strip's
    /// rows (a window short enough that the strips overlap). The bottom
    /// strip leaves them transparent: two translucent strips drawn over the
    /// same pixels would blend the ring twice.
    bottom_skip: i32,
}

/// Computes the strip plan for `rect`, or `None` when a canvas is degenerate
/// (a zero-area window paints nothing rather than allocating a zero-byte
/// buffer: the ring of an invisible window is invisible either way, and
/// `MemoryRenderBuffer::from_slice` on an empty slice would only assert
/// downstream).
///
/// `backdrop` is whether the window paints the CSD backdrop: only then do the
/// strips grow to hold its square, so SSD windows keep the minimal strips.
fn plan_strips(
    rect: Rect,
    appearance: &Appearance,
    thickness: i32,
    scale: f64,
    backdrop: bool,
) -> Option<StripPlan> {
    let (loc, logical, canvas) = ring_layout(rect, thickness, scale);
    if canvas.w <= 0 || canvas.h <= 0 {
        return None;
    }
    let clip = clip_rect(rect, scale);
    let radius_inner = physical_radius(
        appearance.corner_radius,
        appearance.corner_profile,
        clip,
        scale,
    );
    let thickness_phys = (f64::from(thickness) * scale).round() as i32;
    let radius_outer = radius_inner + thickness_phys.max(0);
    let origin: Point<i32, Physical> = loc.to_i32_round();
    let inner = Rectangle::new(
        (clip.loc.x - origin.x, clip.loc.y - origin.y).into(),
        clip.size,
    );
    let outer = Rectangle::new((0, 0).into(), (canvas.w, canvas.h).into());
    // The backdrop square side the strips paint when the window is CSD: the
    // same `max(radius, 24)` rule as the square path's `backdrop_corners`,
    // in physical pixels and clamped to the clip, so tiny windows stay
    // covered corner to corner. Stored in the plan so the paint stays pure.
    let min_side = (f64::from(BACKDROP_CORNER_MIN) * scale).round() as i32;
    let side = min_side
        .max(radius_inner)
        .min(clip.size.w)
        .min(clip.size.h)
        .max(0);
    // Strip height in physical pixels: the band rows plus the arc rows. The
    // logical height rounds UP, so the element's canvas always covers the
    // target: a strip one row short would leave a 1px gap in the ring at a
    // fractional scale, while a strip one row long only repaints side-band
    // pixels the solid bars already cover (the bars are separate elements,
    // so this is only invisible for an opaque ring color; the strips'
    // own overlap is handled by `bottom_skip` below).
    // A CSD window's strip must also hold the whole backdrop square below
    // the band (`thickness + side` rows), or a client rounder than the ring shows the
    // background where the square was cut off at the strip's last row.
    let strip_target = if backdrop {
        (thickness_phys + radius_outer).max(thickness_phys + side)
    } else {
        thickness_phys + radius_outer
    };
    let strip_logical_h = ((strip_target as f64 / scale).ceil() as i32).max(1);
    let strip_logical = Size::<i32, Logical>::from((logical.w, strip_logical_h));
    // Top strip: full-canvas rows `0..canvas_h`, painted in place.
    let top_canvas = element_canvas(loc, strip_logical, scale);
    if top_canvas.w <= 0 || top_canvas.h <= 0 {
        return None;
    }
    // Bottom strip: full-canvas rows `canvas.h - bottom_h..canvas.h`. Its
    // canvas height comes from the same logical height at its own origin, so
    // it can differ from the top's by a pixel at fractional scales -- each
    // strip paints exactly its own canvas, so both stay correct. Seeded from
    // the top height (exact at integer scales). A window whose full height
    // is shorter than two strips overlaps them; the rows the top strip
    // already paints are left transparent in the bottom strip (`bottom_skip`),
    // because translucent ring pixels drawn twice would blend twice. The top
    // strip paints all four backdrop squares clipped to its own rows, so
    // nothing is lost.
    //
    // Recomputed rather than mirrored: the element rounding is
    // origin-sensitive, and the bottom origin differs.
    let bottom_loc =
        Point::<f64, Physical>::from((loc.x, loc.y + f64::from(canvas.h - top_canvas.h)));
    let bottom_canvas = element_canvas(bottom_loc, strip_logical, scale);
    if bottom_canvas.w <= 0 || bottom_canvas.h <= 0 {
        return None;
    }
    let bottom_first_row = canvas.h - bottom_canvas.h;
    let bottom_skip = (top_canvas.h - bottom_first_row).clamp(0, bottom_canvas.h);
    Some(StripPlan {
        top: StripGeometry {
            loc,
            logical: strip_logical,
            canvas: top_canvas,
        },
        bottom: StripGeometry {
            loc: bottom_loc,
            logical: strip_logical,
            canvas: bottom_canvas,
        },
        canvas,
        inner,
        outer,
        radius_inner,
        radius_outer,
        side,
        bottom_skip,
    })
}

/// Refreshes one window's cached strip origins for its current `rect`
/// without repainting: the paint depends only on the key (size, shape,
/// color, scale), but the placement moves with the layout -- scrolling,
/// `fix_view`, `move-column` -- so a cache hit must still re-derive where
/// the strips draw.
///
/// Returns `false` when the cached buffers no longer paint the right rows --
/// a degenerate plan, a first build that never happened, a fractional-scale
/// rounding boundary that moved a strip canvas across a pixel boundary, or
/// one that moved an in-canvas paint offset (`inner`/`outer`) while the
/// canvases happened to match -- so the caller repaints instead. No
/// allocation and no renderer touch on `true`: two origin stores plus the
/// comparisons below, all on values `plan_strips` already computed.
fn refresh_strip_origins(
    rect: Rect,
    appearance: &Appearance,
    thickness: i32,
    scale: f64,
    backdrop: bool,
    entry: &mut PaintedRing,
) -> bool {
    let Some(plan) = plan_strips(rect, appearance, thickness, scale, backdrop) else {
        return false;
    };
    let (Some(top_at), Some(bottom_at)) = (&mut entry.top_at, &mut entry.bottom_at) else {
        return false;
    };
    if top_at.canvas != plan.top.canvas || bottom_at.canvas != plan.bottom.canvas {
        return false;
    }
    // The paint content also depends on absolute position through rounding
    // phases: at fractional scales the in-canvas offsets can move while the
    // canvases match, and reusing the buffers would then land the ring hole
    // up to 1px off the window clip. `outer` is `(0, 0, canvas)` -- compared
    // explicitly because the full-canvas height is invisible in the strip
    // canvases (shifting it by a row shifts the bottom strip's origin by the
    // same exact amount, leaving both strip canvases unchanged). At integer
    // scales neither offset can move without the key, so this never fires.
    if entry.inner_at != Some(plan.inner) || entry.outer_at != Some(plan.outer) {
        return false;
    }
    // The key is unchanged, so size, thickness and scale are too -- the
    // logical sizes cannot have moved, only the origins.
    debug_assert_eq!(top_at.logical, plan.top.logical);
    debug_assert_eq!(bottom_at.logical, plan.bottom.logical);
    top_at.loc = plan.top.loc;
    bottom_at.loc = plan.bottom.loc;
    true
}

/// The two straight side runs of a painted ring, in output-physical pixels:
/// the band between the ring's outer edge and the window's edge, on the rows
/// strictly between the top strip and the bottom strip.
///
/// Derived from exactly what the strips were painted and placed from --
/// their canvases, where the top one draws, and the full-canvas `inner` /
/// `outer` rects -- so the bars start on the row the top strip ends, end on
/// the row the bottom strip starts, and span the columns the strips paint as
/// band: no gap and no overlap at any scale. (No overlap matters beyond
/// tidiness: with a translucent ring color an overlapped row would blend
/// twice.) The strips always reach past both arcs -- `plan_strips` makes
/// them at least `thickness + radius_outer` physical rows tall, while the
/// outer arc spans the first `radius_outer` rows and the window's own arc
/// ends about there too (`thickness + radius_inner`, give or take a
/// rounding row) -- so every row a bar covers is straight on both edges
/// (swept in the tests below).
///
/// `None` for a side with no area: a window too short to leave rows between
/// its strips (they meet or overlap), or a zero-width band.
fn painted_side_bars(
    top: &StripGeometry,
    bottom: &StripGeometry,
    inner: Rectangle<i32, Physical>,
    outer: Rectangle<i32, Physical>,
) -> [Option<Rectangle<i32, Physical>>; 2] {
    // The element draws at its origin rounded, which is where full-canvas
    // row and column 0 land (see `ring_layout`/`element_canvas`).
    let origin: Point<i32, Physical> = top.loc.to_i32_round();
    let first_row = top.canvas.h;
    let end_row = outer.size.h - bottom.canvas.h;
    let rows = end_row - first_row;
    let band = |x0: i32, x1: i32| {
        (rows > 0 && x1 > x0).then(|| {
            Rectangle::new(
                (origin.x + x0, origin.y + first_row).into(),
                (x1 - x0, rows).into(),
            )
        })
    };
    [
        band(outer.loc.x, inner.loc.x),
        band(inner.loc.x + inner.size.w, outer.loc.x + outer.size.w),
    ]
}

/// Repaints `entry`'s two strips for `rect`: computes the full-canvas ring
/// geometry once (the band both strips share -- see [`plan_strips`]), then
/// paints the top rows and the bottom rows into the shared scratch,
/// importing each into its buffer. When `backdrop` is set the strips also
/// carry the CSD corner fill (see `paint_backdrop_corners`), clipped to the
/// outer arc so it can never become the corner wedge. On any failure warns
/// once and leaves the entry empty (the caller falls back to the square ring
/// until the key changes). Both arcs are shaped by masks from `masks`, the
/// same cache the window clip reads, so the ring's inner edge is the
/// window's cut pixel for pixel.
#[allow(clippy::too_many_arguments)]
fn build_strips(
    rect: Rect,
    appearance: &Appearance,
    thickness: i32,
    color: Color,
    scale: f64,
    backdrop: bool,
    entry: &mut PaintedRing,
    masks: &mut CornerMasks,
) {
    entry.top = None;
    entry.bottom = None;
    entry.top_at = None;
    entry.bottom_at = None;
    entry.inner_at = None;
    entry.outer_at = None;
    let Some(plan) = plan_strips(rect, appearance, thickness, scale, backdrop) else {
        tracing::warn!("cannot paint a focus ring with no pixels; falling back to a square ring");
        return;
    };
    let argb = color.to_argb8888();
    let backdrop_side = backdrop.then_some(plan.side);
    let inner_mask = masks.get(plan.radius_inner, appearance.corner_profile);
    // The outer edge is the window's curve pushed out by the ring's
    // thickness along its normal, so the ring is one thickness all the way
    // round (see `rounded/mask.rs`'s offset section): for a circle that is
    // the circle of radius `radius_outer`; for the continuous curve it is
    // not the same curve scaled up.
    let outer_mask = masks.get_offset(
        plan.radius_inner,
        plan.radius_outer - plan.radius_inner,
        appearance.corner_profile,
    );
    paint_strip(
        &mut entry.pixels,
        plan.top.canvas,
        RingPaint {
            canvas: plan.top.canvas,
            outer: plan.outer,
            outer_mask: &outer_mask,
            inner: plan.inner,
            inner_mask: &inner_mask,
        },
        argb,
        backdrop_side,
        0,
    );
    entry.top = Some(MemoryRenderBuffer::from_slice(
        &entry.pixels,
        Fourcc::Argb8888,
        (plan.top.canvas.w, plan.top.canvas.h),
        1,
        Transform::Normal,
        None,
    ));
    // The bottom strip's origin in full-canvas rows, so the shared `outer` /
    // `inner` rects land on the right rows when painted into the small
    // canvas: shift both rects up by the strip's first full-canvas row.
    let first_row = plan.canvas.h - plan.bottom.canvas.h;
    let shift = |rect: Rectangle<i32, Physical>| {
        Rectangle::new((rect.loc.x, rect.loc.y - first_row).into(), rect.size)
    };
    paint_strip(
        &mut entry.pixels,
        plan.bottom.canvas,
        RingPaint {
            canvas: plan.bottom.canvas,
            outer: shift(plan.outer),
            outer_mask: &outer_mask,
            inner: shift(plan.inner),
            inner_mask: &inner_mask,
        },
        argb,
        backdrop_side,
        plan.bottom_skip,
    );
    entry.bottom = Some(MemoryRenderBuffer::from_slice(
        &entry.pixels,
        Fourcc::Argb8888,
        (plan.bottom.canvas.w, plan.bottom.canvas.h),
        1,
        Transform::Normal,
        None,
    ));
    entry.top_at = Some(plan.top);
    entry.bottom_at = Some(plan.bottom);
    entry.inner_at = Some(plan.inner);
    entry.outer_at = Some(plan.outer);
    entry.radius_inner = plan.radius_inner;
}

/// Repaints `entry`'s two strips for a new `color` in their own buffers,
/// for a key that changed in color alone: the same plan, painted into the
/// reused scratch, then copied over each buffer's pixels and damaged whole.
/// No new [`MemoryRenderBuffer`] (so no new texture and no new element
/// id); `false` -- the caller builds afresh -- when there are no buffers to
/// reuse or one no longer holds its canvas's pixels.
#[allow(clippy::too_many_arguments)]
fn recolor_strips(
    rect: Rect,
    appearance: &Appearance,
    thickness: i32,
    color: Color,
    scale: f64,
    backdrop: bool,
    entry: &mut PaintedRing,
    masks: &mut CornerMasks,
) -> bool {
    let Some(plan) = plan_strips(rect, appearance, thickness, scale, backdrop) else {
        return false;
    };
    let argb = color.to_argb8888();
    let backdrop_side = backdrop.then_some(plan.side);
    let inner_mask = masks.get(plan.radius_inner, appearance.corner_profile);
    let outer_mask = masks.get(plan.radius_outer, appearance.corner_profile);
    let PaintedRing {
        top,
        bottom,
        pixels,
        ..
    } = entry;
    let (Some(top), Some(bottom)) = (top.as_mut(), bottom.as_mut()) else {
        return false;
    };
    paint_strip(
        pixels,
        plan.top.canvas,
        RingPaint {
            canvas: plan.top.canvas,
            outer: plan.outer,
            outer_mask: &outer_mask,
            inner: plan.inner,
            inner_mask: &inner_mask,
        },
        argb,
        backdrop_side,
        0,
    );
    if !overwrite(top, pixels, plan.top.canvas) {
        return false;
    }
    let first_row = plan.canvas.h - plan.bottom.canvas.h;
    let shift = |rect: Rectangle<i32, Physical>| {
        Rectangle::new((rect.loc.x, rect.loc.y - first_row).into(), rect.size)
    };
    paint_strip(
        pixels,
        plan.bottom.canvas,
        RingPaint {
            canvas: plan.bottom.canvas,
            outer: shift(plan.outer),
            outer_mask: &outer_mask,
            inner: shift(plan.inner),
            inner_mask: &inner_mask,
        },
        argb,
        backdrop_side,
        plan.bottom_skip,
    );
    overwrite(bottom, pixels, plan.bottom.canvas)
}

/// Copies `pixels` (one strip canvas, `Argb8888`) over `buffer`'s own and
/// damages it whole; `false` when the buffer's size is not the canvas's.
fn overwrite(buffer: &mut MemoryRenderBuffer, pixels: &[u8], canvas: Size<i32, Physical>) -> bool {
    let whole = Rectangle::from_size((canvas.w, canvas.h).into());
    buffer
        .render()
        .draw(|mem| {
            if mem.len() != pixels.len() {
                return Err(());
            }
            mem.copy_from_slice(pixels);
            Ok(vec![whole])
        })
        .is_ok()
}

/// Sizes `pixels` for a strip canvas, zeroes it, and paints the shared ring
/// band into it: the same `outer`/`inner` rects (in full-canvas coordinates)
/// either strip passes, since `paint_ring` only fills rows its rects reach.
/// When `backdrop_side` is set, also fills the CSD corner squares clipped to
/// the outer arc (see `paint_backdrop_corners`) -- the same `side` for both
/// strips, since the squares travel with the shifted `inner` rect. The first
/// `skip_rows` rows are cleared afterwards: rows the other strip owns.
fn paint_strip(
    pixels: &mut Vec<u8>,
    canvas: Size<i32, Physical>,
    paint: RingPaint<'_>,
    color: [u8; 4],
    backdrop_side: Option<i32>,
    skip_rows: i32,
) {
    let len = canvas.w as usize * canvas.h as usize * 4;
    if pixels.len() != len {
        pixels.resize(len, 0);
    }
    pixels.fill(0);
    paint_ring(pixels, &paint, color);
    if let Some(side) = backdrop_side {
        paint_backdrop_corners(pixels, &paint, side, color);
    }
    // Rows the other strip already paints stay transparent (see
    // `StripPlan::bottom_skip`).
    let skip = (skip_rows.max(0) as usize).min(canvas.h as usize) * canvas.w as usize * 4;
    pixels[..skip].fill(0);
}

/// Updates one persistent segment buffer to `rect` (or to empty, if this
/// segment isn't present this frame) and, only if it has real area, pushes a
/// render element for it built from that same buffer -- so the element's
/// `Id` is the buffer's stable one, not a fresh one each call.
///
/// `rect` is logical (`ring_rects` works in the core's coordinates, and the
/// configured ring width is a logical width); `scale` is the output scale the
/// element is ultimately drawn at. The persistent buffer therefore stays
/// sized in logical pixels and `SolidColorRenderElement::from_buffer` does the
/// logical→physical conversion, while the location is converted here by the
/// same `to_physical_precise_round` the rest of the render path uses, so the
/// size and the origin agree. At scale 1.0 both conversions are the identity
/// (this is the code path that shipped before fractional scaling), which is
/// what keeps a scale-1 session pixel-identical.
fn push(
    elements: &mut Vec<SolidColorRenderElement>,
    buffer: &mut SolidColorBuffer,
    rect: Option<Rect>,
    color: Color,
    scale: f64,
) {
    let Some(rect) = rect else {
        buffer.resize((0, 0));
        return;
    };
    buffer.update((rect.w, rect.h), color);
    let location = Point::<i32, Logical>::from((rect.x, rect.y)).to_physical_precise_round(scale);
    elements.push(SolidColorRenderElement::from_buffer(
        buffer,
        location,
        scale,
        1.0,
        Kind::Unspecified,
    ));
}

/// [`push`] for the rounded path's square fallback: same segment update,
/// wrapped as [`RingElement::Rect`] instead of a bare solid element.
fn push_painted_rect<R: Renderer>(
    elements: &mut Vec<RingElement<R>>,
    buffer: &mut SolidColorBuffer,
    rect: Option<Rect>,
    color: Color,
    scale: f64,
) {
    let Some(rect) = rect else {
        buffer.resize((0, 0));
        return;
    };
    buffer.update((rect.w, rect.h), color);
    let location = Point::<i32, Logical>::from((rect.x, rect.y)).to_physical_precise_round(scale);
    elements.push(RingElement::Rect(SolidColorRenderElement::from_buffer(
        buffer,
        location,
        scale,
        1.0,
        Kind::Unspecified,
    )));
}

/// [`push_painted_rect`] for a rect already in output-physical pixels: the
/// buffer holds the physical size and the element is built at scale 1, so
/// Smithay's own logical-to-physical rounding never moves an edge.
fn push_physical_rect<R: Renderer>(
    elements: &mut Vec<RingElement<R>>,
    buffer: &mut SolidColorBuffer,
    rect: Option<Rectangle<i32, Physical>>,
    color: Color,
) {
    let Some(rect) = rect else {
        buffer.resize((0, 0));
        return;
    };
    // `SolidColorBuffer` types its size as logical; at scale 1 the two are
    // the same numbers, which is the point.
    buffer.update((rect.size.w, rect.size.h), color);
    elements.push(RingElement::Rect(SolidColorRenderElement::from_buffer(
        buffer,
        rect.loc,
        1.0,
        1.0,
        Kind::Unspecified,
    )));
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoot_core::OutputId;
    use smithay::backend::renderer::element::Element;

    #[test]
    fn parses_a_six_digit_hex_color_as_opaque() {
        assert_eq!(
            Color::parse("#ff8000"),
            Some(Color::new(1.0, 128.0 / 255.0, 0.0, 1.0))
        );
    }

    #[test]
    fn parses_an_eight_digit_hex_color_with_alpha() {
        assert_eq!(
            Color::parse("#ff800080"),
            Some(Color::new(1.0, 128.0 / 255.0, 0.0, 128.0 / 255.0))
        );
    }

    #[test]
    fn parsing_is_case_insensitive() {
        assert_eq!(Color::parse("#FF8000"), Color::parse("#ff8000"));
    }

    #[test]
    fn rejects_a_missing_hash() {
        assert_eq!(Color::parse("ff8000"), None);
    }

    #[test]
    fn rejects_the_wrong_length() {
        assert_eq!(Color::parse("#fff"), None);
        assert_eq!(Color::parse("#ff80000"), None);
    }

    #[test]
    fn rejects_non_hex_digits() {
        assert_eq!(Color::parse("#gggggg"), None);
    }

    #[test]
    fn opaque_color_is_unchanged_by_premultiplication() {
        let opaque = Color::new(0.2, 0.4, 0.6, 1.0);
        let premultiplied: Color32F = opaque.into();
        assert_eq!(premultiplied.components(), [0.2, 0.4, 0.6, 1.0]);
    }

    #[test]
    fn translucent_color_has_rgb_scaled_by_alpha() {
        // Dyadic fractions so the f32 multiplication is exact and `assert_eq!`
        // can compare directly; a color parsed from "#rrggbbaa" (divided by 255)
        // would need a tolerance instead.
        let translucent = Color::new(1.0, 0.5, 0.25, 0.5);
        let premultiplied: Color32F = translucent.into();
        assert_eq!(premultiplied.components(), [0.5, 0.25, 0.125, 0.5]);
    }

    #[test]
    fn fully_transparent_color_premultiplies_to_all_zero_rgb() {
        let invisible = Color::new(1.0, 1.0, 1.0, 0.0);
        let premultiplied: Color32F = invisible.into();
        assert_eq!(premultiplied.components(), [0.0, 0.0, 0.0, 0.0]);
    }

    /// The byte order, with a color whose channels are all different -- the
    /// only kind that can tell `[B, G, R, A]` from `[R, G, B, A]`. (White,
    /// black and any other gray are symmetric under that swap, which is why
    /// no existing test of the cursor bitmap could have caught a swap.)
    #[test]
    fn an_opaque_color_becomes_bgra_bytes_unscaled() {
        let orange = Color::parse("#ff8000").expect("a valid color");
        assert_eq!(orange.to_argb8888(), [0x00, 0x80, 0xff, 0xff]);
    }

    /// Premultiplication, and the round trip through the same `/255` scaling
    /// `Color::parse` applies: `#ff800080` is R=255, G=128, B=0 at A=128, so
    /// R premultiplies to 255 * (128/255) = 128 and G to 128 * (128/255) =
    /// 64.25, which rounds to 64.
    #[test]
    fn a_translucent_color_has_its_channels_premultiplied() {
        let orange = Color::parse("#ff800080").expect("a valid color");
        assert_eq!(orange.to_argb8888(), [0x00, 64, 0x80, 0x80]);
    }

    #[test]
    fn a_fully_transparent_color_becomes_four_zero_bytes() {
        assert_eq!(Color::new(1.0, 1.0, 1.0, 0.0).to_argb8888(), [0, 0, 0, 0]);
    }

    #[test]
    fn white_and_black_are_exactly_the_bytes_the_cursor_has_always_used() {
        assert_eq!(
            Color::new(1.0, 1.0, 1.0, 1.0).to_argb8888(),
            [255, 255, 255, 255]
        );
        assert_eq!(Color::new(0.0, 0.0, 0.0, 1.0).to_argb8888(), [0, 0, 0, 255]);
    }

    /// `Color`'s fields are plain public floats, so a value outside `0.0..=1.0`
    /// is constructible even though `Color::parse` cannot produce one. The
    /// cast must saturate rather than wrap or panic.
    #[test]
    fn out_of_range_components_saturate_instead_of_wrapping() {
        assert_eq!(
            Color::new(2.0, -1.0, f32::NAN, 1.0).to_argb8888(),
            [0, 0, 255, 255]
        );
    }

    #[test]
    fn cursor_size_clamps_at_both_bounds() {
        for (configured, expected) in [
            (Appearance::MIN_CURSOR_SIZE - 1, Appearance::MIN_CURSOR_SIZE),
            (Appearance::MIN_CURSOR_SIZE, Appearance::MIN_CURSOR_SIZE),
            (16, 16),
            (Appearance::MAX_CURSOR_SIZE, Appearance::MAX_CURSOR_SIZE),
            (Appearance::MAX_CURSOR_SIZE + 1, Appearance::MAX_CURSOR_SIZE),
            (i32::MAX, Appearance::MAX_CURSOR_SIZE),
            (i32::MIN, Appearance::MIN_CURSOR_SIZE),
            (0, Appearance::MIN_CURSOR_SIZE),
            (-1, Appearance::MIN_CURSOR_SIZE),
        ] {
            assert_eq!(
                Appearance::clamp_cursor_size(configured),
                expected,
                "cursor_size {configured} clamped wrongly"
            );
        }
    }

    /// The reason the bound exists at all: `size * size * 4` is the bitmap's
    /// length in bytes, and at `i32::MAX` that product overflows `i32` (a
    /// debug panic inside `cursor::shapes::generate`, a wrapped length in
    /// release). Clamping first keeps it at 256 KiB.
    #[test]
    fn the_clamped_cursor_size_cannot_overflow_the_bitmap_length() {
        let size = Appearance::clamp_cursor_size(i32::MAX);
        assert_eq!(size * size * 4, 262_144);
    }

    #[test]
    fn an_out_of_range_cursor_size_is_clamped_by_clamped() {
        let appearance = Appearance {
            cursor_size: i32::MAX,
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.cursor_size, Appearance::MAX_CURSOR_SIZE);

        let appearance = Appearance {
            cursor_size: 0,
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.cursor_size, Appearance::MIN_CURSOR_SIZE);
    }

    #[test]
    fn an_in_range_cursor_size_survives_clamped_untouched() {
        let appearance = Appearance {
            cursor_size: 48,
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.cursor_size, 48);
    }

    #[test]
    fn a_ring_width_within_half_the_gap_is_left_alone() {
        let appearance = Appearance {
            focus_ring_width: 3,
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.focus_ring_width, 3);
    }

    #[test]
    fn a_ring_wider_than_half_the_gap_is_clamped() {
        let appearance = Appearance {
            focus_ring_width: 8,
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.focus_ring_width, 5);
    }

    #[test]
    fn a_zero_gap_clamps_the_ring_to_zero() {
        let appearance = Appearance {
            focus_ring_width: 4,
            ..Appearance::default()
        }
        .clamped(0);
        assert_eq!(appearance.focus_ring_width, 0);
    }

    #[test]
    fn a_negative_gap_is_treated_as_zero() {
        let appearance = Appearance {
            focus_ring_width: 4,
            ..Appearance::default()
        }
        .clamped(-6);
        assert_eq!(appearance.focus_ring_width, 0);
    }

    #[test]
    fn an_unset_inactive_ring_width_is_the_active_width() {
        let appearance = Appearance {
            focus_ring_width: 4,
            ..Appearance::default()
        };
        assert_eq!(appearance.focus_ring_inactive_width, None);
        assert_eq!(appearance.ring_width(true), 4);
        assert_eq!(appearance.ring_width(false), 4);
        assert_eq!(appearance.max_painted_ring_width(), 4);
    }

    #[test]
    fn a_set_inactive_ring_width_applies_to_unfocused_windows_only() {
        let appearance = Appearance {
            focus_ring_width: 4,
            focus_ring_inactive_width: Some(1),
            ..Appearance::default()
        };
        assert_eq!(appearance.ring_width(true), 4);
        assert_eq!(appearance.ring_width(false), 1);
        assert_eq!(appearance.max_painted_ring_width(), 4);
        let thicker = Appearance {
            focus_ring_inactive_width: Some(6),
            ..appearance
        };
        assert_eq!(thicker.max_painted_ring_width(), 6);
    }

    #[test]
    fn an_inactive_ring_width_wider_than_half_the_gap_is_clamped() {
        let appearance = Appearance {
            focus_ring_width: 2,
            focus_ring_inactive_width: Some(8),
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.focus_ring_width, 2);
        assert_eq!(appearance.focus_ring_inactive_width, Some(5));
    }

    #[test]
    fn an_inactive_ring_width_within_half_the_gap_zero_or_unset_is_left_alone() {
        for inactive in [Some(3), Some(0), None] {
            let appearance = Appearance {
                focus_ring_inactive_width: inactive,
                ..Appearance::default()
            }
            .clamped(10);
            assert_eq!(appearance.focus_ring_inactive_width, inactive);
        }
    }

    #[test]
    fn a_zero_gap_clamps_the_inactive_ring_to_zero() {
        let appearance = Appearance {
            focus_ring_inactive_width: Some(4),
            ..Appearance::default()
        }
        .clamped(0);
        assert_eq!(appearance.focus_ring_inactive_width, Some(0));
    }

    /// The bars of each window are as thick as that window's focus state says
    /// (`ring_width`), for every side, and swap when focus moves -- with the
    /// unfocused ring thinner, the old focused window's bars shrink and the
    /// new one's grow. Sizes and positions are read off the elements.
    #[test]
    fn square_bars_take_the_width_of_their_windows_focus_state() {
        let appearance = Appearance {
            focus_ring_width: 4,
            focus_ring_inactive_width: Some(2),
            ..Appearance::default()
        };
        let a = placement(1, Rect::new(100, 100, 200, 150));
        let b = placement(2, Rect::new(400, 100, 200, 150));
        let mut decorations = Decorations::default();
        for (focused, widths) in [(1, (4, 2)), (2, (2, 4)), (1, (4, 2))] {
            let elements = decorations.elements(
                &arrangement(vec![a, b], focused),
                &appearance,
                OutputId(1),
                SCREEN,
                1.0,
                slot,
                |_| None,
            );
            assert_eq!(elements.len(), 8);
            for element in &elements {
                let geometry = element.geometry(1.0.into());
                let (expected, name) = if geometry.loc.x < 350 {
                    (widths.0, "a")
                } else {
                    (widths.1, "b")
                };
                // The top/bottom bars are `width` tall, the side bars `width` wide.
                let thickness = geometry.size.w.min(geometry.size.h);
                assert_eq!(
                    thickness, expected,
                    "window {name}, focus on {focused}: bar {geometry:?}"
                );
            }
        }
    }

    #[test]
    fn a_zero_inactive_width_builds_no_bars_for_unfocused_windows() {
        let appearance = Appearance {
            focus_ring_inactive_width: Some(0),
            ..Appearance::default()
        };
        let a = placement(1, Rect::new(100, 100, 200, 150));
        let b = placement(2, Rect::new(400, 100, 200, 150));
        let mut decorations = Decorations::default();
        let elements = decorations.elements(
            &arrangement(vec![a, b], 2),
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |_| None,
        );
        assert_eq!(elements.len(), 4, "only the focused window is ringed");
        assert!(
            elements
                .iter()
                .all(|element| element.geometry(1.0.into()).loc.x > 350)
        );
    }

    /// A ring color whose alpha byte is 0 paints nothing, so it counts as
    /// no ring: no bars and no CSD backdrop for the window it surrounds,
    /// while [`Appearance::ring_width`] (the configured value) is unchanged.
    #[test]
    fn a_fully_transparent_ring_color_builds_no_bars_and_no_backdrop() {
        let appearance = Appearance {
            focus_ring_inactive_color: Color::new(1.0, 1.0, 1.0, 0.0),
            ..Appearance::default()
        };
        assert_eq!(appearance.ring_width(false), 3, "the configured width");
        assert_eq!(appearance.painted_ring_width(false), 0);
        assert_eq!(appearance.painted_ring_width(true), 3);
        assert_eq!(appearance.max_painted_ring_width(), 3);
        let a = placement(1, Rect::new(100, 100, 200, 150));
        let b = placement(2, Rect::new(400, 100, 200, 150));
        let mut decorations = Decorations::default();
        let elements = decorations.elements(
            &arrangement(vec![a, b], 2),
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |placement| Some(placement.rect),
        );
        assert_eq!(
            elements.len(),
            8,
            "four bars plus four backdrop corners, the focused window only"
        );
        assert!(
            elements
                .iter()
                .all(|element| element.geometry(1.0.into()).loc.x > 350)
        );
    }

    /// The alpha byte decides, as it does for every painted pixel: an alpha
    /// that rounds to byte 0 is transparent, the smallest that rounds to 1
    /// is a ring. Both colors clear is no ring at all.
    #[test]
    fn the_painted_width_follows_the_alpha_byte() {
        let with = |a: f32| Appearance {
            focus_ring_active_color: Color::new(1.0, 0.0, 0.0, a),
            focus_ring_inactive_color: Color::new(0.0, 0.0, 1.0, a),
            ..Appearance::default()
        };
        assert_eq!(with(0.0).max_painted_ring_width(), 0);
        assert_eq!(with(0.4 / 255.0).max_painted_ring_width(), 0);
        assert_eq!(with(0.6 / 255.0).max_painted_ring_width(), 3);
        assert_eq!(with(1.0).max_painted_ring_width(), 3);
    }

    /// A backdrop is gated on its window's own ring width: an unfocused CSD
    /// window with no ring gets no backdrop corners either, while the focused
    /// one (same frame) keeps its own.
    #[test]
    fn the_csd_backdrop_follows_the_windows_own_ring_width() {
        let appearance = Appearance {
            focus_ring_inactive_width: Some(0),
            ..Appearance::default()
        };
        let a = placement(1, Rect::new(100, 100, 200, 150));
        let b = placement(2, Rect::new(400, 100, 200, 150));
        let mut decorations = Decorations::default();
        let elements = decorations.elements(
            &arrangement(vec![a, b], 2),
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |placement| Some(placement.rect),
        );
        assert_eq!(
            elements.len(),
            8,
            "four bars plus four corners, window b only"
        );
        assert!(
            elements
                .iter()
                .all(|element| element.geometry(1.0.into()).loc.x > 350)
        );
    }

    #[test]
    fn a_negative_corner_radius_is_clamped_to_zero() {
        let appearance = Appearance {
            corner_radius: -8,
            ..Appearance::default()
        }
        .clamped(10);
        assert_eq!(appearance.corner_radius, 0);
    }

    #[test]
    fn a_zero_or_positive_corner_radius_survives_clamped() {
        for configured in [0, 1, 12, i32::MAX] {
            let appearance = Appearance {
                corner_radius: configured,
                ..Appearance::default()
            }
            .clamped(10);
            assert_eq!(
                appearance.corner_radius, configured,
                "corner_radius {configured} must not be clamped: the upper bound \
                 is per window at render time, not per config at load time"
            );
        }
    }

    #[test]
    fn the_default_corner_radius_is_square() {
        assert_eq!(Appearance::default().corner_radius, 0);
    }

    const SCREEN: Rect = Rect::new(0, 0, 1200, 800);

    #[test]
    fn a_zero_width_ring_produces_no_rects() {
        let rects = ring_rects(Rect::new(100, 100, 200, 150), 0, SCREEN);
        assert_eq!(rects, RingRects::default());
    }

    #[test]
    fn a_negative_width_also_produces_no_rects() {
        let rects = ring_rects(Rect::new(100, 100, 200, 150), -1, SCREEN);
        assert_eq!(rects, RingRects::default());
    }

    #[test]
    fn a_window_with_plenty_of_gap_gets_a_full_frame() {
        let rects = ring_rects(Rect::new(100, 100, 200, 150), 4, SCREEN);
        assert_eq!(rects.top, Some(Rect::new(96, 96, 208, 4)));
        assert_eq!(rects.bottom, Some(Rect::new(96, 250, 208, 4)));
        assert_eq!(rects.left, Some(Rect::new(96, 100, 4, 150)));
        assert_eq!(rects.right, Some(Rect::new(300, 100, 4, 150)));
    }

    #[test]
    fn a_window_at_the_top_left_corner_clips_the_off_screen_sides() {
        // The top and left strips would extend to negative coordinates --
        // entirely off `SCREEN` -- so they disappear; bottom and right are
        // still real, with top/bottom clipped to start at x=0.
        let rects = ring_rects(Rect::new(0, 0, 100, 100), 4, SCREEN);
        assert_eq!(rects.top, None);
        assert_eq!(rects.left, None);
        assert_eq!(rects.bottom, Some(Rect::new(0, 100, 104, 4)));
        assert_eq!(rects.right, Some(Rect::new(100, 0, 4, 100)));
    }

    #[test]
    fn a_window_scrolled_partly_off_the_left_edge_clips_its_left_ring() {
        // A column mid-scroll can have a negative x -- the layout still
        // hands this rect to decorations as-is (see the module doc on where
        // the "given rect" comes from).
        let rects = ring_rects(Rect::new(-50, 100, 200, 150), 4, SCREEN);
        assert_eq!(
            rects.left, None,
            "the left strip is entirely at x < -50, off screen"
        );
        assert_eq!(rects.top, Some(Rect::new(0, 96, 154, 4)));
        assert_eq!(rects.right, Some(Rect::new(150, 100, 4, 150)));
    }

    #[test]
    fn only_a_backdrop_window_grows_its_strips_to_hold_the_square() {
        let appearance = Appearance {
            corner_radius: 8,
            ..Appearance::default()
        };
        for scale in [1.0, 1.5, 2.0] {
            let rect = Rect::new(10, 10, 400, 300);
            let plain = plan_strips(rect, &appearance, 2, scale, false).expect("a plan");
            let csd = plan_strips(rect, &appearance, 2, scale, true).expect("a plan");
            let thickness = (2.0 * scale).round() as i32;
            assert!(
                csd.top.canvas.h >= thickness + csd.side,
                "scale {scale}: the strip must hold the whole backdrop square"
            );
            assert!(csd.top.canvas.h > plain.top.canvas.h);
            assert_eq!(plain.top.canvas.h, {
                let ro = plain.radius_outer;
                let target = thickness + ro;
                ((f64::from(target) / scale).ceil() * scale).round() as i32
            });
        }
    }

    #[test]
    fn backdrop_corners_cover_24_or_the_radius_per_corner() {
        let rect = Rect::new(10, 20, 200, 100);
        // The configured radius (10) is under the 24px minimum: the squares
        // cover the widest client rounding with margin.
        assert_eq!(
            backdrop_corners(rect, 10),
            [
                Some(Rect::new(10, 20, 24, 24)),
                Some(Rect::new(186, 20, 24, 24)),
                Some(Rect::new(10, 96, 24, 24)),
                Some(Rect::new(186, 96, 24, 24)),
            ]
        );
        // A large configured radius widens the squares past the minimum.
        assert_eq!(
            backdrop_corners(rect, 40),
            [
                Some(Rect::new(10, 20, 40, 40)),
                Some(Rect::new(170, 20, 40, 40)),
                Some(Rect::new(10, 80, 40, 40)),
                Some(Rect::new(170, 80, 40, 40)),
            ]
        );
    }

    #[test]
    fn backdrop_corners_clamp_to_a_small_window() {
        // The side clamps to the rect itself: the squares overlap, which is
        // idempotent for one opaque color, but none sticks out past an edge.
        let rect = Rect::new(0, 0, 10, 8);
        let corners = backdrop_corners(rect, 10);
        assert_eq!(
            corners,
            [
                Some(Rect::new(0, 0, 8, 8)),
                Some(Rect::new(2, 0, 8, 8)),
                Some(Rect::new(0, 0, 8, 8)),
                Some(Rect::new(2, 0, 8, 8)),
            ]
        );
        for corner in corners.into_iter().flatten() {
            assert!(corner.x >= rect.x && corner.right() <= rect.right());
            assert!(corner.y >= rect.y && corner.bottom() <= rect.bottom());
        }
    }

    #[test]
    fn backdrop_corners_back_nothing_degenerate() {
        assert_eq!(
            backdrop_corners(Rect::new(0, 0, 0, 0), 10),
            [None, None, None, None]
        );
        assert_eq!(
            backdrop_corners(Rect::new(5, 5, 0, 10), 10),
            [None, None, None, None]
        );
    }

    /// The `drawn` lookup for a window that fills its slot: what every
    /// `elements` call below passes, since these tests map no client (the
    /// committed-size behaviour is pinned end to end in
    /// `rounded/tests/committed.rs`).
    fn slot(placement: &Placement) -> Rect {
        placement.rect
    }

    fn placement(id: u64, rect: Rect) -> Placement {
        Placement {
            id: WindowId(id),
            output: OutputId(1),
            rect,
            visible: true,
            fullscreen: false,
            maximized: false,
            floating: false,
            requested: Some(rect.size()),
        }
    }

    fn arrangement(placements: Vec<Placement>, focused: u64) -> Arrangement {
        Arrangement {
            placements,
            focused: Some(WindowId(focused)),
            focused_output: Some(OutputId(1)),
        }
    }

    #[test]
    fn a_visible_focused_window_produces_four_active_colored_segments() {
        let appearance = Appearance::default();
        let arrangement = arrangement(vec![placement(1, Rect::new(100, 100, 200, 150))], 1);
        let mut decorations = Decorations::default();

        let elements = decorations.elements(
            &arrangement,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |_| None,
        );

        assert_eq!(elements.len(), 4);
        let expected: Color32F = appearance.focus_ring_active_color.into();
        for element in &elements {
            assert_eq!(element.color(), expected);
        }
    }

    #[test]
    fn an_invisible_window_produces_no_segments() {
        let appearance = Appearance::default();
        let mut invisible = placement(1, Rect::new(100, 100, 200, 150));
        invisible.visible = false;
        let arrangement = arrangement(vec![invisible], 1);
        let mut decorations = Decorations::default();

        assert!(
            decorations
                .elements(
                    &arrangement,
                    &appearance,
                    OutputId(1),
                    SCREEN,
                    1.0,
                    slot,
                    |_| None
                )
                .is_empty()
        );
    }

    #[test]
    fn a_fullscreen_window_produces_no_segments_even_partly_on_screen() {
        // Focused away from, a fullscreen window can sit half on screen
        // beside the focused column; it still gets no ring (inactive
        // color or otherwise), on either ring path's input.
        let appearance = Appearance::default();
        let mut fullscreen = placement(1, Rect::new(-400, 0, 800, 600));
        fullscreen.fullscreen = true;
        let arrangement = arrangement(
            vec![fullscreen, placement(2, Rect::new(420, 12, 300, 500))],
            2,
        );
        let mut decorations = Decorations::default();

        let elements = decorations.elements(
            &arrangement,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |_| None,
        );
        assert_eq!(elements.len(), 4, "only the focused tiled window is ringed");
    }

    /// The `backdrop` lookup for a self-decorated window: its drawn rect.
    fn drawn_rect(placement: &Placement) -> Option<Rect> {
        Some(placement.rect)
    }

    #[test]
    fn a_self_decorated_window_gets_a_backdrop_under_its_ring() {
        let appearance = Appearance::default();
        let arrangement = arrangement(vec![placement(1, Rect::new(100, 100, 200, 150))], 1);
        let mut decorations = Decorations::default();

        let elements = decorations.elements(
            &arrangement,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            drawn_rect,
        );

        assert_eq!(
            elements.len(),
            8,
            "four ring bars plus four backdrop corners"
        );
        let active: Color32F = appearance.focus_ring_active_color.into();
        let backdrops: Vec<_> = elements
            .iter()
            .filter(|element| element.geometry(1.0.into()).size == (24, 24).into())
            .collect();
        assert_eq!(
            backdrops.len(),
            4,
            "the corners -- not the whole drawn rect -- are backed"
        );
        let mut locs: Vec<_> = backdrops
            .iter()
            .map(|element| element.geometry(1.0.into()).loc)
            .collect();
        locs.sort_by_key(|loc| (loc.x, loc.y));
        assert_eq!(
            locs,
            vec![
                (100, 100).into(),
                (100, 226).into(),
                (276, 100).into(),
                (276, 226).into(),
            ],
            "one square per corner of the drawn rect, output-local"
        );
        for backdrop in backdrops {
            assert_eq!(backdrop.color(), active);
        }
    }

    #[test]
    fn a_self_decorated_unfocused_window_backdrops_in_the_inactive_color() {
        let appearance = Appearance::default();
        let arrangement = arrangement(
            vec![
                placement(1, Rect::new(100, 100, 200, 150)),
                placement(2, Rect::new(400, 100, 200, 150)),
            ],
            2,
        );
        let mut decorations = Decorations::default();

        let elements = decorations.elements(
            &arrangement,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            drawn_rect,
        );

        assert_eq!(
            elements.len(),
            16,
            "two windows, four backdrop corners plus four bars each"
        );
        let inactive: Color32F = appearance.focus_ring_inactive_color.into();
        let unfocused_backdrop = elements
            .iter()
            .find(|element| {
                element.geometry(1.0.into()).loc == (100, 100).into()
                    && element.geometry(1.0.into()).size == (24, 24).into()
            })
            .expect("the unfocused window's top-left backdrop corner");
        assert_eq!(unfocused_backdrop.color(), inactive);
    }

    #[test]
    fn no_backdrop_without_a_ring_width_fullscreen_or_visibility() {
        let mut decorations = Decorations::default();
        let window = placement(1, Rect::new(100, 100, 200, 150));

        // Zero width: the ring pushes nothing, so neither does the backdrop.
        let narrow = Appearance {
            focus_ring_width: 0,
            ..Appearance::default()
        };
        let arranged = arrangement(vec![window], 1);
        assert!(
            decorations
                .elements(
                    &arranged,
                    &narrow,
                    OutputId(1),
                    SCREEN,
                    1.0,
                    slot,
                    drawn_rect
                )
                .is_empty()
        );

        // Fullscreen and invisible: `ringed` excludes them, backdrop included.
        let mut fullscreen = window;
        fullscreen.fullscreen = true;
        let arranged = arrangement(vec![fullscreen], 1);
        assert!(
            decorations
                .elements(
                    &arranged,
                    &Appearance::default(),
                    OutputId(1),
                    SCREEN,
                    1.0,
                    slot,
                    drawn_rect
                )
                .is_empty(),
            "fullscreen gets no ring and no backdrop"
        );
        let mut hidden = window;
        hidden.visible = false;
        let arranged = arrangement(vec![hidden], 1);
        assert!(
            decorations
                .elements(
                    &arranged,
                    &Appearance::default(),
                    OutputId(1),
                    SCREEN,
                    1.0,
                    slot,
                    drawn_rect
                )
                .is_empty(),
            "invisible gets no ring and no backdrop"
        );
    }

    #[test]
    fn a_floating_backdrop_travels_inside_its_windows_span() {
        let appearance = Appearance::default();
        let mut dialog = placement(1, Rect::new(400, 200, 300, 220));
        dialog.floating = true;
        let arrangement = arrangement(vec![dialog], 1);
        let mut decorations = Decorations::default();
        let mut spans = Vec::new();

        let elements = decorations.floating_elements(
            &arrangement,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            &mut spans,
            drawn_rect,
        );

        assert_eq!(
            spans,
            vec![(WindowId(1), 8)],
            "four backdrop corners plus four bars"
        );
        assert_eq!(elements.len(), 8);
        assert!(
            elements
                .iter()
                .filter(|element| element.geometry(1.0.into()).size == (24, 24).into())
                .count()
                == 4,
            "the span carries the backdrop corners with the ring"
        );
    }

    /// The second of two side-by-side outputs, as a frame of it sees it.
    const SECOND: Rect = Rect::new(1200, 0, 1200, 800);

    #[test]
    fn a_window_on_another_output_gets_no_ring_here_even_overlapping_it() {
        // Placed on the second output but hanging back over the first one's
        // right edge: its ring belongs to the second output's frame alone.
        let appearance = Appearance::default();
        let mut overhang = placement(1, Rect::new(1000, 100, 400, 150));
        overhang.output = OutputId(2);
        let arrangement = arrangement(vec![overhang], 1);
        let mut decorations = Decorations::default();

        assert!(
            decorations
                .elements(
                    &arrangement,
                    &appearance,
                    OutputId(1),
                    SCREEN,
                    1.0,
                    slot,
                    |_| None
                )
                .is_empty(),
            "the first output drew the second output's ring"
        );
        assert_eq!(
            decorations
                .elements(
                    &arrangement,
                    &appearance,
                    OutputId(2),
                    SECOND,
                    1.0,
                    slot,
                    |_| None
                )
                .len(),
            3,
            "its own output draws the ring, minus the side cut off at its left edge"
        );
    }

    #[test]
    fn a_ring_on_the_second_output_is_built_in_that_outputs_coordinates() {
        let appearance = Appearance::default();
        let width = appearance.focus_ring_width;
        let mut window = placement(1, Rect::new(1300, 100, 200, 150));
        window.output = OutputId(2);
        let arrangement = arrangement(vec![window], 1);
        let mut decorations = Decorations::default();

        let elements = decorations.elements(
            &arrangement,
            &appearance,
            OutputId(2),
            SECOND,
            1.0,
            slot,
            |_| None,
        );
        let top = elements
            .iter()
            .map(|element| element.geometry(1.0.into()))
            .min_by_key(|geometry| (geometry.loc.y, geometry.loc.x))
            .expect("a ring");
        assert_eq!(
            (top.loc.x, top.loc.y),
            (100 - width, 100 - width),
            "the top bar starts at the window's output-local corner, not its global one"
        );
    }

    #[test]
    fn closing_a_window_drops_its_persistent_buffers() {
        let appearance = Appearance::default();
        let mut decorations = Decorations::default();
        let with_window = arrangement(vec![placement(1, Rect::new(100, 100, 200, 150))], 1);
        decorations.elements(
            &with_window,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |_| None,
        );
        assert_eq!(decorations.rings.len(), 1);

        let closed = Arrangement::default();
        decorations.elements(&closed, &appearance, OutputId(1), SCREEN, 1.0, slot, |_| {
            None
        });
        assert!(decorations.rings.is_empty());
    }

    /// Pitfall #2 from this feature's task notes: when focus moves from one
    /// window to another, *both* windows' rings must change color -- not
    /// just the newly-focused one's. This exercises the exact bug shape a
    /// half-finished persistent-buffer update would have: only touching the
    /// buffers for whichever window's ring changed to *active*, and
    /// forgetting the one that changed to *inactive*.
    #[test]
    fn moving_focus_recolors_both_the_old_and_new_focused_windows_ring() {
        let appearance = Appearance::default();
        let active: Color32F = appearance.focus_ring_active_color.into();
        let inactive: Color32F = appearance.focus_ring_inactive_color.into();
        let mut decorations = Decorations::default();

        let a = placement(1, Rect::new(100, 100, 200, 150));
        let b = placement(2, Rect::new(400, 100, 200, 150));

        let a_focused = arrangement(vec![a, b], 1);
        let elements = decorations.elements(
            &a_focused,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |_| None,
        );
        assert_eq!(elements.len(), 8);
        for element in &elements {
            let expected = if element.geometry(1.0.into()).loc.x < 350 {
                active
            } else {
                inactive
            };
            assert_eq!(element.color(), expected);
        }

        let b_focused = arrangement(vec![a, b], 2);
        let elements = decorations.elements(
            &b_focused,
            &appearance,
            OutputId(1),
            SCREEN,
            1.0,
            slot,
            |_| None,
        );
        assert_eq!(elements.len(), 8);
        for element in &elements {
            let expected = if element.geometry(1.0.into()).loc.x < 350 {
                inactive
            } else {
                active
            };
            assert_eq!(
                element.color(),
                expected,
                "window {}'s ring segment at {:?} did not update after focus moved away from it",
                if element.geometry(1.0.into()).loc.x < 350 {
                    "a"
                } else {
                    "b"
                },
                element.geometry(1.0.into())
            );
        }
    }

    /// The side runs of a painted ring cover exactly the rows between the two
    /// strips -- starting on the row the top strip's element ends, ending on
    /// the row the bottom strip's element starts -- and exactly the band's
    /// columns, and every row they cover is straight on both edges (below
    /// the outer arc and the window's own arc). Swept over scales,
    /// thicknesses and sub-pixel positions, since the rounding phases are
    /// where a bar could land a row into an arc (the shoulders) or leave a
    /// one-row gap.
    #[test]
    fn painted_side_bars_fill_exactly_the_straight_rows_between_the_strips() {
        for scale in [1.0, 1.25, 4.0 / 3.0, 1.5, 1.75, 2.0] {
            for thickness in 1..=4 {
                let appearance = Appearance {
                    focus_ring_width: thickness,
                    corner_radius: 10,
                    ..Appearance::default()
                };
                for (dx, dy) in (0..4).flat_map(|dx| (0..4).map(move |dy| (dx, dy))) {
                    let rect = Rect::new(10 + dx, 20 + dy, 97, 83);
                    let what = format!("scale {scale} thickness {thickness} rect {rect:?}");
                    let plan =
                        plan_strips(rect, &appearance, appearance.focus_ring_width, scale, false)
                            .expect("a plan");
                    let [left, right] =
                        painted_side_bars(&plan.top, &plan.bottom, plan.inner, plan.outer);
                    let (left, right) = (left.expect("a left bar"), right.expect("a right bar"));
                    let origin: Point<i32, Physical> = plan.top.loc.to_i32_round();
                    let bottom_start = plan.bottom.loc.to_i32_round::<i32>().y;
                    for bar in [left, right] {
                        assert_eq!(
                            bar.loc.y,
                            origin.y + plan.top.canvas.h,
                            "{what}: a bar starts where the top strip ends"
                        );
                        assert_eq!(
                            bar.loc.y + bar.size.h,
                            bottom_start,
                            "{what}: a bar ends where the bottom strip starts"
                        );
                        let (first, end) =
                            (bar.loc.y - origin.y, bar.loc.y - origin.y + bar.size.h);
                        assert!(
                            first >= plan.radius_outer && end <= plan.canvas.h - plan.radius_outer,
                            "{what}: a bar reaches into the outer arc (rows {first}..{end})"
                        );
                        assert!(
                            first >= plan.inner.loc.y + plan.radius_inner
                                && end <= plan.inner.loc.y + plan.inner.size.h - plan.radius_inner,
                            "{what}: a bar reaches into the window's arc (rows {first}..{end})"
                        );
                    }
                    let clip = clip_rect(rect, scale);
                    assert_eq!(left.loc.x, origin.x, "{what}: left bar's outer edge");
                    assert_eq!(
                        left.loc.x + left.size.w,
                        clip.loc.x,
                        "{what}: left bar meets the window"
                    );
                    assert_eq!(
                        right.loc.x,
                        clip.loc.x + clip.size.w,
                        "{what}: right bar meets the window"
                    );
                    assert_eq!(
                        right.loc.x + right.size.w,
                        origin.x + plan.canvas.w,
                        "{what}: right bar's outer edge"
                    );
                }
            }
        }
    }

    /// What one ring repaint costs, for a human: [`build_strips`] (paint both
    /// strips into the reused scratch, copy each into a fresh
    /// `MemoryRenderBuffer`) against the cache-hit path
    /// ([`refresh_strip_origins`]), at the gh #205 window sizes. The texture
    /// import that follows a repaint is the renderer's and is priced by
    /// `headless::bench::rounded_resize_churn_cost` instead.
    #[test]
    #[ignore = "prints repaint timings for a human; asserts nothing"]
    fn ring_repaint_cost() {
        const CALLS: u32 = 2000;
        for profile in [CornerProfile::Circular, CornerProfile::Continuous] {
            let appearance = Appearance {
                focus_ring_width: 4,
                corner_radius: 10,
                corner_profile: profile,
                ..Appearance::default()
            };
            for (scale, rect) in [
                (1.5, Rect::new(12, 12, 966, 1083)),
                (1.0, Rect::new(12, 12, 1458, 1636)),
            ] {
                let mut entry = painted_entry(rect, &appearance, scale);
                // Cold: a fresh mask cache per repaint, so every call also
                // builds both corner masks (a radius, thickness or profile
                // change).
                let start = std::time::Instant::now();
                for _ in 0..CALLS {
                    build_strips(
                        rect,
                        &appearance,
                        appearance.focus_ring_width,
                        appearance.focus_ring_active_color,
                        scale,
                        false,
                        &mut entry,
                        &mut CornerMasks::default(),
                    );
                }
                let cold = start.elapsed() / CALLS;
                // Warm: the session's shared cache, as a resize or a color
                // change repaints.
                let mut masks = CornerMasks::default();
                let start = std::time::Instant::now();
                for _ in 0..CALLS {
                    build_strips(
                        rect,
                        &appearance,
                        appearance.focus_ring_width,
                        appearance.focus_ring_active_color,
                        scale,
                        false,
                        &mut entry,
                        &mut masks,
                    );
                }
                let warm = start.elapsed() / CALLS;
                let start = std::time::Instant::now();
                for _ in 0..CALLS {
                    assert!(refresh_strip_origins(
                        rect,
                        &appearance,
                        appearance.focus_ring_width,
                        scale,
                        false,
                        &mut entry
                    ));
                }
                let hit = start.elapsed() / CALLS;
                // In place: a chrome fade's recolor of the same strips.
                let start = std::time::Instant::now();
                for call in 0..CALLS {
                    let v = (call % 255) as f32 / 255.0;
                    assert!(recolor_strips(
                        rect,
                        &appearance,
                        appearance.focus_ring_width,
                        Color::new(v, 0.5, 1.0 - v, 1.0),
                        scale,
                        false,
                        &mut entry,
                        &mut masks,
                    ));
                }
                let recolor = start.elapsed() / CALLS;
                println!(
                    "ring repaint {profile:?} at scale {scale}, {}x{} logical: {cold:?} per \
                     repaint with cold masks, {warm:?} warm, {recolor:?} per in-place \
                     recolor, {hit:?} per cache hit",
                    rect.w, rect.h
                );
            }
        }
    }

    /// A window too short to leave any row between its two strips has no
    /// side bars (the strips meet and paint the whole band themselves),
    /// rather than a bar of zero or negative height.
    #[test]
    fn a_window_too_short_for_rows_between_the_strips_has_no_side_bars() {
        let appearance = Appearance {
            focus_ring_width: 4,
            corner_radius: 10,
            ..Appearance::default()
        };
        for scale in [1.0, 1.5, 2.0] {
            let plan = plan_strips(
                Rect::new(10, 10, 97, 6),
                &appearance,
                appearance.focus_ring_width,
                scale,
                false,
            )
            .expect("a plan");
            assert_eq!(
                painted_side_bars(&plan.top, &plan.bottom, plan.inner, plan.outer),
                [None, None],
                "scale {scale}"
            );
        }
    }

    /// The painted path's inputs for the drift tests: thickness 2 (the
    /// ticket's instance) and a nonzero radius so the strips actually paint.
    fn painted_appearance() -> Appearance {
        Appearance {
            focus_ring_width: 2,
            corner_radius: 8,
            ..Appearance::default()
        }
    }

    fn painted_entry(rect: Rect, appearance: &Appearance, scale: f64) -> PaintedRing {
        let mut entry = PaintedRing::default();
        build_strips(
            rect,
            appearance,
            appearance.focus_ring_width,
            appearance.focus_ring_active_color,
            scale,
            false,
            &mut entry,
            &mut CornerMasks::default(),
        );
        assert!(
            entry.top_at.is_some(),
            "the drift tests need a successfully built entry for {rect:?} at scale {scale}"
        );
        entry
    }

    /// The ticket's concrete instance (scale 1.25, thickness 2, 100px window,
    /// x=1→2): both plans agree on the strip canvases, but the in-canvas
    /// paint offsets move, so reusing the buffers would land the ring hole
    /// 1px off the window clip until a key change repaints.
    #[test]
    fn fractional_scale_move_with_matching_canvases_still_repaints() {
        let appearance = painted_appearance();
        let scale = 1.25;
        let before_rect = Rect::new(1, 50, 100, 100);
        let after_rect = Rect::new(2, 50, 100, 100);
        let before = plan_strips(
            before_rect,
            &appearance,
            appearance.focus_ring_width,
            scale,
            false,
        )
        .expect("a plan");
        let after = plan_strips(
            after_rect,
            &appearance,
            appearance.focus_ring_width,
            scale,
            false,
        )
        .expect("a plan");
        assert_eq!(
            before.top.canvas, after.top.canvas,
            "the test only means something if the canvases match"
        );
        assert_eq!(
            before.bottom.canvas, after.bottom.canvas,
            "the test only means something if the canvases match"
        );
        assert_ne!(
            before.inner, after.inner,
            "the test only means something if the paint inputs actually move"
        );
        let mut entry = painted_entry(before_rect, &appearance, scale);
        assert!(
            !refresh_strip_origins(
                after_rect,
                &appearance,
                appearance.focus_ring_width,
                scale,
                false,
                &mut entry
            ),
            "canvas-matching move at scale {scale} must repaint: the ring hole drifted"
        );
    }

    /// Integer scales have no rounding phases: a move never changes a canvas
    /// or a paint offset, so the added comparison must never fire there and
    /// the session stays byte-identical to before the fix.
    #[test]
    fn integer_scale_moves_never_repaint() {
        let appearance = painted_appearance();
        for scale in [1.0, 2.0, 3.0] {
            for x in -20..20 {
                let before_rect = Rect::new(x, 50, 100, 100);
                let after_rect = Rect::new(x + 1, 50, 100, 100);
                let mut entry = painted_entry(before_rect, &appearance, scale);
                assert!(
                    refresh_strip_origins(
                        after_rect,
                        &appearance,
                        appearance.focus_ring_width,
                        scale,
                        false,
                        &mut entry
                    ),
                    "integer-scale move {x}→{} at scale {scale} must reuse the buffers",
                    x + 1,
                );
            }
        }
    }

    /// A drift-triggered repaint settles: rebuilding for the new position and
    /// refreshing again is a hit, so the window does not oscillate between
    /// repaint and reuse every frame.
    #[test]
    fn repaint_after_drift_settles_into_a_hit() {
        let appearance = painted_appearance();
        let scale = 1.25;
        let before_rect = Rect::new(1, 50, 100, 100);
        let after_rect = Rect::new(2, 50, 100, 100);
        let mut entry = painted_entry(before_rect, &appearance, scale);
        assert!(!refresh_strip_origins(
            after_rect,
            &appearance,
            appearance.focus_ring_width,
            scale,
            false,
            &mut entry
        ));
        build_strips(
            after_rect,
            &appearance,
            appearance.focus_ring_width,
            appearance.focus_ring_active_color,
            scale,
            false,
            &mut entry,
            &mut CornerMasks::default(),
        );
        assert!(
            refresh_strip_origins(
                after_rect,
                &appearance,
                appearance.focus_ring_width,
                scale,
                false,
                &mut entry
            ),
            "refreshing the position just repainted for must be a hit"
        );
    }

    /// The reviewer's brute-force shape, pinned in-harness: across the
    /// ticket's fractional scales (1.25/1.5/1.75/1.33), several thicknesses
    /// and a sweep of 1px moves in both axes, the refresh repaints exactly
    /// when the new plan disagrees with the cached one on a strip canvas or
    /// a paint offset -- no missed drift, no spurious repaint. (At integer
    /// scales the plans never disagree on a move, which is what
    /// `integer_scale_moves_never_repaint` pins.)
    ///
    /// Whether a scale/thickness pair *can* drift is arithmetic, not a bug:
    /// when `thickness * scale` is an integer there is no rounding phase for
    /// the offsets to move through (e.g. thickness 2 at 1.5), so every move
    /// there is a clean hit or a canvas-driven repaint. The sweep covers
    /// thicknesses 1..=4 so each scale has pairs that drift through the
    /// offsets alone, and asserts each scale actually produced some -- a
    /// scale with zero such pairs would pin nothing for that scale.
    #[test]
    fn fractional_sweep_repaints_exactly_on_plan_disagreement() {
        for scale in [1.25, 1.5, 1.75, 4.0 / 3.0] {
            let mut drift_pairs = 0;
            let mut checked_pairs = 0;
            for thickness in 1..=4 {
                let appearance = Appearance {
                    focus_ring_width: thickness,
                    corner_radius: 8,
                    ..Appearance::default()
                };
                // 1px moves along x, and along y (which moves the bottom strip's origin
                // through its own phases).
                let moves: Vec<(Rect, Rect)> = (-40..40)
                    .map(|x| (Rect::new(x, 50, 100, 100), Rect::new(x + 1, 50, 100, 100)))
                    .chain(
                        (-40..40)
                            .map(|y| (Rect::new(7, y, 100, 100), Rect::new(7, y + 1, 100, 100))),
                    )
                    .collect();
                for (before_rect, after_rect) in moves {
                    let before = plan_strips(
                        before_rect,
                        &appearance,
                        appearance.focus_ring_width,
                        scale,
                        false,
                    )
                    .expect("a plan");
                    let after = plan_strips(
                        after_rect,
                        &appearance,
                        appearance.focus_ring_width,
                        scale,
                        false,
                    )
                    .expect("a plan");
                    let plans_agree = before.top.canvas == after.top.canvas
                        && before.bottom.canvas == after.bottom.canvas
                        && before.inner == after.inner
                        && before.outer == after.outer;
                    let mut entry = painted_entry(before_rect, &appearance, scale);
                    let hit = refresh_strip_origins(
                        after_rect,
                        &appearance,
                        appearance.focus_ring_width,
                        scale,
                        false,
                        &mut entry,
                    );
                    assert_eq!(
                        hit, plans_agree,
                        "scale {scale} thickness {thickness} move {before_rect:?}→{after_rect:?}: \
                         refresh disagrees with the plans",
                    );
                    checked_pairs += 1;
                    if !plans_agree
                        && before.top.canvas == after.top.canvas
                        && before.bottom.canvas == after.bottom.canvas
                    {
                        drift_pairs += 1;
                    }
                }
            }
            assert!(
                drift_pairs > 0,
                "scale {scale}: the sweep must actually contain canvas-matching \
                 drift pairs, or it pins nothing ({checked_pairs} pairs checked)"
            );
        }
    }

    /// A failed build leaves the entry poisoned (`top_at`/`bottom_at` empty);
    /// the refresh must report a miss rather than claiming a hit or touching
    /// the empty entry, so the poison contract from #184 holds: the window
    /// stays on the silent square fallback until its key changes instead of
    /// retrying every frame.
    #[test]
    fn refresh_on_a_poisoned_entry_reports_a_miss() {
        let appearance = painted_appearance();
        let mut entry = PaintedRing::default();
        assert!(
            !refresh_strip_origins(
                Rect::new(10, 50, 100, 100),
                &appearance,
                appearance.focus_ring_width,
                1.0,
                false,
                &mut entry
            ),
            "a poisoned entry must never report a hit"
        );
        assert!(
            entry.top_at.is_none() && entry.bottom_at.is_none(),
            "a miss must not populate a poisoned entry"
        );
        assert!(
            entry.inner_at.is_none() && entry.outer_at.is_none(),
            "a miss must not populate a poisoned entry's paint inputs either"
        );
    }
}
