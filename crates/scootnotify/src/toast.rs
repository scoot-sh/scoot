//! A brief, history-free confirmation drawn on its own corner surface.
//!
//! This is not a notification card and never becomes one: nothing is added
//! to the store, nothing enters the center or history, no do-not-disturb
//! gate holds it, and it takes no input (its surface's input region is
//! empty). It is the presentation half only -- one line, a source dot, an
//! optional value bar -- built on the same look tokens as the card
//! (`scootui::surface` padding and wash, the card's fill, ring, radius and
//! shadow) so it reads as kin, and shaped differently (no tile, no header,
//! no meta, no buttons) so it never reads as a notification.
//!
//! Layout runs when a toast arrives, never per frame; [`paint`] replays the
//! stored line and rectangles, and the entrance/exit frames move the same
//! built picture by a few pixels. With `motion = "none"` there are no
//! frames: the toast appears at rest and is gone at the deadline.
//!
//! One surface, one toast: a newer toast retargets the line in place and
//! restarts the deadline, never a stack.

use std::time::{Duration, Instant};

use scoot_ipc::Toast;
use scootui::app_color::app_accent;
use scootui::color::Color;
use scootui::density::Scale;
use scootui::paint::{Canvas, Pad, Shadow};
use scootui::text::{Face, Text};

use crate::look::{CardShape, Look, ShadowStyle};
use crate::view::dev::Dev;
use crate::view::layout::{Metrics, Rect, WASH_ALPHA, ellipsize};
use crate::view::render::{card_shadow, fill_gradient, region};

/// The content pad inside the fill: the shared floating-surface pad.
pub const PAD: u32 = scootui::surface::PAD;
/// The source dot's diameter, logical pixels: a marker, not an app tile.
pub const DOT: u32 = 10;
/// The gap between the dot and the line.
pub const DOT_GAP: u32 = 10;
/// The minimum width, in ems: one em over the bar toast's 13 em floor, so
/// the two read as the same family.
pub const MIN_WIDTH_EM: u32 = 14;
/// The widest a toast grows before the line is ellipsized.
pub const MAX_WIDTH: u32 = 420;
/// The space above the value bar.
pub const VALUE_ABOVE: u32 = 8;
/// The value bar's height.
pub const VALUE_H: u32 = 4;
/// How far the toast slides in from its corner, logical pixels.
pub const SLIDE: u32 = 12;

/// The colors one toast draws with, resolved once at layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub fill: (Color, Color),
    pub ring: Color,
    pub body: Color,
    pub dot: Color,
    pub bar: Color,
    pub track: Color,
    pub wash: Option<Color>,
    pub edge: u8,
    /// The fill's alpha (the look's card opacity).
    pub alpha: u8,
}

/// One laid-out toast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    /// The surface's size, shadow room included.
    pub width: u32,
    pub height: u32,
    /// The shadow's room around the fill.
    pub pad: Pad,
    /// The fill's rectangle, in surface-local logical pixels.
    pub fill: Rect,
    /// The source dot.
    pub dot: Rect,
    /// The one line, already ellipsized, and where its baseline sits.
    pub line: String,
    pub x: i64,
    pub baseline: i64,
    /// The value bar's track, when the toast carries a level.
    pub bar: Option<Rect>,
    /// The filled share of the bar, 0 to 100.
    pub fill_pct: u32,
    pub colors: Colors,
    pub radius: u32,
    /// How long the toast holds.
    pub duration: Duration,
}

