//! Cards in motion: entrances, exits and the restack between layouts.
//!
//! The layout stays the truth. [`layout`](super::layout) says where every
//! card belongs; this module only decides where a card is *drawn* between
//! two layouts, the way the compositor's slide animation moves a window
//! while the arrangement is already at its target. Nothing here is hit by
//! the bus: a closed notification is closed to every client the moment it
//! closes, and its exit is the picture catching up.
//!
//! # What moves
//!
//! - A **new card** enters: from the bar's bell when one is known
//!   ([`Motion::retarget_exits`]'s `entry_bell`), growing out of the point
//!   an expired card is stowed to, else by the look's `card.enter` style.
//! - A **closed card** leaves (`card.exit`) as a *ghost*: a picture of the
//!   card as it was, run backwards through the same style while the layout
//!   has already moved on. A ghost is never hit-tested and has no input
//!   region.
//! - A **card whose place moved** (a neighbor closed or arrived) settles
//!   from where it was seen to where the layout wants it, on the look's
//!   curve. A new target mid-flight continues from what is on screen.
//!
//! # How it is drawn
//!
//! A moving card is rasterized once into a pooled [`Layer`] when its motion
//! begins (or when its content or hover changes), then composited each
//! frame with an offset, a scale and an alpha: no glyph work per frame. A
//! card at rest is not here at all and paints through the unchanged static
//! path, so a look with `motion = none`, and a stack between animations,
//! paint the exact bytes they always did.
//!
//! # Coordinates
//!
//! Positions that must survive the surface changing height are kept
//! relative to the edge the stack is anchored to (`e`: the card's top,
//! counted from the surface top for a top anchor, and from the surface
//! bottom, so negative, for a bottom one). While anything moves the
//! surface holds the height it needs for the whole motion
//! ([`Motion::hold`]) and drops back to the layout's when it ends.
//!
//! # Allocation
//!
//! [`Motion::retarget`] allocates (clones, layers): it runs on a content
//! change. Everything a frame calls does not, and a test pins it:
//! [`settle`](Motion::settle) (while something is still moving),
//! [`pose`](Motion::pose), [`paint_layers`](Motion::paint_layers) when no
//! layer is stale, [`compose`](Motion::compose),
//! [`push_input_rects`](Motion::push_input_rects) and [`unproject`](Motion::unproject).
//! Landing frees the pool once, on the frame after the last card stops.
//!
//! # Scale
//!
//! Everything above is in logical pixels, at every scale: the poses, the
//! travel, the held height, the input region and the pointer's mapping back
//! through a pose. Only a card's layer is in device pixels (a card painted
//! once at the scale it is composited at, so a moving card is as sharp as a
//! resting one), and [`compose`](Motion::compose) maps the poses to device
//! pixels as it blits. A change of scale ([`set_scale`](Motion::set_scale))
//! repaints every layer; nothing else moves.
//!
//! Nothing is read from a clock: every query takes `now`. The popup passes
//! the frame it is drawing, so a late frame jumps forward and a frame past
//! the deadline lands.

use std::time::Instant;

use scootui::density::Scale;
use scootui::motion::{Settle, Timing};
use scootui::paint::{Canvas, Layer};
use scootui::region;

use super::dev::Dev;
use super::layout::{Card, PAD, Part, Stack};
use super::render::{Hover, part_of};
use crate::config::Anchor;
use crate::look::{CardMotion, MotionTokens};

/// How far a sliding card travels, in logical pixels.
pub const SLIDE_PX: f32 = 40.0;
/// How far a dropping card falls, in logical pixels.
pub const DROP_PX: f32 = 24.0;
/// The size a scaling card grows from (a fraction of its own).
pub const SCALE_FROM: f32 = 0.88;
/// At most this many leaving cards are kept: a flood of closes snaps the
/// oldest ghost rather than holding an unbounded number of pictures.
pub const MAX_GHOSTS: usize = 8;
/// The spring's peak past its target (about 9.5%) plus a little slack: the
/// surface holds this much more than the distance a card travels.
const OVERSHOOT: f32 = 0.11;

/// How far a card stowed into the bar's bell shrinks: to this fraction of
/// its size as it arrives.
pub const STOW_TO: f32 = 0.2;

/// How a closed card leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Run a look style backwards.
    Style(CardMotion),
    /// Put away into the bar's bell: it glides toward the bell, shrinking
    /// and fading ([`Motion::set_bell`]). With no bell known it glides up
    /// toward the bar's edge instead ([`CardMotion::Drop`] run backwards).
    Stow,
}

/// How a card that closed for `reason` leaves, under a look whose own exit
/// is `look`: dismissed (the close button, a right click, `msg dismiss`)
/// it slides out to the edge the stack is anchored to, gone; expired (it is
/// kept in the center) it is stowed into the bar's bell. Closed by its app
/// or evicted, the look's exit.
pub fn exit_for(reason: crate::model::store::CloseReason, look: CardMotion) -> Exit {
    use crate::model::store::CloseReason;
    match reason {
        CloseReason::Dismissed => Exit::Style(CardMotion::Slide),
        CloseReason::Expired => Exit::Stow,
        CloseReason::Closed | CloseReason::Evicted => Exit::Style(look),
    }
}

