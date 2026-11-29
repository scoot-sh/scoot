//! Where the minimap's blocks go: pure arithmetic, so the draw and the hit
//! test share one answer ([`Plan`]) and both are unit tests.
//!
//! The capsule is a fixed width (`max-width`), so the bar never re-lays out
//! as columns come and go. Inside it, each column is a block whose width
//! follows the column's: the blocks fill the capsule exactly when the
//! columns fill the screen, half of it when one half-width column is open,
//! and past the screen the whole strip is squeezed in. Every block keeps a
//! minimum width, so a narrow column never vanishes; when even that does
//! not fit, the blocks shown are the ones around the focused column and a
//! small dot at each clipped side says there are more.
//!
//! The viewport, the part of the strip on screen, is mapped through the
//! same blocks, and outlined: when everything is on screen it is the whole
//! capsule.
//!
//! Every length is device pixels; every sum is widened to `i64` (a hostile
//! event can name any `i32` width), so nothing here can overflow or panic.

use super::wire::Column;

#[cfg(test)]
mod tests;

/// The most blocks drawn: the capsule's width caps it well below this at
/// any sane `max-width`, and a fixed array keeps the plan off the heap.
pub const MAX_BLOCKS: usize = 128;

/// The device lengths a plan is laid out with, derived from the scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    /// The inner width the blocks share: the capsule less its padding.
    pub inner: u32,
    /// The gap between two blocks.
    pub gap: u32,
    /// The narrowest a block is drawn.
    pub min_block: u32,
    /// What an overflow hint takes at a clipped side, its gap included.
    pub hint: u32,
}

/// One drawn block: `x .. x + width` from the inner area's left edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Block {
    pub x: u32,
    pub width: u32,
    /// Index into the strip's columns.
    pub column: usize,
}

/// The blocks, the viewport and the hints for one strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    blocks: [Block; MAX_BLOCKS],
    len: usize,
    /// The viewport's extent, `(from, to)` from the inner area's left edge.
    pub viewport: (u32, u32),
    /// Columns are hidden left of the first block shown.
    pub more_left: bool,
    /// Columns are hidden right of the last block shown.
    pub more_right: bool,
}

impl Plan {
    pub fn blocks(&self) -> &[Block] {
        self.blocks.get(..self.len).unwrap_or(&[])
    }

    /// The column whose block holds inner-area `x`, or the nearest block
    /// when `x` is in a gap between two (a click in a 2-pixel gap still
    /// means one of them). `None` with no blocks.
    pub fn hit(&self, x: u32) -> Option<usize> {
        let blocks = self.blocks();
        let mut best: Option<(u32, usize)> = None;
        for block in blocks {
            let end = block.x.saturating_add(block.width);
            let distance = if x < block.x {
                block.x - x
            } else if x >= end {
                x - end + 1
            } else {
                return Some(block.column);
            };
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, block.column));
            }
        }
        best.map(|(_, column)| column)
    }
}

