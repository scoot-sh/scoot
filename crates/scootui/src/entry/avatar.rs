//! A user's avatar on the lock screen and the greeter, drawn: the lab
//! auth kit's `Avatar` in the [`auth`](crate::surface::auth) tokens.
//!
//! - A circle: [`AVATAR`] (64 px) for the chosen user, 56 on a compact
//!   output, [`AVATAR_SMALL`] (40) for the picker's row, 32 in its menu.
//! - Their picture ([`AvatarPicture`]: decoded by the caller, cropped to
//!   the centered square and scaled to each diameter once, masked to the
//!   circle), else an initials tile in the user's own color: the login
//!   name's hue from the curated ten ([`scoot_look::avatar_color`], none
//!   in the yellow-olive band), its lightness searched per look so the
//!   initials read 4.5:1 ([`AvatarPalette`]). The initials are the first
//!   grapheme of the full name's first and last words (else the login's,
//!   else "?"), uppercased, Inter 600 at [`INITIALS_PCT`] of the diameter.
//! - Both carry the contact shadow and a 1 px `foreground` hairline inside
//!   the edge, over the picture too.
//!
//! [`Avatar`] is built once per user (it bounds the name and folds the
//! login: two small allocations); [`AvatarPainter::paint`] allocates
//! nothing once the initials' glyphs are cached.

use super::button::{contact_shadow, hairline_alpha, shadow_ink};
use super::field::FieldStyle;
use super::ring::{clamp_scale, px};
use crate::app_color::{AvatarPalette, avatar_hue};
use crate::bound_text::{NAME, bound_text};
use crate::paint::{Canvas, Shadow, Span};
use crate::region::Rect;
use crate::surface::auth::INITIALS_PCT;
use crate::text::{Face, Text};

/// The initials' weight (the lab's 600).
const INITIALS_WEIGHT: u16 = 600;
/// The initials' letter spacing, in thousandths of their size (the lab's
/// `-0.01em`).
const TRACKING_PERMILLE: f32 = -10.0;
/// The largest picture side kept from the caller's image: an avatar is
/// never drawn bigger than 64 px times the largest scale (4).
const MAX_SOURCE: u32 = 256;
/// The largest image accepted, per side.
const MAX_INPUT: u32 = 8192;
/// How many diameters a picture keeps scaled at once (the chosen face, the
/// picker's row and its menu, and one spare for a scale change).
const MAX_SIZES: usize = 4;
/// The largest circle a picture scales to (256 px at the largest scale);
/// past it the tile draws.
const MAX_DIAMETER: u32 = MAX_SOURCE * 4;

/// Whether `c` joins the grapheme before it: combining marks, variation
/// selectors, the emoji skin tones, ZWJ and ZWNJ, the tag characters. Not
/// all of UAX #29 (no table in std): enough for the names a desktop shows,
/// with the rest named in the lab's `auth-avatar` gap.
fn extends(c: char) -> bool {
    matches!(
        c,
        '\u{300}'..='\u{36f}'
            | '\u{483}'..='\u{489}'
            | '\u{591}'..='\u{5bd}'
            | '\u{610}'..='\u{61a}'
            | '\u{64b}'..='\u{65f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{200c}'..='\u{200d}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{302a}'..='\u{302f}'
            | '\u{3099}'..='\u{309a}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{fe20}'..='\u{fe2f}'
            | '\u{1f3fb}'..='\u{1f3ff}'
            | '\u{e0020}'..='\u{e007f}'
            | '\u{e0100}'..='\u{e01ef}'
    )
}

fn regional(c: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&c)
}

/// The first grapheme of `word` (see [`extends`]): its first character
/// with every mark after it, a ZWJ and the character it joins, and a
/// second regional indicator (a flag).
pub(super) fn first_grapheme(word: &str) -> &str {
    let mut chars = word.char_indices();
    let Some((_, first)) = chars.next() else {
        return "";
    };
    let mut end = first.len_utf8();
    let mut joined = false;
    let mut flag = regional(first);
    for (at, c) in chars {
        if joined || extends(c) || (flag && regional(c)) {
            joined = c == '\u{200d}';
            flag = false;
            end = at + c.len_utf8();
        } else {
            break;
        }
    }
    &word[..end]
}