/// Where a stowed card's center ends: the bell's point, held inside the
/// surface so the card, shrunk to [`STOW_TO`], ends whole on it. The bell
/// itself is on the bar, past the surface's edge where nothing can be
/// drawn, so the card shrinks and fades toward the bell's side at the
/// edge nearest the bar instead of being cut off by it.
pub fn stow_target(bell: (f32, f32), card: (f32, f32), surface: (f32, f32)) -> (f32, f32) {
    let (half_w, half_h) = (card.0 * STOW_TO / 2.0, card.1 * STOW_TO / 2.0);
    let clamp = |value: f32, low: f32, high: f32| {
        if high < low {
            (low + high) / 2.0
        } else {
            value.clamp(low, high)
        }
    };
    (
        clamp(bell.0, half_w, surface.0 - half_w),
        clamp(bell.1, half_h, surface.1 - half_h),
    )
}

/// How a leaving card is posed on its way out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Away {
    /// A look style run backwards.
    Style(CardMotion),
    /// Toward a point: its center travels `(dx, dy)` logical pixels while
    /// it shrinks to [`STOW_TO`] and fades; the point is inside the
    /// surface ([`stow_target`]), so the card is never clipped.
    Toward { dx: f32, dy: f32 },
}

/// Where one card is drawn relative to where the layout put it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Horizontal offset, in logical pixels.
    pub dx: i32,
    /// Vertical offset, in logical pixels.
    pub dy: i32,
    /// Opacity, 0 to 255.
    pub alpha: u8,
    /// Size about the card's center, `1.0` at rest.
    pub scale: f32,
    /// Logical rows cut out of the card's height (a capsule still growing):
    /// the card is drawn `trim` shorter, from `dy` down, at its full width.
    pub trim: u32,
    /// With `trim`, the rows at the card's bottom (its padding and corners)
    /// that are kept whole; the cut is just above them.
    pub cap: u32,
}

impl Pose {
    /// At rest: where the layout put it, whole and opaque.
    pub const REST: Pose = Pose {
        dx: 0,
        dy: 0,
        alpha: 255,
        scale: 1.0,
        trim: 0,
        cap: 0,
    };

    /// The pose of a card `away` of the way to its off-stage state: `0.0`
    /// is at rest, `1.0` is fully gone. A spring's overshoot makes `away`
    /// briefly negative, which pushes the card a little past rest (the
    /// opacity stays clamped).
    fn of(style: CardMotion, away: f32, right: bool) -> Pose {
        let alpha = ((1.0 - away.clamp(0.0, 1.0)) * 255.0).round() as u8;
        let side = if right { 1.0 } else { -1.0 };
        let mut pose = Pose {
            alpha,
            ..Pose::REST
        };
        match style {
            CardMotion::Fade => {}
            CardMotion::Slide => pose.dx = (side * SLIDE_PX * away).round() as i32,
            CardMotion::Drop => pose.dy = (-DROP_PX * away).round() as i32,
            CardMotion::Scale => pose.scale = (1.0 - (1.0 - SCALE_FROM) * away).max(0.05),
        }
        pose
    }

    /// The pose of a card `away` of the way back to the capsule it grows
    /// from, which is `short` rows lower than it: its full width, that much
    /// of its height cut away, fading in. A bottom-anchored stack holds the
    /// bottom edge, so the card's top starts that far down.
    fn grow(short: u32, cap: u32, bottom: bool, away: f32) -> Pose {
        let away = away.clamp(0.0, 1.0);
        let trim = (short as f32 * away).round() as u32;
        Pose {
            dy: if bottom { trim as i32 } else { 0 },
            alpha: ((1.0 - away) * 255.0).round() as u8,
            trim,
            cap,
            ..Pose::REST
        }
    }

    /// The pose of a card `away` of the way to the point `(dx, dy)` from
    /// its center: it travels there, shrinks to [`STOW_TO`], and fades
    /// late (it stays readable for most of the way, then goes).
    fn toward(dx: f32, dy: f32, away: f32) -> Pose {
        let away = away.clamp(0.0, 1.0);
        Pose {
            dx: (dx * away).round() as i32,
            dy: (dy * away).round() as i32,
            alpha: ((1.0 - away * away) * 255.0).round() as u8,
            scale: (1.0 - (1.0 - STOW_TO) * away).max(0.05),
            ..Pose::REST
        }
    }

    /// Whether this is the pose of a card that has not moved.
    pub fn is_rest(&self) -> bool {
        *self == Pose::REST
    }
}

/// One card whose motion is in flight.
struct Track {
    id: u32,
    /// Where the layout wants the card's top, relative to the anchored
    /// edge.
    e: i32,
    /// How far the card is drawn from `e`, settling to zero.
    off: Settle,
    /// Its entrance, while it runs.
    enter: Option<Enter>,
    picture: Picture,
}

/// Where a card's entrance grows from.
#[derive(Debug, Clone, Copy)]
enum Origin {
    /// The look's `card.enter` style.
    Style,
    /// A point in the surface, as an offset from the card's rest center:
    /// the bar's bell ([`Motion::entry_from`]).
    Point(f32, f32),
    /// The capsule this card was, `from` logical pixels high: the card
    /// keeps its width and unfolds downward (or upward, under a bottom
    /// anchor) from that height.
    Grow { from: u32 },
}

/// An entrance in flight.
#[derive(Debug, Clone, Copy)]
struct Enter {
    start: Instant,
    from: Origin,
}

/// A card leaving.
struct Ghost {
    id: u32,
    /// Where its top was drawn when it left, relative to the anchored
    /// edge.
    e: i32,
    start: Instant,
    /// How far gone it already was (it closed mid-enter): the exit
    /// continues from there.
    away0: f32,
    away: Away,
    picture: Picture,
}

