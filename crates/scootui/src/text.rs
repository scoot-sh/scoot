//! Text: measuring and drawing a line with `ab_glyph`, through a bounded
//! glyph cache. Grayscale coverage, no hinting, no shaping and no kerning
//! (one glyph per character, advanced by its width), as M0 chose for a bar
//! whose first text is a clock.
//!
//! ## Fallback fonts
//!
//! A primary font and at most [`MAX_FALLBACKS`] fallbacks. A character is
//! drawn from the first font that has a glyph for it, in order; a font is
//! asked only about the characters the ones before it lack. A character no
//! font has draws the *primary's* `.notdef`, so a missing glyph is a visible
//! box, never a blank or a panic. Each font converts a size to its own
//! `PxScale` (fonts differ in units per em and in height), but the line's
//! vertical metrics are the primary's alone, so a fallback with a taller
//! ascent overflows its row rather than moving the bar's text. The cache key
//! carries the font, so two fonts' glyph ids never collide.
//!
//! ## Weights and italic
//!
//! [`Text::with_face`] adds a face of the primary's family beside it: a
//! weight (a variable font instanced there, or a Medium, SemiBold or Bold
//! file of the family) or an italic. A run asks for a [`Face`], a weight
//! (or the text's body weight, [`Text::with_body_weight`]) upright or
//! italic, and draws in the face that serves it best by CSS's
//! weight-matching rule (`text/face.rs`), the primary counting as regular
//! (400). A missing weight is the nearest face there is, never an error;
//! an italic run with no italic face is the upright face slanted
//! (`text/oblique.rs`). A character the picked face lacks is drawn from the
//! regular chain above, so a face missing a character costs the character
//! its weight, never its glyph. Each face is measured with the face it is
//! drawn with. The faces are loaded by the caller once, at load or reload;
//! nothing here reads a file, and a draw picks among at most [`MAX_FACES`]
//! with a few comparisons and no allocation.
//!
//! ## Tabular digits
//!
//! A [`Run`] with [`Digits::Tabular`] lays every digit `0` to `9` out at
//! the widest digit's advance, centered in it, so a number keeps its width
//! as its digits change (`text/tabular.rs` has the details). Measuring and
//! drawing both honor it, so a span measured tabular holds its ink.
//!
//! Out of scope, stated: shaping (ligatures, complex scripts, marks that
//! combine), right-to-left and bidirectional layout, and color emoji (the
//! rasterizer draws outlines in one color). A title in such a script draws
//! per codepoint, in logical order, and may look wrong.
//!
//! ## Sizes
//!
//! A size is the em in device pixels (the logical `--font-size` times the
//! output's scale). `ab_glyph`'s `PxScale` is the ascent-to-descent height,
//! not the em, so it is converted: `em × height ÷ units per em`, as M0's
//! spike does.
//!
//! ## The cache
//!
//! A glyph is rasterized the first time it is drawn at a size, and its
//! coverage kept: one arena of bytes, one sorted list of entries. Both are
//! bounded ([`MAX_GLYPHS`], [`MAX_ARENA`]); when either would be passed the
//! whole cache is dropped and refilled from what is drawn next, so an
//! endless stream of new characters (a window title, later) costs a
//! bounded amount of memory, not a growing one. A glyph too big to cache
//! ([`MAX_GLYPH`], 1 MiB: a glyph at a 1024-pixel em, `--font-size 256` at
//! scale 4, still fits) is rasterized straight onto the canvas each time.
//!
//! ## The rasterizer's own allocation
//!
//! `ab_glyph` rasterizes into a buffer of one `f32` per pixel of the
//! glyph's bounds, allocated for each rasterization. The bounds come from
//! the font file, so a hostile or broken font (coordinates near `i16::MAX`
//! at a small units-per-em) could ask for gigabytes. A glyph whose bounds
//! pass [`MAX_RASTER_SIDE`] on a side or [`MAX_RASTER`] pixels in all is
//! therefore not rasterized: it draws nothing. Real text stays far inside
//! both (a glyph at a 1024-pixel em is about 1,000 × 1,300).
//!
//! Control characters are neither measured nor drawn.

use ab_glyph::{Font, FontArc, GlyphId, OutlinedGlyph, PxScale, ScaleFont, point};

use crate::color::Color;
#[cfg(feature = "icons")]
use crate::icon::{self, Art, Bitmap};
use crate::paint::{Canvas, Span};

pub mod face;
mod oblique;
mod tabular;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod weight_tests;

pub use face::{Face, Weight};
use oblique::Sheared;
use tabular::Widest;
pub use tabular::{Digits, Run};

