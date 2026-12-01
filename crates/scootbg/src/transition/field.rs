//! The arrival field: how bloom, curtain, dawn, dusk and the feathered
//! wipe and grow turn the screen over. The lab mocks the same math
//! (`lab/src/transition/field.ts`); the two change together.
//!
//! Once per change, [`Field::build`] computes a low-resolution field `A`,
//! one value in `[0, 1]` per [`CELL`]×[`CELL`] block of output pixels,
//! sampled bilinearly between cell centers. It says when each part of the
//! screen turns over: at eased progress `t`, a pixel whose field value is
//! `a` takes the new wallpaper with weight
//!
//! ```text
//! w = smoothstep((t * (1 + F) - a) / F)
//! ```
//!
//! for a feather `F` (a fraction of the field's range): exactly 0
//! everywhere at `t = 0` and exactly 1 everywhere at `t = 1`, whatever the
//! field. Inside the feather band an optional glow screens a color over
//! the blend, strongest mid-band: `k * 4w(1 - w)`.
//!
//! The kinds differ only in how `A` is made:
//!
//! - **bloom**: distance from an origin (the request's `position`, else the
//!   incoming picture's brightest region, else the center), pulled earlier
//!   by up to [`BLOOM_PULL`] where the picture is bright, so the front
//!   follows the picture's own light.
//! - **curtain**: the projection on the sweep direction (`angle`, wipe's
//!   convention; from the top by default), lightly textured by the luma.
//! - **dawn** / **dusk**: the picture's light, softened and
//!   histogram-equalized, with a small vertical lean: dawn turns the
//!   highlights and the top first, dusk the shadows and the bottom.
//! - **wipe** / **grow** with a feather: the plain projection or distance,
//!   the feather in pixels.
//!
//! The picture's light comes from [`Light`], made on the worker thread
//! when the image is drawn, so the loop never reads a full buffer for it.
//!
//! ## Per frame
//!
//! No heap allocation: the field, the per-tile bounds and the scratch rows
//! are allocated once per change. The weights are fixed point: the front
//! and `A` in 1/65535ths, the smoothstep a 256-entry table ([`WEIGHT`]).
//! The output is cut into tiles, one per field cell; each tile's `A` lies
//! within the min and max of the 3×3 cells around it (bilinear
//! interpolation cannot leave them), so a tile is classified once per frame
//! as all old, all new or in the band. A frame buffer remembers the front
//! it was last written at, so a tile whose class did not change since is
//! skipped, a tile the front has newly passed is copied a row at a time,
//! and only band tiles are blended per pixel. Damage is the tiles whose
//! class or band changed since the frame on screen, as at most
//! [`MAX_RECTS`] stack rectangles.
//!
//! ## Memory bound
//!
//! Per transitioning output: two bytes of `A` and four of tile bounds per
//! cell, plus a scratch row of five bytes per cell column (four of
//! interpolated `A`, one of tile action) and eight bytes of damage span per
//! cell row: 196,680 B at 1920×1080 (240×135 cells), 782,160 B at
//! 3840×2160 (480×270), plus 1,536 B for a glow's table when there is one.
//! Freed with the transition. While the field is built, four bytes of
//! `f32` per cell are held besides (129,600 B at 1080p, 518,400 B at 4K;
//! bloom, curtain, dawn and dusk four more per cell of light, and a
//! scratch row) and freed before the first frame. The image's [`Light`] is one byte per
//! cell (32,400 B at 1080p) and lives with its pixels, as the lock
//! screen's picture does.

use super::{Damage, Kind, MAX_RECTS, Rect, Spec};
use crate::color::Color;

#[cfg(test)]
mod tests;

/// Output pixels per field cell, each way: 240×135 cells at 1080p.
pub const CELL: u32 = 8;

/// How far bloom pulls bright cells earlier, as a fraction of its range.
pub const BLOOM_PULL: f32 = 0.15;

/// How far curtain pulls bright cells earlier, as a fraction of its range:
/// enough to texture the edge with the picture, not enough to break it up.
pub const CURTAIN_PULL: f32 = 0.08;

/// How much the dawn and dusk vertical lean weighs against the light.
pub const LIGHT_TILT: f32 = 0.25;

/// How much brightness a corner cell gives up against a central one when
/// bloom looks for the picture's brightest region.
pub const CENTER_PULL: f32 = 0.25;

/// How far the brightest region must stand above the picture's mean light
/// for bloom to open from it (else the center).
pub const BRIGHT_MARGIN: f32 = 0.08;

/// The feathers of the kinds whose field is not in pixels, as fractions of
/// the field's range.
pub const BLOOM_FEATHER: f32 = 0.12;
pub const CURTAIN_FEATHER: f32 = 0.10;
pub const LIGHT_FEATHER: f32 = 0.22;

/// The widest feather, as a fraction of the range: past it the band covers
/// more of the screen than a fade's worth of blending per frame.
pub const MAX_FEATHER: f32 = 0.35;

/// The default wipe and grow feather: this fraction of the output's
/// shorter side, in pixels.
pub const DEFAULT_FEATHER_SHARE: f64 = 0.03;