/// A card rasterized into a layer, and what it was rasterized with.
struct Picture {
    /// The card with its origin at the layer's corner.
    local: Card,
    /// The layer's corner in the stack's coordinates.
    origin: (u32, u32),
    /// The layer's size in logical pixels: the card and its shadow's room.
    /// The layer itself is this size at the scale it is drawn at.
    size: (u32, u32),
    layer: Layer,
    /// The button the layer was painted with hovered, if any.
    painted_hover: Option<Part>,
    /// Whether the layer must be painted again before it is composited.
    stale: bool,
}

/// A layer's size in device pixels for a `size` in logical ones. A card is
/// placed by the position and the length each mapped on their own (see
/// [`dev`](super::dev)), so its far edge can lie a pixel past the mapped
/// size: the layer keeps one more, which a shadow's faint tail clears.
fn layer_dims(dev: Dev, (width, height): (u32, u32)) -> (u32, u32) {
    if dev.is_unit() {
        (width, height)
    } else {
        (
            dev.len(width).saturating_add(1),
            dev.len(height).saturating_add(1),
        )
    }
}

impl Picture {
    /// Shapes the picture for `card` as `stack` lays it out: the layer
    /// sized to the card and its shadow's room, the card translated to the
    /// layer's corner, and the layer due a repaint. Called when the card
    /// first moves and again when a new layout changes its place or its
    /// size (a replace can add a line). False when the card is too large
    /// to move.
    fn refit(&mut self, card: &Card, stack: &Stack, scale: Scale) -> bool {
        let pad = stack.pad;
        let (Some(width), Some(height)) = (
            card.rect
                .width
                .checked_add(pad.left)
                .and_then(|w| w.checked_add(pad.right)),
            card.rect
                .height
                .checked_add(pad.top)
                .and_then(|h| h.checked_add(pad.bottom)),
        ) else {
            return false;
        };
        self.size = (width, height);
        let (device_w, device_h) = layer_dims(Dev::new(scale), self.size);
        if !self.layer.begin(device_w, device_h) {
            return false;
        }
        self.origin = (
            card.rect.x.saturating_sub(pad.left),
            card.rect.y.saturating_sub(pad.top),
        );
        self.local = card.translated(self.origin.0, self.origin.1);
        self.painted_hover = None;
        self.stale = true;
        true
    }
}

/// The motion state of one stack: what is in flight and the layers it is
/// drawn through. Empty (and holding no memory) whenever nothing moves.
pub struct Motion {
    timing: Timing,
    exit_timing: Timing,
    enter: CardMotion,
    exit: CardMotion,
    bottom: bool,
    right: bool,
    tracks: Vec<Track>,
    ghosts: Vec<Ghost>,
    /// Layers not in use, kept while something moves.
    pool: Vec<Layer>,
    /// The surface height the current motion needs.
    hold: u32,
    /// Stowed cards whose flight ended since the popup last drained them:
    /// the bell's receipt. A flight cut short (a scale change, a reset, a
    /// ghost evicted from a burst) still lands here, so the flash is never
    /// lost, only the picture.
    landed: Vec<u32>,
    /// The height of the surface the cards are drawn on, `0` until the
    /// popup says ([`fit`](Self::fit)): a card settling stops at the
    /// surface's edge instead of springing past it.
    surface: u32,
    /// The scale the layers are drawn and composited at.
    scale: Scale,
    /// Where the bar's bell is, in the surface's logical pixels (top-left
    /// origin): a stowed card heads for it. `None` while the bar has not
    /// said, or the bell is not where the stack can reach it.
    bell: Option<(f32, f32)>,
    /// The cards' corner radius in logical pixels ([`Motion::set_corner`]):
    /// how many rows of a growing card's bottom are kept whole.
    corner: u32,
}

impl Motion {
    /// The motion `tokens` ask for on a stack anchored at `anchor`.
    pub fn new(tokens: &MotionTokens, anchor: Anchor) -> Self {
        let timing = tokens.timing();
        Self {
            timing,
            exit_timing: timing.without_overshoot(),
            enter: tokens.enter,
            exit: tokens.exit,
            bottom: matches!(anchor, Anchor::BottomLeft | Anchor::BottomRight),
            right: matches!(anchor, Anchor::TopRight | Anchor::BottomRight),
            tracks: Vec::new(),
            ghosts: Vec::new(),
            pool: Vec::new(),
            hold: 0,
            landed: Vec::new(),
            surface: 0,
            scale: Scale::Integer(1),
            bell: None,
            corner: 0,
        }
    }

    /// Where the bar's bell is, in the surface's logical pixels: a card
    /// stowed from now on heads for it. `None` stows by gliding up.
    /// Cards already leaving keep their course.
    pub fn set_bell(&mut self, bell: Option<(f32, f32)>) {
        self.bell = bell;
    }

    /// The corner radius cards are drawn with, for a capsule that grows
    /// from now on.
    pub fn set_corner(&mut self, radius: u32) {
        self.corner = radius;
    }

    /// The scale cards are drawn at, as a mapper from logical pixels.
    pub fn dev(&self) -> Dev {
        Dev::new(self.scale)
    }

