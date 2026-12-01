//! Where everything in the picker sits, in logical pixels: pure
//! arithmetic over the pane's width, the output's shape and the model's
//! counts, so every rectangle the paint draws, the pointer hits and the
//! agent reads comes from one place.
//!
//! The design lab draws the same numbers (`lab/src/scene/picker/geometry.ts`,
//! pinned against this file by `lab/tests/picker.test.ts`).
//!
//! ```text
//!  ┌ pane ───────────────────────────────────────────────────────────┐
//!  │ Looks  3 / 8   [ Type to filter ]                h l Look  …    │ header
//!  │ ┌ column ┐ ┌ column ┐ ┌ column ┐                                  │
//!  │ │ thumb  │ │ thumb  │ │ thumb  │   one column per shown look,     │
//!  │ │ name   │ │ name   │ │ name   │   the focused one centered       │
//!  │ │ desc   │ │ desc   │ │ desc   │                                  │
//!  │ │ ▭ own  │ │ ▭ own  │ │ ▭ own  │   its wallpapers stacked like    │
//!  │ │ ▭ …    │ │ ▭ …    │ │ ▭ …    │   windows in a scoot column      │
//!  │ └────────┘ └────────┘ └────────┘                                  │
//!  └──────────────────────────────────────────────────────────────────┘
//! ```
//!
//! Every column is as tall as the focused one (each shows its first
//! wallpapers), so the pane fits its content with no empty band.

use scootui::region::Rect;
use scootui::surface::{GAP, PAD};

#[cfg(test)]
mod tests;

/// The header row's height.
pub const HEAD_H: u32 = 32;
/// Between the header and the columns.
pub const HEAD_GAP: u32 = 12;
/// A column's padding around its contents.
pub const COL_PAD: u32 = 6;
/// Between columns: the desktop's gap.
pub const COL_GAP: u32 = GAP;
/// A column's width as thousandths of the pane's width, and its bounds.
pub const COL_PERMILLE: u32 = 135;
pub const COL_MIN: u32 = 176;
pub const COL_MAX: u32 = 264;
/// The name row's height.
pub const NAME_H: u32 = 20;
/// One line of the description.
pub const LINE_H: u32 = 16;
/// Lines the description gets.
pub const DESC_LINES: u32 = 2;
/// A wallpaper row's height and the gap between rows.
pub const ROW_H: u32 = 36;
pub const ROW_GAP: u32 = 4;
/// Wallpaper rows a column shows at most.
pub const ROWS: u32 = 3;
/// A wallpaper row's miniature.
pub const MINI_W: u32 = 48;
pub const MINI_H: u32 = 27;
/// The filter field.
pub const FIELD_X: u32 = 124;
pub const FIELD_W: u32 = 240;
pub const FIELD_H: u32 = 30;
/// The count's place after the title.
pub const COUNT_X: u32 = 68;
/// Text sizes, logical pixels.
pub const TITLE_PX: f32 = 17.0;
pub const NAME_PX: f32 = 14.0;
pub const BODY_PX: f32 = 12.0;
pub const KBD_PX: f32 = 11.0;
/// The shape of an output whose mode is unknown (16:9).
pub const DEFAULT_ASPECT: (u32, u32) = (16, 9);

/// The inputs: the pane's width, the output's shape (width, height in any
/// unit), the tallest pane allowed, and the model's counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Input {
    pub pane_width: u32,
    pub aspect: (u32, u32),
    pub max_height: u32,
    pub shown: usize,
    pub focus: usize,
    pub wallpapers: usize,
    pub wall: usize,
}

/// The laid-out picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub width: u32,
    pub height: u32,
    pub col_w: u32,
    pub col_h: u32,
    pub thumb_w: u32,
    pub thumb_h: u32,
    /// Wallpaper rows each column shows.
    pub rows: u32,
    /// The x of column 0 relative to the pane (negative when scrolled).
    pub strip_x: i64,
    /// The top of the columns.
    pub strip_y: u32,
    /// The first wallpaper row the focused column shows.
    pub first_row: usize,
}

