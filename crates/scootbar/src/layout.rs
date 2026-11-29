//! Where each module goes along the bar: three sections, `left`, `center`
//! and `right`, each a list of module ids, and the spans they get. Pure.
//!
//! - **Left** modules are packed from the left edge, **right** ones from
//!   the right edge, in the order listed; **center** ones are packed
//!   together, centered on the bar.
//! - A module's width is its measured content plus its padding on both
//!   sides; `spacing` separates neighbours in a section, and a module's own
//!   `margin` adds that much more on each side of it (outside its span, so
//!   what the module paints never covers it). A module that shows nothing
//!   (an empty view, or not ready yet) takes no space at all, padding,
//!   margin and spacing included.
//! - The **edge inset** keeps the ends of the bar clear: the left section
//!   starts, and the right one ends, that far in from the bar's edge, and
//!   the center is centered on what is left. A rounded bar asks for its
//!   corner radius here, so no module's paint reaches a corner.
//! - **When they do not fit**, the left section keeps its place, the right
//!   one gives way to it, and the center one is pushed off center to fit
//!   between them, then cut. Every span is clipped to the bar and none
//!   overlaps another, so one module's redraw can never paint over a
//!   neighbour: the bar clips deliberately, never by overflow (every sum
//!   here saturates).

use std::fmt;

use crate::paint::Span;

#[cfg(test)]
mod tests;

/// Default padding on each side of a module, in logical pixels: one
/// spacing step, the shared compact pad (popups pad by it too).
pub const DEFAULT_PADDING: u32 = scootui::surface::PAD_COMPACT;
/// Default space between neighbouring modules, in logical pixels.
pub const DEFAULT_SPACING: u32 = 0;
/// A `"|"` entry in a `left`/`center`/`right` list: where a separator goes.
/// A section list with none draws a line in every gap, as before; a list
/// with any draws only where a `"|"` stands, between the modules around it
/// (see [`Layout`]). Never a module id: no module is named `"|"`
/// (names take letters, digits, `-` and `_`), so it needs no escaping.
pub const SEPARATOR: &str = "|";
/// Whether `id` is a [`SEPARATOR`] mark rather than a module.
pub fn is_separator(id: &str) -> bool {
    id == SEPARATOR
}
/// The most `--padding`, `--spacing`, a module's `margin` and the
/// separator's width take.
pub const MAX_GAP: u32 = 1024;
/// The most modules a layout holds.
pub const MAX_MODULES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Left,
    Center,
    Right,
}

impl Section {
    pub const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    pub fn flag(self) -> &'static str {
        match self {
            Self::Left => "--left",
            Self::Center => "--center",
            Self::Right => "--right",
        }
    }

    /// The section's name in the config file and the `query` reply:
    /// `left`, `center` or `right`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

/// The layout as configured: module ids per section, and the gaps.
/// Each section list holds module ids in order, with [`SEPARATOR`] (`"|"`)
/// entries marking where a separator goes: `["load", "|", "cpu"]` draws one
/// line, between `load` and `cpu`, while `["load", "cpu"]` draws none once
/// any `"|"` is in that section's list, and every gap when the list has
/// none (as before). A mark needs a module on both sides of it in its own
/// section (see [`check_placement`]); it is not a module (it is never
/// started, takes no space and is not counted in [`MAX_MODULES`]), so an
/// unstarted module beside one never moves a line: the line goes between
/// the modules around it that do show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub left: Vec<&'static str>,
    pub center: Vec<&'static str>,
    pub right: Vec<&'static str>,
    /// Logical pixels on each side of a module's content.
    pub padding: u32,
    /// Logical pixels between neighbouring modules.
    pub spacing: u32,
    /// The width of the line drawn in the gap between neighbours in a
    /// section, in logical pixels; 0 draws none. At most `spacing` (the
    /// config refuses more): the line sits in the gap and never under a
    /// module.
    pub separator: u32,
    /// Extra logical pixels on each side of a module, by id: only the
    /// nonzero ones are listed, so a bar with none has an empty list.
    pub margins: Vec<(&'static str, u32)>,
}

impl Default for Layout {
    /// The clock in the center, when this build has it.
    fn default() -> Self {
        let center = crate::modules::REGISTRY
            .iter()
            .map(|spec| spec.id)
            .filter(|&id| id == "clock")
            .collect();
        Self {
            left: Vec::new(),
            center,
            right: Vec::new(),
            padding: DEFAULT_PADDING,
            spacing: DEFAULT_SPACING,
            separator: 0,
            margins: Vec::new(),
        }
    }
}

impl Layout {
    pub fn section(&self, section: Section) -> &[&'static str] {
        match section {
            Section::Left => &self.left,
            Section::Center => &self.center,
            Section::Right => &self.right,
        }
    }

    /// The margin module `id` has, in logical pixels (0 for none).
    pub fn margin_of(&self, id: &str) -> u32 {
        self.margins
            .iter()
            .find(|(module, _)| *module == id)
            .map_or(0, |&(_, margin)| margin)
    }

