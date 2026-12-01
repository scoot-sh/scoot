//! The bar's shape (`[bar] shape`) and its module chrome (`[bar] chrome`).
//!
//! **Shape.** `span` (the default) is one fill across the surface, as the
//! bar always was. `islands` keeps the surface full width but transparent,
//! and gives each section that shows something its own capsule: its fill,
//! corners, shadow, padding and (with a look's state ladder) the hairline
//! and lit top edge every floating surface carries. `island` packs every
//! section into one capsule as wide as its content, centered on the bar;
//! the sections run left, center, right inside it, [`SECTION_GAP`] apart,
//! so "center" is the middle of the run, not of the output. The surface,
//! its margins and its exclusive zone are the same in every shape: only
//! what is painted, and the input region, follow the capsules.
//!
//! **Chrome.** `none` (the default) draws nothing around modules. `chips`
//! puts each module on its own capsule: the state ladder's `hover` step
//! over the bar's fill (`selected` under the pointer), [`CHIP_INSET`] in
//! from the bar's top and bottom, its corners concentric with the bar's.
//! `separators` draws the separator line in the ladder's hairline instead
//! of `dim`, 1 px unless `bar.separator` asks for more. Both keep their
//! gaps open: chips at least [`CHIP_GAP`] apart, separators at least as
//! far apart as the line is wide.
//!
//! Everything here is a few rectangles a frame: no table, no allocation.

use scootui::color::Color;
use scootui::paint::Canvas;
use scootui::region::Rect;
use scootui::theme::{StateColors, Theme, Tint};

use crate::density::Scale;
use crate::paint::Span;

use super::device;

#[cfg(test)]
#[path = "shape_tests.rs"]
mod tests;

/// The bar's outline: one fill, a capsule per section, or one capsule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BarShape {
    /// One fill across the whole surface (the default, as before).
    #[default]
    Span,
    /// A capsule per section that shows something, transparent between.
    Islands,
    /// One capsule as wide as every section's content, centered.
    Island,
}

impl BarShape {
    /// The names `[bar] shape` takes, in the order the docs list them.
    pub const NAMES: [&'static str; 3] = ["span", "islands", "island"];

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "span" => Some(Self::Span),
            "islands" => Some(Self::Islands),
            "island" => Some(Self::Island),
            _ => None,
        }
    }
}

/// What each module carries around it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Chrome {
    /// Nothing (the default, as before).
    #[default]
    None,
    /// A capsule under each module, in the state ladder.
    Chips,
    /// A hairline between neighbouring modules.
    Separators,
}

impl Chrome {
    /// The names `[bar] chrome` takes, in the order the docs list them.
    pub const NAMES: [&'static str; 3] = ["none", "chips", "separators"];

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "none" => Some(Self::None),
            "chips" => Some(Self::Chips),
            "separators" => Some(Self::Separators),
            _ => None,
        }
    }
}

/// The least space between two chips, in logical pixels: half a spacing
/// step (`scootui::surface::STEP`), so neighbouring chips never touch at
/// the default `spacing = 0`. The lab reads the number from this line.
pub const CHIP_GAP: u32 = 4;
/// How far a chip sits in from the bar's top and bottom, in logical pixels
/// (cut back so the chip stays as tall as the text's line).
pub const CHIP_INSET: u32 = 4;
/// The space between two sections inside one `island`, in logical pixels:
/// the desktop's one gap (`scootui::surface::GAP`).
pub const SECTION_GAP: u32 = 12;

/// The space laid out between neighbouring modules, in logical pixels: the
/// configured `spacing`, widened to what the chrome needs to stay visible.
pub fn spacing(spacing: u32, separator: u32, chrome: Chrome) -> u32 {
    match chrome {
        Chrome::None => spacing,
        Chrome::Chips => spacing.max(CHIP_GAP),
        Chrome::Separators => spacing.max(separator.max(1)),
    }
}