/// Fallback fonts at most, after the primary.
pub const MAX_FALLBACKS: usize = 2;
/// Cached glyphs at most, across every size.
pub const MAX_GLYPHS: usize = 512;
/// Coverage bytes cached at most.
pub const MAX_ARENA: usize = 4 * 1024 * 1024;
/// The largest glyph cached, in coverage bytes (a 1024-pixel square).
pub const MAX_GLYPH: usize = 1024 * 1024;
/// The longest side, in pixels, of a glyph that is rasterized at all.
pub const MAX_RASTER_SIDE: u32 = 4096;
/// The most pixels a glyph that is rasterized at all may cover: the
/// rasterizer's buffer is 4 bytes each, so at most 16 MiB, transiently.
pub const MAX_RASTER: usize = 4 * 1024 * 1024;

/// Faces of the primary's family beside it, at most: three weights and an
/// italic (`crate::font` loads no more).
pub const MAX_FACES: usize = 4;

/// The first face's font index: past the fallbacks, so no key collides.
const FACE0: usize = MAX_FALLBACKS + 1;

/// Character advances resolved at once: a direct-mapped table, so a line's
/// repeated characters do not go back to the font. A power of two.
const ADVANCES: usize = 256;

/// One resolved character, keyed by [`advance_key`].
type Advance = (u64, Option<Resolved>);

/// A face of the primary's family beside it.
struct Styled {
    weight: u16,
    italic: bool,
    /// A display optical size face: picked only by a [`Face`] that asks
    /// for one ([`Text::with_display_face`]).
    display: bool,
    font: FontArc,
}

/// The italic face's loader ([`Text::with_lazy_italic`]).
struct LazyItalic(Box<dyn FnOnce() -> Option<(u16, FontArc)> + Send>);

/// Where a [`Face`] lands: the font index it draws from first (0, the
/// primary, or a face's) and whether it is slanted synthetically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pick {
    font: usize,
    oblique: bool,
}

/// A character's cache key: the char, the size's bits, and the picked face,
/// mixed so every one of them reaches the low bits the slot reads.
fn advance_key(c: char, em: f32, pick: Pick) -> u64 {
    let face = pick.font as u64 | (u64::from(pick.oblique) << 32);
    let mut key = u64::from(c as u32) ^ (u64::from(em.to_bits()) << 32);
    key ^= face.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    key ^= key >> 33;
    key = key.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    key ^ (key >> 33)
}

impl Pick {
    /// The primary, upright.
    const PRIMARY: Self = Self {
        font: 0,
        oblique: false,
    };

    /// The pick's slot in [`Text`]'s table of widest digits: 0 the primary,
    /// then one per face.
    fn slot(self) -> usize {
        self.font.checked_sub(FACE0).map_or(0, |i| i + 1)
    }
}

/// One cached glyph: its coverage at `arena[offset..offset + w × h]`, and
/// where its top-left pixel sits from the pen on the baseline.
#[derive(Debug, Clone, Copy)]
struct Cached {
    key: u64,
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    offset: usize,
}

/// One character resolved against the font chain.
#[derive(Debug, Clone, Copy)]
struct Resolved {
    /// 0 the primary, then the fallbacks.
    font: usize,
    id: GlyphId,
    /// That font's scale for the size.
    scale: PxScale,
    /// In device pixels, unrounded.
    advance: f32,
    /// Slanted synthetically (an italic run with no italic face).
    oblique: bool,
}

/// A glyph ready to draw.
enum Glyph {
    Cached(Cached),
    Uncached(OutlinedGlyph),
}

/// A glyph's bounds as whole pixels, if they are finite and within the
/// rasterizer's bounds ([`MAX_RASTER_SIDE`], [`MAX_RASTER`]).
fn raster_size(width: f32, height: f32) -> Option<(u32, u32)> {
    let side = |length: f32| {
        (length.is_finite() && (0.0..=MAX_RASTER_SIDE as f32).contains(&length))
            .then_some(length as u32)
    };
    let (width, height) = (side(width)?, side(height)?);
    (width as usize * height as usize <= MAX_RASTER).then_some((width, height))
}

