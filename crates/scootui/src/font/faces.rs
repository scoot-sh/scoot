//! The faces of a family beside its regular one: the weights and the italic
//! an app draws, loaded when the text is built (at start or on a reload),
//! never when a frame is drawn.
//!
//! For each weight the app wants, most wanted first:
//!
//! - a variable font (one with a `wght` axis) is instanced at the weight,
//!   clamped to its axis: `InterVariable.ttf` at 500 is Inter Medium;
//! - a mapped font collection (a `.ttc`, such as the `Inter.ttc` NixOS's
//!   `inter` package installs and fontconfig answers for `Inter`) gives the
//!   faces in it of the regular face's family, by the weight and slant
//!   each face's `OS/2` table states;
//! - else the static files beside it named for their weight
//!   ([`family::weight_siblings`]: `Inter-Medium.otf`, `Inter-SemiBold.otf`,
//!   `Inter-Bold.otf`), plus a bold file the family search found in another
//!   folder, give the one CSS's weight-matching rule picks
//!   (`crate::text::face`). A weight whose pick is the regular face loads
//!   nothing.
//!
//! The italic is one face, at the body weight, loaded only at the first
//! italic run ([`italic_loader`]): the collection's italic, or the italic
//! file beside the regular one ([`family::italic_siblings`]: `InterVariable-Italic.ttf`,
//! instanced at the weight, or the static italic whose weight serves it
//! best, `Inter-MediumItalic.otf` for 500).
//!
//! When no wanted weight would draw the regular face (the bar and the
//! launcher at 500), the face at the body weight becomes the primary and the
//! regular one is dropped ([`promote`]), so its memory is not held.
//!
//! A weight or italic the family does not have is not an error and loads
//! nothing: the text draws the nearest face it has, and an italic run with
//! no italic face is the upright one slanted.
//!
//! ## Caps
//!
//! A mapped face (a read-only font on a read-only mount, the Nix store) is
//! a parser struct over pages the page cache shares; a variable font's
//! instances are parsed from the same mapping. A face read into the heap
//! costs its whole file (a variable font's instance, the whole file
//! again; a collection's face, the whole collection, 13 MB for Inter's, so
//! a collection read into the heap gives no faces at all). So at most
//! [`MAX_WEIGHTS`] weighted faces are loaded, all of which may be read into
//! the heap ([`MAX_READ_WEIGHTS`]: the lock screen's 450, 500 and 600, each
//! its own instance of a variable font, or the auth kit's 300, 500 and 600
//! static files), plus one italic. A weight past the caps loads nothing and
//! draws the nearest face that was loaded. Fallback fonts are never
//! instanced.

use std::path::Path;

use ab_glyph::FontArc;

use super::{Font, Held, display_instance, family, instance, load_at};
use crate::text::face::{BOLD, nearest};

/// Weighted (upright, not regular) faces loaded at most.
pub const MAX_WEIGHTS: usize = 3;
/// Of [`MAX_WEIGHTS`], read into the heap at most: all of them, so an app
/// on a writable font directory draws every weight it asks for, as one on
/// the Nix store does. At most one more font file in memory per weight.
pub const MAX_READ_WEIGHTS: usize = MAX_WEIGHTS;
/// The most faces of a collection looked at: a real one has a few dozen
/// (Inter's 36); past this a file is not a family's collection.
pub const MAX_COLLECTION: u32 = 256;

/// A face loaded beside the regular one.
pub struct Loaded {
    pub weight: u16,
    pub italic: bool,
    pub font: FontArc,
}