/// The glow's peak strength per kind, mid-band.
pub fn glow_strength(kind: Kind) -> f32 {
    match kind {
        Kind::Bloom => 0.10,
        Kind::Curtain | Kind::Dawn | Kind::Dusk => 0.06,
        Kind::Wipe | Kind::Grow => 0.08,
        Kind::None | Kind::Fade => 0.0,
    }
}

/// The histogram's bins for equalizing dawn and dusk.
const BINS: usize = 4096;

/// `A` and the front in fixed point: 1.0 is this.
const ONE: i32 = 65_535;

/// The smoothstep table: `WEIGHT[i] = round(256 * s²(3 - 2s))` for
/// `s = i / 255`, so `WEIGHT[0] = 0` (old) and `WEIGHT[255] = 256` (new),
/// exactly.
pub const WEIGHT: [u16; 256] = weights();

const fn weights() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        // 256 * i²(765 - 2i) / 255³, rounded: integers only, so it is
        // exact and a const.
        let n = 256 * (i as u64) * (i as u64) * (765 - 2 * i as u64);
        let d = 255 * 255 * 255;
        table[i] = ((n + d / 2) / d) as u16;
        i += 1;
    }
    table
}

/// Whether `spec` runs through the arrival field rather than the plain
/// sweep: every kind but `none` and `fade`, except a wipe or a grow with a
/// zero feather, which keeps the hard edge and its damage exactly.
pub fn uses_field(spec: &Spec) -> bool {
    match spec.kind {
        Kind::None | Kind::Fade => false,
        Kind::Wipe | Kind::Grow => spec.feather != Some(0),
        Kind::Bloom | Kind::Curtain | Kind::Dawn | Kind::Dusk => true,
    }
}

/// The wipe and grow feather in pixels on a buffer of `dims`: the
/// request's, else [`DEFAULT_FEATHER_SHARE`] of the shorter side (at least
/// one pixel).
pub fn feather_px(spec: &Spec, dims: (u32, u32)) -> u32 {
    spec.feather.unwrap_or_else(|| {
        let short = f64::from(dims.0.min(dims.1));
        ((short * DEFAULT_FEATHER_SHARE).round() as u32).max(1)
    })
}

/// The field's cells for a buffer of `dims`: at least one each way.
pub fn cells(dims: (u32, u32)) -> (u32, u32) {
    (dims.0.div_ceil(CELL).max(1), dims.1.div_ceil(CELL).max(1))
}

/// A picture's light at field resolution: the mean Rec.709 luma of each
/// [`CELL`]×[`CELL`] cell, one byte each. Made on the worker thread when an
/// image is drawn ([`Light::of_xrgb`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Light {
    gw: u32,
    gh: u32,
    v: Box<[u8]>,
}

impl Light {
    /// The light of `XRGB8888` pixels (`B, G, R, X` bytes), `dims` in
    /// pixels, `stride` bytes per row. `None` when the buffer is shorter
    /// than `dims` says or a size is zero. Integer weights (54, 183, 19 of
    /// 256: Rec.709's, rounded), so the lab reproduces it exactly.
    pub fn of_xrgb(pixels: &[u8], dims: (u32, u32), stride: usize) -> Option<Self> {
        let (w, h) = (dims.0 as usize, dims.1 as usize);
        if w == 0 || h == 0 || stride < w.checked_mul(4)? {
            return None;
        }
        let needed = stride.checked_mul(h - 1)?.checked_add(w * 4)?;
        if pixels.len() < needed {
            return None;
        }
        let (gw, gh) = cells(dims);
        let cell = CELL as usize;
        let mut v = vec![0u8; gw as usize * gh as usize].into_boxed_slice();
        // One cell row's sums: at most 64 pixels of at most 255 * 256
        // each, so a u32 holds it.
        let mut sums = vec![0u32; gw as usize];
        for j in 0..gh as usize {
            sums.fill(0);
            let y0 = j * cell;
            let y1 = (y0 + cell).min(h);
            for y in y0..y1 {
                let row = &pixels[y * stride..y * stride + w * 4];
                for (sum, block) in sums.iter_mut().zip(row.chunks(cell * 4)) {
                    for &[b, g, r, _] in block.as_chunks::<4>().0 {
                        *sum += 54 * u32::from(r) + 183 * u32::from(g) + 19 * u32::from(b);
                    }
                }
            }
            for (i, sum) in sums.iter().enumerate() {
                let x0 = i * cell;
                let count = ((x0 + cell).min(w) - x0) * (y1 - y0);
                let denominator = count as u64 * 256;
                v[j * gw as usize + i] =
                    ((u64::from(*sum) + denominator / 2) / denominator).min(255) as u8;
            }
        }
        Some(Self { gw, gh, v })
    }

    /// The light of one cell, `0` to `255`.
    #[cfg(test)]
    pub fn at(&self, i: u32, j: u32) -> u8 {
        self.v[(j * self.gw + i) as usize]
    }

    /// The cells, each way.
    pub fn cells(&self) -> (u32, u32) {
        (self.gw, self.gh)
    }
}

/// What a tile is at one front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Old,
    Band,
    New,
}