/// A font and its glyph cache.
pub struct Text {
    primary: FontArc,
    /// At most [`MAX_FALLBACKS`], in the order they are tried.
    fallbacks: Vec<FontArc>,
    /// Faces of the primary's family beside it, at most [`MAX_FACES`]:
    /// font index [`FACE0`] and on.
    faces: Vec<Styled>,
    /// The weight [`Face::BODY`] asks for.
    body: u16,
    /// The primary's own weight: regular, unless the caller made a weighted
    /// face the primary because regular is never drawn
    /// ([`Text::with_primary_weight`]).
    primary_weight: u16,
    /// Loads the family's italic face, once, at the first italic run that
    /// asks ([`Text::load_italic`]); until then an italic run is slanted.
    lazy_italic: Option<LazyItalic>,
    /// The widest digit of each face (the primary, then each of `faces`),
    /// found when the chain is set: what a [`Digits::Tabular`] run advances
    /// its digits by.
    widest: [Option<Widest>; 1 + MAX_FACES],
    /// Sorted by `key`.
    entries: Vec<Cached>,
    arena: Vec<u8>,
    /// Resolved characters, direct-mapped ([`ADVANCES`]).
    advances: std::cell::RefCell<[Advance; ADVANCES]>,
    /// Path and image icons at the sizes drawn (`crate::icon`).
    #[cfg(feature = "icons")]
    icons: icon::Cache,
}

/// A size's vertical metrics, in device pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// Above the baseline, positive.
    pub ascent: f32,
    /// Below the baseline, negative.
    pub descent: f32,
}

impl Metrics {
    /// The baseline that centers a line vertically in `height` rows.
    pub fn baseline(self, height: u32) -> i64 {
        let line = self.ascent - self.descent;
        let top = (height as f32 - line) / 2.0;
        (top + self.ascent).round() as i64
    }
}

impl Text {
    /// A text with `font` and no fallbacks: test support (the bar's own
    /// tests and the apps' integration tests build one from `testfont`),
    /// kept alongside `with_fallbacks` so those call sites move unchanged.
    pub fn new(font: FontArc) -> Self {
        Self::with_fallbacks(font, Vec::new())
    }

    /// `primary`, then `fallbacks` (only the first [`MAX_FALLBACKS`] are
    /// kept).
    pub fn with_fallbacks(primary: FontArc, mut fallbacks: Vec<FontArc>) -> Self {
        fallbacks.truncate(MAX_FALLBACKS);
        let mut text = Self {
            primary,
            fallbacks,
            faces: Vec::new(),
            body: face::REGULAR,
            primary_weight: face::REGULAR,
            lazy_italic: None,
            widest: [None; 1 + MAX_FACES],
            entries: Vec::new(),
            arena: Vec::new(),
            advances: std::cell::RefCell::new([(0, None); ADVANCES]),
            #[cfg(feature = "icons")]
            icons: icon::Cache::default(),
        };
        text.refresh_widest();
        text
    }

    /// This text with `font` as its family's face at `weight` (clamped to
    /// 1 to 1000), italic or upright. It replaces a face of the same weight
    /// and slant; past [`MAX_FACES`] faces it is not added. A face at
    /// regular weight, upright, is never picked over the primary.
    pub fn with_face(mut self, weight: u16, italic: bool, font: FontArc) -> Self {
        self.add_face(weight, italic, false, font);
        self
    }

    /// This text with `font` as its family's display optical size face at
    /// `weight` (clamped to 1 to 1000), upright: what a [`Face`] with
    /// `display` draws in (the nearest display weight), where one without
    /// never does. Replaces a display face of the same weight; past
    /// [`MAX_FACES`] faces it is not added.
    pub fn with_display_face(mut self, weight: u16, font: FontArc) -> Self {
        self.add_face(weight, false, true, font);
        self
    }

    /// [`Text::with_face`] in place.
    fn add_face(&mut self, weight: u16, italic: bool, display: bool, font: FontArc) {
        let weight = face::clamp(weight);
        let styled = Styled {
            weight,
            italic,
            display,
            font,
        };
        let same = |f: &Styled| f.weight == weight && f.italic == italic && f.display == display;
        match self.faces.iter().position(same) {
            Some(at) => {
                if let Some(slot) = self.faces.get_mut(at) {
                    *slot = styled;
                }
                // The old face's glyphs are keyed by the same index.
                self.entries.clear();
                self.arena.clear();
                self.advances.get_mut().fill((0, None));
            }
            None if self.faces.len() < MAX_FACES => self.faces.push(styled),
            None => return,
        }
        self.refresh_widest();
    }

    /// This text with `bold` as the bold face (700) of its family.
    pub fn with_bold(self, bold: FontArc) -> Self {
        self.with_face(face::BOLD, false, bold)
    }

    /// This text with `weight` (clamped to 1 to 1000) as the weight
    /// [`Face::BODY`] asks for: what [`Text::draw`], [`Text::measure`] and
    /// [`Text::advance`] draw in.
    pub fn with_body_weight(mut self, weight: u16) -> Self {
        self.body = face::clamp(weight);
        self
    }

    /// The weight [`Face::BODY`] asks for.
    pub fn body_weight(&self) -> u16 {
        self.body
    }

