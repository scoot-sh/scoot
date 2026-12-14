//! Corner shapes: which curve a rounded corner follows
//! ([`CornerProfile`]), and the per-radius tables every consumer of that
//! curve reads ([`CornerMask`]).
//!
//! # One coverage function, three cuts
//!
//! Everything here derives from [`CornerMask::coverage`]: how much of one
//! corner pixel lies inside the window's rounded rect, as a byte. The window
//! clip, the ring paint and the anti-aliasing fringe all read the same
//! function through the same mask, so their edges agree by construction:
//!
//! - [`CornerMask::staircase`]: the pixel-center cut (a pixel draws iff its
//!   center is inside the curve). What a window with no ring around it is
//!   cut by: the color just outside its corner is unknown (wallpaper,
//!   another window), so there is nothing to blend toward.
//! - [`CornerMask::smooth`]: the zero-coverage cut (a pixel is cut iff no
//!   part of it is inside). What a ringed window is cut by: its partly
//!   covered pixels are drawn, and the fringe above them blends the ring
//!   color back in at `255 - coverage` (see `fringe.rs`). The ring's inner
//!   edge is this same cut, so window and ring tile the corner with no gap
//!   and no overlap. (Under a translucent ring the window is cut at
//!   [`CornerMask::full`] instead and draws these pixels at their coverage,
//!   over the ring: see `blend.rs`.)
//! - [`CornerMask::full`]: the full-coverage cut (the first pixel wholly
//!   inside). Past it, coverage is 255: the ring paint and the fringe build
//!   stop evaluating the curve there.
//!
//! Only these three `radius`-long rows are stored; per-pixel coverage is
//! computed on demand, and only between `smooth` and `full`, where it is
//! neither 0 nor 255. A mask is a few hundred bytes at any radius a screen
//! can show, so the cache below holds them without a size budget beyond its
//! entry count.
//!
//! # The coverage estimate
//!
//! A signed-distance estimate, the same one scootui's rounded fills use: the
//! pixel center's distance from the curve, clamped to one pixel either way
//! (`0.5 - distance`). Exact for a straight edge, within a percent or so on
//! a curve of the radii people configure, and cheap -- one `hypot` for a
//! circle. For the continuous profile the distance is the superellipse's
//! implicit function over its gradient, the standard first-order estimate;
//! at exponent 2 it reduces to the circle's exactly.
//!
//! # Offset curves: the ring's outer edge
//!
//! A ring of thickness `t` must be `t` thick everywhere, so its outer edge
//! is the window curve pushed out by `t` along its normal: the true offset
//! curve ([`CornerMask::offset`]). For a circle that is just the circle
//! `t` larger, and the offset mask is the plain mask at `radius + t`. A
//! superellipse's offset is not a superellipse: the same curve scaled to
//! `radius + t` runs about 14 % thicker across the diagonal than along the
//! edges (at the continuous exponent, `sqrt(2) * 2^(-1/n)` times `t`). So a
//! continuous offset mask measures each pixel's exact Euclidean distance to
//! the window's curve (a bisection along the curve for the foot of the
//! normal, see [`CornerMask::offset_distance`]) and subtracts `t`. The
//! tables are built row by row from the row above
//! ([`CornerMask::build_offset_tables`]), so the solve runs only where it
//! decides a cut or a stored coverage: about as many solves as the corner
//! has partly covered pixels, within a small factor of a plain mask's
//! build. Every mask stores the partly covered pixels' coverage, so
//! painting reads bytes and never evaluates the curve.

use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

/// `[appearance] corner_profile`: the curve a rounded corner follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CornerProfile {
    /// A quarter circle of radius `corner_radius`. The default.
    #[default]
    Circular,
    /// A superellipse ("squircle") whose curvature falls to zero where it
    /// meets the straight edge, so the edge flows into the corner instead
    /// of turning at a visible seam -- the corner shape macOS and iOS draw.
    ///
    /// Sized so it reads as the same corner as a circular one of the same
    /// `corner_radius`: the curve starts [`CONTINUOUS_EXTENT`] times further
    /// from the corner, and its exponent is chosen so the curve crosses the
    /// diagonal exactly where the circle does (see [`continuous_exponent`]).
    Continuous,
}

/// How far from the corner a continuous curve starts, in circular radii.
/// The commonly measured value for the iOS continuous corner, which this
/// profile approximates.
pub const CONTINUOUS_EXTENT: f64 = 1.528;