/// Lays one toast out: the line ellipsized to fit, a dot at the left, the
/// value bar under it when the toast carries a level, and the shadow room
/// around the fill. `shadow_room` is the look's shadow pad at scale 1
/// ([`shadow_room`]).
pub fn layout(toast: &Toast, look: &Look, text: &Text, shadow_room: Pad) -> Built {
    let em = look.font_size_px.max(1.0);
    let metrics = Metrics::of(text, em);
    let min_width = (MIN_WIDTH_EM as f32 * em).ceil() as u32;
    let natural = text.measure_face(None, &toast.message, em, Face::weight(look.title_weight))
        + PAD * 2
        + DOT
        + DOT_GAP;
    // A large `font-size` (the look allows up to 256 px) can put the 14 em
    // floor above the cap: clamp the floor first instead of asking
    // `clamp` for min > max.
    let width = natural.clamp(min_width.min(MAX_WIDTH), MAX_WIDTH);
    let line_room = width.saturating_sub(PAD * 2 + DOT + DOT_GAP).max(1);
    let line = ellipsize(&toast.message, text, em, line_room);
    let bar = toast.bar().map(|_| Rect {
        x: PAD,
        y: PAD + metrics.line_h + VALUE_ABOVE,
        width: width.saturating_sub(PAD * 2).max(1),
        height: VALUE_H,
    });
    let height = PAD * 2 + metrics.line_h + bar.map_or(0, |bar| VALUE_ABOVE + bar.height);
    let fill = Rect {
        x: shadow_room.left,
        y: shadow_room.top,
        width,
        height,
    };
    let radius = match look.shape {
        CardShape::Rounded => look.card_radius(None).min(height / 2).min(width / 2),
        CardShape::Pill => height / 2,
    };
    let dot = Rect {
        x: fill.x + PAD,
        y: fill.y + PAD + metrics.line_h.saturating_sub(DOT) / 2,
        width: DOT,
        height: DOT,
    };
    let x = i64::from(dot.x + DOT + DOT_GAP);
    let baseline = i64::from(fill.y) + metrics.centered(PAD, metrics.line_h);
    let colors = colors(look, &toast.source, toast.muted);
    Built {
        width: fill.width + shadow_room.left + shadow_room.right,
        height: fill.height + shadow_room.top + shadow_room.bottom,
        pad: shadow_room,
        fill,
        dot,
        line,
        x,
        baseline,
        bar,
        fill_pct: toast.percent(),
        colors,
        radius,
        duration: Duration::from_millis(u64::from(toast.duration_ms.clamp(
            scoot_ipc::TOAST_DURATION_MIN_MS,
            scoot_ipc::TOAST_DURATION_MAX_MS,
        ))),
    }
}