    /// Every placed module, left to right by section: `(section, id)`.
    /// [`SEPARATOR`] marks are placed too, in order, so the render can see
    /// where the lines go; starting a layout skips what is no module.
    pub fn placed(&self) -> impl Iterator<Item = (Section, &'static str)> + '_ {
        Section::ALL
            .into_iter()
            .flat_map(|section| self.section(section).iter().map(move |&id| (section, id)))
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        Section::ALL
            .into_iter()
            .all(|section| self.section(section).iter().all(|id| is_separator(id)))
    }

    /// Whether `section`'s list names any [`SEPARATOR`] mark: with none the
    /// section draws every gap, as before; with any it draws only at marks.
    pub fn has_markers(&self, section: Section) -> bool {
        self.section(section).iter().any(|id| is_separator(id))
    }
}

/// Why placed modules are refused: a duplicate, too many, or a
/// [`SEPARATOR`] mark with no module on one side of it. Unknown ids are
/// refused earlier, where the list is read (a flag or a file key), so they
/// name that context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementError {
    /// Placed twice (in one section or across two).
    Twice(&'static str),
    TooMany,
    /// A `"|"` with no module before it in its section.
    SeparatorFirst,
    /// A `"|"` with no module after it in its section.
    SeparatorLast,
    /// Two `"|"` marks in a row: no module between them.
    SeparatorDoubled,
}

impl fmt::Display for PlacementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Twice(id) => write!(f, "`{id}` is placed twice; a module goes in one place"),
            Self::TooMany => write!(f, "at most {MAX_MODULES} modules"),
            Self::SeparatorFirst => write!(
                f,
                "`{SEPARATOR}` separates two modules; it has no module before it"
            ),
            Self::SeparatorLast => write!(
                f,
                "`{SEPARATOR}` separates two modules; it has no module after it"
            ),
            Self::SeparatorDoubled => write!(
                f,
                "two `{SEPARATOR}` marks in a row leave no module between them"
            ),
        }
    }
}

/// No module twice across the sections, at most [`MAX_MODULES`] modules,
/// and every [`SEPARATOR`] mark between two modules of its own section.
/// `Err` is the offending section and why, for the caller to name its own
/// context (a flag or a file key). Marks take no place: they are not
/// counted in the most, and one may stand in every gap.
pub fn check_placement(layout: &Layout) -> Result<(), (Section, PlacementError)> {
    let mut seen: Vec<&str> = Vec::new();
    for section in Section::ALL {
        let mut have_module = false;
        let mut need_module = false;
        for &id in layout.section(section) {
            if is_separator(id) {
                if need_module {
                    return Err((section, PlacementError::SeparatorDoubled));
                }
                if !have_module {
                    return Err((section, PlacementError::SeparatorFirst));
                }
                need_module = true;
                continue;
            }
            if seen.contains(&id) {
                return Err((section, PlacementError::Twice(id)));
            }
            if seen.len() >= MAX_MODULES {
                return Err((section, PlacementError::TooMany));
            }
            seen.push(id);
            have_module = true;
            need_module = false;
        }
        if need_module {
            return Err((section, PlacementError::SeparatorLast));
        }
    }
    Ok(())
}

/// Lays out modules `sections[i]` wide `widths[i]` (device pixels, padding
/// included; 0 takes no space) with `margins[i]` more on each side and
/// `spacing` between neighbours, on a bar `bar` wide whose ends are `edge`
/// pixels clear, into `spans`. The four slices are as long as each other;
/// modules of one section must be contiguous and in order, as
/// [`Layout::placed`] lists them.
pub fn arrange(
    sections: &[Section],
    widths: &[u32],
    margins: &[u32],
    spacing: u32,
    edge: u32,
    bar: u32,
    spans: &mut [Span],
) {
    // The room between the clear ends; every position below is relative
    // to its start, and `edge` is added back at the end.
    let edge = edge.min(bar / 2);
    let bar = i64::from(bar - 2 * edge);
    let spacing = i64::from(spacing);
    let margin = |index: usize| i64::from(margins.get(index).copied().unwrap_or(0));
    // Each section's total width, margins and spacing included.
    let total = |wanted: Section| -> i64 {
        let mut sum = 0i64;
        let mut count = 0i64;
        for (index, (section, width)) in sections.iter().zip(widths).enumerate() {
            if *section == wanted && *width > 0 {
                sum = sum
                    .saturating_add(i64::from(*width))
                    .saturating_add(margin(index).saturating_mul(2));
                count += 1;
            }
        }
        sum.saturating_add(spacing.saturating_mul((count - 1).max(0)))
    };
    let left = total(Section::Left);
    let center = total(Section::Center);
    let right = total(Section::Right);
    // Where each section starts, and the room it may use: `[lo, hi)`.
    let left_end = left.min(bar);
    let right_start = (bar - right).max(left_end);
    let center_start = ((bar - center) / 2).min(right_start - center).max(left_end);
    let bounds = |section: Section| match section {
        Section::Left => (0, 0, left_end),
        Section::Center => (center_start, left_end, right_start),
        Section::Right => (right_start, right_start, bar),
    };
    let mut pens = [
        bounds(Section::Left).0,
        bounds(Section::Center).0,
        bounds(Section::Right).0,
    ];
    for (index, ((section, width), span)) in sections
        .iter()
        .zip(widths)
        .zip(spans.iter_mut())
        .enumerate()
    {
        let (_, lo, hi) = bounds(*section);
        let pen = &mut pens[*section as usize];
        if *width == 0 {
            *span = Span {
                x: clamp_u32(*pen, lo, hi) + edge,
                width: 0,
            };
            continue;
        }
        let margin = margin(index);
        let start = pen.saturating_add(margin);
        let end = start.saturating_add(i64::from(*width));
        *pen = end.saturating_add(margin).saturating_add(spacing);
        let x = start.clamp(lo, hi.max(lo));
        let end = end.clamp(x, hi.max(x));
        *span = Span {
            x: clamp_u32(x, 0, i64::from(u32::MAX - edge)) + edge,
            width: clamp_u32(end - x, 0, i64::from(u32::MAX)),
        };
    }
}

fn clamp_u32(value: i64, lo: i64, hi: i64) -> u32 {
    // Clamped into `u32`'s range first, so the cast is exact.
    value.clamp(lo.max(0), hi.clamp(0, i64::from(u32::MAX)).max(lo.max(0))) as u32
}