/// The superellipse exponent for [`CornerProfile::Continuous`]: the `n` in
/// `|x|^n + |y|^n = 1` for which a curve [`CONTINUOUS_EXTENT`] radii long
/// crosses the diagonal at the same point as a circle of one radius.
///
/// The circle's diagonal crossing sits `1 - 1/sqrt(2)` radii in from the
/// corner; a superellipse in a box `E` long crosses at `E * (1 - 2^(-1/n))`.
/// Equating the two gives `n = -1 / log2(1 - (1 - 1/sqrt(2)) / E)`, about
/// 3.26. Any exponent above 2 has zero curvature where it meets the
/// straight edge, which is the property the profile is for.
pub fn continuous_exponent() -> f64 {
    let inset = (1.0 - FRAC_1_SQRT_2) / CONTINUOUS_EXTENT;
    -1.0 / (1.0 - inset).log2()
}

impl CornerProfile {
    /// The config spelling: `"circular"` or `"continuous"`, exactly (the
    /// config is case-sensitive everywhere else too).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "circular" => Some(Self::Circular),
            "continuous" => Some(Self::Continuous),
            _ => None,
        }
    }

    /// The config spelling of this profile; [`Self::parse`]'s inverse.
    pub fn name(self) -> &'static str {
        match self {
            Self::Circular => "circular",
            Self::Continuous => "continuous",
        }
    }

    /// How many pixels along each edge one corner occupies for a circular
    /// radius of `radius` pixels: the radius itself for a circle,
    /// [`CONTINUOUS_EXTENT`] times it for the continuous curve.
    pub fn extent(self, radius: f64) -> f64 {
        match self {
            Self::Circular => radius,
            Self::Continuous => radius * CONTINUOUS_EXTENT,
        }
    }
}

/// One corner's cut tables for a corner `radius` physical pixels on a side,
/// in one profile. Row `0` is the outermost row (the window's top edge for a
/// top corner), and every cut counts pixels in from the outer side edge.
/// Mirrored for the other three corners by the consumers.
///
/// `radius` here is the corner's extent (see [`CornerProfile::extent`]):
/// the side of the square the curve lives in, which is also what every
/// geometry consumer (the opaque cut, the ring strips) sizes by.
#[derive(Debug)]
pub struct CornerMask {
    radius: i32,
    /// How far this curve is pushed out from the profile's own curve (see
    /// [`CornerMask::offset`]): 0 for a window's corner, the ring thickness
    /// for a ring's outer edge. Always 0 for the circular profile, whose
    /// offset is a plain larger circle.
    offset: i32,
    profile: CornerProfile,
    /// The superellipse exponent (2 for a circle), resolved once.
    exponent: f64,
    staircase: Box<[i32]>,
    smooth: Box<[i32]>,
    full: Box<[i32]>,
    /// The coverage of every partly covered pixel, row by row: row `r`'s
    /// pixels `smooth(r)..full(r)` start at `partial_start[r]`.
    partial: Box<[u8]>,
    partial_start: Box<[u32]>,
    /// The same partly covered pixels as corner-local `(x, y, coverage)`,
    /// ordered by coverage: what a window drawn at its coverage walks, one
    /// draw per run of equal steps (see `rounded/blend.rs`). Empty for an
    /// offset mask, which no window is cut by.
    by_coverage: Box<[EdgePixel]>,
}

/// One partly covered corner pixel, in corner-local coordinates (row `y`
/// counted from the outer edge, `x` in from the side edge, as every cut
/// here), with its coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgePixel {
    pub x: i32,
    pub y: i32,
    pub coverage: u8,
}

impl CornerMask {
    /// Builds the tables for one radius. A non-positive radius builds an
    /// empty mask that cuts nothing. `O(radius * log radius)` curve
    /// evaluations (a binary search per row per cut), so even an absurd
    /// radius builds without a hitch.
    pub fn new(radius: i32, profile: CornerProfile) -> Self {
        Self::offset(radius, 0, profile)
    }