/// The colors from the look, with the source's own accent hue for the dot
/// and the wash (one app color per source, the desktop's color language),
/// falling back to the look's accent for an unknown source.
fn colors(look: &Look, source: &str, muted: bool) -> Colors {
    let surface = look.surface;
    let ink = look.theme.foreground;
    let accent = app_accent(source, surface, ink).unwrap_or(scootui::app_color::Accent::on(
        look.theme.accent,
        ink,
        surface,
    ));
    let fill = look.fill_stops();
    let wash = look.app_accent.then_some(accent.fill);
    let card = crate::view::layout::Inks::of(
        look,
        crate::bus::hints::Urgency::Normal,
        fill,
        fill,
        (wash, WASH_ALPHA),
    );
    Colors {
        fill,
        ring: card.ring,
        body: ink,
        dot: accent.fill,
        bar: if muted { look.theme.dim } else { accent.fill },
        track: look.progress_track(),
        wash,
        edge: card.edge,
        alpha: (look.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
    }
}

/// The shadow's room in logical pixels at scale 1: what the surface pads
/// its fill by. `None` (no shadow) is [`Pad::ZERO`].
pub fn shadow_room(look: &Look) -> Pad {
    card_shadow(look, Dev::new(Scale::Integer(1))).map_or(Pad::ZERO, |shadow| shadow.pad())
}

/// The shadow at `scale`, with its corner table prepared for this toast.
/// Built when a toast opens or the scale changes, never per frame.
pub fn shadow_at(look: &Look, built: &Built, scale: Scale) -> Option<Shadow> {
    let mut shadow = card_shadow(look, Dev::new(scale))?;
    let dev = Dev::new(scale);
    let fill = dev.rect(built.fill);
    shadow.prepare(dev.len(built.radius), [(fill.width, fill.height)]);
    Some(shadow)
}

/// Paints `built` into `canvas`, moved `dy` logical pixels by the
/// entrance/exit motion: the shadow, fill, wash, lit edge, dot, line and
/// value bar, in that order. Allocation-free.
pub fn paint(
    canvas: &mut Canvas<'_>,
    built: &Built,
    look: &Look,
    text: &mut Text,
    shadow: Option<&Shadow>,
    dev: Dev,
) {
    canvas.clear();
    let rect = dev.rect(built.fill);
    if let Some(shadow) = shadow {
        let tint = match look.shadow {
            ShadowStyle::Glow => built.colors.ring,
            _ => Color { r: 0, g: 0, b: 0 },
        };
        shadow.paint(canvas, region(rect), dev.len(built.radius), tint);
    }
    let (inner, inner_radius) = if look.shape == CardShape::Rounded {
        // A hairline ring like the card's: fill the ring color, then inset
        // the fill by one device pixel.
        let inset = dev.thick(1);
        fill_gradient(
            canvas,
            rect,
            dev.len(built.radius),
            (built.colors.ring, built.colors.ring),
            255,
        );
        let inner = Rect {
            x: rect.x.saturating_add(inset),
            y: rect.y.saturating_add(inset),
            width: rect.width.saturating_sub(2 * inset),
            height: rect.height.saturating_sub(2 * inset),
        };
        (inner, dev.len(built.radius).saturating_sub(inset))
    } else {
        (rect, dev.len(built.radius))
    };
    fill_gradient(
        canvas,
        inner,
        inner_radius,
        built.colors.fill,
        built.colors.alpha,
    );
    if let Some(wash) = built.colors.wash {
        let reach = scootui::surface::wash_reach(inner.width);
        canvas.fill_rounded_hfade(region(inner), inner_radius, wash, WASH_ALPHA, reach);
    }
    if built.colors.edge > 0 {
        canvas.edge_light(
            region(inner),
            inner_radius,
            Color {
                r: 255,
                g: 255,
                b: 255,
            },
            built.colors.edge,
        );
    }
    let dot = dev.rect(built.dot);
    fill_gradient(
        canvas,
        dot,
        dot.height / 2,
        (built.colors.dot, built.colors.dot),
        255,
    );
    let clip = scootui::paint::Span {
        x: inner.x,
        width: inner.width,
    };
    text.draw_tracked(
        canvas,
        None,
        &built.line,
        (
            dev.em(look.font_size_px.max(1.0)),
            Face::weight(look.title_weight),
            0.0,
        ),
        dev.x(built.x),
        dev.y(built.baseline),
        built.colors.body,
        clip,
    );
    if let (Some(bar), pct) = (built.bar, built.fill_pct) {
        let bar = dev.rect(bar);
        let radius = bar.height / 2;
        fill_gradient(
            canvas,
            bar,
            radius,
            (built.colors.track, built.colors.track),
            255,
        );
        let filled = bar.width.saturating_mul(pct.min(100)) / 100;
        if filled > 0 {
            let span = Rect {
                width: filled,
                ..bar
            };
            fill_gradient(
                canvas,
                span,
                radius,
                (built.colors.bar, built.colors.bar),
                255,
            );
        }
    }
}

/// Where the one live toast stands: when it arrived and what the deadline
/// is. The surface owns the built picture.
#[derive(Debug)]
pub struct Showing {
    pub opened: Instant,
    pub until: Instant,
    /// The motion's timing: inactive for `motion = "none"`.
    pub timing: scootui::motion::Timing,
    /// The exit started at this instant; the surface closes when it ends.
    pub leaving: Option<Instant>,
}

impl Showing {
    /// How far the surface sits from its rest place at `now`, in logical
    /// pixels toward the inside of the screen: `SLIDE` when the entrance
    /// starts, easing to 0, then back up on the exit. Moving the layer
    /// surface's margin is the slide -- the buffer never redraws for it,
    /// and nothing is ever clipped. Zero without motion.
    pub fn slide(&self, now: Instant) -> u32 {
        let eased = match self.leaving {
            Some(leaving) => self.timing.eased(leaving, now),
            None => 1.0 - self.timing.eased(self.opened, now),
        };
        (SLIDE as f32 * eased.clamp(0.0, 1.0)).round() as u32
    }

    /// Whether frames are still moving it.
    pub fn animating(&self, now: Instant) -> bool {
        match self.leaving {
            Some(leaving) => !self.timing.settled(leaving, now),
            None => !self.timing.settled(self.opened, now),
        }
    }

    /// Whether the exit has finished at `now` (the surface closes).
    pub fn departed(&self, now: Instant) -> bool {
        self.leaving.is_some() && !self.animating(now)
    }
}

pub mod subscribe;
#[cfg(test)]
mod tests;
mod wire;