impl Geometry {
    pub fn new(input: Input) -> Self {
        let width = input.pane_width.max(2 * PAD + COL_MIN);
        let col_w = (u64::from(width) * u64::from(COL_PERMILLE) / 1000)
            .clamp(u64::from(COL_MIN), u64::from(COL_MAX)) as u32;
        let thumb_w = col_w - 2 * COL_PAD;
        let (aw, ah) = if input.aspect.0 == 0 || input.aspect.1 == 0 {
            DEFAULT_ASPECT
        } else {
            input.aspect
        };
        // Between 1:2.5 and 1:1, so a strange mode never makes a thumbnail
        // a sliver or a tower.
        let thumb_h = ((u64::from(thumb_w) * u64::from(ah) + u64::from(aw) / 2) / u64::from(aw))
            .clamp(u64::from(thumb_w) * 2 / 5, u64::from(thumb_w)) as u32;
        let fixed = |rows: u32| -> u32 {
            let list = if rows == 0 {
                0
            } else {
                rows * ROW_H + (rows - 1) * ROW_GAP
            };
            COL_PAD + thumb_h + 8 + NAME_H + 4 + DESC_LINES * LINE_H + 8 + list + COL_PAD
        };
        let chrome = 2 * PAD + HEAD_H + HEAD_GAP;
        let wanted_rows = ROWS.min(u32::try_from(input.wallpapers).unwrap_or(ROWS));
        // Fewer rows on a short output, never fewer than one.
        let mut rows = wanted_rows;
        while rows > 1 && chrome + fixed(rows) > input.max_height {
            rows -= 1;
        }
        let col_h = fixed(rows);
        let height = chrome + col_h;
        let inner = i64::from(width - 2 * PAD);
        let step = i64::from(col_w + COL_GAP);
        let n = i64::try_from(input.shown).unwrap_or(i64::MAX / 2);
        let total = if n == 0 {
            0
        } else {
            n * step - i64::from(COL_GAP)
        };
        let offset = if total <= inner {
            (inner - total) / 2
        } else {
            let focus = i64::try_from(input.focus).unwrap_or(0).min(n - 1);
            let want = focus * step + i64::from(col_w) / 2 - inner / 2;
            -want.clamp(0, total - inner)
        };
        let shown_rows = rows as usize;
        let first_row = if input.wallpapers <= shown_rows || shown_rows == 0 {
            0
        } else {
            input
                .wall
                .saturating_sub(shown_rows / 2)
                .min(input.wallpapers - shown_rows)
        };
        Self {
            width,
            height,
            col_w,
            col_h,
            thumb_w,
            thumb_h,
            rows,
            strip_x: i64::from(PAD) + offset,
            strip_y: PAD + HEAD_H + HEAD_GAP,
            first_row,
        }
    }

    /// Column `i`'s rectangle, unclipped: `x` may run off either side.
    pub fn column_x(&self, i: usize) -> i64 {
        self.strip_x + i64::try_from(i).unwrap_or(0) * i64::from(self.col_w + COL_GAP)
    }

    /// Column `i`'s rectangle clipped to the strip, `None` when wholly
    /// outside it.
    pub fn column(&self, i: usize) -> Option<Rect> {
        clip(
            self.column_x(i),
            self.strip_y,
            self.col_w,
            self.col_h,
            i64::from(PAD),
            i64::from(self.width - PAD),
        )
    }

    pub fn thumb_y(&self) -> u32 {
        self.strip_y + COL_PAD
    }

    pub fn name_y(&self) -> u32 {
        self.thumb_y() + self.thumb_h + 8
    }

    pub fn desc_y(&self) -> u32 {
        self.name_y() + NAME_H + 4
    }

    /// The top of shown wallpaper row `r` (0 is the column's first shown).
    pub fn row_y(&self, r: u32) -> u32 {
        self.desc_y() + DESC_LINES * LINE_H + 8 + r * (ROW_H + ROW_GAP)
    }

    /// The wallpaper row for wallpaper `k` in column `i` (whose first
    /// shown row is `first`), clipped to the strip; `None` when `k` is not
    /// among the shown rows or the column is out of view.
    pub fn row(&self, i: usize, first: usize, k: usize) -> Option<Rect> {
        let r = k.checked_sub(first)?;
        if r >= self.rows as usize {
            return None;
        }
        clip(
            self.column_x(i) + i64::from(COL_PAD),
            self.row_y(r as u32),
            self.col_w - 2 * COL_PAD,
            ROW_H,
            i64::from(PAD),
            i64::from(self.width - PAD),
        )
    }

    /// The filter field.
    pub fn field(&self) -> Rect {
        Rect {
            x: PAD + FIELD_X,
            y: PAD + (HEAD_H - FIELD_H) / 2,
            width: FIELD_W.min(self.width.saturating_sub(2 * PAD + FIELD_X)),
            height: FIELD_H,
        }
    }

    /// Which column and wallpaper row a point in the pane falls on:
    /// `(column, Some(k))` for a row of the focused column's, `(column,
    /// None)` elsewhere in a column.
    pub fn hit(
        &self,
        x: u32,
        y: u32,
        shown: usize,
        focus: usize,
    ) -> Option<(usize, Option<usize>)> {
        if y < self.strip_y || y >= self.strip_y + self.col_h {
            return None;
        }
        for i in 0..shown {
            let Some(rect) = self.column(i) else {
                continue;
            };
            if x < rect.x || x >= rect.x + rect.width {
                continue;
            }
            let first = if i == focus { self.first_row } else { 0 };
            for r in 0..self.rows as usize {
                if let Some(row) = self.row(i, first, first + r)
                    && y >= row.y
                    && y < row.y + row.height
                {
                    return Some((i, Some(first + r)));
                }
            }
            return Some((i, None));
        }
        None
    }
}

/// `[x, x + width)` × `[y, y + height)` clipped to `[left, right)`.
fn clip(x: i64, y: u32, width: u32, height: u32, left: i64, right: i64) -> Option<Rect> {
    let x0 = x.max(left);
    let x1 = (x + i64::from(width)).min(right);
    (x1 > x0).then(|| Rect {
        x: x0 as u32,
        y,
        width: (x1 - x0) as u32,
        height,
    })
}
