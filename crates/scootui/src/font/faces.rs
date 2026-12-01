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
//! The italic is one face, at the body weight: the collection's italic, or
//! the italic file beside the regular one ([`family::italic_siblings`]: `InterVariable-Italic.ttf`,
//! instanced at the weight, or the static italic whose weight serves it
//! best, `Inter-MediumItalic.otf` for 500).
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
//! a collection read into the heap gives no faces at all). So at most [`MAX_WEIGHTS`] weighted faces are loaded, of which at
//! most [`MAX_READ_WEIGHTS`] are read into the heap (one middle weight and
//! a bold beside the regular), plus one italic. A weight past the caps loads
//! nothing and draws the nearest face that was loaded. Fallback fonts are
//! never instanced.

use std::path::Path;

use ab_glyph::FontArc;

use super::{Font, Held, family, instance, load_at};
use crate::text::face::{BOLD, REGULAR, nearest};

/// Weighted (upright, not regular) faces loaded at most.
pub const MAX_WEIGHTS: usize = 3;
/// Of [`MAX_WEIGHTS`], read into the heap at most.
pub const MAX_READ_WEIGHTS: usize = 2;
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
/// first) and, if `italic` is given, the italic at that weight. `bold` is a
/// bold file the family search found away from the regular one. Allocates
/// a few paths and the faces; reads only files it keeps.
pub fn load(
    primary: &Font,
    bold: Option<&Path>,
    wanted: &[u16],
    italic: Option<u16>,
) -> Vec<Loaded> {
    let mut faces: Vec<Loaded> = Vec::new();
    // Faces read into the heap so far.
    let mut read = 0usize;
    let collection = collection_faces(primary);
    match primary.wght {
        Some(axis) => {
            for &want in wanted {
                let at = axis.clamp(want);
                if at == REGULAR || faces.iter().any(|face| face.weight == at) {
                    continue;
                }
                if faces.len() >= MAX_WEIGHTS {
                    break;
                }
                if let Some(font) = instance(primary, at, read < MAX_READ_WEIGHTS) {
                    keep(&mut faces, &mut read, at, font);
                }
            }
        }
        None if !collection.is_empty() => {
            let upright: Vec<&Member> = collection.iter().filter(|m| !m.italic).collect();
            for &want in wanted {
                let weights = std::iter::once(REGULAR).chain(upright.iter().map(|m| m.weight));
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
                if let Some(font) = member_font(primary, member.index) {
                    keep(&mut faces, &mut read, member.weight, font);
                }
            }
        }
        None => {
            let mut files = family::weight_siblings(&primary.path);
            if let Some(bold) = bold
                && !files.iter().any(|(weight, _)| *weight == BOLD)
            {
                files.push((BOLD, bold.to_owned()));
            }
            for &want in wanted {
                let weights = std::iter::once(REGULAR).chain(files.iter().map(|(w, _)| *w));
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
        }
    }
    let italic_face = italic.and_then(|want| {
        if collection.is_empty() {
            italic_face(primary, want)
        } else {
            collection_italic(primary, &collection, want)
        }
    });
    faces.extend(italic_face);
    faces
}

/// One face of a collection: its index, its weight class and its slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Member {
    index: u32,
    weight: u16,
    italic: bool,
}

/// The faces of the mapped collection `primary` was loaded from (its face
/// 0), other than face 0, of face 0's family (`Inter`, not `Inter
/// Display`): each face's typographic family name (else its family name),
/// `OS/2` weight class and italic flag. Empty for a font that is not a
/// collection, is not mapped (a collection's face read into the heap
/// copies the whole collection), or has no other face of its family.
fn collection_faces(primary: &Font) -> Vec<Member> {
    let Some(bytes) = primary.mapped else {
        return Vec::new();
    };
    let Some(count) = ttf_parser::fonts_in_collection(bytes) else {
        return Vec::new();
    };
    let Some(family) = ttf_parser::Face::parse(bytes, 0)
        .ok()
        .as_ref()
        .and_then(family_of)
    else {
        return Vec::new();
    };
    (1..count.min(MAX_COLLECTION))
        .filter_map(|index| {
            let face = ttf_parser::Face::parse(bytes, index).ok()?;
            (family_of(&face)? == family).then(|| Member {
                index,
                weight: face.weight().to_number(),
                italic: face.is_italic() || face.is_oblique(),
            })
        })
        .collect()
}

/// A face's family: its typographic family name (`Inter` for every Inter
/// weight), else its family name.
fn family_of(face: &ttf_parser::Face<'_>) -> Option<String> {
    let named = |id: u16| {
        face.names()
            .into_iter()
            .filter(|name| name.name_id == id)
            .find_map(|name| name.to_string())
    };
    named(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| named(ttf_parser::name_id::FAMILY))
}

/// Face `index` of the mapped collection `primary` was loaded from.
fn member_font(primary: &Font, index: u32) -> Option<Font> {
    let bytes = primary.mapped?;
    let face = ab_glyph::FontRef::try_from_slice_and_index(bytes, index).ok()?;
    Some(Font {
        face: FontArc::new(face),
        path: primary.path.clone(),
        held: Held::Mapped,
        mapped: Some(bytes),
        wght: None,
    })
}

/// The collection's italic nearest weight `want`, by CSS's rule.
fn collection_italic(primary: &Font, collection: &[Member], want: u16) -> Option<Loaded> {
    let italics: Vec<&Member> = collection.iter().filter(|m| m.italic).collect();
    let member = italics.get(nearest(want, italics.iter().map(|m| m.weight))?)?;
    Some(Loaded {
        weight: member.weight,
        italic: true,
        font: member_font(primary, member.index)?.face,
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

/// The italic face of `primary`'s family nearest weight `want`: a variable
/// italic instanced at it, or the static italic CSS's rule picks.
fn italic_face(primary: &Font, want: u16) -> Option<Loaded> {
    let files = family::italic_siblings(&primary.path);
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
