//! Finding and loading the bar's font: a file path, no fontconfig.
//!
//! `--font PATH` names it; without the flag, the first usable file in a
//! short fixed list of well-known places ([`WELL_KNOWN`]) is used, and with
//! none the bar refuses to start, saying how to give it one. A font is
//! needed only when a module is placed: a bar with no modules draws no text.
//!
//! An app with a look can also name a family ([`Spec::family`]) and the
//! file the look tool resolved it to ([`Spec::file`], from fontconfig or the
//! look's own font files, found once at `scoot look apply`). Between the
//! flag and the well-known list the file is tried first and reads nothing
//! else; with no file (a hand-edited config, a look applied by an older
//! tool) [`family`] looks for the family's files in the usual font
//! directories instead. The heavier weights and the italic the app draws
//! are loaded beside the regular face, whichever way it was found
//! ([`faces`]). A family or file that cannot be used is a note and the next choice,
//! never a refusal. All of it happens when the text is built, at start or
//! on a reload, never when a frame is drawn.
//!
//! ## Mapped or read: the decision
//!
//! M0 chose to map the font (`mmap`): with `ab_glyph`'s lazy parser, a
//! mapping costs only the pages actually read, in the page cache, shared
//! with every other process using the font, where reading costs the whole
//! file in the bar's heap (DejaVu Sans: 742 KiB). But **a mapped file
//! truncated in place kills the bar with `SIGBUS`**, and `cp new.ttf
//! ~/.local/share/fonts/font.ttf` over the one in use does exactly that
//! (it opens the old file with `O_TRUNC`).
//!
//! So the font is mapped **only where nothing but a root process rewriting the
//! file in place can change it** (root ignores the write bit): a root-owned file with no write bit,
//! on a read-only mount (`scootbg_mem::file::map_if_read_only`). That is
//! NixOS's `/nix/store` (root, `0444`, mounted read-only), where Stylix and
//! the NixOS modules take fonts from. A read-only mount alone is not
//! enough: it is a property of the mount, and the same file is often
//! writable elsewhere (a read-only bind mount, systemd's
//! `ProtectHome=read-only`, flatpak's `/run/host/fonts`), which a review
//! showed ends in `SIGBUS`. **Everywhere else it is read into the heap**,
//! at most [`MAX_FONT`] bytes, and no later write to the file can reach the
//! bar, at the price of the file's size in memory. The measured cost of
//! each is in `https://linear.app/yackey-labs/issue/YAC-966` §8.
//!
//! Opened `O_NONBLOCK` and checked to be a regular file first, so a FIFO or
//! a device cannot hang or balloon start-up.

use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ab_glyph::{FontArc, FontRef, FontVec, VariableFont};

use crate::text::face::REGULAR;
use rustix::fs::{FileType, Mode, OFlags, fstat, open};

use crate::text::{MAX_FALLBACKS, Text};

pub mod faces;
pub mod family;
pub mod fontconfig;

#[cfg(test)]
mod tests;

/// The largest font file taken, in bytes. The largest common fonts, CJK
/// collections, are 20 to 30 MB; past this is not a font meant for a bar.
pub const MAX_FONT: u64 = 64 * 1024 * 1024;

/// Where a font is looked for without `--font`: a regular sans face in the
/// place each distribution's package puts it, first found wins.
pub const WELL_KNOWN: &[&str] = &[
    // Debian, Ubuntu (fonts-dejavu-core).
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    // Fedora (dejavu-sans-fonts).
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    // Arch (ttf-dejavu).
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    // openSUSE, Alpine.
    "/usr/share/fonts/truetype/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    // NixOS with `fonts.fontDir.enable` and DejaVu installed.
    "/run/current-system/sw/share/X11/fonts/DejaVuSans.ttf",
    // Noto Sans: Debian and Ubuntu (fonts-noto-core), Arch (noto-fonts).
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
];

/// The families looked for by name in the font directories
/// ([`family::font_dirs`], then [`family::fontconfig_dirs`]) when no [`WELL_KNOWN`]
/// file is there: where a distribution keeps fonts elsewhere, NixOS's
/// `fonts.packages` above all.
pub const DEFAULT_FAMILIES: &[&str] = &["DejaVu Sans", "Noto Sans"];

/// How the font's bytes are held (see the module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Mapped: a root-owned, unwritable file on a read-only mount.
    Mapped,
    /// Read into the heap.
    Read,
}