    /// The tables for the curve `by` pixels outside a `radius` corner in
    /// `profile`, measured along the curve's normal: a ring's outer edge
    /// around a window whose corner is `radius` (see the module doc's
    /// offset section). The mask's own [`Self::radius`] is `radius + by`,
    /// the square the offset curve lives in. A circle's offset is the
    /// circle `by` larger, so the circular profile builds exactly
    /// `new(radius + by, Circular)`. Non-positive inputs count as 0.
    pub fn offset(radius: i32, by: i32, profile: CornerProfile) -> Self {
        let (radius, by) = (radius.max(0), by.max(0));
        let (extent, offset) = match profile {
            CornerProfile::Circular => (radius.saturating_add(by), 0),
            CornerProfile::Continuous => (radius.saturating_add(by), by),
        };
        let exponent = match profile {
            CornerProfile::Circular => 2.0,
            CornerProfile::Continuous => continuous_exponent(),
        };
        let mut mask = Self {
            radius: extent,
            offset,
            profile,
            exponent,
            staircase: Box::default(),
            smooth: Box::default(),
            full: Box::default(),
            partial: Box::default(),
            partial_start: Box::default(),
            by_coverage: Box::default(),
        };
        if offset > 0 {
            mask.build_offset_tables();
            return mask;
        }
        let radius = extent;
        // The searches read only the radius, offset, profile and exponent,
        // never the tables being filled.
        let staircase = (0..radius)
            .map(|row| mask.first(|x| mask.center_inside(x, row)))
            .collect();
        let smooth = (0..radius)
            .map(|row| mask.first(|x| mask.raw_coverage(x, row) > 0))
            .collect();
        let full = (0..radius)
            .map(|row| mask.first(|x| mask.raw_coverage(x, row) == 255))
            .collect();
        mask.staircase = staircase;
        mask.smooth = smooth;
        mask.full = full;
        let mut partial = Vec::new();
        let mut partial_start = Vec::with_capacity(radius as usize);
        for row in 0..radius {
            // At most `radius` per row and `radius` rows: an absurd radius
            // is clamped to half the window long before this could pass
            // `u32` (and `effective_radius` bounds it by the output).
            partial_start.push(u32::try_from(partial.len()).unwrap_or(u32::MAX));
            partial.extend((mask.smooth(row)..mask.full(row)).map(|x| mask.raw_coverage(x, row)));
        }
        let mut by_coverage: Vec<EdgePixel> = (0..radius)
            .flat_map(|y| {
                let mask = &mask;
                (mask.smooth(y)..mask.full(y)).map(move |x| EdgePixel {
                    x,
                    y,
                    coverage: mask.raw_coverage(x, y),
                })
            })
            .collect();
        by_coverage.sort_unstable_by_key(|pixel| (pixel.coverage, pixel.y, pixel.x));
        mask.by_coverage = by_coverage.into_boxed_slice();
        mask.partial = partial.into_boxed_slice();
        mask.partial_start = partial_start.into_boxed_slice();
        mask
    }

    /// Every partly covered pixel of the corner, ordered by coverage (see
    /// [`EdgePixel`]). Empty for an offset mask.
    pub fn by_coverage(&self) -> &[EdgePixel] {
        &self.by_coverage
    }

    /// The corner's extent in physical pixels (what it was built for).
    pub fn radius(&self) -> i32 {
        self.radius
    }

    pub fn profile(&self) -> CornerProfile {
        self.profile
    }

    /// How far this curve lies outside the profile's own (see
    /// [`Self::offset`]); 0 for every circular mask.
    pub fn offset_by(&self) -> i32 {
        self.offset
    }

    /// Pixels the pixel-center rule cuts from corner row `row`; 0 outside
    /// `0..radius`.
    pub fn staircase(&self, row: i32) -> i32 {
        Self::row(&self.staircase, row)
    }

    /// Pixels with no coverage at all at the start of corner row `row`; 0
    /// outside `0..radius`.
    pub fn smooth(&self, row: i32) -> i32 {
        Self::row(&self.smooth, row)
    }

    /// The first fully covered pixel of corner row `row`; 0 outside
    /// `0..radius`.
    pub fn full(&self, row: i32) -> i32 {
        Self::row(&self.full, row)
    }

    /// The cut for `row` under the chosen rule: [`Self::smooth`] when the
    /// window is anti-aliased, [`Self::staircase`] otherwise.
    pub fn cut(&self, row: i32, smooth: bool) -> i32 {
        if smooth {
            self.smooth(row)
        } else {
            self.staircase(row)
        }
    }