/// A user's initials: the first grapheme of the bounded full name's first
/// word and, when it has more than one, of its last word, uppercased
/// ("Alex Rivera" is "AR", "ada" is "A"); the login's when the name has
/// nothing in it, "?" when neither has.
pub fn initials(full_name: &str, login: &str) -> String {
    let source = if full_name.trim().is_empty() {
        login
    } else {
        full_name
    };
    let name = bound_text(source, &NAME);
    let mut words = name.split(' ').filter(|w| !w.is_empty());
    let Some(first) = words.next() else {
        return "?".into();
    };
    let mut out = first_grapheme(first).to_uppercase();
    if let Some(last) = words.next_back() {
        out.push_str(&first_grapheme(last).to_uppercase());
    }
    out
}

/// A user as an avatar draws them: their hue and initials, and their
/// picture when they have one. Built once per user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avatar {
    hue: u32,
    initials: String,
    picture: Option<AvatarPicture>,
}

impl Avatar {
    /// The avatar of the account `login` whose full (GECOS) name is
    /// `full_name` (empty for none). Both are untrusted: the name is
    /// bounded before its initials are taken, and the login only keys the
    /// hue.
    pub fn new(login: &str, full_name: &str) -> Self {
        Self {
            hue: avatar_hue(login),
            initials: initials(full_name, login),
            picture: None,
        }
    }

    /// With `picture` drawn in place of the initials tile.
    pub fn with_picture(mut self, picture: AvatarPicture) -> Self {
        self.picture = Some(picture);
        self
    }

    pub fn hue(&self) -> u32 {
        self.hue
    }

    pub fn initials(&self) -> &str {
        &self.initials
    }

    pub fn picture(&self) -> Option<&AvatarPicture> {
        self.picture.as_ref()
    }

    /// Scales the picture, if any, for a `diameter`-pixel circle (see
    /// [`AvatarPicture::prepare`]). `false` when there is a picture and the
    /// allocator refused.
    pub fn prepare(&mut self, diameter: u32) -> bool {
        self.picture.as_mut().is_none_or(|p| p.prepare(diameter))
    }
}

/// A user's picture: the caller's decoded image (premultiplied `b, g, r,
/// a`, as [`icon::image`](crate::icon) decodes a PNG), cropped to its
/// centered square and kept at most [`MAX_SOURCE`] a side, then scaled
/// and masked to the circle once per diameter by [`Self::prepare`], so a
/// paint only blends.
#[derive(Clone, PartialEq, Eq)]
pub struct AvatarPicture {
    side: u32,
    square: Box<[u8]>,
    scaled: Vec<(u32, Box<[u8]>)>,
}

impl std::fmt::Debug for AvatarPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AvatarPicture")
            .field("side", &self.side)
            .field(
                "sizes",
                &self.scaled.iter().map(|(d, _)| *d).collect::<Vec<_>>(),
            )
            .finish()
    }
}

/// The average of the `[x0, x1) x [y0, y1)` box of `src` (`side` wide,
/// premultiplied), or transparent for an empty box.
fn box_average(src: &[u8], side: u32, (x0, x1): (u32, u32), (y0, y1): (u32, u32)) -> [u8; 4] {
    let mut sum = [0u64; 4];
    let mut n = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * side + x) * 4) as usize;
            if let Some(p) = src.get(i..i + 4) {
                for k in 0..4 {
                    sum[k] += u64::from(p[k]);
                }
                n += 1;
            }
        }
    }
    if n == 0 {
        return [0; 4];
    }
    sum.map(|s| ((s + n / 2) / n) as u8)
}