/// What a frame does with one tile.
const SKIP: u8 = 0;
const OLD: u8 = 1;
const NEW: u8 = 2;
const BAND: u8 = 3;

/// One endpoint's pixels for [`Field::render`]: one scanline used for
/// every row (a solid color), or a whole buffer, both `XRGB8888` with rows
/// of `width * 4` bytes.
#[derive(Debug, Clone, Copy)]
pub enum Src<'a> {
    Row(&'a [u8]),
    Full(&'a [u8]),
}

impl<'a> Src<'a> {
    #[inline]
    fn row(self, y: usize, row_len: usize) -> &'a [u8] {
        match self {
            Self::Row(row) => &row[..row_len],
            Self::Full(bytes) => &bytes[y * row_len..(y + 1) * row_len],
        }
    }
}

/// One change's arrival field, ready to draw frames from.
pub struct Field {
    dims: (u32, u32),
    gw: u32,
    gh: u32,
    /// `A` per cell, 0 to [`ONE`].
    a: Box<[u16]>,
    /// The min and max of `A` over each tile's 3×3 cells.
    lo: Box<[u16]>,
    hi: Box<[u16]>,
    /// Scratch, one row: `A` interpolated down to a pixel row (in
    /// 1/16ths of a unit, exact), and what each tile of a tile row does
    /// this frame.
    col: Box<[i32]>,
    act: Box<[u8]>,
    /// Scratch, one per tile row: the changed tiles' span, for damage.
    spans: Box<[(u32, u32)]>,
    /// The feather in fixed point (at least 1), and `255 << 16` over it.
    feather: i32,
    scale: i64,
    /// The glow per smoothstep index and channel (`B, G, R`, as the bytes
    /// lie), in 1/256ths; `None` without one.
    glow: Option<Box<[[u16; 3]; 256]>>,
    /// The point the field grows from, where it has one.
    origin: Option<(f64, f64)>,
}

impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Field")
            .field("dims", &self.dims)
            .field("cells", &(self.gw, self.gh))
            .field("feather", &self.feather)
            .field("glow", &self.glow.is_some())
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

impl Field {
    /// The field for `spec` on a buffer of `dims`, from the incoming
    /// picture's `light` (`None`: a solid color, or no light known, which
    /// reads as flat). `None` for a kind without a field, or a zero size.
    pub fn build(spec: &Spec, dims: (u32, u32), light: Option<&Light>) -> Option<Self> {
        if !uses_field(spec) || dims.0 == 0 || dims.1 == 0 {
            return None;
        }
        let (gw, gh) = cells(dims);
        // A light made for another size reads as flat rather than being
        // sampled wrongly (the target's pixels are drawn at `dims`, so this
        // does not happen in practice).
        let light = light.filter(|light| light.cells() == (gw, gh));
        let (values, feather, origin) = values(spec, dims, light);
        let n = values.len();
        let a: Box<[u16]> = values
            .iter()
            .map(|v| (v.clamp(0.0, 1.0) * ONE as f32).round() as u16)
            .collect();
        let (lo, hi) = bounds(&a, gw as usize, gh as usize);
        let feather =
            ((feather.clamp(1.0 / ONE as f32, MAX_FEATHER) * ONE as f32).round() as i32).max(1);
        let scale = (255_i64 << 16) / i64::from(feather);
        let glow = spec
            .glow
            .and_then(|color| glow_table(color, glow_strength(spec.kind)));
        debug_assert_eq!(n, gw as usize * gh as usize);
        Some(Self {
            dims,
            gw,
            gh,
            a,
            lo,
            hi,
            col: vec![0; gw as usize].into_boxed_slice(),
            act: vec![SKIP; gw as usize].into_boxed_slice(),
            spans: vec![(0, 0); gh as usize].into_boxed_slice(),
            feather,
            scale,
            glow,
            origin,
        })
    }

    /// The heap it holds, in bytes: what the module doc's memory bound
    /// counts.
    #[cfg(test)]
    pub fn heap_bytes(&self) -> usize {
        size_of_val(&*self.a)
            + size_of_val(&*self.lo)
            + size_of_val(&*self.hi)
            + size_of_val(&*self.col)
            + size_of_val(&*self.act)
            + size_of_val(&*self.spans)
            + self.glow.as_deref().map_or(0, size_of_val)
    }

    /// The point the field grows from (bloom, grow), in buffer pixels.
    #[cfg(test)]
    pub fn origin(&self) -> Option<(f64, f64)> {
        self.origin
    }

    /// The feather, as a fraction of the field's range.
    #[cfg(test)]
    pub fn feather(&self) -> f64 {
        f64::from(self.feather) / f64::from(ONE)
    }

    /// `A` at cell `(i, j)`, 0 to 1.
    #[cfg(test)]
    pub fn value(&self, i: u32, j: u32) -> f64 {
        f64::from(self.a[(j * self.gw + i) as usize]) / f64::from(ONE)
    }

