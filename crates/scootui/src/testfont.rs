//! A tiny TrueType font built in code, for tests: seven-segment digits and
//! a few letters, every glyph a set of axis-aligned rectangles, so text
//! drawn with it can be read back from pixels ([`decode`]).
//!
//! Built rather than checked in: no font file (and no font licence) in the
//! repository, no font needed on the machine, and every pixel predictable.
//! The integration tests write it to a file and pass it as `--font`, then
//! read the time off a compositor's screenshot.
//!
//! The metrics make the arithmetic exact: 1000 units per em, ascent 800,
//! descent -200 (so `ab_glyph`'s scale equals the em), every glyph 600 wide.
//! At a 50-pixel em a unit is 0.05 pixels and every edge lands on a whole
//! pixel, so the shapes are crisp.
//!
//! [`build_proportional`] is the same font with digits of different widths
//! (`1` narrow, `8` wide), for tabular-digit tests.
//!
//! Glyphs: `0`-`9`, `a` (drawn `A`), `p` (`P`), `m` (an arch: `∩`), `:`,
//! a space, and `.notdef` (a solid block, what any other character draws).
//! Standard library only: `tests/common` compiles this file by `#[path]`.

#![allow(dead_code)] // Each test binary uses a different part.

pub const UNITS_PER_EM: u16 = 1000;
pub const ASCENT: i16 = 800;
pub const DESCENT: i16 = -200;
pub const ADVANCE: u16 = 600;

/// A rectangle in font units: `(x0, y0, x1, y1)`, y up.
type Rect = (i16, i16, i16, i16);

/// The seven segments, `a` to `g` in the usual order.
const SEGMENTS: [Rect; 7] = [
    (200, 600, 400, 700), // a: top
    (400, 400, 500, 600), // b: upper right
    (400, 100, 500, 300), // c: lower right
    (200, 0, 400, 100),   // d: bottom
    (100, 100, 200, 300), // e: lower left
    (100, 400, 200, 600), // f: upper left
    (200, 300, 400, 400), // g: middle
];

/// Below the lower left segment, beside the bottom one: ink only in
/// `.notdef`.
const HOLE: (i16, i16) = (150, 50);

/// Each shape by its segments, as a bit mask (bit 0 is `a`).
const SHAPES: [(char, u8); 13] = [
    ('0', 0b0111111),
    ('1', 0b0000110),
    ('2', 0b1011011),
    ('3', 0b1001111),
    ('4', 0b1100110),
    ('5', 0b1101101),
    ('6', 0b1111101),
    ('7', 0b0000111),
    ('8', 0b1111111),
    ('9', 0b1101111),
    ('a', 0b1110111),
    ('p', 0b1110011),
    ('m', 0b0110111),
];

const COLON: [Rect; 2] = [(250, 150, 350, 250), (250, 450, 350, 550)];
const NOTDEF: Rect = (100, 0, 500, 700);
/// What [`build_symbols`]' glyphs draw: a bar across the middle.
pub const BAR: Rect = (100, 300, 500, 400);

/// The font's glyphs in id order, with the character each maps from.
fn glyphs() -> Vec<(Option<char>, Vec<Rect>)> {
    let mut glyphs = vec![(None, vec![NOTDEF])];
    for (c, mask) in SHAPES {
        let rects = (0..7)
            .filter(|bit| mask >> bit & 1 == 1)
            .map(|bit| SEGMENTS[bit])
            .collect();
        glyphs.push((Some(c), rects));
    }
    glyphs.push((Some(':'), COLON.to_vec()));
    glyphs.push((Some(' '), Vec::new()));
    glyphs
}

