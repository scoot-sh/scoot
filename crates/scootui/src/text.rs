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
//! ## A bold face
//!
//! [`Text::with_bold`] adds a bold face of the primary's family. A character
//! asked for in [`Face::Bold`] is drawn from it when it has a glyph, else
//! from the regular chain above, so a bold file missing a character (or no
//! bold file at all) costs the character its weight, never its glyph. Bold
//! text is measured with the face it is drawn with. The face is loaded by
//! the caller once, at load or reload; nothing here reads a file.
//!
//! ## A medium face
//!
//! [`Text::with_medium`] adds a medium face (about weight 550: a variable
//! font's `wght` axis set there, or a SemiBold or Medium file of the
//! family). [`Face::Medium`] draws from it the way [`Face::Bold`] draws from
//! the bold face, and falls back to [`Face::Bold`] (then regular) without
//! one, so a family with no medium file draws what a bold title always drew.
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

mod tabular;
#[cfg(test)]
mod tests;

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

/// The bold face's font index: past the fallbacks, so no key collides.
const BOLD: usize = MAX_FALLBACKS + 1;
/// The medium face's font index: past the bold one.
const MEDIUM: usize = MAX_FALLBACKS + 2;

/// Which face of the family a run is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Face {
    #[default]
    Regular,
    /// The bold file if the text has one, else the regular face.
    Bold,
    /// The medium face (about 550) if the text has one, else [`Face::Bold`].
    Medium,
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
    /// The primary family's bold face, if one was found.
    bold: Option<FontArc>,
    /// The primary family's medium face, if one was found.
    medium: Option<FontArc>,
    /// The widest digit of each face (regular, bold, medium), found when the
    /// chain is set: what a [`Digits::Tabular`] run advances its digits by.
    widest: [Option<Widest>; 3],
    /// Sorted by `key`.
    entries: Vec<Cached>,
    arena: Vec<u8>,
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
            bold: None,
            medium: None,
            widest: [None; 3],
            entries: Vec::new(),
            arena: Vec::new(),
            #[cfg(feature = "icons")]
            icons: icon::Cache::default(),
        };
        text.refresh_widest();
        text
    }

    /// This text with `bold` as the bold face of its family.
    pub fn with_bold(mut self, bold: FontArc) -> Self {
        self.bold = Some(bold);
        self.refresh_widest();
        self
    }

    /// Whether [`Face::Bold`] is a real face (else it draws regular, and a
    /// caller that wants weight strikes the glyphs again).
    pub fn has_bold(&self) -> bool {
        self.bold.is_some()
    }

    /// This text with `medium` as the medium face of its family.
    pub fn with_medium(mut self, medium: FontArc) -> Self {
        self.medium = Some(medium);
        self.refresh_widest();
        self
    }

    /// Whether some font of the chain has a glyph for `c` (else it draws as
    /// the primary's `.notdef` box): what a caller asks before choosing a
    /// symbol it can fall back from. Allocates nothing.
    pub fn has_glyph(&self, c: char) -> bool {
        self.primary.glyph_id(c).0 != 0 || self.fallbacks.iter().any(|font| font.glyph_id(c).0 != 0)
    }

    /// Whether [`Face::Medium`] draws a face of its own (else it is
    /// [`Face::Bold`]).
    pub fn has_medium(&self) -> bool {
        self.medium.is_some()
    }

    /// Whether `face` draws a real face heavier than regular: what a caller
    /// that strikes glyphs again for weight asks before striking.
    pub fn has_weight(&self, face: Face) -> bool {
        match face {
            Face::Regular => false,
            Face::Bold => self.has_bold(),
            Face::Medium => self.has_medium() || self.has_bold(),
        }
    }

    /// Font `index`: 0 the primary, then the fallbacks, then [`BOLD`] and
    /// [`MEDIUM`]. An index with no font behind it is the primary (none is
    /// ever made).
    fn face(&self, index: usize) -> &FontArc {
        if index == BOLD {
            return self.bold.as_ref().unwrap_or(&self.primary);
        }
        if index == MEDIUM {
            return self.medium.as_ref().unwrap_or(&self.primary);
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

    /// The font that draws `c` at `em`, with its glyph, scale and advance:
    /// the first with a glyph for it, else the primary's `.notdef`.
    fn resolve(&self, c: char, em: f32, face: Face) -> Resolved {
        let mut index = 0;
        let mut id = self.primary.glyph_id(c);
        if face == Face::Medium
            && let Some(medium) = &self.medium
        {
            let found = medium.glyph_id(c);
            if found.0 != 0 {
                (index, id) = (MEDIUM, found);
            }
        }
        // Medium without a face of its own (or without this glyph) is bold.
        if (face == Face::Bold || (face == Face::Medium && index != MEDIUM))
            && let Some(bold) = &self.bold
        {
            let found = bold.glyph_id(c);
            if found.0 != 0 {
                (index, id) = (BOLD, found);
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
        self.measure_face(icon, text, em, Face::Regular)
    }

    /// [`Text::measure`] in `face`.
    pub fn measure_face(&self, icon: Option<char>, text: &str, em: f32, face: Face) -> u32 {
        self.measure_run(icon, text, Run::new(em).with_face(face))
    }

    /// [`Text::measure`] set as `run`: its face and its digits.
    pub fn measure_run(&self, icon: Option<char>, text: &str, run: Run) -> u32 {
        let digit = self.digit_advance(run);
        let mut width = 0.0f32;
        for c in chars(icon, text) {
            width += match digit {
                Some(advance) if c.is_ascii_digit() => advance,
                _ => self.resolve(c, run.em, run.face).advance,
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
        self.advance_face(c, em, Face::Regular)
    }

    /// [`Text::advance`] in `face`.
    pub fn advance_face(&self, c: char, em: f32, face: Face) -> f32 {
        self.resolve(c, em, face).advance
    }

    /// [`Text::advance`] set as `run`: a digit of a tabular run advances
    /// by the widest digit's advance, as [`Text::draw_run`] steps it.
    pub fn advance_run(&self, c: char, run: Run) -> f32 {
        match self.digit_advance(run) {
            Some(advance) if c.is_ascii_digit() => advance,
            _ => self.resolve(c, run.em, run.face).advance,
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
            (em, Face::Regular, 0.0),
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
            color,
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
        self.draw_set(canvas, icon, text, (run, 0.0), x, baseline, color, clip);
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
        color: Color,
        clip: Span,
    ) {
        let tracking = finite_tracking(tracking);
        let digit = self.digit_advance(run);
        let mut pen = x as f32;
        for c in chars(icon, text) {
            let glyph = self.resolve(c, run.em, run.face);
            // A tabular digit sits centered in the widest digit's advance.
            let (inset, advance) = match digit {
                Some(advance) if c.is_ascii_digit() => ((advance - glyph.advance) / 2.0, advance),
                _ => (0.0, glyph.advance),
            };
            let origin = (pen + inset).round() as i64;
            if origin >= i64::from(clip.end()) {
                break;
            }
            self.draw_glyph(canvas, glyph, origin, baseline, color, clip);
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
        Resolved {
            font, id, scale, ..
        }: Resolved,
        x: i64,
        baseline: i64,
        color: Color,
        clip: Span,
    ) {
        // Font, glyph id and size: the font's index (at most 3) above the
        // id's 16 bits above the size's 32.
        let key = (font as u64) << 48 | u64::from(id.0) << 32 | u64::from(scale.y.to_bits());
        let found = match self.entries.binary_search_by_key(&key, |e| e.key) {
            Ok(index) => self.entries.get(index).copied().map(Glyph::Cached),
            Err(index) => self.fill(key, font, id, scale, index),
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
                        canvas.blend(px, y, c, color, clip);
                    }
                }
            }
            // Too big to cache (but not to rasterize): straight to the
            // canvas.
            Some(Glyph::Uncached(outline)) => {
                let bounds = outline.px_bounds();
                let (left, top) = (bounds.min.x as i64, bounds.min.y as i64);
                outline.draw(|gx, gy, c| {
                    canvas.blend(
                        x + left + i64::from(gx),
                        baseline + top + i64::from(gy),
                        coverage(c),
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

    /// Rasterizes glyph `id` at `scale` into the cache at `index` (where a
    /// search for `key` found its place). The outline alone for a glyph
    /// too big to cache; `None` for one with no outline (a space) or too
    /// big to rasterize (see the module docs).
    fn fill(
        &mut self,
        key: u64,
        font: usize,
        id: GlyphId,
        scale: PxScale,
        index: usize,
    ) -> Option<Glyph> {
        let outline = self.outline(font, id, scale)?;
        let bounds = outline.px_bounds();
        let (width, height) = raster_size(bounds.width(), bounds.height())?;
        let len = width as usize * height as usize;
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
        outline.draw(|gx, gy, c| {
            if gx < width
                && let Some(slot) = target.get_mut(gy as usize * width as usize + gx as usize)
            {
                *slot = coverage(c);
            }
        });
        let glyph = Cached {
            key,
            width,
            height,
            left: bounds.min.x as i32,
            top: bounds.min.y as i32,
            offset,
        };
        self.entries.insert(index.min(self.entries.len()), glyph);
        Some(Glyph::Cached(glyph))
    }

    /// Glyphs cached now, for tests and the bench.
    #[cfg(test)]
    pub fn cached(&self) -> (usize, usize) {
        (self.entries.len(), self.arena.len())
    }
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