    /// This text with its primary counted as `weight` (clamped to 1 to
    /// 1000) when a face is picked: for a primary that is not the family's
    /// regular face (a variable font whose axis stops above 400, or a
    /// weighted face made the primary because regular is never drawn).
    pub fn with_primary_weight(mut self, weight: u16) -> Self {
        self.primary_weight = face::clamp(weight);
        self
    }

    /// The weight the primary is counted as: regular unless set.
    pub fn primary_weight(&self) -> u16 {
        self.primary_weight
    }

    /// This text with `load` as the way to its family's italic face, run
    /// at most once, by [`Text::load_italic`]: so an app that may draw
    /// italic holds no italic face until it does.
    pub fn with_lazy_italic(
        mut self,
        load: impl FnOnce() -> Option<(u16, FontArc)> + Send + 'static,
    ) -> Self {
        self.lazy_italic = Some(LazyItalic(Box::new(load)));
        self
    }

    /// Whether an italic face is still to be loaded by [`Text::load_italic`].
    pub fn italic_pending(&self) -> bool {
        self.lazy_italic.is_some()
    }

    /// Loads the italic face [`Text::with_lazy_italic`] named, if it has
    /// not been: reads a file, so call it when content changes (an italic
    /// run arrives), never per frame. Whether a face was added; with none
    /// (the family has no italic), italic runs stay slanted and nothing is
    /// tried again.
    pub fn load_italic(&mut self) -> bool {
        let Some(LazyItalic(load)) = self.lazy_italic.take() else {
            return false;
        };
        let Some((weight, font)) = load() else {
            return false;
        };
        let before = self.faces.len();
        self.add_face(weight, true, false, font);
        self.faces.len() > before
    }