fn u16be(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}
fn i16be(out: &mut Vec<u8>, v: i16) {
    out.extend_from_slice(&v.to_be_bytes());
}
fn u32be(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// One simple glyph: a contour of four on-curve points per rectangle.
fn glyph(rects: &[Rect]) -> Vec<u8> {
    let mut out = Vec::new();
    if rects.is_empty() {
        return out;
    }
    let x_min = rects.iter().map(|r| r.0).min().unwrap_or(0);
    let y_min = rects.iter().map(|r| r.1).min().unwrap_or(0);
    let x_max = rects.iter().map(|r| r.2).max().unwrap_or(0);
    let y_max = rects.iter().map(|r| r.3).max().unwrap_or(0);
    i16be(&mut out, rects.len() as i16);
    for v in [x_min, y_min, x_max, y_max] {
        i16be(&mut out, v);
    }
    for i in 0..rects.len() {
        u16be(&mut out, (i * 4 + 3) as u16);
    }
    u16be(&mut out, 0); // no instructions
    let points: Vec<(i16, i16)> = rects
        .iter()
        .flat_map(|&(x0, y0, x1, y1)| [(x0, y0), (x0, y1), (x1, y1), (x1, y0)])
        .collect();
    out.extend(std::iter::repeat_n(0x01u8, points.len())); // on curve, long coordinates
    let (mut x, mut y) = (0i16, 0i16);
    for &(px, _) in &points {
        i16be(&mut out, px - x);
        x = px;
    }
    for &(_, py) in &points {
        i16be(&mut out, py - y);
        y = py;
    }
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}

/// The font file's bytes.
pub fn build() -> Vec<u8> {
    build_from(glyphs(), UNITS_PER_EM, ADVANCE)
}

/// The advance, in units, of each digit in [`build_proportional`]: `1` the
/// narrowest and `8` the widest, as in a font with proportional digits.
/// Every other glyph keeps [`ADVANCE`].
pub const fn proportional_advance(c: char) -> u16 {
    match c {
        '1' => 400,
        '7' => 500,
        '2' | '3' | '5' => 560,
        '0' | '6' | '9' => 600,
        '4' => 640,
        '8' => 700,
        _ => ADVANCE,
    }
}

/// [`build`] with proportional digits ([`proportional_advance`]): the
/// same shapes, so text still reads back, but `11:11` is narrower than
/// `08:48`.
pub fn build_proportional() -> Vec<u8> {
    build_proportional_without(None)
}

/// [`build_proportional`] with no glyph for `missing` (it draws
/// `.notdef`, [`ADVANCE`] wide).
pub fn build_proportional_without(missing: Option<char>) -> Vec<u8> {
    let glyphs = glyphs()
        .into_iter()
        .filter(|(c, _)| c.is_none() || *c != missing)
        .collect();
    build_advances(glyphs, UNITS_PER_EM, |c| {
        c.map_or(ADVANCE, proportional_advance)
    })
}

/// A hostile font: 16 units to the em, and `8` a square 32,000 units on a
/// side, so at a 50-pixel em its bounds are 100,000 pixels square (a
/// rasterizer buffer of 40 GB). Every other glyph as in [`build`].
pub fn build_hostile() -> Vec<u8> {
    let mut glyphs = glyphs();
    for (c, rects) in &mut glyphs {
        if *c == Some('8') {
            *rects = vec![(0, 0, 32_000, 32_000)];
        }
    }
    build_from(glyphs, 16, ADVANCE)
}

/// How far past its advance, in units, each glyph of [`build_overhang`]
/// draws on either side: 0.02 em, inside a clock's ink slack (0.06 em,
/// less the time's −0.03 em tracking after its last digit).
pub const OVERHANG: i16 = 20;

/// [`build`] with every glyph's ink reaching [`OVERHANG`] units left of
/// its origin and right of its advance (a bar at mid height on each side),
/// as a real font's italics and round letters do: for a test that a
/// damage rect allows for ink past the advances.
pub fn build_overhang() -> Vec<u8> {
    let mut glyphs = glyphs();
    for (_, rects) in &mut glyphs {
        if !rects.is_empty() {
            rects.push((-OVERHANG, 300, 0, 400));
            rects.push((ADVANCE as i16, 300, ADVANCE as i16 + OVERHANG, 400));
        }
    }
    build_from(glyphs, UNITS_PER_EM, ADVANCE)
}

/// A symbol font: `.notdef` (the same solid block) and one glyph for each
/// of `chars`, a horizontal bar, so a test can tell which font drew a
/// character. Every glyph is [`ADVANCE`] wide, as in [`build`].
pub fn build_symbols(chars: impl IntoIterator<Item = char>) -> Vec<u8> {
    build_symbols_advance(chars, ADVANCE)
}

/// [`build_symbols`] with every glyph `advance` units wide, so a test can
/// tell a second face of the same family (a bold, wider one) by width.
pub fn build_symbols_advance(chars: impl IntoIterator<Item = char>, advance: u16) -> Vec<u8> {
    let mut glyphs = vec![(None, vec![NOTDEF])];
    glyphs.extend(chars.into_iter().map(|c| (Some(c), vec![BAR])));
    build_from(glyphs, UNITS_PER_EM, advance)
}

fn build_from(glyphs: Vec<(Option<char>, Vec<Rect>)>, units_per_em: u16, advance: u16) -> Vec<u8> {
    build_advances(glyphs, units_per_em, |_| advance)
}

/// [`build_symbols_advance`] as a variable font: an `fvar` table with one
/// `wght` axis from `min` to `max`, default 400 (or `max` when 400 is past
/// it, `min` when under it), and nothing that varies (no `gvar`, no
/// `HVAR`), so every instance draws and measures as the default. Enough
/// for a test of which weights are instanced.
pub fn build_variable(
    chars: impl IntoIterator<Item = char>,
    advance: u16,
    (min, max): (u16, u16),
) -> Vec<u8> {
    build_variable_at(chars, advance, (min, 400u16.clamp(min, max), max))
}

/// [`build_variable`] with the axis's default at `default`.
pub fn build_variable_at(
    chars: impl IntoIterator<Item = char>,
    advance: u16,
    (min, default, max): (u16, u16, u16),
) -> Vec<u8> {
    build_variable_axes(chars, advance, &[(*b"wght", min, default, max)])
}

/// [`build_symbols_advance`] as a variable font with the axes `axes`,
/// each `(tag, min, default, max)`, and nothing that varies: InterVariable's
/// shape is `wght` 100..900 and `opsz` 14..32.
pub fn build_variable_axes(
    chars: impl IntoIterator<Item = char>,
    advance: u16,
    axes: &[([u8; 4], u16, u16, u16)],
) -> Vec<u8> {
    let mut glyphs = vec![(None, vec![NOTDEF])];
    glyphs.extend(chars.into_iter().map(|c| (Some(c), vec![BAR])));
    let mut fvar = Vec::new();
    // Version 1.0, axes at 16, reserved, the axis count and size, no
    // instances (count 0, size 8).
    for v in [1, 0, 16, 2, axes.len() as u16, 20, 0, 8] {
        u16be(&mut fvar, v);
    }
    for &(tag, min, default, max) in axes {
        fvar.extend_from_slice(&tag);
        for v in [min, default, max] {
            u32be(&mut fvar, u32::from(v) << 16); // 16.16 fixed
        }
        u16be(&mut fvar, 0); // flags
        u16be(&mut fvar, 256); // name id
    }
    build_tables(glyphs, UNITS_PER_EM, |_| advance, vec![(b"fvar", fvar)])
}

/// A font collection (`.ttc`) of [`build_symbols_advance`] faces, one per
/// `(family, weight, italic, advance)`, each with a `name` table naming
/// its family (typographic family, name id 16) and an `OS/2` table with
/// its weight class and italic bit, so a test can tell the faces apart by
/// width.
pub fn build_collection(faces: &[(&str, u16, bool, u16)]) -> Vec<u8> {
    let fonts: Vec<Vec<u8>> = faces
        .iter()
        .map(|&(family, weight, italic, advance)| {
            let mut glyphs = vec![(None, vec![NOTDEF])];
            glyphs.extend(['3', 'x'].map(|c| (Some(c), vec![BAR])));
            let mut os2 = vec![0u8; 78]; // version 0
            os2[4..6].copy_from_slice(&weight.to_be_bytes());
            os2[6..8].copy_from_slice(&5u16.to_be_bytes()); // normal width
            let selection: u16 = if italic { 0x01 } else { 0x40 };
            os2[62..64].copy_from_slice(&selection.to_be_bytes());
            let text: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
            let mut name = Vec::new();
            for v in [0u16, 1, 18] {
                u16be(&mut name, v); // format, one record, strings at 6 + 12
            }
            for v in [3u16, 1, 0x409, 16, text.len() as u16, 0] {
                u16be(&mut name, v); // Windows, Unicode BMP, en-US, id 16
            }
            name.extend(text);
            build_tables(
                glyphs,
                UNITS_PER_EM,
                |_| advance,
                vec![(b"OS/2", os2), (b"name", name)],
            )
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(b"ttcf");
    u32be(&mut out, 0x0001_0000);
    u32be(&mut out, fonts.len() as u32);
    let mut base = 12 + 4 * fonts.len();
    for font in &fonts {
        u32be(&mut out, base as u32);
        base += font.len();
    }
    for font in fonts {
        // Each font's table offsets count from its own start: move them to
        // the collection's.
        let at = out.len() as u32;
        let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
        let mut font = font;
        for t in 0..tables {
            let field = 12 + 16 * t + 8;
            let offset = u32::from_be_bytes([
                font[field],
                font[field + 1],
                font[field + 2],
                font[field + 3],
            ]);
            font[field..field + 4].copy_from_slice(&(offset + at).to_be_bytes());
        }
        out.extend(font);
    }
    out
}

/// The font file for `glyphs`, each `advance(its character)` units wide
/// (`None` for `.notdef`).
fn build_advances(
    glyphs: Vec<(Option<char>, Vec<Rect>)>,
    units_per_em: u16,
    advance: impl Fn(Option<char>) -> u16,
) -> Vec<u8> {
    build_tables(glyphs, units_per_em, advance, Vec::new())
}

/// [`build_advances`] with `extra` tables beside the seven every face has.
fn build_tables(
    glyphs: Vec<(Option<char>, Vec<Rect>)>,
    units_per_em: u16,
    advance: impl Fn(Option<char>) -> u16,
    extra: Vec<(&[u8; 4], Vec<u8>)>,
) -> Vec<u8> {
    let count = glyphs.len() as u16;
    let widest = glyphs.iter().map(|(c, _)| advance(*c)).max().unwrap_or(0);

    let mut glyf = Vec::new();
    let mut loca = Vec::new();
    for (_, rects) in &glyphs {
        u32be(&mut loca, glyf.len() as u32);
        glyf.extend(glyph(rects));
    }
    u32be(&mut loca, glyf.len() as u32);

    let mut head = Vec::new();
    u16be(&mut head, 1);
    u16be(&mut head, 0);
    u32be(&mut head, 0x0001_0000); // revision
    u32be(&mut head, 0); // checksum adjustment
    u32be(&mut head, 0x5F0F_3CF5); // magic
    u16be(&mut head, 0x000B); // flags
    u16be(&mut head, units_per_em);
    head.extend_from_slice(&[0; 16]); // created, modified
    for v in [0, DESCENT, widest as i16, ASCENT] {
        i16be(&mut head, v);
    }
    u16be(&mut head, 0); // mac style
    u16be(&mut head, 8); // lowest readable size
    i16be(&mut head, 2); // direction hint
    i16be(&mut head, 1); // long `loca`
    i16be(&mut head, 0); // glyph data format

    let mut hhea = Vec::new();
    u16be(&mut hhea, 1);
    u16be(&mut hhea, 0);
    i16be(&mut hhea, ASCENT);
    i16be(&mut hhea, DESCENT);
    i16be(&mut hhea, 0); // line gap
    u16be(&mut hhea, widest);
    i16be(&mut hhea, 100); // min left side bearing
    i16be(&mut hhea, 100); // min right side bearing
    i16be(&mut hhea, 500); // x max extent
    i16be(&mut hhea, 1); // caret rise
    hhea.extend_from_slice(&[0; 14]); // caret run, offset, reserved x4, format
    u16be(&mut hhea, count);

    let mut hmtx = Vec::new();
    for (c, rects) in &glyphs {
        u16be(&mut hmtx, advance(*c));
        i16be(&mut hmtx, rects.iter().map(|r| r.0).min().unwrap_or(0));
    }

    let mut maxp = Vec::new();
    u32be(&mut maxp, 0x0001_0000);
    u16be(&mut maxp, count);
    // Seven segments, or more for build_overhang's bars.
    let contours = glyphs
        .iter()
        .map(|(_, r)| r.len())
        .max()
        .unwrap_or(0)
        .max(7) as u16;
    u16be(&mut maxp, contours * 4); // points
    u16be(&mut maxp, contours); // contours
    maxp.extend_from_slice(&[0; 4]);
    u16be(&mut maxp, 2); // zones
    maxp.extend_from_slice(&[0; 16]);

    let mut groups: Vec<(u32, u32)> = glyphs
        .iter()
        .enumerate()
        .filter_map(|(id, (c, _))| Some((u32::from((*c)?), id as u32)))
        .collect();
    groups.sort_unstable();
    let mut cmap = Vec::new();
    u16be(&mut cmap, 0);
    u16be(&mut cmap, 1);
    u16be(&mut cmap, 3); // Windows
    u16be(&mut cmap, 10); // full Unicode
    u32be(&mut cmap, 12);
    u16be(&mut cmap, 12); // format 12
    u16be(&mut cmap, 0);
    u32be(&mut cmap, 16 + 12 * groups.len() as u32);
    u32be(&mut cmap, 0);
    u32be(&mut cmap, groups.len() as u32);
    for (code, id) in groups {
        u32be(&mut cmap, code);
        u32be(&mut cmap, code);
        u32be(&mut cmap, id);
    }

    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"cmap", cmap)];
    tables.extend(extra);
    tables.extend([
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
    ]);
    // In tag order: readers search the directory by binary search.
    tables.sort_by_key(|(tag, _)| **tag);
    let mut out = Vec::new();
    u32be(&mut out, 0x0001_0000);
    u16be(&mut out, tables.len() as u16);
    u16be(&mut out, 64); // search range
    u16be(&mut out, 2); // entry selector
    u16be(&mut out, 48); // range shift
    let mut offset = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend_from_slice(&tag[..]);
        u32be(&mut out, 0); // checksum: not checked by readers
        u32be(&mut out, offset as u32);
        u32be(&mut out, data.len() as u32);
        body.extend_from_slice(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        offset = 12 + 16 * tables.len() + body.len();
    }
    out.extend(body);
    out
}

/// Reads text drawn in this font back from pixels. `ink(x, y)` says
/// whether a pixel is text; `baseline` is the row of the baseline, `em`
/// the size in pixels; `right` is the rightmost column with ink, which is
/// the last glyph's right edge (every glyph but `:` and the space has one
/// of the right-hand segments), and `left` the leftmost. Spaces are left
/// out of what is returned (they have no ink to tell them by);
/// `.notdef` reads as `?`, anything unreadable as `!`.
pub fn decode(
    ink: impl Fn(i64, i64) -> bool,
    left: i64,
    right: i64,
    baseline: i64,
    em: f64,
) -> String {
    let unit = em / f64::from(UNITS_PER_EM);
    let at = |origin: f64, x: i16, y: i16| -> bool {
        let px = (origin + f64::from(x) * unit).floor() as i64;
        let py = (baseline as f64 - f64::from(y) * unit).floor() as i64;
        ink(px, py)
    };
    let center = |r: Rect| ((r.0 + r.2) / 2, (r.1 + r.3) / 2);
    // The last glyph's origin: its right edge is at 500 units.
    let mut origin = (right + 1) as f64 - 500.0 * unit;
    let advance = f64::from(ADVANCE) * unit;
    let mut read = Vec::new();
    while origin + 500.0 * unit > left as f64 {
        let colon = COLON.iter().all(|&r| {
            let (x, y) = center(r);
            at(origin, x, y)
        });
        let mask = SEGMENTS
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let (x, y) = center(**r);
                at(origin, x, y)
            })
            .fold(0u8, |mask, (bit, _)| mask | 1 << bit);
        let c = if at(origin, HOLE.0, HOLE.1) {
            '?'
        } else if colon && mask == 0 {
            ':'
        } else if mask == 0 {
            ' '
        } else {
            SHAPES
                .iter()
                .find(|(_, shape)| *shape == mask)
                .map_or('!', |(c, _)| *c)
        };
        if c != ' ' {
            read.push(c);
        }
        origin -= advance;
    }
    read.iter().rev().collect()
}