/// A loaded font.
#[derive(Clone)]
pub struct Font {
    pub face: FontArc,
    pub path: PathBuf,
    pub held: Held,
    /// The mapped bytes, when [`Held::Mapped`]: another instance of a
    /// variable font is parsed from these, sharing the pages.
    mapped: Option<&'static [u8]>,
    /// The `wght` axis, when it is a variable font with one.
    pub wght: Option<Axis>,
    /// The `opsz` (optical size) axis, when it is a variable font with one
    /// (`InterVariable.ttf`: 14 to 32): its top is the display face.
    pub opsz: Option<Axis>,
}

impl Font {
    /// The weight this font draws when loaded by [`load`]: regular, or for
    /// a variable font whose axis does not reach 400, the nearest it does.
    pub fn regular_weight(&self) -> u16 {
        self.wght.map_or(REGULAR, |axis| axis.clamp(REGULAR))
    }
}

/// A variable font's `wght` axis: the weights it can be instanced at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

impl Axis {
    /// `weight` within the axis, as the whole weight a face records.
    pub fn clamp(self, weight: u16) -> u16 {
        // Both bounds are finite (`wght_of` keeps no other axis), so `as`
        // only rounds.
        f32::from(weight)
            .clamp(self.min, self.max)
            .round()
            .clamp(0.0, f32::from(u16::MAX)) as u16
    }
}

impl fmt::Debug for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Font")
            .field("path", &self.path)
            .field("held", &self.held)
            .field("wght", &self.wght)
            .finish_non_exhaustive()
    }
}

/// Why no font could be used.
#[derive(Debug)]
pub enum Error {
    /// `--font` was not given and no well-known file is usable; `tried`
    /// says what was wrong with each that exists. `named` says why the
    /// look's own file or family, if it had one, was not used either.
    NoneFound {
        named: Vec<String>,
        tried: Vec<(PathBuf, FileError)>,
    },
    /// The `--font` file cannot be used.
    Given { path: PathBuf, error: FileError },
    /// A `bar.fallback-fonts` file cannot be used.
    Fallback { path: PathBuf, error: FileError },
}

