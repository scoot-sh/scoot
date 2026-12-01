//! The bar surface's input region, as a value: what `set_input_region`
//! last sent, so a draw sends it only when it changes. Pure, so the
//! geometry is a unit test.
//!
//! A `span` bar takes input on its own rect inside the surface, its
//! corners cut, never its shadow; a square shadowless one keeps the
//! default region (the whole surface, which is the bar). A capsule bar
//! (`bar.shape = "islands"` or `"island"`) takes input on its capsules
//! only, so a press between or beside them reaches what is below the bar.

use crate::outputs::Size;
use crate::paint::Span;
use crate::region::{self, Rect};
use crate::render::{BarShape, Style};

/// Up to three shapes the surface takes input on, logical pixels: each
/// `(x, width)` along the bar's rows `y .. y + height`, its corners cut
/// by `style.radius` (cut back to what it holds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputShape {
    /// The surface's logical size.
    pub size: Size,
    pub y: u32,
    pub height: u32,
    /// The bar, or each capsule; `(0, 0)` for none.
    pub columns: [(u32, u32); 3],
    pub radius: u32,
    /// Whether the region is sent at all: `false` keeps the default (the
    /// whole surface), for a square shadowless `span` bar.
    pub explicit: bool,
}

impl InputShape {
    /// The input shape of a bar drawn with `style` on a surface `size`
    /// logical pixels (`device` in its buffer's pixels), whose capsules
    /// are `islands` (surface x, device pixels, as the scene lays them
    /// out). `room` is the shadow's grown room around the bar (logical).
    pub fn new(
        style: &Style,
        room: scootui::paint::Pad,
        size: Size,
        device: (u32, u32),
        islands: &[Span; 3],
    ) -> Self {
        let bar_x = room.left.min(size.width);
        let y = room.top.min(size.height);
        let bar_w = size
            .width
            .saturating_sub(room.left)
            .saturating_sub(room.right)
            .max(1);
        let height = size
            .height
            .saturating_sub(room.top)
            .saturating_sub(room.bottom)
            .max(1);
        let shadow = style.shadow != scootui::effects::ShadowStyle::None;
        if style.shape == BarShape::Span {
            let radius = region::effective_radius(style.radius, bar_w, height);
            return Self {
                size,
                y,
                height,
                columns: [(bar_x, bar_w), (0, 0), (0, 0)],
                radius,
                explicit: radius > 0 || shadow,
            };
        }
        let columns = islands.map(|island| logical_columns(island, size.width, device.0));
        Self {
            size,
            y,
            height,
            columns,
            radius: style.radius,
            explicit: true,
        }
    }

    /// The region's rectangles, surface-local logical pixels, into `out`
    /// (cleared first; reused, so a change allocates only while it grows).
    pub fn rects(&self, out: &mut Vec<Rect>) {
        out.clear();
        for (x, width) in self.columns {
            if width == 0 || self.height == 0 {
                continue;
            }
            let radius = region::effective_radius(self.radius, width, self.height);
            let from = out.len();
            if radius == 0 {
                out.push(Rect {
                    x: 0,
                    y: 0,
                    width,
                    height: self.height,
                });
            } else {
                region::push_input_rects(width, self.height, radius, out);
            }
            for rect in &mut out[from..] {
                rect.x = rect.x.saturating_add(x);
                rect.y = rect.y.saturating_add(self.y);
            }
        }
    }
}

/// A capsule's columns in logical pixels, from device ones on a surface
/// `logical` wide drawn `device` wide: the first column floored, the end
/// ceiled, so every pixel that shows the capsule takes input. `(0, 0)` for
/// none.
fn logical_columns(island: Span, logical: u32, device: u32) -> (u32, u32) {
    if island.width == 0 || device == 0 {
        return (0, 0);
    }
    let (logical, device) = (u64::from(logical), u64::from(device));
    let x = u64::from(island.x) * logical / device;
    let end = (u64::from(island.end()) * logical)
        .div_ceil(device)
        .min(logical);
    let x = x.min(end);
    (x as u32, (end - x) as u32)
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