    /// Draws at `scale` from now on. A different scale repaints every
    /// moving card's layer at its new size on the next
    /// [`paint_layers`](Self::paint_layers); the same scale changes
    /// nothing. A leaving card is not repainted (the notification it
    /// pictured is gone, and so is what it was painted with): it vanishes,
    /// as does a card whose layer is too large at the new scale, which
    /// snaps to its place instead of moving.
    pub fn set_scale(&mut self, scale: Scale) {
        if self.scale == scale {
            return;
        }
        self.scale = scale;
        self.land_ghosts();
        let dev = self.dev();
        let fits = |picture: &mut Picture| {
            let (width, height) = layer_dims(dev, picture.size);
            picture.painted_hover = None;
            picture.stale = true;
            picture.layer.begin(width, height)
        };
        self.tracks.retain_mut(|track| fits(&mut track.picture));
    }

    /// Tells the motion how tall the surface it draws on is. A spring
    /// overshoots its target; toward the edge the stack is anchored to
    /// there is no surface left to overshoot into, so a card is held at
    /// the edge there (the far side has the room `hold` reserves).
    pub fn fit(&mut self, surface: u32) {
        self.surface = surface;
    }

    /// Whether the look moves anything at all. When false, every other
    /// method is a no-op and nothing was ever allocated.
    pub fn enabled(&self) -> bool {
        self.timing.active()
    }

    /// Whether something is in flight: the popup keeps asking for frames
    /// while this holds, and stops the moment it does not.
    pub fn active(&self) -> bool {
        !self.tracks.is_empty() || !self.ghosts.is_empty()
    }

    /// The surface height the motion in flight needs, `0` at rest. The
    /// popup makes the surface at least this tall while [`active`](Self::active).
    pub fn hold(&self) -> u32 {
        if self.active() { self.hold } else { 0 }
    }

    /// Whether the stack is anchored to the bottom edge.
    pub fn bottom(&self) -> bool {
        self.bottom
    }

    /// Drops everything in flight and every pooled layer: the motion
    /// snaps. For a surface that went away, a re-theme, a new anchor.
    /// Stowed cards keep their receipt: they were put away even though
    /// their picture goes.
    pub fn reset(&mut self) {
        self.land_ghosts();
        self.tracks.clear();
        self.pool.clear();
        self.hold = 0;
        self.surface = 0;
    }

    /// Ends every leaving card's flight, reporting the stowed ones as
    /// landed: the picture goes, the receipt stays.
    fn land_ghosts(&mut self) {
        self.landed.extend(
            self.ghosts
                .iter()
                .filter(|ghost| matches!(ghost.away, Away::Toward { .. }))
                .map(|ghost| ghost.id),
        );
        self.ghosts.clear();
    }

    /// The stowed cards that landed since the popup last drained them.
    /// The popup sends one receipt each.
    pub fn landed(&self) -> &[u32] {
        &self.landed
    }

    /// Clears what [`landed`](Self::landed) listed.
    pub fn clear_landed(&mut self) {
        self.landed.clear();
    }

    /// A card's top relative to the anchored edge.
    fn edge(&self, rect_y: u32, stack_height: u32) -> i32 {
        let y = i32::try_from(rect_y).unwrap_or(i32::MAX);
        if self.bottom {
            y.saturating_sub(i32::try_from(stack_height).unwrap_or(i32::MAX))
        } else {
            y
        }
    }

    /// A layer sized for `card` and its shadow's room, from the pool.
    /// `None` when the card is too large to move (it then snaps).
    fn picture(&mut self, card: &Card, stack: &Stack) -> Option<Picture> {
        let layer = self.pool.pop().unwrap_or_default();
        let mut picture = Picture {
            local: card.clone(),
            origin: (0, 0),
            size: (0, 0),
            layer,
            painted_hover: None,
            stale: true,
        };
        picture.refit(card, stack, self.scale).then_some(picture)
    }

    /// Takes the layer back into the pool, capped so a burst does not
    /// leave a pile of large buffers behind.
    fn recycle(&mut self, picture: Picture) {
        if self.pool.len() < MAX_GHOSTS + 8 {
            self.pool.push(picture.layer);
        }
    }

    /// Notes that the layout changed from `old` to `new` at `now`: new
    /// cards enter, cards that left become ghosts, cards that moved settle
    /// from where they are seen. Allocates (clones, layers): this runs on
    /// a content change, never per frame.
    pub fn retarget(&mut self, old: &Stack, new: &Stack, now: Instant) {
        self.retarget_exits(old, new, now, &[], None);
    }

    /// The offset from `card`'s rest center to the point it grows out of:
    /// the bell's point held inside `stack`'s surface, the mirror of
    /// [`stow_target`]. Both ends are in the stack's own coordinates, so
    /// the vector is the same at either anchor and at every scale.
    fn entry_from(&self, card: &Card, stack: &Stack, bell: (f32, f32)) -> Option<(f32, f32)> {
        let width = card.rect.width as f32;
        let height = card.rect.height as f32;
        if width <= 0.0 || height <= 0.0 || stack.width == 0 || stack.height == 0 {
            return None;
        }
        let (x, y) = stow_target(
            bell,
            (width, height),
            (stack.width as f32, stack.height as f32),
        );
        Some((
            x - (card.rect.x as f32 + width / 2.0),
            y - (card.rect.y as f32 + height / 2.0),
        ))
    }

