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
//!   and no overlap.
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
    profile: CornerProfile,
    /// The superellipse exponent (2 for a circle), resolved once.
    exponent: f64,
    staircase: Box<[i32]>,
    smooth: Box<[i32]>,
    full: Box<[i32]>,
}

impl CornerMask {
    /// Builds the tables for one radius. A non-positive radius builds an
    /// empty mask that cuts nothing. `O(radius * log radius)` curve
    /// evaluations (a binary search per row per cut), so even an absurd
    /// radius builds without a hitch.
    pub fn new(radius: i32, profile: CornerProfile) -> Self {
        let radius = radius.max(0);
        let exponent = match profile {
            CornerProfile::Circular => 2.0,
            CornerProfile::Continuous => continuous_exponent(),
        };
        let mut mask = Self {
            radius,
            profile,
            exponent,
            staircase: Box::default(),
            smooth: Box::default(),
            full: Box::default(),
        };
        // The searches read only the radius, profile and exponent, never the
        // tables being filled.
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
        mask
    }

    /// The corner's extent in physical pixels (what it was built for).
    pub fn radius(&self) -> i32 {
        self.radius
    }

    pub fn profile(&self) -> CornerProfile {
        self.profile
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
        if x < self.smooth(y) {
            0
        } else if x >= self.full(y) {
            255
        } else {
            self.raw_coverage(x, y)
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
        match self.profile {
            // The closed form the window clip has always used, so a circular
            // staircase is exactly what it was before profiles existed.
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

    /// The curve estimate itself (see the module doc), unclamped by the
    /// cut tables.
    fn raw_coverage(&self, x: i32, y: i32) -> u8 {
        let r = f64::from(self.radius);
        let (p, q) = self.normalized(x, y);
        let distance = match self.profile {
            CornerProfile::Circular => r * (p.hypot(q) - 1.0),
            CornerProfile::Continuous => {
                let n = self.exponent;
                let rho = (p.powf(n) + q.powf(n)).powf(1.0 / n);
                let gradient = p.powf(n - 1.0).hypot(q.powf(n - 1.0)) / rho.powf(n - 1.0);
                r * (rho - 1.0) / gradient
            }
        };
        ((0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u8
    }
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
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let radius = radius.max(0);
        if let Some((mask, used)) = self
            .entries
            .iter_mut()
            .find(|(mask, _)| mask.radius == radius && mask.profile == profile)
        {
            *used = tick;
            return Arc::clone(mask);
        }
        let mask = Arc::new(CornerMask::new(radius, profile));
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