/// `src` (`from` a side) resampled to `to` a side: a box average when
/// shrinking (every source pixel counts), bilinear when enlarging.
fn resample(src: &[u8], from: u32, to: u32, out: &mut [u8]) {
    for dy in 0..to {
        for dx in 0..to {
            let pixel = if from >= to {
                let x0 = dx * from / to;
                let x1 = ((dx + 1) * from / to).max(x0 + 1).min(from);
                let y0 = dy * from / to;
                let y1 = ((dy + 1) * from / to).max(y0 + 1).min(from);
                box_average(src, from, (x0, x1), (y0, y1))
            } else {
                let fx = ((dx as f32 + 0.5) * from as f32 / to as f32 - 0.5).max(0.0);
                let fy = ((dy as f32 + 0.5) * from as f32 / to as f32 - 0.5).max(0.0);
                let (x0, y0) = (fx as u32, fy as u32);
                let (x1, y1) = ((x0 + 1).min(from - 1), (y0 + 1).min(from - 1));
                let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                let at = |x: u32, y: u32, k: usize| {
                    src.get(((y * from + x) * 4) as usize + k)
                        .map_or(0.0, |v| f32::from(*v))
                };
                std::array::from_fn(|k| {
                    let top = at(x0, y0, k) * (1.0 - tx) + at(x1, y0, k) * tx;
                    let bottom = at(x0, y1, k) * (1.0 - tx) + at(x1, y1, k) * tx;
                    (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8
                })
            };
            let i = ((dy * to + dx) * 4) as usize;
            if let Some(slot) = out.get_mut(i..i + 4) {
                slot.copy_from_slice(&pixel);
            }
        }
    }
}

/// The circle's coverage of pixel `(x, y)` in a `side` square: one pixel
/// of antialiasing at the edge.
fn disc_coverage(x: u32, y: u32, side: u32) -> f32 {
    let r = side as f32 / 2.0;
    let d = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r);
    (r - d + 0.5).clamp(0.0, 1.0)
}

impl AvatarPicture {
    /// The picture from `pixels`, `width` x `height` premultiplied `b, g,
    /// r, a` rows packed. `None` for an empty image, one larger than 8192
    /// a side, a buffer shorter than its size says, or a refused
    /// allocation.
    pub fn new(pixels: &[u8], width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 || width > MAX_INPUT || height > MAX_INPUT {
            return None;
        }
        let needed = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if pixels.len() < needed {
            return None;
        }
        let crop = width.min(height);
        let (ox, oy) = ((width - crop) / 2, (height - crop) / 2);
        let side = crop.min(MAX_SOURCE);
        let mut square = Vec::new();
        square.try_reserve_exact((side * side * 4) as usize).ok()?;
        square.resize((side * side * 4) as usize, 0);
        // The centered square, box-averaged down to `side`.
        for dy in 0..side {
            for dx in 0..side {
                let x0 = dx * crop / side;
                let x1 = ((dx + 1) * crop / side).max(x0 + 1);
                let y0 = dy * crop / side;
                let y1 = ((dy + 1) * crop / side).max(y0 + 1);
                let mut sum = [0u64; 4];
                let mut n = 0u64;
                for y in y0..y1 {
                    let row = ((oy + y) * width) as usize;
                    for x in x0..x1 {
                        let i = (row + (ox + x) as usize) * 4;
                        if let Some(p) = pixels.get(i..i + 4) {
                            for k in 0..4 {
                                sum[k] += u64::from(p[k]);
                            }
                            n += 1;
                        }
                    }
                }
                let i = ((dy * side + dx) * 4) as usize;
                if let (Some(slot), true) = (square.get_mut(i..i + 4), n > 0) {
                    for k in 0..4 {
                        slot[k] = ((sum[k] + n / 2) / n) as u8;
                    }
                }
            }
        }
        Some(Self {
            side,
            square: square.into_boxed_slice(),
            scaled: Vec::new(),
        })
    }

    /// Scales the picture to a `diameter`-pixel circle (premultiplied,
    /// masked, antialiased at the edge) unless it already is, dropping the
    /// oldest size past [`MAX_SIZES`]. Runs when the scale changes, never
    /// per frame. `false` past [`MAX_DIAMETER`] or when the allocator
    /// refused: the tile draws.
    pub fn prepare(&mut self, diameter: u32) -> bool {
        if diameter > MAX_DIAMETER {
            return false;
        }
        if diameter == 0 || self.scaled.iter().any(|(d, _)| *d == diameter) {
            return true;
        }
        let len = (diameter * diameter * 4) as usize;
        let mut out = Vec::new();
        if out.try_reserve_exact(len).is_err() {
            return false;
        }
        out.resize(len, 0);
        resample(&self.square, self.side, diameter, &mut out);
        for y in 0..diameter {
            for x in 0..diameter {
                let cover = disc_coverage(x, y, diameter);
                let i = ((y * diameter + x) * 4) as usize;
                if let Some(p) = out.get_mut(i..i + 4) {
                    for v in p {
                        *v = (f32::from(*v) * cover).round() as u8;
                    }
                }
            }
        }
        if self.scaled.len() >= MAX_SIZES {
            self.scaled.remove(0);
        }
        self.scaled.push((diameter, out.into_boxed_slice()));
        true
    }