    /// [`Motion::retarget`], with `exits` naming a leaving card's own exit
    /// where it is not the look's (`card.exit`): why it left decides how it
    /// goes ([`exit_for`]). A card not named leaves the look's way.
    /// `entry_bell` is where a new card grows from, in the new stack's
    /// logical pixels: the point an expired card is stowed to
    /// ([`stow_target`]); `None` runs the look's enter style.
    pub fn retarget_exits(
        &mut self,
        old: &Stack,
        new: &Stack,
        now: Instant,
        exits: &[(u32, Exit)],
        entry_bell: Option<(f32, f32)>,
    ) {
        if !self.enabled() {
            return;
        }
        // Landings are bounded by the ghost cap between two drains; making
        // room here (a content change) keeps a landing from allocating.
        if self.landed.capacity() < MAX_GHOSTS {
            self.landed.reserve(MAX_GHOSTS);
        }
        let tracks = std::mem::take(&mut self.tracks);
        let mut previous: Vec<Option<Track>> = tracks.into_iter().map(Some).collect();
        // Pills caught still arriving by their result: how far from at rest
        // each was, so its ghost fades from what was on screen.
        let mut arriving: Vec<(u32, f32)> = Vec::new();
        for card in &new.cards {
            let e = self.edge(card.rect.y, new.height);
            let before = old.cards.iter().find(|before| before.id == card.id);
            // A capsule becoming its full card grows out of the pill's
            // height on the existing layer path, with the pill's ghost
            // fading under it.
            let grow = before
                .filter(|before| before.capsule.is_some() && card.capsule.is_none())
                .map(|before| before.rect.height);
            // A card becoming a capsule is a new shape, not a card that
            // moved: it snaps, with whatever was still in flight for it.
            let snap = grow.is_none()
                && before.is_some_and(|before| before.capsule.is_some() != card.capsule.is_some());
            if snap {
                self.drop_ghosts(card.id);
            }
            let existing = previous
                .iter_mut()
                .find(|track| track.as_ref().is_some_and(|track| track.id == card.id))
                .and_then(Option::take);
            let track = match existing {
                Some(track) if snap => {
                    self.recycle(track.picture);
                    None
                }
                Some(mut track) => {
                    // Continue from what is on screen, not from where the
                    // card was headed.
                    let seen = track.e as f32 + track.off.value(&self.timing, now);
                    let running = track
                        .enter
                        .filter(|enter| !self.timing.settled(enter.start, now));
                    let growing = grow.is_some()
                        || running.is_some_and(|enter| matches!(enter.from, Origin::Grow { .. }));
                    // A growing card holds its anchored edge, which under a
                    // bottom anchor is its bottom: a height change is not a
                    // move there.
                    let held = if growing {
                        self.held(track.picture.local.rect.height, card.rect.height)
                    } else {
                        0
                    };
                    track.e = e;
                    track.off = Settle::new(seen - e as f32 + held as f32, now);
                    if let Some(from) = grow {
                        if let Some(enter) = running {
                            let away = 1.0 - self.timing.eased(enter.start, now);
                            arriving.push((card.id, away.clamp(0.0, 1.0)));
                        }
                        track.enter = Some(Enter {
                            start: now,
                            from: Origin::Grow { from },
                        });
                    }
                    if track.picture.refit(card, new, self.scale) {
                        Some(track)
                    } else {
                        // Grew too large to move: it snaps.
                        self.recycle(track.picture);
                        None
                    }
                }
                None => match before {
                    Some(before) => {
                        let from = self.edge(before.rect.y, old.height);
                        let off = match grow {
                            Some(_) => from - e + self.held(before.rect.height, card.rect.height),
                            None => from - e,
                        };
                        if grow.is_some() || (off != 0 && !snap) {
                            self.picture(card, new).map(|picture| Track {
                                id: card.id,
                                e,
                                off: Settle::new(off as f32, now),
                                enter: grow.map(|from| Enter {
                                    start: now,
                                    from: Origin::Grow { from },
                                }),
                                picture,
                            })
                        } else {
                            None
                        }
                    }
                    None => {
                        let from = entry_bell.and_then(|bell| self.entry_from(card, new, bell));
                        self.picture(card, new).map(|picture| Track {
                            id: card.id,
                            e,
                            off: Settle::new(0.0, now),
                            enter: Some(Enter {
                                start: now,
                                from: from.map_or(Origin::Style, |(dx, dy)| Origin::Point(dx, dy)),
                            }),
                            picture,
                        })
                    }
                },
            };
            if let Some(track) = track {
                self.tracks.push(track);
            }
        }
        // What was in flight or on screen and is no longer in the stack
        // leaves. A capsule whose card replaced it is still live: its ghost
        // fades under the card that is growing out of its place.
        for before in &old.cards {
            let after = new.cards.iter().find(|card| card.id == before.id);
            let morph =
                before.capsule.is_some() && after.is_some_and(|card| card.capsule.is_none());
            if after.is_some() && !morph {
                continue;
            }
            let track = if morph {
                None
            } else {
                previous
                    .iter_mut()
                    .find(|track| track.as_ref().is_some_and(|track| track.id == before.id))
                    .and_then(Option::take)
            };
            let (e, away0) = match &track {
                Some(track) => {
                    let e = track.e as f32 + track.off.value(&self.timing, now);
                    let away = track
                        .enter
                        .map_or(0.0, |enter| 1.0 - self.timing.eased(enter.start, now));
                    (e.round() as i32, away.clamp(0.0, 1.0))
                }
                None => {
                    let away = arriving
                        .iter()
                        .find(|(id, _)| morph && *id == before.id)
                        .map_or(0.0, |(_, away)| *away);
                    (self.edge(before.rect.y, old.height), away)
                }
            };
            let picture = match track {
                Some(track) => Some(track.picture),
                None => self.picture(before, old),
            };
            if let Some(picture) = picture {
                if self.ghosts.len() >= MAX_GHOSTS {
                    let oldest = self.ghosts.remove(0);
                    if matches!(oldest.away, Away::Toward { .. }) {
                        self.landed.push(oldest.id);
                    }
                    self.recycle(oldest.picture);
                }
                let exit = exits
                    .iter()
                    .rev()
                    .find(|(id, _)| *id == before.id)
                    .map_or(Exit::Style(self.exit), |(_, exit)| *exit);
                let away = if morph {
                    // The card that replaced it carries the growth; the
                    // pill just gives up its pixels.
                    Away::Style(CardMotion::Fade)
                } else {
                    match (exit, self.bell) {
                        (Exit::Style(style), _) => Away::Style(style),
                        (Exit::Stow, None) => Away::Style(CardMotion::Drop),
                        (Exit::Stow, Some(bell)) => {
                            // From the card's center where it was drawn:
                            // its top is `e` from the anchored edge.
                            let rect = &before.rect;
                            let height = self.surface.max(old.height) as f32;
                            let top = if self.bottom {
                                e as f32 + height
                            } else {
                                e as f32
                            };
                            let cx = rect.x as f32 + rect.width as f32 / 2.0;
                            let cy = top + rect.height as f32 / 2.0;
                            let (tx, ty) = stow_target(
                                bell,
                                (rect.width as f32, rect.height as f32),
                                (old.width as f32, height),
                            );
                            Away::Toward {
                                dx: tx - cx,
                                dy: ty - cy,
                            }
                        }
                    }
                };
                self.ghosts.push(Ghost {
                    id: before.id,
                    e,
                    start: now,
                    away0,
                    away,
                    picture,
                });
            }
        }
        for track in previous.into_iter().flatten() {
            self.recycle(track.picture);
        }
        self.hold = self.hold.max(self.reach(old, new));
        self.release();
    }