    /// The coverage (0 to 255) of corner pixel `(x, y)`, consistent with the
    /// cut tables by construction: 0 before [`Self::smooth`], 255 from
    /// [`Self::full`] on (and everywhere outside the corner square), the
    /// curve estimate in between. Every consumer reads coverage through
    /// this, so no two of them can disagree about a pixel.
    pub fn coverage(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.radius || y >= self.radius {
            return 255;
        }
        let smooth = self.smooth(y);
        if x < smooth {
            0
        } else if x >= self.full(y) {
            255
        } else {
            // `y` is in `0..radius` and `x` in `smooth..full` here, so both
            // lookups are in range by construction; the fallback is the
            // curve itself, never a panic.
            usize::try_from(y)
                .ok()
                .and_then(|row| self.partial_start.get(row))
                .and_then(|&start| self.partial.get(start as usize + (x - smooth) as usize))
                .copied()
                .unwrap_or_else(|| self.raw_coverage(x, y))
        }
    }

    fn row(cuts: &[i32], row: i32) -> i32 {
        usize::try_from(row)
            .ok()
            .and_then(|row| cuts.get(row))
            .copied()
            .unwrap_or(0)
    }

    /// The first `x` in `0..=radius` for which `inside` holds, assuming it
    /// is monotone along the row (false then true): the curve is convex, so
    /// moving inward along a row only moves toward the inside. Pinned for
    /// every radius `1..=64` in both profiles by a test that checks every
    /// pixel, so a profile that broke the assumption would fail there.
    fn first(&self, inside: impl Fn(i32) -> bool) -> i32 {
        let (mut lo, mut hi) = (0, self.radius);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if inside(mid) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        lo
    }

    /// Whether corner pixel `(x, y)`'s center lies inside the curve.
    fn center_inside(&self, x: i32, y: i32) -> bool {
        if self.offset > 0 {
            let (u, v) = self.centered(x, y);
            return self.offset_distance(u, v) < f64::from(self.offset);
        }
        match self.profile {
            // The same closed form as the window clip (`cut_width`), so a circular
            // staircase matches it exactly.
            CornerProfile::Circular => x >= super::cut_width(self.radius, y),
            CornerProfile::Continuous => {
                let (p, q) = self.normalized(x, y);
                p.powf(self.exponent) + q.powf(self.exponent) < 1.0
            }
        }
    }

    /// Corner pixel `(x, y)`'s center relative to the curve's center, in
    /// radii: `(1, 1)` is the outer corner, `(0, 0)` the center. Both are
    /// positive for any pixel in the corner square.
    fn normalized(&self, x: i32, y: i32) -> (f64, f64) {
        let r = f64::from(self.radius);
        (
            (r - (f64::from(x) + 0.5)) / r,
            (r - (f64::from(y) + 0.5)) / r,
        )
    }

    /// Corner pixel `(x, y)`'s center relative to the curve's center, in
    /// pixels: both positive for any pixel in the corner square.
    fn centered(&self, x: i32, y: i32) -> (f64, f64) {
        let r = f64::from(self.radius);
        (r - (f64::from(x) + 0.5), r - (f64::from(y) + 0.5))
    }