/// The separator line's width in logical pixels and its tint: `dim`,
/// `separator` wide (0 draws none), without chrome; the ladder's hairline,
/// at least 1 px, with `chrome = "separators"`. Chips draw no line.
pub fn separator_line(separator: u32, chrome: Chrome, theme: &Theme) -> (u32, Tint) {
    match chrome {
        Chrome::None => (separator, Tint::opaque(theme.dim)),
        Chrome::Separators => (separator.max(1), ladder(theme).hairline),
        Chrome::Chips => (0, Tint::opaque(theme.dim)),
    }
}

/// The state ladder the chrome is drawn in: the look's (`[state]`), else
/// the default steps of the bar's foreground.
pub fn ladder(theme: &Theme) -> StateColors {
    theme
        .state
        .unwrap_or_else(|| StateColors::ladder(theme.foreground))
}

/// A chip's rows `(top, bottom)` on a bar `height` device pixels tall
/// whose text line is `line` tall: [`CHIP_INSET`] in from each edge, cut
/// back so the chip is never shorter than the line.
pub fn chip_rows(height: u32, line: u32, scale: Scale) -> (u32, u32) {
    let room = height.saturating_sub(line) / 2;
    let inset = device(CHIP_INSET, scale).min(room);
    (inset, height - inset)
}

/// Paints a chip under the module `span` (bar-view rows `rows`), its
/// corners `radius` (cut back to what it holds), in `tint` blended over
/// the fill: the module paints over it.
pub fn paint_chip(canvas: &mut Canvas<'_>, span: Span, rows: (u32, u32), radius: u32, tint: Tint) {
    let rect = Rect {
        x: span.x,
        y: rows.0,
        width: span.width,
        height: rows.1.saturating_sub(rows.0),
    };
    canvas.fill_rounded_gradient(rect, radius, tint.color, tint.color, tint.alpha);
}

/// Paints a separator line: `span` across, rows `top .. bottom`, in
/// `tint`. An opaque tint is the plain store the `dim` line always was; a
/// translucent one (the hairline) blends over the fill.
pub fn paint_line(canvas: &mut Canvas<'_>, span: Span, top: u32, bottom: u32, tint: Tint) {
    if tint.alpha == u8::MAX {
        canvas.fill_rect(span, top, bottom, tint.color);
        return;
    }
    let rect = Rect {
        x: span.x,
        y: top,
        width: span.width,
        height: bottom.saturating_sub(top),
    };
    canvas.fill_rounded_gradient(rect, 0, tint.color, tint.color, tint.alpha);
}

/// The state ladder's edges on one capsule, as a popup's frame has them:
/// a hairline `frame` device pixels wide along its outline and one lit row
/// inside the frame's top, faded across the corners. Nothing without a
/// look's state ladder (`theme.state`), exactly as popups.
pub fn paint_ladder_edges(
    canvas: &mut Canvas<'_>,
    theme: &Theme,
    rect: Rect,
    radius: u32,
    frame: u32,
) {
    let Some(state) = theme.state else {
        return;
    };
    canvas.stroke_rounded(
        rect,
        radius,
        frame,
        state.hairline.color,
        state.hairline.alpha,
    );
    let inner = Rect {
        x: rect.x.saturating_add(frame),
        y: rect.y.saturating_add(frame),
        width: rect.width.saturating_sub(frame.saturating_mul(2)),
        height: rect.height.saturating_sub(frame.saturating_mul(2)),
    };
    canvas.edge_light(
        inner,
        scootui::surface::inner_radius(radius, frame),
        state.highlight.color,
        state.highlight.alpha,
    );
}

/// The shadow's tint for `shadow`: the accent for `glow`, black otherwise.
pub fn shadow_tint(shadow: scootui::effects::ShadowStyle, theme: &Theme) -> Color {
    match shadow {
        scootui::effects::ShadowStyle::Glow => theme.accent,
        _ => Color { r: 0, g: 0, b: 0 },
    }
}