    /// The front at eased progress `eased` (clamped to `[0, 1]`), in fixed
    /// point: what [`render`](Self::render) and [`damage`](Self::damage)
    /// take.
    pub fn front(&self, eased: f64) -> i32 {
        let eased = if eased.is_finite() {
            eased.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (eased * f64::from(ONE + self.feather)).round() as i32
    }

    /// The smoothstep index for `d = front - a`: 0 (old) to 255 (new).
    #[inline]
    fn index(&self, d: i32) -> usize {
        ((i64::from(d) * self.scale + (1 << 15)) >> 16).clamp(0, 255) as usize
    }

    /// [`index`](Self::index) for `d` in 1/256ths of a unit, as a pixel's
    /// interpolated `A` is: the same index for `256 * d` exactly, so a tile
    /// classified from its bounds agrees with every pixel in it.
    /// (The frame loop steps this numerator per pixel rather than calling
    /// it: `blend_pixels`.)
    #[cfg(test)]
    fn index_fine(&self, d: i64) -> usize {
        ((d * self.scale + (1 << 23)) >> 24).clamp(0, 255) as usize
    }

    /// The new picture's weight at pixel `(x, y)` and `front`, 0 (old) to
    /// 256 (new): what [`render`](Self::render) blends with.
    #[cfg(test)]
    pub fn weight(&self, x: u32, y: u32, front: i32) -> u16 {
        WEIGHT[self.index_fine(i64::from(front) * 256 - i64::from(self.at(x, y)))]
    }

    /// `A` at pixel `(x, y)` in 1/256ths of a unit, interpolated as a
    /// frame does: bilinear between the four nearest cell centers, exact.
    #[cfg(test)]
    fn at(&self, x: u32, y: u32) -> i32 {
        let (gw, gh) = (self.gw as usize, self.gh as usize);
        let (j0, j1, ay) = axis(y, gh);
        let (i0, i1, ax) = axis(x, gw);
        let column = |i: usize| {
            let top = i32::from(self.a[j0 * gw + i]);
            let bottom = i32::from(self.a[j1 * gw + i]);
            top * 16 + (bottom - top) * ay
        };
        let (left, right) = (column(i0), column(i1));
        left * 16 + (right - left) * ax
    }

    fn class(&self, front: i32, tile: usize) -> Class {
        if self.index(front - i32::from(self.hi[tile])) >= 255 {
            Class::New
        } else if self.index(front - i32::from(self.lo[tile])) == 0 {
            Class::Old
        } else {
            Class::Band
        }
    }

    /// Draws the frame at `front` into `out` (`XRGB8888`, rows of
    /// `width * 4` bytes) from `old` and `new`. `since` is the front `out`
    /// was last drawn at by this field from these endpoints (`None`: its
    /// content is unknown, so every tile is drawn): tiles whose class did
    /// not change since are left as they are. Returns how many pixels were
    /// blended per pixel (the band), for measurement.
    pub fn render(
        &mut self,
        front: i32,
        since: Option<i32>,
        old: Src<'_>,
        new: Src<'_>,
        out: &mut [u8],
    ) -> u64 {
        let (w, h) = (self.dims.0 as usize, self.dims.1 as usize);
        let (gw, gh) = (self.gw as usize, self.gh as usize);
        let row_len = w * 4;
        let cell = CELL as usize;
        let mut band = 0u64;
        for j in 0..gh {
            let mut any = false;
            let mut blends = false;
            for i in 0..gw {
                let tile = j * gw + i;
                let now = self.class(front, tile);
                let keep =
                    since.is_some_and(|since| now != Class::Band && self.class(since, tile) == now);
                let act = match (keep, now) {
                    (true, _) => SKIP,
                    (false, Class::Old) => OLD,
                    (false, Class::New) => NEW,
                    (false, Class::Band) => BAND,
                };
                any |= act != SKIP;
                blends |= act == BAND;
                self.act[i] = act;
            }
            if !any {
                continue;
            }
            let y0 = j * cell;
            let y1 = (y0 + cell).min(h);
            for y in y0..y1 {
                if blends {
                    self.interpolate_row(y);
                }
                let old_row = old.row(y, row_len);
                let new_row = new.row(y, row_len);
                let out_row = &mut out[y * row_len..(y + 1) * row_len];
                let mut i = 0;
                while i < gw {
                    let act = self.act[i];
                    let start = i;
                    while i < gw && self.act[i] == act {
                        i += 1;
                    }
                    let x0 = start * cell;
                    let x1 = (i * cell).min(w);
                    let bytes = x0 * 4..x1 * 4;
                    match act {
                        OLD => out_row[bytes.clone()].copy_from_slice(&old_row[bytes]),
                        NEW => out_row[bytes.clone()].copy_from_slice(&new_row[bytes]),
                        BAND => {
                            self.blend_span(x0, x1, front, old_row, new_row, out_row);
                            band += (x1 - x0) as u64;
                        }
                        _ => {}
                    }
                }
            }
        }
        band
    }

    /// `A` interpolated down to pixel row `y`, per cell column, into the
    /// scratch row.
    fn interpolate_row(&mut self, y: usize) {
        let gw = self.gw as usize;
        let (j0, j1, ay) = axis(y as u32, self.gh as usize);
        let top = &self.a[j0 * gw..(j0 + 1) * gw];
        let bottom = &self.a[j1 * gw..(j1 + 1) * gw];
        for ((col, &t), &b) in self.col.iter_mut().zip(top).zip(bottom) {
            let t = i32::from(t);
            *col = t * 16 + (i32::from(b) - t) * ay;
        }
    }

    /// Blends pixels `x0..x1` of one row by their weights at `front`.
    fn blend_span(&self, x0: usize, x1: usize, front: i32, old: &[u8], new: &[u8], out: &mut [u8]) {
        match &self.glow {
            None => self.blend_pixels(x0, x1, front, old, new, out, |_, pixel| pixel),
            Some(glow) => self.blend_pixels(x0, x1, front, old, new, out, |index, pixel| {
                let [b, g, r] = glow[index];
                let screen = |shift: u32, k: u16| {
                    let value = (pixel >> shift) & 0xff;
                    ((value + (((255 - value) * u32::from(k) + 128) >> 8)).min(255)) << shift
                };
                screen(0, b) | screen(8, g) | screen(16, r) | 0xff00_0000
            }),
        }
    }

    /// One half of tile column `i`'s pixels (`half` 0: its left four, 1:
    /// its right four) as a run of `A` in 1/256ths: the value at the
    /// half's first pixel, and the step per pixel. Within a half, pixels
    /// interpolate between the same two cell centers, `ax` rising by two
    /// sixteenths a pixel, so `A` is exactly linear there; at the outer
    /// edges it is clamped to the edge cell, constant.
    #[inline(always)]
    fn run(&self, i: usize, half: usize) -> (i64, i64) {
        let gw = self.gw as usize;
        let col = |c: usize| i64::from(self.col[c]);
        match half {
            0 if i == 0 => (col(0) * 16, 0),
            0 => {
                let (left, right) = (col(i - 1), col(i));
                (left * 16 + (right - left) * 9, 2 * (right - left))
            }
            _ if i + 1 >= gw => (col(gw - 1) * 16, 0),
            _ => {
                let (left, right) = (col(i), col(i + 1));
                (left * 16 + (right - left), 2 * (right - left))
            }
        }
    }

    /// The per-pixel blend, `tint` applied to each blended pixel (the
    /// glow, or nothing): generic, so the glow-free loop carries no branch
    /// for it. `A` advances by a constant per pixel within each half tile
    /// ([`run`](Self::run)), so the smoothstep index is one add and a shift
    /// a pixel. Pixels are read as little-endian `u32`s (`0xXXRRGGBB`) and
    /// lerped two channels at a time: red and blue in one word, green in
    /// another, each lane's `old * (256 - w) + new * w + 128` under 2^16,
    /// so no lane carries into the next and the result is the per-channel
    /// `(old * (256 - w) + new * w + 128) >> 8` exactly.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn blend_pixels(
        &self,
        x0: usize,
        x1: usize,
        front: i32,
        old: &[u8],
        new: &[u8],
        out: &mut [u8],
        tint: impl Fn(usize, u32) -> u32,
    ) {
        let cell = CELL as usize;
        let front = i64::from(front) * 256;
        let mut x = x0;
        while x < x1 {
            let (i, p) = (x / cell, x % cell);
            let half = usize::from(p >= cell / 2);
            let end = (i * cell + (half + 1) * cell / 2).min(x1);
            let (a0, da) = self.run(i, half);
            let a = a0 + da * (p - half * cell / 2) as i64;
            // The index's numerator, rounded, stepped per pixel.
            let mut acc = (front - a) * self.scale + (1 << 23);
            let step = da * self.scale;
            let bytes = x * 4..end * 4;
            // Whole pixels, so each is one 32-bit load and store.
            let pixels = old[bytes.clone()]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(new[bytes.clone()].as_chunks::<4>().0)
                .zip(out[bytes].as_chunks_mut::<4>().0);
            for ((old, new), out) in pixels {
                let index = (acc >> 24).clamp(0, 255) as usize;
                acc -= step;
                let weight = u32::from(WEIGHT[index]);
                let inverse = 256 - weight;
                let o = u32::from_le_bytes(*old);
                let n = u32::from_le_bytes(*new);
                let rb = (((o & 0x00ff_00ff) * inverse + (n & 0x00ff_00ff) * weight + 0x0080_0080)
                    >> 8)
                    & 0x00ff_00ff;
                let g = (((o & 0x0000_ff00) * inverse + (n & 0x0000_ff00) * weight + 0x0000_8000)
                    >> 8)
                    & 0x0000_ff00;
                *out = tint(index, rb | g | 0xff00_0000).to_le_bytes();
            }
            x = end;
        }
    }