    /// The weights and slants of the text faces beside the primary, in the
    /// order they were added.
    pub fn faces(&self) -> impl Iterator<Item = (u16, bool)> + '_ {
        self.faces
            .iter()
            .filter(|f| !f.display)
            .map(|f| (f.weight, f.italic))
    }

    /// The weights of the display optical size faces, in the order they
    /// were added.
    pub fn display_faces(&self) -> impl Iterator<Item = u16> + '_ {
        self.faces.iter().filter(|f| f.display).map(|f| f.weight)
    }

    /// Whether [`Face::BOLD`] draws a real face heavier than regular (else
    /// it draws regular, and a caller that wants weight strikes the glyphs
    /// again).
    pub fn has_bold(&self) -> bool {
        self.has_weight(Face::BOLD)
    }

    /// Whether some font of the chain has a glyph for `c` (else it draws as
    /// the primary's `.notdef` box): what a caller asks before choosing a
    /// symbol it can fall back from. Allocates nothing.
    pub fn has_glyph(&self, c: char) -> bool {
        self.primary.glyph_id(c).0 != 0 || self.fallbacks.iter().any(|font| font.glyph_id(c).0 != 0)
    }

    /// Whether `face` draws a real face heavier than regular: what a caller
    /// that strikes glyphs again for weight asks before striking.
    pub fn has_weight(&self, face: Face) -> bool {
        self.drawn_weight(face) > face::REGULAR
    }

    /// The weight `face` asks for: the body weight, or its own, clamped.
    pub fn weight_of(&self, face: Face) -> u16 {
        match face.weight {
            Weight::Body => self.body,
            Weight::Exact(weight) => face::clamp(weight),
        }
    }

    /// The weight of the face `face` draws in: the nearest the text has
    /// (regular for the primary). Less than [`Text::weight_of`] when the
    /// family has nothing as heavy.
    pub fn drawn_weight(&self, face: Face) -> u16 {
        let pick = self.pick(face);
        pick.font
            .checked_sub(FACE0)
            .and_then(|i| self.faces.get(i))
            .map_or(self.primary_weight, |f| f.weight)
    }

    /// The face `face` draws in first: the nearest weight among the faces
    /// of its slant (the primary counting as regular upright), and an
    /// italic with no italic face is the nearest upright one, slanted.
    fn pick(&self, face: Face) -> Pick {
        let want = self.weight_of(face);
        if face.display && !face.italic {
            let display = self.faces.iter().enumerate().filter(|(_, f)| f.display);
            if let Some(i) = face::nearest(want, display.clone().map(|(_, f)| f.weight))
                && let Some((index, _)) = display.clone().nth(i)
            {
                return Pick {
                    font: FACE0 + index,
                    oblique: false,
                };
            }
        }
        if face.italic {
            let italics = self.faces.iter().enumerate().filter(|(_, f)| f.italic);
            if let Some(i) = face::nearest(want, italics.clone().map(|(_, f)| f.weight))
                && let Some((index, _)) = italics.clone().nth(i)
            {
                return Pick {
                    font: FACE0 + index,
                    oblique: false,
                };
            }
        }
        let upright = self
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.italic && !f.display);
        let weights =
            std::iter::once(self.primary_weight).chain(upright.clone().map(|(_, f)| f.weight));
        let font = match face::nearest(want, weights) {
            Some(i) if i > 0 => upright
                .clone()
                .nth(i - 1)
                .map_or(0, |(index, _)| FACE0 + index),
            _ => 0,
        };
        Pick {
            font,
            oblique: face.italic,
        }
    }

    /// Font `index`: 0 the primary, then the fallbacks, then the faces from
    /// [`FACE0`]. An index with no font behind it is the primary (none is
    /// ever made).
    fn face(&self, index: usize) -> &FontArc {
        if let Some(i) = index.checked_sub(FACE0) {
            return self.faces.get(i).map_or(&self.primary, |f| &f.font);
        }
        match index.checked_sub(1) {
            None => &self.primary,
            Some(i) => self.fallbacks.get(i).unwrap_or(&self.primary),
        }
    }

    fn scale(font: &FontArc, em: f32) -> PxScale {
        let units = font.units_per_em().unwrap_or(1000.0).max(1.0);
        PxScale::from(em.max(0.0) * font.height_unscaled() / units)
    }

    /// Drops the memoized character advances. A layout after a font or face
    /// change starts cold; otherwise they stay warm for the process, so a
    /// content change only resolves the characters it has not seen.
    pub fn clear_advance_cache(&self) {
        self.advances.borrow_mut().fill((0, None));
    }

    /// The font that draws `c` at `em` for `pick`, with its glyph, scale
    /// and advance: the picked face if it has a glyph for it, else the first
    /// of the regular chain that does, else the primary's `.notdef`.
    fn resolve(&self, c: char, em: f32, pick: Pick) -> Resolved {
        let key = advance_key(c, em, pick);
        let slot = (key as usize) & (ADVANCES - 1);
        {
            let advances = self.advances.borrow();
            if let (stored, Some(resolved)) = advances[slot]
                && stored == key
            {
                return resolved;
            }
        }
        let resolved = self.resolve_uncached(c, em, pick);
        self.advances.borrow_mut()[slot] = (key, Some(resolved));
        resolved
    }

    fn resolve_uncached(&self, c: char, em: f32, pick: Pick) -> Resolved {
        let mut index = 0;
        let mut id = self.primary.glyph_id(c);
        if pick.font != 0 {
            let found = self.face(pick.font).glyph_id(c);
            if found.0 != 0 {
                (index, id) = (pick.font, found);
            }
        }
        if id.0 == 0 {
            for (i, font) in self.fallbacks.iter().enumerate() {
                let found = font.glyph_id(c);
                if found.0 != 0 {
                    (index, id) = (i + 1, found);
                    break;
                }
            }
        }
        let font = self.face(index);
        let scale = Self::scale(font, em);
        Resolved {
            font: index,
            id,
            scale,
            advance: font.as_scaled(scale).h_advance(id),
            oblique: pick.oblique,
        }
    }

    pub fn metrics(&self, em: f32) -> Metrics {
        let scaled = self.primary.as_scaled(Self::scale(&self.primary, em));
        Metrics {
            ascent: scaled.ascent(),
            descent: scaled.descent(),
        }
    }

    /// The width, in device pixels rounded up, of `icon` (then a space)
    /// and `text` at `em`.
    pub fn measure(&self, icon: Option<char>, text: &str, em: f32) -> u32 {
        self.measure_face(icon, text, em, Face::BODY)
    }

    /// [`Text::measure`] in `face`.
    pub fn measure_face(&self, icon: Option<char>, text: &str, em: f32, face: Face) -> u32 {
        self.measure_run(icon, text, Run::new(em).with_face(face))
    }

    /// [`Text::measure`] set as `run`: its face and its digits.
    pub fn measure_run(&self, icon: Option<char>, text: &str, run: Run) -> u32 {
        let pick = self.pick(run.face);
        let digit = self.digit_advance(run, pick);
        let mut width = 0.0f32;
        for c in chars(icon, text) {
            width += match digit {
                Some(advance) if c.is_ascii_digit() => advance,
                _ => self.resolve(c, run.em, pick).advance,
            };
        }
        // Finite and non-negative for any real font; `as` saturates the
        // rest.
        width.ceil().max(0.0) as u32
    }

    /// One character's advance at `em`, in device pixels, unrounded: what
    /// [`Text::measure`] sums and [`Text::draw`] steps its pen by. A caller
    /// walking the same characters in the same order lands exactly where
    /// the draw lands, which is how the workspaces module's pill rects
    /// match its ink.
    #[allow(dead_code)] // Only the workspaces module walks advances.
    pub fn advance(&self, c: char, em: f32) -> f32 {
        self.advance_face(c, em, Face::BODY)
    }

    /// [`Text::advance`] in `face`.
    pub fn advance_face(&self, c: char, em: f32, face: Face) -> f32 {
        self.resolve(c, em, self.pick(face)).advance
    }

    /// [`Text::advance`] set as `run`: a digit of a tabular run advances
    /// by the widest digit's advance, as [`Text::draw_run`] steps it.
    pub fn advance_run(&self, c: char, run: Run) -> f32 {
        let pick = self.pick(run.face);
        match self.digit_advance(run, pick) {
            Some(advance) if c.is_ascii_digit() => advance,
            _ => self.resolve(c, run.em, pick).advance,
        }
    }

    /// The side, in device pixels, of a path or image icon at `em`: the
    /// em, rounded, at least 1.
    pub fn art_side(em: f32) -> u32 {
        // `as` saturates a non-finite or huge em; `icon` refuses past its
        // own bound when drawing.
        em.round().max(1.0) as u32
    }

    /// The gap after a path or image icon that has text after it: one
    /// space of the primary font, as a glyph icon has.
    pub fn art_gap(&self, em: f32) -> u32 {
        self.advance(' ', em).round().max(0.0) as u32
    }

    /// Icon bitmaps cached and their bytes, for tests (the tray's
    /// eviction test reads it through the bar).
    #[cfg(feature = "tray")]
    pub fn icons_cached(&self) -> (usize, usize) {
        self.icons.cached()
    }

    /// The bitmap of `art` at `side` device pixels, made and cached on
    /// first use ([`crate::icon`]). The tray draws its items itself
    /// (one module, many icons), through this rather than [`Text::draw`].
    /// `None` for a size of 0 or past the cache's bound, which draws
    /// nothing.
    #[cfg(feature = "tray")]
    pub fn bitmap(&mut self, art: &Art, side: u32) -> Option<icon::Bitmap<'_>> {
        self.icons.get(art, side)
    }

    /// Draws `art`, a square [`Text::art_side`] on a side, its left edge
    /// at `x` and centered vertically in the canvas, clipped to `clip`. A
    /// path icon is tinted `color`; an image is drawn as it is.
    #[cfg(feature = "icons")]
    pub fn draw_art(
        &mut self,
        canvas: &mut Canvas<'_>,
        art: &Art,
        em: f32,
        x: i64,
        color: Color,
        clip: Span,
    ) {
        let side = Self::art_side(em);
        let Some(bitmap) = self.icons.get(art, side) else {
            return;
        };
        let top = (i64::from(canvas.height()) - i64::from(side)) / 2;
        let side = side as usize;
        match bitmap {
            Bitmap::Mask(coverage) => {
                for (gy, row) in coverage.chunks_exact(side).enumerate() {
                    for (gx, &c) in row.iter().enumerate() {
                        canvas.blend(x + gx as i64, top + gy as i64, c, color, clip);
                    }
                }
            }
            Bitmap::Premultiplied(pixels) => {
                for (gy, row) in pixels.chunks_exact(side * 4).enumerate() {
                    for (gx, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                        let pixel = [pixel[0], pixel[1], pixel[2], pixel[3]];
                        canvas.blend_premultiplied(x + gx as i64, top + gy as i64, pixel, clip);
                    }
                }
            }
        }
    }

    /// Draws `icon` and `text` at `em` in `color`, the pen starting at `x`
    /// on the baseline `baseline`, clipped to `clip`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        canvas: &mut Canvas<'_>,
        icon: Option<char>,
        text: &str,
        em: f32,
        x: i64,
        baseline: i64,
        color: Color,
        clip: Span,
    ) {
        self.draw_tracked(
            canvas,
            icon,
            text,
            (em, Face::BODY, 0.0),
            x,
            baseline,
            color,
            clip,
        );
    }

    /// [`Text::draw`] in `face`, with `tracking` extra device pixels after
    /// every character (letter spacing; negative tightens): `style` is
    /// `(em, face, tracking)`. A regular face and zero `tracking` is `draw`
    /// exactly. A non-finite tracking counts as zero, so a bad value cannot
    /// stall the pen or send it off to infinity.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_tracked(
        &mut self,
        canvas: &mut Canvas<'_>,
        icon: Option<char>,
        text: &str,
        (em, face, tracking): (f32, Face, f32),
        x: i64,
        baseline: i64,
        color: Color,
        clip: Span,
    ) {
        self.draw_set(
            canvas,
            icon,
            text,
            (Run::new(em).with_face(face), tracking),
            x,
            baseline,
            (color, 255),
            clip,
        );
    }

    /// [`Text::draw`] set as `run`: its face and its digits (a tabular
    /// digit is centered in the widest digit's advance).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_run(
        &mut self,
        canvas: &mut Canvas<'_>,
        icon: Option<char>,
        text: &str,
        run: Run,
        x: i64,
        baseline: i64,
        color: Color,
        clip: Span,
    ) {
        self.draw_set(
            canvas,
            icon,
            text,
            (run, 0.0),
            x,
            baseline,
            (color, 255),
            clip,
        );
    }

    /// [`Text::draw_run`] at `alpha` (0 to 255): each glyph's coverage
    /// scaled by it, so the line fades over whatever is under it. At 255
    /// it is `draw_run` exactly.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_run_alpha(
        &mut self,
        canvas: &mut Canvas<'_>,
        text: &str,
        run: Run,
        x: i64,
        baseline: i64,
        (color, alpha): (Color, u8),
        clip: Span,
    ) {
        if alpha == 0 {
            return;
        }
        self.draw_set(
            canvas,
            None,
            text,
            (run, 0.0),
            x,
            baseline,
            (color, alpha),
            clip,
        );
    }

    /// [`Text::draw_run`] with `tracking` extra device pixels after every
    /// character (letter spacing): `style` is `(run, tracking)`. Measure
    /// it with [`Text::measure_run`] plus [`Text::tracking_extra`].
    #[allow(clippy::too_many_arguments)]
    pub fn draw_run_tracked(
        &mut self,
        canvas: &mut Canvas<'_>,
        icon: Option<char>,
        text: &str,
        style: (Run, f32),
        x: i64,
        baseline: i64,
        color: Color,
        clip: Span,
    ) {
        self.draw_set(canvas, icon, text, style, x, baseline, (color, 255), clip);
    }

    /// The one draw loop: `run` with `tracking` after every character.
    #[allow(clippy::too_many_arguments)]
    fn draw_set(
        &mut self,
        canvas: &mut Canvas<'_>,
        icon: Option<char>,
        text: &str,
        (run, tracking): (Run, f32),
        x: i64,
        baseline: i64,
        ink: (Color, u8),
        clip: Span,
    ) {
        let tracking = finite_tracking(tracking);
        let pick = self.pick(run.face);
        let digit = self.digit_advance(run, pick);
        let mut pen = x as f32;
        for c in chars(icon, text) {
            let glyph = self.resolve(c, run.em, pick);
            // A tabular digit sits centered in the widest digit's advance.
            let (inset, advance) = match digit {
                Some(advance) if c.is_ascii_digit() => ((advance - glyph.advance) / 2.0, advance),
                _ => (0.0, glyph.advance),
            };
            let origin = (pen + inset).round() as i64;
            if origin >= i64::from(clip.end()) {
                break;
            }
            self.draw_glyph(canvas, glyph, origin, baseline, ink, clip);
            pen += advance + tracking;
        }
    }

    /// What `tracking` adds to the width of `text` drawn by
    /// [`Text::draw_tracked`]: `tracking` per character, in device pixels
    /// (the characters the draw steps over, so control characters add
    /// nothing).
    pub fn tracking_extra(text: &str, tracking: f32) -> f32 {
        finite_tracking(tracking) * chars(None, text).count() as f32
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_glyph(
        &mut self,
        canvas: &mut Canvas<'_>,
        glyph: Resolved,
        x: i64,
        baseline: i64,
        (color, alpha): (Color, u8),
        clip: Span,
    ) {
        let key = cache_key(glyph);
        let found = match self.entries.binary_search_by_key(&key, |e| e.key) {
            Ok(index) => self.entries.get(index).copied().map(Glyph::Cached),
            Err(index) => self.fill(key, glyph, index),
        };
        match found {
            Some(Glyph::Cached(glyph)) => {
                let len = glyph.width as usize * glyph.height as usize;
                let Some(coverage) = self.arena.get(glyph.offset..glyph.offset + len) else {
                    return;
                };
                let rows = coverage.chunks_exact(glyph.width.max(1) as usize);
                for (gy, row) in rows.enumerate() {
                    let y = baseline + i64::from(glyph.top) + gy as i64;
                    for (gx, &c) in row.iter().enumerate() {
                        let px = x + i64::from(glyph.left) + gx as i64;
                        canvas.blend(px, y, faded(c, alpha), color, clip);
                    }
                }
            }
            // Too big to cache (but not to rasterize): straight to the
            // canvas.
            Some(Glyph::Uncached(outline)) => {
                let bounds = outline.px_bounds();
                let (left, top) = (bounds.min.x as i64, bounds.min.y as i64);
                let oblique = glyph.oblique;
                outline.draw(|gx, gy, c| {
                    let slant = if oblique {
                        Sheared::row(top as i32, gy)
                    } else {
                        0
                    };
                    canvas.blend(
                        x + left + slant + i64::from(gx),
                        baseline + top + i64::from(gy),
                        faded(coverage(c), alpha),
                        color,
                        clip,
                    );
                });
            }
            // Blank (a space), or too big to rasterize at all.
            None => {}
        }
    }

    fn outline(&self, font: usize, id: GlyphId, scale: PxScale) -> Option<OutlinedGlyph> {
        self.face(font)
            .outline_glyph(id.with_scale_and_position(scale, point(0.0, 0.0)))
    }

    /// Rasterizes `glyph` into the cache at `index` (where a search for
    /// `key` found its place), slanted if it is oblique. The outline alone
    /// for a glyph too big to cache; `None` for one with no outline (a
    /// space) or too big to rasterize (see the module docs).
    fn fill(&mut self, key: u64, glyph: Resolved, index: usize) -> Option<Glyph> {
        let outline = self.outline(glyph.font, glyph.id, glyph.scale)?;
        let bounds = outline.px_bounds();
        let (width, height) = raster_size(bounds.width(), bounds.height())?;
        let (left, top) = (bounds.min.x as i32, bounds.min.y as i32);
        let sheared = glyph.oblique.then(|| Sheared::of(top, height));
        let stored = width.saturating_add(sheared.map_or(0, |s| s.extra));
        let len = stored as usize * height as usize;
        if len > MAX_GLYPH {
            return Some(Glyph::Uncached(outline));
        }
        let mut index = index;
        if self.entries.len() >= MAX_GLYPHS || self.arena.len() + len > MAX_ARENA {
            self.entries.clear();
            self.arena.clear();
            index = 0;
        }
        let offset = self.arena.len();
        // Fallible: a refused block draws no glyph, asked for again on the
        // next draw, rather than ending the bar.
        self.arena.try_reserve(len).ok()?;
        self.arena.resize(offset + len, 0);
        let target = self.arena.get_mut(offset..offset + len)?;
        let row = stored as usize;
        match sheared {
            None => outline.draw(|gx, gy, c| {
                if gx < width
                    && let Some(slot) = target.get_mut(gy as usize * row + gx as usize)
                {
                    *slot = coverage(c);
                }
            }),
            // Each pixel split between the two columns its slanted
            // position spans; the parts of neighbours add up.
            Some(sheared) => outline.draw(|gx, gy, c| {
                if gx >= width {
                    return;
                }
                let (column, share) = sheared.place(top, gx, gy);
                let at = gy as usize * row + column as usize;
                for (i, part) in [(at, c * share), (at + 1, c * (1.0 - share))] {
                    if column as usize + (i - at) < row
                        && let Some(slot) = target.get_mut(i)
                    {
                        *slot = slot.saturating_add(coverage(part));
                    }
                }
            }),
        }
        let cached = Cached {
            key,
            width: stored,
            height,
            left: left.saturating_add(sheared.map_or(0, |s| s.left)),
            top,
            offset,
        };
        self.entries.insert(index.min(self.entries.len()), cached);
        Some(Glyph::Cached(cached))
    }

    /// Glyphs cached now, for tests and the bench.
    #[cfg(test)]
    pub fn cached(&self) -> (usize, usize) {
        (self.entries.len(), self.arena.len())
    }
}