    /// What a growing card's offset gains when its height goes from `was`
    /// to `now`: under a bottom anchor its bottom edge is what holds, so the
    /// change in height is taken out of its top's move.
    fn held(&self, was: u32, now: u32) -> i32 {
        if self.bottom {
            i32::try_from(i64::from(was) - i64::from(now)).unwrap_or(0)
        } else {
            0
        }
    }

    /// Drops the ghosts of a card that is still live (the pill fading under
    /// a growth that was called off).
    fn drop_ghosts(&mut self, id: u32) {
        while let Some(index) = self.ghosts.iter().position(|ghost| ghost.id == id) {
            let ghost = self.ghosts.remove(index);
            self.recycle(ghost.picture);
        }
    }

    /// With nothing in flight, lets go of the pooled layers and the held
    /// height: an idle stack holds no motion memory.
    fn release(&mut self) {
        if !self.active() {
            self.pool.clear();
            self.pool.shrink_to_fit();
            self.hold = 0;
        }
    }

    /// The surface height every card in flight needs at either end of its
    /// travel, with the spring's overshoot.
    fn reach(&self, old: &Stack, new: &Stack) -> u32 {
        let mut need = i64::from(old.height.max(new.height));
        let pad = new.pad;
        let mut take = |e: f32, height: u32, slack: f32| {
            let e = i64::from(e.round() as i32);
            let slack = i64::from(slack.round() as i32);
            let needed = if self.bottom {
                i64::from(pad.top) - e
            } else {
                e + i64::from(height) + i64::from(pad.bottom)
            };
            need = need.max(needed + slack);
        };
        for track in &self.tracks {
            let height = track.picture.local.rect.height;
            let travel = track.off.from();
            let slack = travel.abs() * OVERSHOOT;
            take(track.e as f32, height, slack);
            take(track.e as f32 + travel, height, slack);
        }
        for ghost in &self.ghosts {
            take(ghost.e as f32, ghost.picture.local.rect.height, 0.0);
        }
        u32::try_from(need.clamp(0, i64::from(u32::MAX))).unwrap_or(u32::MAX)
    }
}

impl Motion {
    /// The exit style of every leaving card, oldest first: for tests.
    #[cfg(test)]
    pub(crate) fn ghost_styles(&self) -> Vec<Away> {
        self.ghosts.iter().map(|ghost| ghost.away).collect()
    }

    /// Drops what has landed at `now` and returns its layers to the pool.
    /// When nothing is left, the pool and the held height go too: an idle
    /// stack holds no motion memory. Returns whether anything landed.
    pub fn settle(&mut self, now: Instant) -> bool {
        let in_flight = self.tracks.len() + self.ghosts.len();
        let timing = self.timing;
        let exit_timing = self.exit_timing;
        let mut index = 0;
        while index < self.tracks.len() {
            let track = &self.tracks[index];
            let entering = track
                .enter
                .is_some_and(|enter| !timing.settled(enter.start, now));
            if entering || !track.off.settled(&timing, now) {
                index += 1;
            } else {
                let track = self.tracks.remove(index);
                self.recycle(track.picture);
            }
        }
        let mut index = 0;
        while index < self.ghosts.len() {
            if exit_timing.settled(self.ghosts[index].start, now) {
                let ghost = self.ghosts.remove(index);
                if matches!(ghost.away, Away::Toward { .. }) {
                    self.landed.push(ghost.id);
                }
                self.recycle(ghost.picture);
            } else {
                index += 1;
            }
        }
        self.release();
        self.tracks.len() + self.ghosts.len() != in_flight
    }