    /// What changed between the fronts `prev` and `now` (either order):
    /// every tile not old at both or new at both, as row spans merged into
    /// at most [`MAX_RECTS`] rectangles. Always a superset of the changed
    /// pixels.
    pub fn damage(&mut self, prev: i32, now: i32) -> Damage {
        if prev == now {
            return Damage::none();
        }
        let (gw, gh) = (self.gw as usize, self.gh as usize);
        let mut first = None;
        let mut last = 0;
        for j in 0..gh {
            let mut span: Option<(u32, u32)> = None;
            for i in 0..gw {
                let tile = j * gw + i;
                let (a, b) = (self.class(prev, tile), self.class(now, tile));
                if a == b && a != Class::Band {
                    continue;
                }
                let i = i as u32;
                span = Some(match span {
                    None => (i, i + 1),
                    Some((start, _)) => (start, i + 1),
                });
            }
            self.spans[j] = span.unwrap_or((0, 0));
            if span.is_some() {
                first.get_or_insert(j);
                last = j;
            }
        }
        let Some(first) = first else {
            return Damage::none();
        };
        // Equal strips of the changed rows, each its rows' bounding span;
        // a strip with the same span as the one above merges into it.
        let rows = last - first + 1;
        let per = rows.div_ceil(MAX_RECTS);
        let mut damage = Damage::none();
        let mut j = first;
        while j <= last {
            let end = (j + per).min(last + 1);
            let mut x0 = u32::MAX;
            let mut x1 = 0;
            for &(start, stop) in &self.spans[j..end] {
                if stop > start {
                    x0 = x0.min(start);
                    x1 = x1.max(stop);
                }
            }
            if x1 > x0 {
                self.push_rect(&mut damage, (x0, x1), (j, end));
            }
            j = end;
        }
        damage
    }