    /// The exact Euclidean distance from `(u, v)` (pixels from the curve's
    /// center, both positive) to the profile's own curve -- the one this
    /// offset mask is pushed out from, `E = radius - offset` pixels from
    /// the center along each axis -- or 0 inside it.
    ///
    /// The curve is symmetric about the diagonal and so is the distance, so
    /// take `u >= v`: the foot of the normal then lies on the half of the
    /// curve below the diagonal, `(x(y), y)` for `y` in `0..=y_d` with
    /// `x(y) = (E^n - y^n)^(1/n)` and `y_d = E 2^(-1/n)`. Along it,
    /// `(S - P) . (x'(y), 1)` runs from `-v` at `y = 0` to `u - v >= 0` at
    /// the diagonal and crosses zero once, at the foot (the outward normals
    /// of a convex curve never cross), so a bisection on `y` finds it.
    ///
    /// The iteration count is derived, not guessed. `|S'(y)| <= sqrt(2)` on
    /// this half, so after the halvings leave a bracket `w` wide in `y`, its
    /// midpoint is at most `w / sqrt(2)` of arc from the foot, and the
    /// distance there is off by at most `arc^2 (1 / (2d) + k / 2)` (second
    /// order: the first-order term vanishes at the foot; `k` is the
    /// curvature, at most `(n - 1) 2^(1/n) / (sqrt(2) E)`, about `2 / E`, at
    /// the diagonal). Every distance the tables compare lies within half a
    /// pixel of the offset (at least 1), so `d >= 0.5`. With `w <= 1/64` px
    /// and `E >= 1` that is under `4e-4` px, a fifth of a coverage step
    /// (`1/510`). So `ceil(log2(64 y_d))` halvings: 10 at `E = 15`, 16 at
    /// `E = 1000`.
    fn offset_distance(&self, u: f64, v: f64) -> f64 {
        let e = f64::from(self.radius - self.offset);
        if e <= 0.0 {
            // A square corner's offset is the circle around its point.
            return u.hypot(v);
        }
        let n = self.exponent;
        if (u / e).powf(n) + (v / e).powf(n) <= 1.0 {
            return 0.0;
        }
        let (u, v) = if u >= v { (u, v) } else { (v, u) };
        let e_n = e.powf(n);
        let diagonal = e * 2f64.powf(-1.0 / n);
        let x_at = |y: f64| (e_n - y.powf(n)).max(0.0).powf(1.0 / n);
        let halvings = (64.0 * diagonal).log2().ceil().clamp(1.0, 60.0) as u32;
        let (mut lo, mut hi) = (0.0_f64, diagonal);
        for _ in 0..halvings {
            let y = 0.5 * (lo + hi);
            let y_n = y.powf(n);
            let x_n = (e_n - y_n).max(f64::MIN_POSITIVE);
            let x = x_n.powf(1.0 / n);
            // x'(y) = -(y / x)^(n - 1) = -(y^n / x^n) (x / y); x > 0 below
            // the diagonal and y > 0 past the first halving's midpoint.
            let slope = -(y_n / x_n) * (x / y);
            if (x - u) * slope + (y - v) < 0.0 {
                lo = y;
            } else {
                hi = y;
            }
        }
        let y = 0.5 * (lo + hi);
        (u - x_at(y)).hypot(v - y)
    }