    /// The picture scaled for `diameter`, if prepared.
    fn at(&self, diameter: u32) -> Option<&[u8]> {
        self.scaled
            .iter()
            .find(|(d, _)| *d == diameter)
            .map(|(_, p)| &**p)
    }
}

/// Draws avatars of one diameter. Build once per look, size and scale
/// (the tiles and the shadow's tables), paint every frame.
#[derive(Debug, Clone)]
pub struct AvatarPainter {
    style: FieldStyle,
    palette: AvatarPalette,
    shadow: Shadow,
    scale: f32,
    diameter: u32,
}

impl AvatarPainter {
    /// A painter for `style` drawing `size`-logical-pixel avatars at
    /// `scale` (clamped to 1..=4).
    pub fn new(style: FieldStyle, size: u32, scale: f32) -> Self {
        let scale = clamp_scale(scale);
        let diameter = px(size.min(256), scale).max(1);
        let mut shadow = contact_shadow(&style, scale);
        shadow.prepare(diameter / 2, [(diameter, diameter)]);
        Self {
            palette: AvatarPalette::new(style.dark, style.background, style.foreground),
            style,
            shadow,
            scale,
            diameter,
        }
    }

    /// The circle's side in device pixels: what [`Avatar::prepare`] takes.
    pub fn diameter(&self) -> u32 {
        self.diameter
    }

    /// What a change of avatar repaints with its top-left at `(x, y)`: the
    /// circle and its contact shadow (`0 2px 8px`).
    pub fn damage(&self, x: u32, y: u32) -> Rect {
        let side = px(8, self.scale);
        let below = px(10, self.scale);
        let left = x.saturating_sub(side);
        let top = y.saturating_sub(px(6, self.scale));
        Rect {
            x: left,
            y: top,
            width: x.saturating_add(self.diameter).saturating_add(side) - left,
            height: y.saturating_add(self.diameter).saturating_add(below) - top,
        }
    }

    /// Draws `avatar` with its top-left at `(x, y)`, over what the canvas
    /// holds. Its picture when prepared for [`Self::diameter`], else its
    /// tile. Clipped to the canvas; allocates nothing once the initials'
    /// glyphs are cached.
    pub fn paint(&self, canvas: &mut Canvas<'_>, text: &mut Text, avatar: &Avatar, x: u32, y: u32) {
        if x >= canvas.width() || y >= canvas.height() {
            return;
        }
        let d = self.diameter;
        let rect = Rect {
            x,
            y,
            width: d,
            height: d,
        };
        let s = &self.style;
        let radius = d / 2;
        self.shadow.paint(canvas, rect, radius, shadow_ink(s));
        let picture = avatar.picture.as_ref().and_then(|p| p.at(d));
        if let Some(pixels) = picture {
            let clip = Span {
                x: 0,
                width: canvas.width(),
            };
            for row in 0..d {
                for col in 0..d {
                    let i = ((row * d + col) * 4) as usize;
                    let Some(p) = pixels.get(i..i + 4) else {
                        continue;
                    };
                    if p[3] == 0 {
                        continue;
                    }
                    let px4 = [p[0], p[1], p[2], p[3]];
                    canvas.blend_premultiplied(
                        i64::from(x) + i64::from(col),
                        i64::from(y) + i64::from(row),
                        px4,
                        clip,
                    );
                }
            }
        } else {
            let tile = self.palette.of_hue(avatar.hue);
            canvas.fill_rounded_gradient(rect, radius, tile.fill, tile.fill, 255);
            let em = (d as f32 * INITIALS_PCT as f32 / 100.0).round();
            let face = Face::weight(INITIALS_WEIGHT);
            let tracking = em * TRACKING_PERMILLE / 1000.0;
            let label = avatar.initials.as_str();
            let wide = (text.measure_face(None, label, em, face) as f32
                + Text::tracking_extra(label, tracking))
            .max(0.0)
            .round() as u32;
            let pen = i64::from(x) + (i64::from(d) - i64::from(wide)) / 2;
            let baseline = i64::from(y) + text.metrics(em).baseline(d);
            let ink = tile.ink;
            text.draw_tracked(
                canvas,
                None,
                label,
                (em, face, tracking),
                pen,
                baseline,
                ink,
                Span { x, width: d },
            );
        }
        let line = px(1, self.scale).max(1);
        canvas.stroke_rounded(rect, radius, line, s.foreground, hairline_alpha(s));
    }
}