    /// Appends the tiles `xs` by `ys` as a pixel rect, merged into the
    /// previous one when it spans the same columns and touches it.
    fn push_rect(&self, damage: &mut Damage, xs: (u32, u32), ys: (usize, usize)) {
        let px = |tiles: u32, limit: u32| tiles.saturating_mul(CELL).min(limit);
        let x = px(xs.0, self.dims.0);
        let w = px(xs.1, self.dims.0) - x;
        let y = px(ys.0 as u32, self.dims.1);
        let h = px(ys.1 as u32, self.dims.1) - y;
        if w == 0 || h == 0 {
            return;
        }
        if let Some(previous) = damage.n.checked_sub(1).map(usize::from) {
            let above = &mut damage.rects[previous];
            if above.x == x && above.w == w && above.y + above.h == y {
                above.h += h;
                return;
            }
        }
        if usize::from(damage.n) < MAX_RECTS {
            damage.rects[usize::from(damage.n)] = Rect { x, y, w, h };
            damage.n += 1;
        }
    }
}

/// The two cells and the sixteenths between them that pixel `p` of an axis
/// of `cells` cells interpolates: `(p + 0.5) / 8 - 0.5`, clamped.
#[inline]
fn axis(p: u32, cells: usize) -> (usize, usize, i32) {
    let last = (cells as i64 - 1) * 16;
    let f = (2 * i64::from(p) - 7).clamp(0, last);
    let c0 = (f >> 4) as usize;
    (c0, (c0 + 1).min(cells - 1), (f & 15) as i32)
}

/// Each tile's min and max of `A` over its 3×3 cells, clamped at the
/// edges: the range bilinear interpolation inside the tile stays within.
fn bounds(a: &[u16], gw: usize, gh: usize) -> (Box<[u16]>, Box<[u16]>) {
    let mut lo = vec![0u16; a.len()].into_boxed_slice();
    let mut hi = vec![0u16; a.len()].into_boxed_slice();
    for j in 0..gh {
        for i in 0..gw {
            let (mut min, mut max) = (u16::MAX, 0);
            for jj in j.saturating_sub(1)..=(j + 1).min(gh - 1) {
                for ii in i.saturating_sub(1)..=(i + 1).min(gw - 1) {
                    let v = a[jj * gw + ii];
                    min = min.min(v);
                    max = max.max(v);
                }
            }
            lo[j * gw + i] = min;
            hi[j * gw + i] = max;
        }
    }
    (lo, hi)
}

/// The glow per smoothstep index: `strength * 4w(1 - w)` of `color` per
/// channel, in 1/256ths. `None` when it would add nothing.
fn glow_table(color: Color, strength: f32) -> Option<Box<[[u16; 3]; 256]>> {
    if strength <= 0.0 {
        return None;
    }
    let mut table = Box::new([[0u16; 3]; 256]);
    let channels = [color.b, color.g, color.r];
    for (index, entry) in table.iter_mut().enumerate() {
        let w = f32::from(WEIGHT[index]) / 256.0;
        let s = strength * 4.0 * w * (1.0 - w);
        for (slot, channel) in entry.iter_mut().zip(channels) {
            *slot = (f32::from(channel) / 255.0 * s * 256.0).round() as u16;
        }
    }
    Some(table)
}