/// The faces of `primary`'s family for the weights `wanted` (most wanted
/// first), `primary` drawing `regular` (400, or a variable font's nearest).
/// `bold` is a bold file the family search found away from the regular one.
/// Loads nothing when every wanted weight is the regular face's, and reads
/// only files it keeps. The italic is not loaded here: see
/// [`italic_loader`].
pub fn load(primary: &Font, regular: u16, bold: Option<&Path>, wanted: &[u16]) -> Vec<Loaded> {
    let mut faces: Vec<Loaded> = Vec::new();
    if wanted.iter().all(|&want| want == regular) {
        return faces;
    }
    // Faces read into the heap so far.
    let mut read = 0usize;
    if let Some(axis) = primary.wght {
        for &want in wanted {
            let at = axis.clamp(want);
            if at == regular || faces.iter().any(|face| face.weight == at) {
                continue;
            }
            if faces.len() >= MAX_WEIGHTS {
                break;
            }
            if let Some(font) = instance(primary, at, read < MAX_READ_WEIGHTS) {
                keep(&mut faces, &mut read, at, font);
            }
        }
        return faces;
    }
    let collection = primary.mapped.map(collection_faces).unwrap_or_default();
    if !collection.is_empty() {
        let upright: Vec<&Member> = collection.iter().filter(|m| !m.italic).collect();
        for &want in wanted {
            let weights = std::iter::once(regular).chain(upright.iter().map(|m| m.weight));
            let Some(member) = nearest(want, weights)
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| upright.get(i))
            else {
                continue;
            };
            if faces.iter().any(|face| face.weight == member.weight) {
                continue;
            }
            if faces.len() >= MAX_WEIGHTS {
                break;
            }
            if let Some(font) = member_font(primary.mapped, member.index) {
                keep(&mut faces, &mut read, member.weight, font);
            }
        }
        return faces;
    }
    let mut files = family::weight_siblings(&primary.path);
    if let Some(bold) = bold
        && !files.iter().any(|(weight, _)| *weight == BOLD)
    {
        files.push((BOLD, bold.to_owned()));
    }
    for &want in wanted {
        let weights = std::iter::once(regular).chain(files.iter().map(|(w, _)| *w));
        // Index 0 is the regular face itself: nothing to load.
        let Some((weight, path)) = nearest(want, weights)
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| files.get(i))
        else {
            continue;
        };
        if faces.iter().any(|face| face.weight == *weight) {
            continue;
        }
        if faces.len() >= MAX_WEIGHTS {
            break;
        }
        if let Ok(Some(font)) = load_at(path, read < MAX_READ_WEIGHTS, None) {
            keep(&mut faces, &mut read, *weight, font);
        }
    }
    faces
}

/// The face to draw as the primary in place of the regular one, taken out
/// of `faces`, when no weight in `wanted` (the body's among them) would
/// ever pick the regular face (`regular` its weight): the bar and the
/// launcher at 500, which draw only their Medium. `None` when the regular
/// face is drawn, or the body's face is not among `faces`. Dropping the
/// regular face frees its file's memory (about 600 KB for an Inter static
/// file read into the heap).
pub fn promote(faces: &mut Vec<Loaded>, regular: u16, wanted: &[u16], body: u16) -> Option<Loaded> {
    let weights =
        || std::iter::once(regular).chain(faces.iter().filter(|f| !f.italic).map(|f| f.weight));
    if wanted
        .iter()
        .any(|&want| nearest(want, weights()) == Some(0))
    {
        return None;
    }
    let body = nearest(crate::text::face::clamp(body), weights())?.checked_sub(1)?;
    let at = faces
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.italic)
        .nth(body)
        .map(|(at, _)| at)?;
    Some(faces.remove(at))
}

/// Display optical size faces loaded at most, and of them read into the
/// heap at most (each a whole variable font file again).
pub const MAX_DISPLAY: usize = 2;
pub const MAX_READ_DISPLAY: usize = 1;