    /// How a card in flight is drawn at `now`, or `None` for a card at
    /// rest (it paints through the static path).
    pub fn pose(&self, id: u32, now: Instant) -> Option<Pose> {
        let track = self.tracks.iter().find(|track| track.id == id)?;
        let mut pose = match track.enter {
            Some(enter) if !self.timing.settled(enter.start, now) => {
                let away = 1.0 - self.timing.eased(enter.start, now);
                match enter.from {
                    // The mirror of a stow: it grows out of the bell and
                    // fades in.
                    Origin::Point(dx, dy) => Pose::toward(dx, dy, away),
                    // A capsule's full card unfolds from the pill's height.
                    Origin::Grow { from } => {
                        let short = track.picture.local.rect.height.saturating_sub(from);
                        // The bottom padding, or the corners if rounder:
                        // never more than half the pill.
                        let cap = self.corner.max(PAD).min(from / 2);
                        Pose::grow(short, cap, self.bottom, away)
                    }
                    Origin::Style => Pose::of(self.enter, away, self.right),
                }
            }
            _ => Pose::REST,
        };
        let off = track.off.value(&self.timing, now).round() as i32;
        pose.dy = pose.dy.saturating_add(self.keep_on_surface(track, off));
        Some(pose)
    }

    /// `off` limited so the card, at its target plus `off`, stays on the
    /// surface. Only a spring's overshoot toward the anchored edge ever
    /// reaches the limit: a card never travels farther than the surface
    /// held for it.
    fn keep_on_surface(&self, track: &Track, off: i32) -> i32 {
        if self.surface == 0 {
            return off;
        }
        let surface = i64::from(self.surface);
        let top = if self.bottom {
            surface + i64::from(track.e)
        } else {
            i64::from(track.e)
        };
        let height = i64::from(track.picture.local.rect.height);
        let (lowest, highest) = (-top, surface - top - height);
        if lowest > highest {
            return off;
        }
        i64::from(off).clamp(lowest, highest) as i32
    }

    /// Whether `id` is drawn through a layer this frame.
    pub fn moving(&self, id: u32) -> bool {
        self.tracks.iter().any(|track| track.id == id)
    }

    /// Paints every layer that is stale or was painted with a different
    /// hover through `paint`, which receives the card (at the layer's
    /// origin), the layer to clear and paint into, the hovered button or
    /// close of this card, and the mapper from the layer's logical pixels to its
    /// device ones. Allocates nothing itself.
    pub fn paint_layers(
        &mut self,
        hover: Hover,
        mut paint: impl FnMut(&Card, &mut Layer, Option<Part>, Dev),
    ) {
        let scale = self.scale;
        let hovered = |id: u32| part_of(hover, id);
        let pictures = self
            .tracks
            .iter_mut()
            .map(|track| (&mut track.picture, hovered(track.id)))
            .chain(
                self.ghosts
                    .iter_mut()
                    .map(|ghost| (&mut ghost.picture, None)),
            );
        for (picture, button) in pictures {
            if !picture.stale && picture.painted_hover == button {
                continue;
            }
            let (width, height) = layer_dims(Dev::new(scale), picture.size);
            if !picture.layer.begin(width, height) {
                continue;
            }
            let dev = Dev::new(scale).from_origin(picture.origin.0, picture.origin.1);
            paint(&picture.local, &mut picture.layer, button, dev);
            picture.painted_hover = button;
            picture.stale = false;
        }
    }

    /// Composites the leaving cards, then the moving ones, onto `canvas`
    /// at `now`; `stack_height` is the layout's height in logical pixels.
    /// The static cards were painted before this.
    pub fn compose(&self, canvas: &mut Canvas<'_>, stack_height: u32, now: Instant) {
        let surface = canvas.height();
        for ghost in &self.ghosts {
            let leaving = if self.exit_timing.settled(ghost.start, now) {
                1.0
            } else {
                ghost.away0 + (1.0 - ghost.away0) * self.exit_timing.eased(ghost.start, now)
            };
            let pose = match ghost.away {
                Away::Style(style) => Pose::of(style, leaving, self.right),
                Away::Toward { dx, dy } => Pose::toward(dx, dy, leaving),
            };
            blit(
                canvas,
                self.dev(),
                &ghost.picture,
                &pose,
                self.layer_top(ghost.e, &ghost.picture, surface, stack_height),
            );
        }
        for track in &self.tracks {
            let Some(pose) = self.pose(track.id, now) else {
                continue;
            };
            blit(
                canvas,
                self.dev(),
                &track.picture,
                &pose,
                self.layer_top(track.e, &track.picture, surface, stack_height),
            );
        }
    }

    /// Where a picture's layer top lies, in device pixels, on a surface
    /// `surface` device pixels tall, for a card whose top is `e` logical
    /// pixels from the anchored edge: the card's own top less the shadow
    /// room above it.
    ///
    /// A bottom-anchored stack is drawn as the stack of `stack_height` that
    /// it is, in whole device rows from the surface's bottom edge: the
    /// held height above it (which comes and goes as cards move) moves
    /// nothing inside it, so a card lands on the pixels it was moving
    /// through to the pixel.
    fn layer_top(&self, e: i32, picture: &Picture, surface: u32, stack_height: u32) -> i32 {
        let scale = self.scale;
        let room = i64::from(picture.local.rect.y);
        let top = if self.bottom {
            let stack = i64::from(stack_height);
            i64::from(surface) - scale.to_device(stack)
                + scale.to_device(stack + i64::from(e) - room)
        } else {
            scale.to_device(i64::from(e) - room)
        };
        i32::try_from(top.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0)
    }