/// The field's values (0 to 1, per cell), its feather (a fraction of the
/// range) and its origin, for `spec` on `dims`.
fn values(
    spec: &Spec,
    dims: (u32, u32),
    light: Option<&Light>,
) -> (Vec<f32>, f32, Option<(f64, f64)>) {
    let (gw, gh) = cells(dims);
    let (gwu, ghu) = (gw as usize, gh as usize);
    let (w, h) = (f64::from(dims.0), f64::from(dims.1));
    let cell = f64::from(CELL);
    // Cell centers, clamped to the output (the last cell may be partial).
    let center = |i: usize, j: usize| {
        (
            ((i as f64 + 0.5) * cell).min(w),
            ((j as f64 + 0.5) * cell).min(h),
        )
    };
    let mut v = vec![0f32; gwu * ghu];
    let fill = |v: &mut Vec<f32>, f: &dyn Fn(f64, f64, usize) -> f32| {
        for j in 0..ghu {
            for i in 0..gwu {
                let (x, y) = center(i, j);
                v[j * gwu + i] = f(x, y, j * gwu + i);
            }
        }
    };
    let px_feather = |range: f64| {
        let px = f64::from(feather_px(spec, dims));
        (px / range.max(1e-9)) as f32
    };
    match spec.kind {
        Kind::None | Kind::Fade => (v, MAX_FEATHER, None),
        Kind::Wipe => {
            let (dx, dy, lo, span) = projection(spec.angle_deg, dims);
            fill(&mut v, &|x, y, _| {
                ((x.mul_add(dx, y * dy) - lo) / span) as f32
            });
            (v, px_feather(span), None)
        }
        Kind::Grow => {
            let pos = spec.pos.unwrap_or((0.5, 0.5));
            let origin = (pos.0 * w, pos.1 * h);
            let far = farthest(origin, dims);
            fill(&mut v, &|x, y, _| {
                ((x - origin.0).hypot(y - origin.1) / far) as f32
            });
            (v, px_feather(far), Some(origin))
        }
        Kind::Bloom => {
            let luma = luma(light, gwu, ghu);
            let origin = match spec.pos {
                Some(pos) => (pos.0 * w, pos.1 * h),
                None => brightest(&luma, gwu, ghu).unwrap_or((w / 2.0, h / 2.0)),
            };
            let far = farthest(origin, dims);
            fill(&mut v, &|x, y, k| {
                ((x - origin.0).hypot(y - origin.1) / far) as f32 - BLOOM_PULL * luma[k]
            });
            normalize(&mut v);
            (v, BLOOM_FEATHER, Some(origin))
        }
        Kind::Curtain => {
            let luma = luma(light, gwu, ghu);
            let (dx, dy, lo, span) = projection(spec.angle_deg, dims);
            fill(&mut v, &|x, y, k| {
                ((x.mul_add(dx, y * dy) - lo) / span) as f32 - CURTAIN_PULL * luma[k]
            });
            normalize(&mut v);
            (v, CURTAIN_FEATHER, None)
        }
        Kind::Dawn | Kind::Dusk => {
            let dawn = spec.kind == Kind::Dawn;
            let mut light = luma(light, gwu, ghu);
            // Softened first, so a small dark patch turns with its
            // surroundings rather than late, as a cut-out; then equalized so
            // a low-contrast picture still spreads over the whole range.
            let mut scratch = vec![0f32; gwu.max(ghu)];
            blur(
                &mut light,
                gwu,
                ghu,
                soften_radius(gwu, ghu),
                2,
                &mut scratch,
            );
            equalize(&mut light);
            fill(&mut v, &|_, y, k| {
                let l = light[k];
                let down = (y / h) as f32;
                if dawn {
                    1.0 - l + LIGHT_TILT * down
                } else {
                    l + LIGHT_TILT * (1.0 - down)
                }
            });
            // Smoothed once more before ranking, so the front stays a
            // front rather than a scatter of cells.
            blur(&mut v, gwu, ghu, 1, 1, &mut scratch);
            equalize(&mut v);
            (v, LIGHT_FEATHER, None)
        }
    }
}

/// How far dawn and dusk soften the light before equalizing it, in cells:
/// a twelfth of the shorter side (11 cells, 88 px, at 1080p), so the front
/// follows the picture's large masses of light and a small dark patch turns
/// with its surroundings rather than last, as a cut-out.
pub fn soften_radius(gw: usize, gh: usize) -> usize {
    ((gw.min(gh) as f64 / 12.0).round() as usize).max(1)
}

/// The sweep direction for `angle_deg` (wipe's convention), and the
/// projection's minimum and span over the four corners.
fn projection(angle_deg: f64, dims: (u32, u32)) -> (f64, f64, f64, f64) {
    let radians = super::normalize_angle(angle_deg).to_radians();
    let (dx, dy) = (radians.cos(), radians.sin());
    let (w, h) = (f64::from(dims.0), f64::from(dims.1));
    let corners = [0.0, w * dx, h * dy, w.mul_add(dx, h * dy)];
    let lo = corners.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = corners.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (dx, dy, lo, (hi - lo).max(1e-9))
}