/// The display optical size faces of `primary`'s family for the weights
/// `wanted` (most wanted first), as `(weight, face)`:
///
/// - a variable font with an `opsz` axis (`InterVariable.ttf`, 14 to 32)
///   instanced at the axis's top and each weight, clamped to its `wght`
///   axis: Inter Display without another file;
/// - a mapped collection's faces of the family `<family> Display` (the
///   NixOS `Inter.ttc` holds Inter Display's statics), the one CSS's rule
///   picks for each weight;
/// - else none: a display run draws the text face.
///
/// At most [`MAX_DISPLAY`] faces, of which [`MAX_READ_DISPLAY`] read into
/// the heap; nothing is read for a font that has neither.
pub fn load_display(primary: &Font, wanted: &[u16]) -> Vec<Loaded> {
    let mut faces: Vec<Loaded> = Vec::new();
    if wanted.is_empty() {
        return faces;
    }
    let mut read = 0usize;
    if primary.opsz.is_some() {
        for &want in wanted {
            let at = primary.wght.map_or(want, |axis| axis.clamp(want));
            if faces.len() >= MAX_DISPLAY || faces.iter().any(|f| f.weight == at) {
                continue;
            }
            if let Some(font) = display_instance(primary, at, read < MAX_READ_DISPLAY) {
                read += usize::from(font.held == Held::Read);
                faces.push(Loaded {
                    weight: at,
                    italic: false,
                    font: font.face,
                });
            }
        }
        return faces;
    }
    let members = primary
        .mapped
        .map(collection_display_faces)
        .unwrap_or_default();
    for &want in wanted {
        let Some(member) =
            nearest(want, members.iter().map(|m| m.weight)).and_then(|i| members.get(i))
        else {
            break;
        };
        if faces.len() >= MAX_DISPLAY || faces.iter().any(|f| f.weight == member.weight) {
            continue;
        }
        if let Some(font) = member_font(primary.mapped, member.index) {
            faces.push(Loaded {
                weight: member.weight,
                italic: false,
                font: font.face,
            });
        }
    }
    faces
}

/// The way to `primary`'s italic face nearest weight `want`, for
/// [`crate::text::Text::with_lazy_italic`]: run at the first italic run,
/// never at load. Holds the primary's path and mapping only, not its face.
pub fn italic_loader(
    primary: &Font,
    want: u16,
) -> impl FnOnce() -> Option<(u16, FontArc)> + Send + 'static {
    let path = primary.path.clone();
    let mapped = primary.mapped;
    move || {
        let face = match mapped.map(collection_faces) {
            Some(collection) if !collection.is_empty() => {
                collection_italic(mapped, &collection, want)
            }
            _ => italic_face(&path, want),
        }?;
        Some((face.weight, face.font))
    }
}

/// One face of a collection: its index, its weight class and its slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Member {
    index: u32,
    weight: u16,
    italic: bool,
}

/// The faces of the mapped collection `bytes` (its face 0 the primary),
/// other than face 0, of face 0's family (`Inter`, not `Inter Display`):
/// each face's typographic family name (else its family name), `OS/2`
/// weight class and italic flag. Empty for a font that is not a collection
/// or has no other face of its family. Reads each face's table directory
/// and its `OS/2` and `name` tables only (a few pages each of a mapping),
/// never its glyph tables.
fn collection_faces(bytes: &'static [u8]) -> Vec<Member> {
    let Some(count) = ttf_parser::fonts_in_collection(bytes) else {
        return Vec::new();
    };
    let Some(family) = ttf_parser::RawFace::parse(bytes, 0)
        .ok()
        .and_then(family_of)
    else {
        return Vec::new();
    };
    (1..count.min(MAX_COLLECTION))
        .filter_map(|index| {
            let face = ttf_parser::RawFace::parse(bytes, index).ok()?;
            if family_of(face)? != family {
                return None;
            }
            let os2 =
                ttf_parser::os2::Table::parse(face.table(ttf_parser::Tag::from_bytes(b"OS/2"))?)?;
            Some(Member {
                index,
                weight: os2.weight().to_number(),
                italic: os2.style() != ttf_parser::Style::Normal,
            })
        })
        .collect()
}