/// Lays `columns` out across `metrics.inner`, keeping `focused` in view,
/// with the strip's view at `view_x .. view_x + view_width`.
pub fn plan(
    columns: &[Column],
    focused: Option<usize>,
    view_x: i32,
    view_width: i32,
    truncated: bool,
    metrics: Metrics,
) -> Plan {
    let mut plan = Plan {
        blocks: [Block::default(); MAX_BLOCKS],
        len: 0,
        viewport: (0, metrics.inner),
        more_left: false,
        more_right: truncated,
    };
    let n = columns.len();
    if n == 0 || metrics.inner == 0 {
        return plan;
    }
    let inner = i64::from(metrics.inner);
    let gap = i64::from(metrics.gap);
    let min_block = i64::from(metrics.min_block.max(1));
    let hint = i64::from(metrics.hint);
    let per = min_block + gap;
    // How many blocks fit at their minimum, with no hint.
    let fit = usize::try_from((inner + gap) / per)
        .unwrap_or(0)
        .min(MAX_BLOCKS);
    let (first, last) = if n <= fit && !truncated {
        (0, n)
    } else {
        // Room for hints at both sides; the blocks shown center on focus.
        let room = (inner - 2 * hint).max(min_block);
        let shown = usize::try_from((room + gap) / per)
            .unwrap_or(1)
            .clamp(1, MAX_BLOCKS)
            .min(n);
        let focus = focused.unwrap_or(0).min(n - 1);
        let first = focus.saturating_sub(shown / 2).min(n - shown);
        (first, first + shown)
    };
    plan.more_left = first > 0;
    plan.more_right = last < n || truncated;
    let from = if plan.more_left { hint } else { 0 };
    let to = if plan.more_right { inner - hint } else { inner };
    let shown = &columns[first..last];
    let count = shown.len() as i64;
    let avail = (to - from - gap * (count - 1)).max(count * min_block);
    let widths = |column: &Column| i64::from(column.width.max(1));
    let sum: i64 = shown.iter().map(widths).sum::<i64>().max(1);
    // With every column shown, the blocks take the share of the capsule
    // the columns take of the screen (the compositor's own gaps between
    // them aside); otherwise they take all of it.
    let total = if first == 0 && last == n && !truncated {
        let span = strip_end(columns) - i64::from(columns[0].x);
        let gaps = (span - sum).max(0);
        let screen = (i64::from(view_width) - gaps).max(sum);
        mul_div(avail, sum, screen).max(count * min_block)
    } else {
        avail
    };
    let extra = total - count * min_block;
    let mut x = from;
    let mut before = 0i64;
    let mut acc = 0i64;
    for (offset, column) in shown.iter().enumerate() {
        acc += widths(column);
        let edge = mul_div(extra, acc, sum);
        let width = min_block + edge - before;
        before = edge;
        // Never past the capsule: only a capsule too narrow for one block
        // and its hints gets here, and then the block is cut, not spilled.
        if x >= inner {
            break;
        }
        if let Some(slot) = plan.blocks.get_mut(offset) {
            *slot = Block {
                x: clamp_u32(x),
                width: clamp_u32(width.min(inner - x)),
                column: first + offset,
            };
            plan.len = offset + 1;
        }
        x += width + gap;
    }
    // The viewport, through the same blocks.
    let left = map(columns, &plan, i64::from(view_x), inner);
    let right = map(
        columns,
        &plan,
        i64::from(view_x) + i64::from(view_width.max(0)),
        inner,
    );
    plan.viewport = (clamp_u32(left), clamp_u32(right.max(left)));
    plan
}

/// The strip's right end: the last column's right edge.
fn strip_end(columns: &[Column]) -> i64 {
    columns
        .last()
        .map_or(0, |c| i64::from(c.x) + i64::from(c.width.max(1)))
}

/// Inner-area x for strip coordinate `s`: inside a shown column, the same
/// fraction of its block; in a gap, the next block's edge; in a hidden
/// column, the hint's side; past the strip's end, the capsule's right
/// edge. (With every column shown the blocks take the screen's share of
/// the capsule, so the screen's right edge is the capsule's; with the
/// strip past the screen, the last block ends there.)
fn map(columns: &[Column], plan: &Plan, s: i64, inner: i64) -> i64 {
    let blocks = plan.blocks();
    let Some(first) = blocks.first() else {
        return 0;
    };
    let column_at = |block: &Block| columns.get(block.column).copied().unwrap_or_default();
    if s < i64::from(column_at(first).x) && plan.more_left {
        return 0;
    }
    for block in blocks {
        let column = column_at(block);
        let (cx, cw) = (i64::from(column.x), i64::from(column.width.max(1)));
        if s <= cx {
            return i64::from(block.x);
        }
        if s < cx + cw {
            return i64::from(block.x) + (s - cx) * i64::from(block.width) / cw;
        }
    }
    inner
}

/// `a × b ÷ c`, widened so no product of an `i32`-derived length and a
/// device length can overflow; a zero divisor is taken as 1, and the
/// result saturates into `i64`.
fn mul_div(a: i64, b: i64, c: i64) -> i64 {
    let wide = i128::from(a) * i128::from(b) / i128::from(c.max(1));
    i64::try_from(wide).unwrap_or(if wide < 0 { i64::MIN } else { i64::MAX })
}

fn clamp_u32(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}