/// The farthest corner's distance from `origin` (at least a hair, so a
/// division by it is defined).
fn farthest(origin: (f64, f64), dims: (u32, u32)) -> f64 {
    let (w, h) = (f64::from(dims.0), f64::from(dims.1));
    [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
        .into_iter()
        .map(|(x, y)| (x - origin.0).hypot(y - origin.1))
        .fold(1e-9_f64, f64::max)
}

/// The light as fractions per cell, lightly blurred (one cell, twice):
/// flat mid-grey without one.
fn luma(light: Option<&Light>, gw: usize, gh: usize) -> Vec<f32> {
    match light {
        None => vec![0.5; gw * gh],
        Some(light) => {
            let mut v: Vec<f32> = light.v.iter().map(|&l| f32::from(l) / 255.0).collect();
            let mut scratch = vec![0f32; gw.max(gh)];
            blur(&mut v, gw, gh, 1, 2, &mut scratch);
            v
        }
    }
}

/// The brightest region of the light in buffer pixels: the light blurred
/// hard (about a twenty-fourth of the shorter side, three times), less a
/// mild pull toward the center so an evenly bright sky does not win at the
/// top edge. `None` when no region stands [`BRIGHT_MARGIN`] above the mean.
pub fn brightest(luma: &[f32], gw: usize, gh: usize) -> Option<(f64, f64)> {
    let mut v = luma.to_vec();
    let mut scratch = vec![0f32; gw.max(gh)];
    let radius = ((gw.min(gh) as f64 / 24.0).round() as usize).max(2);
    blur(&mut v, gw, gh, radius, 3, &mut scratch);
    let mean = v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len().max(1) as f64;
    let (cx, cy) = (gw as f64 / 2.0, gh as f64 / 2.0);
    let far = cx.hypot(cy).max(1e-9);
    let mut best = None;
    let mut best_score = f64::NEG_INFINITY;
    for j in 0..gh {
        for i in 0..gw {
            let k = j * gw + i;
            let off = (i as f64 + 0.5 - cx).hypot(j as f64 + 0.5 - cy) / far;
            let score = f64::from(v[k]) - f64::from(CENTER_PULL) * off;
            if score > best_score {
                best_score = score;
                best = Some(k);
            }
        }
    }
    let best = best?;
    if f64::from(v[best]) - mean < f64::from(BRIGHT_MARGIN) {
        return None;
    }
    let cell = f64::from(CELL);
    Some((
        ((best % gw) as f64 + 0.5) * cell,
        ((best / gw) as f64 + 0.5) * cell,
    ))
}

/// A separable box blur of `radius` cells, `passes` times, in place, edges
/// clamped. `scratch` holds at least `max(gw, gh)` values.
pub fn blur(
    v: &mut [f32],
    gw: usize,
    gh: usize,
    radius: usize,
    passes: usize,
    scratch: &mut [f32],
) {
    if radius == 0 || gw == 0 || gh == 0 {
        return;
    }
    let n = (2 * radius + 1) as f32;
    for _ in 0..passes {
        blur_rows(v, gw, gh, radius, n, scratch);
        blur_cols(v, gw, gh, radius, n, scratch);
    }
}

fn blur_rows(v: &mut [f32], gw: usize, gh: usize, radius: usize, n: f32, scratch: &mut [f32]) {
    for j in 0..gh {
        let row = &mut v[j * gw..(j + 1) * gw];
        scratch[..gw].copy_from_slice(row);
        slide(&scratch[..gw], radius, n, |k, x| row[k] = x);
    }
}

fn blur_cols(v: &mut [f32], gw: usize, gh: usize, radius: usize, n: f32, scratch: &mut [f32]) {
    for i in 0..gw {
        for j in 0..gh {
            scratch[j] = v[j * gw + i];
        }
        slide(&scratch[..gh], radius, n, |k, x| v[k * gw + i] = x);
    }
}

/// One line of the box blur: the sliding sum over `2 * radius + 1` values,
/// edges clamped, the way the lab's `blurGrid` runs it.
fn slide(line: &[f32], radius: usize, n: f32, mut put: impl FnMut(usize, f32)) {
    let len = line.len() as isize;
    let at = |k: isize| line[k.clamp(0, len - 1) as usize];
    let r = radius as isize;
    let mut acc = 0f32;
    for k in -r..=r {
        acc += at(k);
    }
    for k in 0..len {
        put(k as usize, acc / n);
        acc += at(k + r + 1) - at(k - r);
    }
}

/// Rescales `v` to span `[0, 1]`; a flat field becomes all zeros.
pub fn normalize(v: &mut [f32]) {
    let lo = v.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = hi - lo;
    for x in v.iter_mut() {
        *x = if span > 1e-9 { (*x - lo) / span } else { 0.0 };
    }
}

/// Replaces each value by its rank (ties share their middle rank) over a
/// [`BINS`]-bin histogram, rescaled to `[0, 1]`: the same share of cells
/// turns per unit of `A` whatever the picture's histogram. A flat input
/// becomes all zeros.
pub fn equalize(v: &mut [f32]) {
    let n = v.len();
    let lo = v.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = hi - lo;
    if n < 2 || span.is_nan() || span <= 1e-9 {
        v.fill(0.0);
        return;
    }
    let bin = |x: f32| (((x - lo) / span * BINS as f32) as usize).min(BINS - 1);
    let mut counts = vec![0u32; BINS];
    for &x in v.iter() {
        counts[bin(x)] += 1;
    }
    // Each bin's middle rank: those below it, plus half its own less one.
    let mut ranks = vec![0f32; BINS];
    let mut below = 0u32;
    for (rank, &count) in ranks.iter_mut().zip(&counts) {
        *rank = below as f32 + (count.max(1) - 1) as f32 / 2.0;
        below += count;
    }
    for x in v.iter_mut() {
        *x = ranks[bin(*x)];
    }
    normalize(v);
}