/// Why one file cannot be used.
#[derive(Debug)]
pub enum FileError {
    Io(io::Error),
    NotRegular,
    Empty,
    TooLarge(u64),
    /// The allocator refused the bytes to read it into (an address-space
    /// limit such as `LimitAS=` or `ulimit -v`, or strict overcommit).
    NoMemory(u64),
    /// ttf-parser cannot read it as a TrueType or OpenType font.
    NotAFont,
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::NotRegular => write!(f, "not a regular file"),
            Self::Empty => write!(f, "empty"),
            Self::TooLarge(size) => {
                write!(f, "{size} bytes, larger than the {MAX_FONT} a font may be")
            }
            Self::NoMemory(size) => {
                write!(f, "out of memory: cannot allocate {size} bytes to read it")
            }
            Self::NotAFont => write!(f, "not a TrueType or OpenType font"),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Given { path, error } => {
                write!(f, "cannot use the font {}: {error}", path.display())
            }
            Self::Fallback { path, error } => {
                write!(
                    f,
                    "cannot use the fallback font {}: {error}",
                    path.display()
                )
            }
            Self::NoneFound { named, tried } => {
                write!(f, "no font: ")?;
                if !named.is_empty() {
                    write!(f, "{}, and ", named.join("; "))?;
                }
                write!(
                    f,
                    "none of the usual font files is usable; give one with \
                     `--font PATH` (a .ttf or .otf file, such as DejaVuSans.ttf)"
                )?;
                for (path, error) in tried {
                    write!(f, "; {}: {error}", path.display())?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Error {}

/// The bar's text: the font `given` names (or the first well-known one)
/// with `fallbacks` behind it, each a file that must load: a fallback that
/// cannot is a loud refusal, like the primary, not a silent gap in the
/// glyphs. At most [`MAX_FALLBACKS`] are taken (the config refuses more).
pub fn text(given: Option<&Path>, fallbacks: &[PathBuf]) -> Result<Text, Error> {
    text_in(given, fallbacks, WELL_KNOWN, family::font_dirs)
}

/// [`text`] with `well_known` for [`WELL_KNOWN`] and `usual` for
/// [`family::font_dirs`]; fontconfig's directories are the system's.
fn text_in(
    given: Option<&Path>,
    fallbacks: &[PathBuf],
    well_known: &[&str],
    usual: impl FnOnce() -> Vec<PathBuf>,
) -> Result<Text, Error> {
    let mut dirs = Dirs::new(usual, family::fontconfig_dirs);
    let primary = find_in(given, well_known, &mut dirs)?;
    let weight = primary.regular_weight();
    text_of(primary.face, weight, fallbacks)
}

/// `primary`, counted as `weight`, with `fallbacks` behind it.
fn text_of(primary: FontArc, weight: u16, fallbacks: &[PathBuf]) -> Result<Text, Error> {
    let fallbacks = fallbacks
        .iter()
        .take(MAX_FALLBACKS)
        .map(|path| {
            load(path)
                .map(|font| font.face)
                .map_err(|error| Error::Fallback {
                    path: path.clone(),
                    error,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Text::with_fallbacks(primary, fallbacks).with_primary_weight(weight))
}

/// What an app asks of [`text_with`].
#[derive(Debug, Clone, Copy)]
pub struct Spec<'a> {
    /// The font file the user named (`--font`, a config's `font`): it wins.
    pub given: Option<&'a Path>,
    /// The font file the look tool resolved the family to (the fragment's
    /// `font-file`), tried before any directory is read. Ignored when
    /// `given` is set.
    pub file: Option<&'a Path>,
    /// A bold file found with `file`'s family away from it ([`Resolved::bold`]),
    /// used when `file` loads: what an app that builds its text again
    /// passes so that the family's directories are not walked again.
    pub bold_file: Option<&'a Path>,
    /// `file` is one an earlier build resolved ([`Resolved::regular`]),
    /// not the look's own `font-file`: a note about it says so.
    pub resolved: bool,
    /// The look's family, looked for in the font directories when no file
    /// is given or the file cannot be used. Empty: none.
    pub family: &'a str,
    /// Fallback files, as for [`text`].
    pub fallbacks: &'a [PathBuf],
    /// The weight plain text draws at ([`crate::text::Face::BODY`]): the
    /// app's `font-weight`, from the look's `fonts.ui-weight`. 400 regular.
    pub body: u16,
    /// The other weights the app draws, most wanted first (the notifier: its
    /// title's, then bold): a face is loaded for each, as far as
    /// [`faces`]'s caps allow, and a weight with none draws the nearest.
    pub weights: &'a [u16],
    /// Whether the app draws italic, and so wants the family's italic face
    /// at the body weight.
    pub italic: bool,
    /// The weights the app draws at the display optical size (a large
    /// clock), most wanted first: a display face is loaded for each, as far
    /// as [`faces::load_display`] finds one and its caps allow. Empty: none.
    pub display: &'a [u16],
    /// The family the `display` weights draw in (a look's `fonts.display`),
    /// looked for in the font directories like `family`. Empty, not found,
    /// or with `given` set: `family`'s own display faces, as above.
    pub display_family: &'a str,
}

impl Default for Spec<'_> {
    fn default() -> Self {
        Self {
            given: None,
            file: None,
            bold_file: None,
            resolved: false,
            family: "",
            fallbacks: &[],
            body: REGULAR,
            weights: &[],
            italic: false,
            display: &[],
            display_family: "",
        }
    }
}

/// [`text`] for an app with a look: the font `spec.given` names, else the
/// look's resolved `spec.file`, else its `spec.family` found by name, else
/// the first well-known one, with the faces for `spec.body`,
/// `spec.weights` and `spec.italic` beside it ([`faces`]). The note says
/// why a named file or family was not used (not installed, or its file
/// cannot be read), for the caller to log; the text is the next choice
/// then. A missing weight or italic is no note: it draws the nearest face
/// (and an app that wants more weight than that strikes the glyphs again).
pub fn text_with(spec: &Spec<'_>) -> Result<(Text, Option<String>), Error> {
    build(spec, family::font_dirs)
}

/// The files a text was built from: the regular face's, and a bold file
/// the family search found away from it. An app that builds the same text
/// again later (scootnotify's stack, for each burst of cards) passes them
/// back as [`Spec::file`] and [`Spec::bold_file`], so the font directories
/// are walked once, not on every build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub regular: PathBuf,
    pub bold: Option<PathBuf>,
}

/// [`text_with`] looking for the family in the directories `dirs` lists,
/// asked only if the walk is needed.
fn build(
    spec: &Spec<'_>,
    dirs: impl FnOnce() -> Vec<PathBuf>,
) -> Result<(Text, Option<String>), Error> {
    text_resolved_in(spec, dirs).map(|(text, note, _)| (text, note))
}

/// [`text_with`] looking for the family in the directories `dirs` lists
/// (asked only if the walk is needed; [`family::font_dirs`] is the usual
/// list), also saying which files it used ([`Resolved`]).
pub fn text_resolved_in(
    spec: &Spec<'_>,
    dirs: impl FnOnce() -> Vec<PathBuf>,
) -> Result<(Text, Option<String>, Resolved), Error> {
    text_resolved_with(spec, WELL_KNOWN, dirs, family::fontconfig_dirs)
}

/// [`text_resolved_in`] with `well_known` for [`WELL_KNOWN`].
fn text_resolved_with(
    spec: &Spec<'_>,
    well_known: &[&str],
    dirs: impl FnOnce() -> Vec<PathBuf>,
    more: impl FnOnce() -> Vec<PathBuf>,
) -> Result<(Text, Option<String>, Resolved), Error> {
    let looked_up = spec.given.is_none();
    let mut dirs = Dirs::new(dirs, more);
    // The weights to load faces for, most wanted first: the body's, then
    // the app's others. Bounded by what an app passes (a handful).
    let mut wanted: Vec<u16> = Vec::with_capacity(1 + spec.weights.len());
    for &weight in std::iter::once(&spec.body).chain(spec.weights) {
        let weight = crate::text::face::clamp(weight);
        if !wanted.contains(&weight) {
            wanted.push(weight);
        }
    }
    let want_bold = wanted.iter().any(|&weight| weight > 500);
    let mut notes: Vec<String> = Vec::new();
    let mut primary = None;
    // A bold file found with the family in another folder of its font
    // directory, which the siblings beside the regular one would miss.
    let mut bold_path = None;
    if looked_up && let Some(file) = spec.file {
        match load(file) {
            Ok(font) => {
                primary = Some(font);
                bold_path = spec.bold_file.map(Path::to_path_buf);
            }
            Err(error) => notes.push(format!(
                "{} {}: {error}{}",
                if spec.resolved {
                    "the font file found earlier for the look"
                } else {
                    "the look's font file"
                },
                file.display(),
                if spec.family.is_empty() {
                    String::new()
                } else {
                    format!("; looking for `{}` instead", spec.family)
                }
            )),
        }
    }
    if primary.is_none() && looked_up && !spec.family.is_empty() {
        match dirs.find(spec.family, want_bold) {
            Some(found) => match load(&found.regular) {
                Ok(font) => {
                    primary = Some(font);
                    bold_path = found.bold;
                }
                Err(error) => notes.push(format!(
                    "the look's font `{}`: {}: {error}",
                    spec.family,
                    found.regular.display()
                )),
            },
            None => notes.push(format!(
                "the look's font `{}` has no .ttf or .otf file in the font directories",
                spec.family
            )),
        }
    }
    // The note ends with the fallback only when the default font was the
    // outcome: a file that failed but whose family was found says no more.
    let default_used = primary.is_none();
    let primary = match primary {
        Some(primary) => primary,
        None => find_in(spec.given, well_known, &mut dirs).map_err(|error| match error {
            Error::NoneFound { tried, .. } => Error::NoneFound {
                named: std::mem::take(&mut notes),
                tried,
            },
            other => other,
        })?,
    };
    let resolved = Resolved {
        regular: primary.path.clone(),
        bold: bold_path.clone(),
    };
    let regular = primary.regular_weight();
    let mut loaded = faces::load(&primary, regular, bold_path.as_deref(), &wanted);
    let display = match display_family(spec, looked_up, &mut dirs, &mut notes) {
        Some(faces) => faces,
        None => faces::load_display(&primary, spec.display),
    };
    // The italic loads at the first italic run (`Text::load_italic`), so an
    // app that never draws one never holds it.
    let italic = spec
        .italic
        .then(|| faces::italic_loader(&primary, crate::text::face::clamp(spec.body)));
    // A regular face no wanted weight draws (the bar at 500 has only its
    // Medium) is not kept: the face at the body weight becomes the primary
    // and the regular file's memory is released.
    let (face, weight) = match faces::promote(&mut loaded, regular, &wanted, spec.body) {
        Some(body) => (body.font, body.weight),
        None => (primary.face, regular),
    };
    let mut text = text_of(face, weight, spec.fallbacks)?.with_body_weight(spec.body);
    for face in loaded {
        text = text.with_face(face.weight, face.italic, face.font);
    }
    for face in display {
        text = text.with_display_face(face.weight, face.font);
    }
    if let Some(load) = italic {
        text = text.with_lazy_italic(load);
    }
    let note = (!notes.is_empty()).then(|| {
        let tail = if default_used {
            "; using the default font"
        } else {
            ""
        };
        format!("{}{tail}", notes.join("; "))
    });
    Ok((text, note, resolved))
}

/// The font directories, listed at most once and only when asked: the
/// usual ones, then fontconfig's, which are read only when the usual ones
/// have not got what is looked for.
struct Dirs<F, G> {
    list: Option<F>,
    dirs: Vec<PathBuf>,
    more_list: Option<G>,
    more: Vec<PathBuf>,
}

impl<F: FnOnce() -> Vec<PathBuf>, G: FnOnce() -> Vec<PathBuf>> Dirs<F, G> {
    fn new(list: F, more: G) -> Self {
        Self {
            list: Some(list),
            dirs: Vec::new(),
            more_list: Some(more),
            more: Vec::new(),
        }
    }

    /// The usual directories.
    fn get(&mut self) -> &[PathBuf] {
        if let Some(list) = self.list.take() {
            self.dirs = list();
        }
        &self.dirs
    }

    /// fontconfig's directories, less the usual ones.
    fn more(&mut self) -> &[PathBuf] {
        self.get();
        if let Some(list) = self.more_list.take() {
            let usual = &self.dirs;
            self.more = list();
            self.more.retain(|dir| !usual.contains(dir));
        }
        &self.more
    }

    /// `family`'s files from the usual directories, else fontconfig's.
    fn find(&mut self, family: &str, want_bold: bool) -> Option<family::Family> {
        family::find_family(family, self.get(), want_bold)
            .or_else(|| family::find_family(family, self.more(), want_bold))
    }
}

/// The display faces from `spec.display_family`, when it names a family
/// the font directories hold: its display optical size where it has one,
/// else its text faces nearest each wanted weight, at most
/// [`faces::MAX_DISPLAY`]. `None` (with a note when the family was not
/// found or did not load) leaves the display faces to `spec.family`.
fn display_family(
    spec: &Spec<'_>,
    looked_up: bool,
    dirs: &mut Dirs<impl FnOnce() -> Vec<PathBuf>, impl FnOnce() -> Vec<PathBuf>>,
    notes: &mut Vec<String>,
) -> Option<Vec<faces::Loaded>> {
    if !looked_up || spec.display.is_empty() || spec.display_family.is_empty() {
        return None;
    }
    let want_bold = spec.display.iter().any(|&weight| weight > 500);
    let Some(found) = dirs.find(spec.display_family, want_bold) else {
        notes.push(format!(
            "the look's display font `{}` has no .ttf or .otf file in the font directories; the clock draws `{}`",
            spec.display_family, spec.family
        ));
        return None;
    };
    let font = match load(&found.regular) {
        Ok(font) => font,
        Err(error) => {
            notes.push(format!(
                "the look's display font `{}`: {}: {error}",
                spec.display_family,
                found.regular.display()
            ));
            return None;
        }
    };
    let optical = faces::load_display(&font, spec.display);
    if !optical.is_empty() {
        return Some(optical);
    }
    // No optical size: the family's text faces are its display faces.
    let wanted: Vec<u16> = spec
        .display
        .iter()
        .map(|&weight| crate::text::face::clamp(weight))
        .collect();
    let regular = font.regular_weight();
    let mut faces = faces::load(&font, regular, found.bold.as_deref(), &wanted);
    faces.retain(|face| !face.italic);
    let wants_regular = wanted.iter().any(|&want| {
        let weights = std::iter::once(regular).chain(faces.iter().map(|face| face.weight));
        crate::text::face::nearest(want, weights) == Some(0)
    });
    if wants_regular {
        faces.insert(
            0,
            faces::Loaded {
                weight: regular,
                italic: false,
                font: font.face,
            },
        );
    }
    faces.truncate(faces::MAX_DISPLAY);
    (!faces.is_empty()).then_some(faces)
}

/// The font `--font` names, or the first usable well-known one. Reads no
/// directory: [`text`] and [`text_with`] also look for
/// [`DEFAULT_FAMILIES`] in the font directories.
pub fn find(given: Option<&Path>) -> Result<Font, Error> {
    find_in(given, WELL_KNOWN, &mut Dirs::new(Vec::new, Vec::new))
}

/// The font `given` names; else the first usable file of `well_known`;
/// else the first of [`DEFAULT_FAMILIES`] the directories `dirs` lists
/// have, which are listed only then.
fn find_in(
    given: Option<&Path>,
    well_known: &[&str],
    dirs: &mut Dirs<impl FnOnce() -> Vec<PathBuf>, impl FnOnce() -> Vec<PathBuf>>,
) -> Result<Font, Error> {
    if let Some(path) = given {
        return load(path).map_err(|error| Error::Given {
            path: path.to_owned(),
            error,
        });
    }
    let mut tried = Vec::new();
    for candidate in well_known {
        let path = Path::new(candidate);
        match load(path) {
            Ok(font) => return Ok(font),
            // Absent is the common case, and says nothing worth listing.
            Err(FileError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => tried.push((path.to_owned(), error)),
        }
    }
    // Every default family in the usual directories before fontconfig's
    // are read: a machine that has one there pays nothing for them.
    for fontconfig in [false, true] {
        for name in DEFAULT_FAMILIES {
            let list = if fontconfig { dirs.more() } else { dirs.get() };
            let Some(found) = family::find_family(name, list, false) else {
                continue;
            };
            match load(&found.regular) {
                Ok(font) => return Ok(font),
                Err(error) => tried.push((found.regular, error)),
            }
        }
    }
    Err(Error::NoneFound {
        named: Vec::new(),
        tried,
    })
}

/// A font file's bytes, mapped or read.
enum Bytes {
    Mapped(&'static [u8]),
    Read(Vec<u8>),
}

/// Opens `path` and maps or reads it, refusing what is not a regular,
/// non-empty file within [`MAX_FONT`].
fn bytes_of(path: &Path) -> Result<Bytes, FileError> {
    bytes_if(path, true)?.ok_or(FileError::NotRegular)
}

/// [`bytes_of`], but `None` rather than reading the file into the heap
/// when it cannot be mapped and `read` is false: what a face past the
/// heap's cap asks ([`faces`]).
fn bytes_if(path: &Path, read: bool) -> Result<Option<Bytes>, FileError> {
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map_err(|errno| FileError::Io(errno.into()))?;
    let stat = fstat(&fd).map_err(|errno| FileError::Io(errno.into()))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(FileError::NotRegular);
    }
    let size = u64::try_from(stat.st_size).unwrap_or(0);
    if size == 0 {
        return Err(FileError::Empty);
    }
    if size > MAX_FONT {
        return Err(FileError::TooLarge(size));
    }
    if let Some(bytes) =
        scootbg_mem::file::map_if_read_only(&fd, MAX_FONT).map_err(FileError::Io)?
    {
        return Ok(Some(Bytes::Mapped(bytes)));
    }
    if !read {
        return Ok(None);
    }
    read_capped(fd, size).map(|bytes| Some(Bytes::Read(bytes)))
}

/// Loads the font at `path`, mapped or read (see the module docs).
pub fn load(path: &Path) -> Result<Font, FileError> {
    // A variable font draws its regular instance as the primary, whatever
    // its axis's default (a light-default font would otherwise draw light
    // text as "regular").
    font_of(path, bytes_of(path)?, Some(REGULAR), false)
}

/// [`load`], with a variable font's `wght` axis set to `at` (clamped to
/// the axis; ignored for a font with none), and `None` for a file that
/// would be read into the heap when `read` is false.
fn load_at(path: &Path, read: bool, at: Option<u16>) -> Result<Option<Font>, FileError> {
    bytes_if(path, read)?
        .map(|bytes| font_of(path, bytes, at, false))
        .transpose()
}

/// The `wght` axis of `face`, if it has one with finite, ordered bounds.
fn wght_of(face: &impl VariableFont) -> Option<Axis> {
    axis_of(face, b"wght")
}

/// The axis `tag` of `face`, if it has one with finite, ordered bounds.
fn axis_of(face: &impl VariableFont, tag: &[u8; 4]) -> Option<Axis> {
    face.variations()
        .into_iter()
        .find(|axis| axis.tag == *tag)
        .map(|axis| Axis {
            min: axis.min_value,
            default: axis.default_value,
            max: axis.max_value,
        })
        .filter(|axis| axis.min.is_finite() && axis.max.is_finite() && axis.min <= axis.max)
}

/// `face` with its `wght` axis at `at`, clamped to the axis, when it has
/// one and `at` is given, and with `display` its `opsz` axis at its top
/// (the display optical size); its two axes either way.
fn weighted<F: VariableFont>(
    mut face: F,
    at: Option<u16>,
    display: bool,
) -> (F, Option<Axis>, Option<Axis>) {
    let wght = wght_of(&face);
    let opsz = axis_of(&face, b"opsz");
    if let (Some(axis), Some(at)) = (wght, at) {
        face.set_variation(b"wght", f32::from(axis.clamp(at)));
    }
    if let (Some(axis), true) = (opsz, display) {
        face.set_variation(b"opsz", axis.max);
    }
    (face, wght, opsz)
}

/// The font `bytes` hold, read from `path`, its `wght` axis at `at`
/// ([`load_at`]), at the display optical size with `display`.
fn font_of(path: &Path, bytes: Bytes, at: Option<u16>, display: bool) -> Result<Font, FileError> {
    let (face, held, mapped, wght, opsz) = match bytes {
        Bytes::Mapped(bytes) => {
            let face = FontRef::try_from_slice(bytes).map_err(|_| FileError::NotAFont)?;
            let (face, wght, opsz) = weighted(face, at, display);
            (FontArc::new(face), Held::Mapped, Some(bytes), wght, opsz)
        }
        Bytes::Read(bytes) => {
            let face = FontVec::try_from_vec(bytes).map_err(|_| FileError::NotAFont)?;
            let (face, wght, opsz) = weighted(face, at, display);
            (FontArc::new(face), Held::Read, None, wght, opsz)
        }
    };
    Ok(Font {
        face,
        path: path.to_owned(),
        held,
        mapped,
        wght,
        opsz,
    })
}

/// Another instance of the variable font `font` with its `wght` axis at
/// `at` (clamped to the axis): parsed from the mapped pages when `font` is
/// mapped (no new mapping, no read), else the file read again, which only
/// `read` allows. `None` when `font` has no `wght` axis, or it is past
/// `read`, or it cannot be loaded again.
fn instance(font: &Font, at: u16, read: bool) -> Option<Font> {
    font.wght?;
    let bytes = match font.mapped {
        Some(bytes) => Bytes::Mapped(bytes),
        None => bytes_if(&font.path, read).ok()??,
    };
    let again = font_of(&font.path, bytes, Some(at), false).ok()?;
    // The file read again may no longer be the variable font it was.
    again.wght.is_some().then_some(again)
}

/// Another instance of the variable font `font` at its display optical
/// size (its `opsz` axis at the top) and its `wght` axis at `at`, shared
/// or read again as [`instance`] does. `None` when `font` has no `opsz`
/// axis, or it is past `read`, or it cannot be loaded again.
fn display_instance(font: &Font, at: u16, read: bool) -> Option<Font> {
    font.opsz?;
    let bytes = match font.mapped {
        Some(bytes) => Bytes::Mapped(bytes),
        None => bytes_if(&font.path, read).ok()??,
    };
    let again = font_of(&font.path, bytes, Some(at), true).ok()?;
    again.opsz.is_some().then_some(again)
}

/// The file's bytes, at most [`MAX_FONT`]: a file that grew past it since
/// `fstat` is refused rather than read without end.
fn read_capped(fd: std::os::fd::OwnedFd, size: u64) -> Result<Vec<u8>, FileError> {
    // At most `MAX_FONT`, which fits a `usize` on every Linux target. One
    // byte past the size `fstat` gave, so `read_to_end` reaches the end of
    // the file without growing the block (growing is infallible). Fallible:
    // this is the largest block the bar owns, and a refusal is a named
    // error, not an abort.
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(usize::try_from(size).unwrap_or(0).saturating_add(1))
        .map_err(|_| FileError::NoMemory(size))?;
    std::fs::File::from(fd)
        .take(MAX_FONT + 1)
        .read_to_end(&mut bytes)
        .map_err(FileError::Io)?;
    let read = bytes.len() as u64;
    if read > MAX_FONT {
        return Err(FileError::TooLarge(read));
    }
    if read == 0 {
        return Err(FileError::Empty);
    }
    Ok(bytes)
}