    /// How far a static card lies below its layout coordinates on a
    /// surface `surface` pixels tall: the held height a bottom-anchored
    /// surface has over the layout's own.
    pub fn shift(&self, surface: u32, stack_height: u32) -> u32 {
        if self.bottom {
            surface.saturating_sub(stack_height)
        } else {
            0
        }
    }

    /// Maps a pointer position on the surface to the layout coordinates of
    /// the card `card` is drawn as, undoing its pose (and a bottom
    /// anchor's held height), so the layout's own rectangles and buttons
    /// hit-test the card where it is seen. A card at rest only loses the
    /// shift.
    pub fn unproject(&self, card: &Card, px: i64, py: i64, shift: u32, now: Instant) -> (i64, i64) {
        let py = py - i64::from(shift);
        let Some(pose) = self.pose(card.id, now) else {
            return (px, py);
        };
        let rect = card.rect;
        let (cx, cy) = (
            i64::from(rect.x) + i64::from(rect.width) / 2,
            i64::from(rect.y) + i64::from(rect.height) / 2,
        );
        let scale = f64::from(pose.scale).max(0.05);
        let unscale =
            |p: i64, c: i64, d: i32| c + (((p - i64::from(d) - c) as f64) / scale).round() as i64;
        let (x, mut y) = (unscale(px, cx, pose.dx), unscale(py, cy, pose.dy));
        // Below a growth's cut, what is seen is the card's bottom rows.
        let cut = i64::from(rect.y)
            + i64::from(
                rect.height
                    .saturating_sub(pose.trim.saturating_add(pose.cap)),
            );
        if pose.trim > 0 && y >= cut {
            y += i64::from(pose.trim);
        }
        (x, y)
    }

    /// Appends to `out` the rectangles `card`'s shape covers on the
    /// surface at `now`, clipped to `surface` (width, height), for the
    /// input region: the pose applied to the card's rounded outline
    /// (`radius`, scaled with the card), plus a bottom anchor's shift.
    /// Appends nothing when none of it is on the surface. No allocation
    /// once `out` has its capacity.
    pub fn push_input_rects(
        &self,
        card: &Card,
        radius: u32,
        shift: u32,
        surface: (u32, u32),
        now: Instant,
        out: &mut Vec<region::Rect>,
    ) {
        let rect = card.rect;
        let pose = self.pose(card.id, now).unwrap_or(Pose::REST);
        let scale = f64::from(pose.scale).max(0.05);
        let height = rect.height.saturating_sub(pose.trim);
        let (w, h) = (
            (f64::from(rect.width) * scale).round() as i64,
            (f64::from(height) * scale).round() as i64,
        );
        let x = i64::from(rect.x) + i64::from(pose.dx) + (i64::from(rect.width) - w) / 2;
        let y =
            i64::from(rect.y) + i64::from(pose.dy) + i64::from(shift) + (i64::from(height) - h) / 2;
        let radius = (f64::from(radius) * scale).round() as u32;
        let start = out.len();
        region::push_input_rects(
            u32::try_from(w).unwrap_or(0),
            u32::try_from(h).unwrap_or(0),
            radius,
            out,
        );
        // Move each row to where the card is seen and clip it to the
        // surface, in place, dropping the rows that fall outside.
        let mut kept = start;
        for read in start..out.len() {
            let row = out[read];
            let x0 = (x + i64::from(row.x)).max(0);
            let y0 = (y + i64::from(row.y)).max(0);
            let x1 = (x + i64::from(row.x) + i64::from(row.width)).min(i64::from(surface.0));
            let y1 = (y + i64::from(row.y) + i64::from(row.height)).min(i64::from(surface.1));
            if x0 < x1 && y0 < y1 {
                out[kept] = region::Rect {
                    x: x0 as u32,
                    y: y0 as u32,
                    width: (x1 - x0) as u32,
                    height: (y1 - y0) as u32,
                };
                kept += 1;
            }
        }
        out.truncate(kept);
    }
}

/// Composites `picture` at its pose, its layer's top at `top` (device
/// pixels, before the pose's own vertical offset). The pose's offsets are
/// logical pixels and are mapped here; the layer is already in device
/// pixels.
fn blit(canvas: &mut Canvas<'_>, dev: Dev, picture: &Picture, pose: &Pose, top: i32) {
    let device = |logical: i64| {
        i32::try_from(
            dev.scale()
                .to_device(logical)
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)),
        )
        .unwrap_or(0)
    };
    let left = device(i64::from(picture.origin.0)).saturating_add(device(i64::from(pose.dx)));
    let top = top.saturating_add(device(i64::from(pose.dy)));
    let layer = &picture.layer;
    if pose.trim == 0 {
        layer.composite(canvas, left, top, pose.scale, pose.alpha);
        return;
    }
    // A growing card: the layer with a band cut out above its bottom rows,
    // which close up under what is left (never scaled).
    let rect = picture.local.rect;
    let resume = rect.y + rect.height.saturating_sub(pose.cap);
    let split = resume.saturating_sub(pose.trim);
    let row = |logical: u32| u32::try_from(device(i64::from(logical))).unwrap_or(0);
    let (split, resume) = (row(split), row(resume));
    let cut = i32::try_from(resume.saturating_sub(split)).unwrap_or(0);
    layer.composite_rows(canvas, left, top, 0..split, pose.alpha);
    layer.composite_rows(
        canvas,
        left,
        top.saturating_sub(cut),
        resume..layer.height(),
        pose.alpha,
    );
}

#[cfg(test)]
mod tests;