/// The upright faces of the mapped collection `bytes` whose family is face
/// 0's followed by " Display" (`Inter Display` beside `Inter`), by weight.
/// Empty for a font that is not a collection or has no such faces. Reads
/// each face's `OS/2` and `name` tables only.
fn collection_display_faces(bytes: &'static [u8]) -> Vec<Member> {
    let Some(count) = ttf_parser::fonts_in_collection(bytes) else {
        return Vec::new();
    };
    let Some(family) = ttf_parser::RawFace::parse(bytes, 0)
        .ok()
        .and_then(family_name)
    else {
        return Vec::new();
    };
    let display = format!("{family} Display");
    (1..count.min(MAX_COLLECTION))
        .filter_map(|index| {
            let face = ttf_parser::RawFace::parse(bytes, index).ok()?;
            if family_name(face)? != display {
                return None;
            }
            let os2 =
                ttf_parser::os2::Table::parse(face.table(ttf_parser::Tag::from_bytes(b"OS/2"))?)?;
            (os2.style() == ttf_parser::Style::Normal).then(|| Member {
                index,
                weight: os2.weight().to_number(),
                italic: false,
            })
        })
        .collect()
}

/// A face's family as text: the typographic family, else the family, from
/// a Unicode or Windows `name` record (UTF-16, big-endian).
fn family_name(face: ttf_parser::RawFace<'_>) -> Option<String> {
    let names =
        ttf_parser::name::Table::parse(face.table(ttf_parser::Tag::from_bytes(b"name"))?)?.names;
    let named = |id: u16| {
        names
            .into_iter()
            .filter(|name| name.name_id == id && name.is_unicode())
            .find_map(|name| {
                let units = name
                    .name
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&pair| u16::from_be_bytes(pair));
                char::decode_utf16(units)
                    .collect::<Result<String, _>>()
                    .ok()
            })
    };
    named(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| named(ttf_parser::name_id::FAMILY))
}

/// A face's family as its `name` table spells it: the typographic family
/// (`Inter` for every Inter weight), else the family, as (platform,
/// encoding, the name's bytes). Faces of one collection spell a shared
/// family the same way, so the bytes compare without decoding.
fn family_of(face: ttf_parser::RawFace<'_>) -> Option<(u16, u16, &[u8])> {
    let names =
        ttf_parser::name::Table::parse(face.table(ttf_parser::Tag::from_bytes(b"name"))?)?.names;
    let named = |id: u16| {
        names
            .into_iter()
            .find(|name| name.name_id == id)
            .map(|name| (name.platform_id as u16, name.encoding_id, name.name))
    };
    named(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| named(ttf_parser::name_id::FAMILY))
}

/// Face `index` of the mapped collection `mapped`.
fn member_font(mapped: Option<&'static [u8]>, index: u32) -> Option<Font> {
    let bytes = mapped?;
    let face = ab_glyph::FontRef::try_from_slice_and_index(bytes, index).ok()?;
    Some(Font {
        face: FontArc::new(face),
        path: std::path::PathBuf::new(),
        held: Held::Mapped,
        mapped: Some(bytes),
        wght: None,
        opsz: None,
    })
}

/// The collection's italic nearest weight `want`, by CSS's rule.
fn collection_italic(
    mapped: Option<&'static [u8]>,
    collection: &[Member],
    want: u16,
) -> Option<Loaded> {
    let italics: Vec<&Member> = collection.iter().filter(|m| m.italic).collect();
    let member = italics.get(nearest(want, italics.iter().map(|m| m.weight))?)?;
    Some(Loaded {
        weight: member.weight,
        italic: true,
        font: member_font(mapped, member.index)?.face,
    })
}

/// Keeps `font` as the upright face at `weight`, counting it if it was
/// read into the heap.
fn keep(faces: &mut Vec<Loaded>, read: &mut usize, weight: u16, font: Font) {
    *read += usize::from(font.held == Held::Read);
    faces.push(Loaded {
        weight,
        italic: false,
        font: font.face,
    });
}

/// The italic face of the family whose regular file is `regular` nearest
/// weight `want`: a variable italic instanced at it, or the static italic
/// CSS's rule picks.
fn italic_face(regular: &Path, want: u16) -> Option<Loaded> {
    let files = family::italic_siblings(regular);
    let (weight, path) = files.get(nearest(want, files.iter().map(|(w, _)| *w))?)?;
    let font = load_at(path, true, Some(want)).ok()??;
    let weight = font.wght.map_or(*weight, |axis| axis.clamp(want));
    Some(Loaded {
        weight,
        italic: true,
        font: font.face,
    })
}

#[cfg(test)]
mod tests;
