//! Wallpaper aspects: which file beside an image an output shows, by its
//! shape.
//!
//! A look can bake its scene at several aspects (16:9, 16:10, 21:9, 9:16)
//! so an ultrawide or a portrait output gets a picture composed for it
//! rather than a cover-crop of the 16:9 one. A section's `aspects` lists
//! them, `"16:9,16:10,21:9,9:16"`: **the first is the image's own aspect**,
//! and each other is a file beside the image, the image's name with
//! `.<W>x<H>` before its extension ([`file_for`]): `wallpaper.21x9.webp`
//! beside `wallpaper.webp`, `wallpaper.night.21x9.webp` beside a night
//! variant's `wallpaper.night.webp`. So aspects and variants compose with
//! one key.
//!
//! **The rule**, shared with the design lab (the cases in
//! `lab/tests/fixtures/wallpaper-aspects.json`, which both sides test):
//! an output shows the listed aspect nearest its own, the smallest `max(r, a) / min(r, a)` of its
//! ratio `r` and the aspect's `a`, compared exactly in integers (no float
//! can make two machines disagree); on a tie the one listed first; an
//! output with no size yet takes the first. Pure: no file here. A file
//! that is missing is the worker's to fall back from (`daemon::worker`).

use std::fmt;

#[cfg(test)]
mod tests;

/// The most aspects a list takes.
pub const MAX_ASPECTS: usize = 8;
/// The largest side of an aspect, `100:1` at most.
pub const MAX_SIDE: u32 = 100;

/// One `W:H`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aspect {
    pub w: u32,
    pub h: u32,
}

impl Aspect {
    /// Whether `self` and `other` are one shape (`16:9` and `32:18`).
    fn same_shape(self, other: Self) -> bool {
        u64::from(self.w) * u64::from(other.h) == u64::from(other.w) * u64::from(self.h)
    }

    /// How far `(width, height)` is from this aspect: `max / min` of the
    /// two ratios as a fraction `(numerator, denominator)`, both nonzero.
    fn distance(self, (width, height): (u32, u32)) -> (u64, u64) {
        let x = u64::from(width) * u64::from(self.h);
        let y = u64::from(height) * u64::from(self.w);
        (x.max(y), x.min(y))
    }
}

/// Why an `aspects` list is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AspectError {
    Empty,
    /// One entry, by position (from 1), that is not `W:H`.
    NotAspect(usize, String),
    /// One entry, by position, with a side outside 1 to [`MAX_SIDE`].
    Side(usize, String),
    OnlyOne,
    TooMany(usize),
    /// Two entries, by position, of one shape.
    SameShape(usize, usize),
}

impl fmt::Display for AspectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("`aspects` is empty: list the image's own aspect first, then the others, as W:H"),
            Self::NotAspect(at, text) => write!(f, "`aspects` entry {at} is {text:?}, not W:H (such as 21:9)"),
            Self::Side(at, text) => write!(f, "`aspects` entry {at} is {text:?}: each side is 1 to {MAX_SIDE}"),
            Self::OnlyOne => f.write_str(
                "`aspects` needs at least two: the image's own aspect first, then each other file's",
            ),
            Self::TooMany(count) => write!(f, "`aspects` lists {count}; at most {MAX_ASPECTS} are taken"),
            Self::SameShape(a, b) => write!(f, "`aspects` entries {a} and {b} are the same shape; one of them would never show"),
        }
    }
}

/// Parses `aspects` (see the module docs): comma-separated `W:H`, spaces
/// around an entry allowed, 2 to [`MAX_ASPECTS`], no two of one shape.
pub fn parse_list(text: &str) -> Result<Vec<Aspect>, AspectError> {
    if text.trim().is_empty() {
        return Err(AspectError::Empty);
    }
    let mut list: Vec<Aspect> = Vec::new();
    for (index, entry) in text.split(',').enumerate() {
        let at = index + 1;
        if at > MAX_ASPECTS {
            return Err(AspectError::TooMany(text.split(',').count()));
        }
        let entry = entry.trim_matches(' ');
        let not = || AspectError::NotAspect(at, entry.to_owned());
        let (w, h) = entry.split_once(':').ok_or_else(not)?;
        let side = |digits: &str| -> Result<u32, AspectError> {
            if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(not());
            }
            let value: u32 = digits.parse().map_err(|_| not())?;
            if value == 0 || value > MAX_SIDE {
                return Err(AspectError::Side(at, entry.to_owned()));
            }
            Ok(value)
        };
        let aspect = Aspect {
            w: side(w)?,
            h: side(h)?,
        };
        if let Some(other) = list.iter().position(|other| other.same_shape(aspect)) {
            return Err(AspectError::SameShape(other + 1, at));
        }
        list.push(aspect);
    }
    if list.len() < 2 {
        return Err(AspectError::OnlyOne);
    }
    Ok(list)
}

/// The index of the aspect in `list` an output of `dims` (pixels) shows
/// (see the module docs); 0 for an empty list or an output with no size.
/// The daemon picks through [`Candidates::pick`]; this list form is what
/// the shared cases check.
#[cfg(test)]
pub fn nearest(list: &[Aspect], dims: (u32, u32)) -> usize {
    nearest_in(list.iter().copied(), dims)
}

fn nearest_in(aspects: impl Iterator<Item = Aspect>, dims: (u32, u32)) -> usize {
    if dims.0 == 0 || dims.1 == 0 {
        return 0;
    }
    let mut best = 0;
    let mut best_distance: Option<(u64, u64)> = None;
    for (index, aspect) in aspects.enumerate() {
        let (n, d) = aspect.distance(dims);
        // n/d < bn/bd, exactly: each side is at most 2^32 * 100, so the
        // products fit a u128.
        let nearer = best_distance
            .is_none_or(|(bn, bd)| u128::from(n) * u128::from(bd) < u128::from(bn) * u128::from(d));
        if nearer {
            best = index;
            best_distance = Some((n, d));
        }
    }
    best
}

/// The file beside `image` for `aspect`: `.<W>x<H>` before the file
/// name's extension (the last `.` of the name, unless it leads it), or at
/// the end without one.
pub fn file_for(image: &str, aspect: Aspect) -> String {
    let name_at = image.rfind('/').map_or(0, |slash| slash + 1);
    let tag = format!(".{}x{}", aspect.w, aspect.h);
    match image[name_at..].rfind('.').filter(|&dot| dot > 0) {
        Some(dot) => {
            let at = name_at + dot;
            format!("{}{tag}{}", &image[..at], &image[at..])
        }
        None => format!("{image}{tag}"),
    }
}

/// One image's files by aspect: the image itself for the first, the file
/// beside it for each other. Made once, when a section is applied, so
/// starting a job allocates nothing for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidates {
    list: Vec<(Aspect, String)>,
}

impl Candidates {
    pub fn new(image: &str, aspects: &[Aspect]) -> Self {
        let list = aspects
            .iter()
            .enumerate()
            .map(|(index, &aspect)| {
                let file = if index == 0 {
                    image.to_owned()
                } else {
                    file_for(image, aspect)
                };
                (aspect, file)
            })
            .collect();
        Self { list }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// The file at `index` (0: the image itself).
    pub fn file(&self, index: usize) -> &str {
        self.list.get(index).map_or("", |(_, file)| file.as_str())
    }

    /// The index an output of `dims` shows ([`nearest`]), with no
    /// allocation.
    pub fn pick(&self, dims: (u32, u32)) -> usize {
        nearest_in(self.list.iter().map(|(aspect, _)| *aspect), dims)
    }
}