/// `coverage` at `alpha`, both out of 255; full alpha is the coverage
/// as it is.
fn faded(coverage: u8, alpha: u8) -> u8 {
    if alpha == 255 {
        coverage
    } else {
        ((u32::from(coverage) * u32::from(alpha) + 127) / 255) as u8
    }
}

/// A glyph's cache key: the font's index (at most [`FACE0`] +
/// [`MAX_FACES`], well inside 15 bits) above the synthetic-slant bit above
/// the id's 16 bits above the size's 32.
fn cache_key(glyph: Resolved) -> u64 {
    (glyph.font as u64) << 49
        | u64::from(glyph.oblique) << 48
        | u64::from(glyph.id.0) << 32
        | u64::from(glyph.scale.y.to_bits())
}

/// `icon`, a space after it if there is text, then `text`, without control
/// characters.
fn chars(icon: Option<char>, text: &str) -> impl Iterator<Item = char> + '_ {
    let gap = icon.filter(|_| !text.is_empty()).map(|_| ' ');
    icon.into_iter()
        .chain(gap)
        .chain(text.chars())
        .filter(|c| !c.is_control())
}

/// `tracking`, or zero when it is NaN or infinite.
fn finite_tracking(tracking: f32) -> f32 {
    if tracking.is_finite() { tracking } else { 0.0 }
}

/// `ab_glyph`'s coverage, 0 to 1, as a byte.
fn coverage(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}