    /// The signed distance of corner pixel `(x, y)`'s center past this
    /// offset mask's curve (positive outside), and its coverage byte: the
    /// one evaluation every table of an offset mask is read from.
    fn offset_sample(&self, x: i32, y: i32) -> (f64, u8) {
        let (u, v) = self.centered(x, y);
        let distance = self.offset_distance(u, v) - f64::from(self.offset);
        let coverage = ((0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u8;
        (distance, coverage)
    }

    /// The tables of an offset mask, row by row, with the exact distance
    /// evaluated only where it decides something.
    ///
    /// Coverage never falls moving inward along a row, nor moving inward
    /// from row to row (the offset shape is convex and symmetric, so a
    /// pixel nearer the center is no further outside it), so row `r`'s
    /// smooth cut is at most row `r - 1`'s: a search galloping down from
    /// it finds the new cut in about `2 log2(step)` samples, and the steps
    /// sum to `radius` over the rows. From the smooth cut, one walk inward
    /// through the partly covered pixels yields the staircase cut, the
    /// full cut and the stored coverage together, sampling each pixel once.
    /// That is `O(radius)` distance solves where the plain build's binary
    /// searches take `O(radius log radius)` estimates, and the tables are
    /// the ones those searches would find (a test holds them equal).
    fn build_offset_tables(&mut self) {
        let radius = self.radius;
        let rows = radius as usize;
        let (mut staircase, mut smooth, mut full) = (
            Vec::with_capacity(rows),
            Vec::with_capacity(rows),
            Vec::with_capacity(rows),
        );
        let mut partial = Vec::new();
        let mut partial_start = Vec::with_capacity(rows);
        // Row -1's cut: the whole row, every pixel cut.
        let mut above = radius;
        for row in 0..radius {
            let covered = |x: i32| x >= radius || self.offset_sample(x, row).1 > 0;
            let cut = gallop_down(above, covered);
            above = cut;
            partial_start.push(u32::try_from(partial.len()).unwrap_or(u32::MAX));
            let mut stair = None;
            let mut x = cut;
            while x < radius {
                let (distance, coverage) = self.offset_sample(x, row);
                if stair.is_none() && distance < 0.0 {
                    stair = Some(x);
                }
                if coverage == 255 {
                    break;
                }
                partial.push(coverage);
                x += 1;
            }
            smooth.push(cut);
            staircase.push(stair.unwrap_or(x));
            full.push(x);
        }
        self.staircase = staircase.into_boxed_slice();
        self.smooth = smooth.into_boxed_slice();
        self.full = full.into_boxed_slice();
        self.partial = partial.into_boxed_slice();
        self.partial_start = partial_start.into_boxed_slice();
    }

    /// The curve estimate itself (see the module doc), unclamped by the
    /// cut tables.
    fn raw_coverage(&self, x: i32, y: i32) -> u8 {
        let r = f64::from(self.radius);
        let (p, q) = self.normalized(x, y);
        let distance = if self.offset > 0 {
            let (u, v) = self.centered(x, y);
            self.offset_distance(u, v) - f64::from(self.offset)
        } else {
            self.curve_distance(r, p, q)
        };
        ((0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// The profile's own signed-distance estimate (see the module doc) for
    /// the normalized center `(p, q)` of a mask `r` pixels on a side.
    fn curve_distance(&self, r: f64, p: f64, q: f64) -> f64 {
        match self.profile {
            CornerProfile::Circular => r * (p.hypot(q) - 1.0),
            CornerProfile::Continuous => {
                let n = self.exponent;
                let rho = (p.powf(n) + q.powf(n)).powf(1.0 / n);
                let gradient = p.powf(n - 1.0).hypot(q.powf(n - 1.0)) / rho.powf(n - 1.0);
                r * (rho - 1.0) / gradient
            }
        }
    }
}

/// The first `x` in `0..=hi` for which `inside` holds, given that it holds
/// at `hi` and is monotone (false, then true): steps down from `hi` by
/// doubling strides until it finds a pixel outside, then bisects the last
/// stride. `O(log(hi - answer))` calls, so a cut that barely moved from
/// the row above costs two.
fn gallop_down(hi: i32, inside: impl Fn(i32) -> bool) -> i32 {
    let (mut hi, mut stride) = (hi.max(0), 1);
    let mut lo = loop {
        let probe = hi - stride;
        if probe < 0 {
            break 0;
        }
        if !inside(probe) {
            break probe + 1;
        }
        hi = probe;
        stride *= 2;
    };
    // The answer is in `lo..=hi`: `inside(hi)` holds, and everything below
    // `lo` is outside (or `lo` is 0).
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if inside(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// How many masks the cache keeps. A session uses one radius per scale and
/// profile, plus one per window small enough to clamp it (see
/// `effective_radius`), so a handful are live at once; past this many the
/// least recently used is rebuilt on its next use, which is cheap.
const MASK_CACHE_ENTRIES: usize = 32;

/// The shared [`CornerMask`]s, keyed by radius and profile, so every window
/// with the same corner reads one set of tables instead of rebuilding them
/// per frame. Lookups hand out an `Arc` (a reference-count bump, no
/// allocation); a miss builds and inserts, evicting the least recently used
/// entry past [`MASK_CACHE_ENTRIES`].
#[derive(Debug, Default)]
pub struct CornerMasks {
    entries: Vec<(Arc<CornerMask>, u64)>,
    tick: u64,
}

impl CornerMasks {
    /// The mask for `radius` in `profile`, built on first use.
    pub fn get(&mut self, radius: i32, profile: CornerProfile) -> Arc<CornerMask> {
        self.get_offset(radius, 0, profile)
    }

    /// The mask for the curve `by` pixels outside a `radius` corner in
    /// `profile` (see [`CornerMask::offset`]), built on first use. A
    /// circular offset shares the plain mask at `radius + by`.
    pub fn get_offset(&mut self, radius: i32, by: i32, profile: CornerProfile) -> Arc<CornerMask> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let (radius, by) = (radius.max(0), by.max(0));
        let (extent, offset) = match profile {
            CornerProfile::Circular => (radius.saturating_add(by), 0),
            CornerProfile::Continuous => (radius.saturating_add(by), by),
        };
        if let Some((mask, used)) = self.entries.iter_mut().find(|(mask, _)| {
            mask.radius == extent && mask.offset == offset && mask.profile == profile
        }) {
            *used = tick;
            return Arc::clone(mask);
        }
        let mask = Arc::new(CornerMask::offset(radius, by, profile));
        if self.entries.len() >= MASK_CACHE_ENTRIES
            && let Some(oldest) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(index, _)| index)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push((Arc::clone(&mask), tick));
        mask
    }

    /// How many masks are cached. Test-only.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests;
